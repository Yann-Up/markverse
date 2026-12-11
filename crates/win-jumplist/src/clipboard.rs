//! Native Windows `CF_HDROP` file clipboard helper so users can paste copied
//! Markdown files directly into WeChat, DingTalk, Feishu, QQ, Slack, or Explorer.

use std::path::Path;

/// Copies a local file path to the Windows clipboard using `CF_HDROP` (`DROPFILES`).
///
/// On non-Windows targets this returns an error (handled natively on macOS/Linux in `desktop`).
#[cfg(not(target_os = "windows"))]
pub fn copy_file_to_clipboard(_path: &Path) -> Result<(), String> {
    Err("CF_HDROP clipboard is only available on Windows".into())
}

#[cfg(target_os = "windows")]
pub fn copy_file_to_clipboard(path: &Path) -> Result<(), String> {
    imp::copy_file_to_clipboard(path)
}

#[cfg(target_os = "windows")]
mod imp {
    use std::{
        ffi::OsStr, mem::size_of, os::windows::ffi::OsStrExt, path::Path, ptr, thread,
        time::Duration,
    };
    use windows::Win32::{
        Foundation::{FALSE, GlobalFree, HANDLE, HGLOBAL, POINT, TRUE},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
        UI::Shell::DROPFILES,
    };

    /// Standard Win32 `CF_HDROP` clipboard format identifier.
    const CF_HDROP: u32 = 15;

    /// Strip `\\?\` / `\\?\UNC\` extended-length prefixes that many Windows apps
    /// (including WeChat and Explorer) reject inside `CF_HDROP`.
    fn clean_win_path(path: &Path) -> String {
        let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let raw = resolved.to_string_lossy();
        if let Some(unc) = raw.strip_prefix("\\\\?\\UNC\\") {
            format!("\\\\{unc}")
        } else if let Some(disk) = raw.strip_prefix("\\\\?\\") {
            disk.to_owned()
        } else {
            raw.into_owned()
        }
        .replace('/', "\\")
    }

    pub(super) fn copy_file_to_clipboard(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err("File does not exist on disk".into());
        }
        let clean = clean_win_path(path);
        // UTF-16LE file path + NUL terminator + final NUL list terminator.
        let mut wide: Vec<u16> = OsStr::new(&clean).encode_wide().collect();
        wide.push(0);
        wide.push(0);

        let header_bytes = size_of::<DROPFILES>();
        let total_bytes = header_bytes + wide.len() * size_of::<u16>();

        // SAFETY: Standard Win32 GlobalAlloc/GlobalLock/SetClipboardData sequence.
        // Ownership of `hglobal` transfers to the OS upon `SetClipboardData` success;
        // on any error prior to that, we free `hglobal` ourselves.
        unsafe {
            let hglobal: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, total_bytes)
                .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
            let locked = GlobalLock(hglobal) as *mut u8;
            if locked.is_null() {
                let _ = GlobalFree(Some(hglobal));
                return Err("GlobalLock returned null".into());
            }

            let header = DROPFILES {
                pFiles: header_bytes as u32,
                pt: POINT { x: 0, y: 0 },
                fNC: FALSE,
                fWide: TRUE,
            };
            ptr::write_unaligned(locked as *mut DROPFILES, header);
            ptr::copy_nonoverlapping(
                wide.as_ptr() as *const u8,
                locked.add(header_bytes),
                wide.len() * size_of::<u16>(),
            );
            let _ = GlobalUnlock(hglobal);

            // Retry OpenClipboard briefly in case another app holds the clipboard lock.
            let mut opened = false;
            for _ in 0..4 {
                if OpenClipboard(None).is_ok() {
                    opened = true;
                    break;
                }
                thread::sleep(Duration::from_millis(15));
            }
            if !opened {
                let _ = GlobalFree(Some(hglobal));
                return Err("OpenClipboard failed (clipboard busy)".into());
            }

            if let Err(e) = EmptyClipboard() {
                let _ = CloseClipboard();
                let _ = GlobalFree(Some(hglobal));
                return Err(format!("EmptyClipboard failed: {e}"));
            }

            let set_res = SetClipboardData(CF_HDROP, Some(HANDLE(hglobal.0)));
            let _ = CloseClipboard();
            if let Err(e) = set_res {
                let _ = GlobalFree(Some(hglobal));
                return Err(format!("SetClipboardData(CF_HDROP) failed: {e}"));
            }
        }
        Ok(())
    }
}

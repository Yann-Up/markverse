//! PicGo / PicList local HTTP server image-hosting backend.
//!
//! Speaks the standard PicGo Server protocol (`POST http://127.0.0.1:36677/upload`
//! with `{"list": ["/abs/path/to/image.png"]}` -> `{"success": true, "result": ["https://..."]}`),
//! unlocking all PicGo/PicList uploaders and plugins with zero extra runtime dependencies.

#[cfg(feature = "desktop")]
use super::generate_filename;
use super::{
    ImagePayload, MediaStore, ProbeResult, StoreContext, StoredImage, media_is_zh, msg_zh_en,
};
use crate::preferences::{DEFAULT_PICGO_SERVER_URL, ImageNamingRule};
use std::{
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};
#[cfg(feature = "desktop")]
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(feature = "desktop")]
static PICGO_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub struct PicGoMediaStore {
    server_url: String,
    #[cfg_attr(not(feature = "desktop"), allow(dead_code))]
    naming: ImageNamingRule,
}

impl PicGoMediaStore {
    pub fn new(server_url: String, naming: ImageNamingRule) -> Self {
        Self { server_url, naming }
    }
}

pub fn normalize_picgo_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let effective = if trimmed.is_empty() {
        DEFAULT_PICGO_SERVER_URL
    } else {
        trimmed
    };
    if effective
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(msg_zh_en(
            "PicGo 上传地址包含非法空格或控制字符",
            "PicGo server URL contains invalid whitespace or control characters",
        )
        .into());
    }
    if !effective.starts_with("http://") && !effective.starts_with("https://") {
        return Err(msg_zh_en(
            "PicGo 上传地址必须以 http:// 或 https:// 开头",
            "PicGo server URL must start with http:// or https://",
        )
        .into());
    }
    let Some((host, _port)) = extract_host_port(effective) else {
        return Err(msg_zh_en(
            "无法解析 PicGo 服务主机与端口",
            "Failed to parse PicGo server host and port",
        )
        .into());
    };
    if !is_loopback_host(&host) {
        return Err(msg_zh_en(
            "PicGo Server 协议需读取本机临时文件，仅支持本地回环地址（127.0.0.1 / localhost / [::1]）",
            "PicGo Server reads local temporary files and only supports loopback addresses (127.0.0.1 / localhost / [::1])",
        )
        .into());
    }
    Ok(effective.to_owned())
}

pub fn extract_host_port(url: &str) -> Option<(String, u16)> {
    let (default_port, rest) = if let Some(r) = url.strip_prefix("https://") {
        (443u16, r)
    } else {
        (80u16, url.strip_prefix("http://")?)
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let end = bracketed.find(']')?;
        let host = &bracketed[..end];
        let after = &bracketed[end + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse::<u16>().ok()?
        } else {
            default_port
        };
        return Some((host.to_owned(), port));
    }
    if let Some((host, port_str)) = host_port.rsplit_once(':') {
        if host.is_empty() {
            return None;
        }
        let port = port_str.parse::<u16>().ok()?;
        Some((host.to_owned(), port))
    } else {
        Some((host_port.to_owned(), default_port))
    }
}

pub fn is_loopback_host(host: &str) -> bool {
    let lower = host.trim().to_ascii_lowercase();
    lower == "localhost" || lower == "127.0.0.1" || lower == "::1" || lower.starts_with("127.")
}

pub fn parse_picgo_response(body: &str) -> Result<String, String> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|e| {
        if media_is_zh() {
            format!("PicGo 返回格式异常：{e}")
        } else {
            format!("Invalid PicGo response JSON: {e}")
        }
    })?;
    let success = json
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !success {
        let msg = json
            .get("message")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                msg_zh_en(
                    "PicGo 上传返回失败（success=false），请检查 PicGo 图床配置",
                    "PicGo upload failed (success=false); check your PicGo uploader settings",
                )
            });
        return Err(msg.to_owned());
    }
    let url = json
        .get("result")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            msg_zh_en(
                "PicGo 未返回有效的图片链接",
                "PicGo did not return a valid image URL",
            )
            .to_owned()
        })?;
    Ok(url.to_owned())
}

#[cfg(feature = "desktop")]
struct TempDirGuard(PathBuf);

#[cfg(feature = "desktop")]
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl MediaStore for PicGoMediaStore {
    fn kind(&self) -> &'static str {
        "picgo"
    }

    fn put(&self, payload: &ImagePayload, ctx: &StoreContext) -> Result<StoredImage, String> {
        #[cfg(not(feature = "desktop"))]
        {
            let _ = (payload, ctx);
            Err(msg_zh_en(
                "当前无桌面网络客户端构建，无法调用 PicGo 上传",
                "PicGo upload requires the desktop build with HTTP support",
            )
            .into())
        }
        #[cfg(feature = "desktop")]
        {
            let url = normalize_picgo_url(&self.server_url)?;
            let (host, _port) = extract_host_port(&url).ok_or_else(|| {
                msg_zh_en(
                    "无法解析 PicGo 服务地址",
                    "Failed to parse PicGo server URL",
                )
                .to_owned()
            })?;

            let doc_stem = ctx
                .doc_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str());
            let filename = generate_filename(payload, self.naming, doc_stem);
            let seq = PICGO_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let temp_dir =
                std::env::temp_dir().join(format!("markverse-picgo-{}-{seq}", std::process::id()));
            std::fs::create_dir_all(&temp_dir).map_err(|e| {
                if media_is_zh() {
                    format!("无法创建 PicGo 临时目录：{e}")
                } else {
                    format!("Failed to create PicGo temp directory: {e}")
                }
            })?;
            let _dir_guard = TempDirGuard(temp_dir.clone());
            let temp_path = temp_dir.join(&filename);
            std::fs::write(&temp_path, &payload.bytes).map_err(|e| {
                if media_is_zh() {
                    format!("无法写入 PicGo 临时图片：{e}")
                } else {
                    format!("Failed to write PicGo temp image: {e}")
                }
            })?;

            let path_str = temp_path.to_string_lossy().into_owned();
            let req_body = serde_json::json!({ "list": [path_str] }).to_string();

            let mut cfg_builder = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(20)))
                .http_status_as_error(false);
            if is_loopback_host(&host) {
                cfg_builder = cfg_builder.proxy(None);
            }
            let agent: ureq::Agent = cfg_builder.build().into();
            let mut resp = agent
                .post(&url)
                .header("Content-Type", "application/json")
                .send(req_body)
                .map_err(|e| {
                    if media_is_zh() {
                        format!(
                            "无法连接到 PicGo 服务（{url}）：{e}。请确认 PicGo / PicList 已启动并开启 Server"
                        )
                    } else {
                        format!(
                            "Cannot connect to PicGo server ({url}): {e}. Ensure PicGo / PicList is running with Server enabled"
                        )
                    }
                })?;

            let status = resp.status().as_u16();
            let body = resp.body_mut().read_to_string().unwrap_or_default();

            if !(200..300).contains(&status) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body)
                    && let Some(msg) = json.get("message").and_then(|v| v.as_str())
                    && !msg.trim().is_empty()
                {
                    return Err(if media_is_zh() {
                        format!("PicGo 上传失败 (HTTP {status})：{msg}")
                    } else {
                        format!("PicGo upload failed (HTTP {status}): {msg}")
                    });
                }
                return Err(if media_is_zh() {
                    format!("PicGo 上传失败 (HTTP {status})")
                } else {
                    format!("PicGo upload failed (HTTP {status})")
                });
            }

            let uploaded_url = parse_picgo_response(&body)?;
            Ok(StoredImage {
                markdown_url: uploaded_url,
                alt: payload.alt.clone(),
                local_preview_path: None,
                backend_label: "PicGo",
                fell_back_to_local: false,
                warning: None,
            })
        }
    }

    fn probe(&self) -> Result<ProbeResult, String> {
        let url = normalize_picgo_url(&self.server_url)?;
        let (host, port) = extract_host_port(&url).ok_or_else(|| {
            msg_zh_en(
                "无法解析 PicGo 服务主机与端口",
                "Failed to parse PicGo server host and port",
            )
            .to_owned()
        })?;
        let started = Instant::now();
        let addr_str = format!("{host}:{port}");
        let addrs: Vec<_> = addr_str
            .to_socket_addrs()
            .map_err(|e| {
                if media_is_zh() {
                    format!("无法解析地址 {addr_str}：{e}")
                } else {
                    format!("Failed to resolve {addr_str}: {e}")
                }
            })?
            .collect();
        if addrs.is_empty() {
            return Err(if media_is_zh() {
                format!("无法解析地址 {addr_str}")
            } else {
                format!("Failed to resolve {addr_str}")
            });
        }
        let mut last_err = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                Ok(_stream) => {
                    let latency_ms = started.elapsed().as_millis() as u64;
                    return Ok(ProbeResult {
                        ok: true,
                        latency_ms,
                        message: if media_is_zh() {
                            format!("已检测到 PicGo 服务运行中（{addr_str}）")
                        } else {
                            format!("PicGo server is reachable ({addr_str})")
                        },
                    });
                }
                Err(e) => last_err = Some(e),
            }
        }
        let reason = last_err.map(|e| e.to_string()).unwrap_or_default();
        Err(if media_is_zh() {
            format!(
                "未连接到 PicGo 服务（{addr_str}）：{reason}。请确认 PicGo / PicList 已启动并在设置中开启了 Server"
            )
        } else {
            format!(
                "Cannot connect to PicGo server ({addr_str}): {reason}. Ensure PicGo / PicList is running with Server enabled"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn validates_and_normalizes_picgo_url_and_loopback() {
        assert_eq!(normalize_picgo_url("").unwrap(), DEFAULT_PICGO_SERVER_URL);
        assert_eq!(
            normalize_picgo_url("  http://127.0.0.1:36677/upload  ").unwrap(),
            "http://127.0.0.1:36677/upload"
        );
        assert!(normalize_picgo_url("ftp://127.0.0.1:36677/upload").is_err());
        assert!(normalize_picgo_url("http://example.com:36677/upload").is_err());
        assert!(normalize_picgo_url("http://[::1]:36677/upload").is_ok());
        assert_eq!(
            extract_host_port("http://127.0.0.1:36677/upload"),
            Some(("127.0.0.1".into(), 36677))
        );
        assert_eq!(
            extract_host_port("http://localhost:36677/upload"),
            Some(("localhost".into(), 36677))
        );
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("::1"));
        assert!(!is_loopback_host("example.com"));
    }

    #[test]
    fn parses_picgo_upload_response_and_rejects_failures() {
        let ok = r#"{"success":true,"result":["https://cdn.example.com/a.png"]}"#;
        assert_eq!(
            parse_picgo_response(ok).unwrap(),
            "https://cdn.example.com/a.png"
        );
        let err = r#"{"success":false,"message":"upload failed"}"#;
        assert_eq!(parse_picgo_response(err).unwrap_err(), "upload failed");
        let empty = r#"{"success":true,"result":[]}"#;
        assert!(parse_picgo_response(empty).is_err());
    }

    #[test]
    fn probes_local_tcp_listener_without_side_effects() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        let store = PicGoMediaStore::new(
            format!("http://127.0.0.1:{port}/upload"),
            ImageNamingRule::DateHash,
        );
        let res = store
            .probe()
            .expect("probe must succeed against live listener");
        assert!(res.ok);
    }
}

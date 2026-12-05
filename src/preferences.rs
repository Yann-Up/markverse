//! Versioned, bounded settings; native migration uses a separate settings file.
use crate::storage::{self, FileSnapshot};
use std::{io, path::PathBuf, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearanceMode {
    Light,
    Dark,
    System,
}

impl AppearanceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProseFont {
    System,
    Serif,
    Mono,
}

impl ProseFont {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Serif => "serif",
            Self::Mono => "mono",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(Self::System),
            "serif" => Some(Self::Serif),
            "mono" => Some(Self::Mono),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLanguage {
    ZhCn,
    En,
}

impl UiLanguage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::En => "en",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "zh-CN" | "zh" => Some(Self::ZhCn),
            "en" | "en-US" => Some(Self::En),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEndingPref {
    Auto,
    Lf,
    Crlf,
}

impl LineEndingPref {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Lf => "lf",
            Self::Crlf => "crlf",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "lf" => Some(Self::Lf),
            "crlf" => Some(Self::Crlf),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    // ── Appearance ──────────────────────────────────────────────────────────
    pub theme: String,
    pub appearance: AppearanceMode,
    /// Retained for v1 compatibility (`appearance == AppearanceMode::System`).
    pub system: bool,
    pub language: UiLanguage,
    /// Interface chrome font size in DIP (`12` | `13` | `14`).
    pub ui_scale: u8,
    /// Optional explicit UI font family (`""` = platform default).
    pub ui_font: String,

    // ── Typography ──────────────────────────────────────────────────────────
    pub prose_font: ProseFont,
    /// Optional explicit prose/editor font family (`""` = follow `prose_font` preset).
    pub prose_font_family: String,
    /// Optional explicit code/monospace font family (`""` = platform modern monospace).
    pub code_font_family: String,
    /// Retained for backward compatibility with v1 callers (`prose_font == Serif`).
    pub serif: bool,
    /// Editor prose font size in DIP (`14..=24`).
    pub prose: u8,
    /// Line-height scaled by 100 (`150` = 1.50, `168` = 1.68, `185` = 1.85).
    pub line_height_x100: u16,
    /// Code block font size in DIP (`12..=18`).
    pub code_size: u8,
    /// Reading column width in DIP (`640` | `720` | `840` | `960`).
    pub column: u16,

    // ── Reading & Preview ───────────────────────────────────────────────────
    pub open_in_preview: bool,
    pub reading_ribbon: bool,
    pub toc_auto_open: bool,
    pub hide_md_ext: bool,
    pub prune_empty_dirs: bool,

    // ── Writing ─────────────────────────────────────────────────────────────
    pub auto_quiet_chrome: bool,
    pub paragraph_focus: bool,
    pub typewriter: bool,
    pub auto_pairs: bool,
    /// Code-block Tab indentation width (`2` | `4`).
    pub tab_size: u8,

    // ── Files ───────────────────────────────────────────────────────────────
    pub line_ending: LineEndingPref,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: "paper".into(),
            appearance: AppearanceMode::Light,
            system: false,
            language: UiLanguage::ZhCn,
            ui_scale: 13,
            ui_font: String::new(),
            prose_font: ProseFont::System,
            prose_font_family: String::new(),
            code_font_family: String::new(),
            serif: false,
            prose: 16,
            line_height_x100: 168,
            code_size: 14,
            column: 720,
            open_in_preview: true,
            reading_ribbon: true,
            toc_auto_open: true,
            hide_md_ext: true,
            prune_empty_dirs: true,
            auto_quiet_chrome: true,
            paragraph_focus: false,
            typewriter: false,
            auto_pairs: true,
            tab_size: 2,
            line_ending: LineEndingPref::Auto,
        }
    }
}

/// Canonical 8 editorial theme families, each with paired Light & Dark editions.
pub const THEMES: [&str; 8] = [
    "paper", "warm", "mist", "sage", "graphite", "sakura", "lavender", "amber",
];

fn normalize_legacy_theme(raw: &str) -> Option<(&'static str, bool)> {
    match raw {
        "paper" | "pearl" => Some(("paper", false)),
        "warm" => Some(("warm", false)),
        "mist" => Some(("mist", false)),
        "sage" => Some(("sage", false)),
        "graphite" => Some(("graphite", true)),
        "sakura" => Some(("sakura", false)),
        "lavender" => Some(("lavender", false)),
        "amber" | "sand" => Some(("amber", false)),
        "ink" => Some(("mist", true)),
        "pine" => Some(("sage", true)),
        "plum" => Some(("lavender", true)),
        _ => None,
    }
}

impl Preferences {
    pub fn parse(text: &str) -> io::Result<Self> {
        if text.len() > 8192 {
            return Err(io::Error::other("外观配置过大，保留原文件"));
        }
        let mut lines = text.lines();
        let header = lines.next();
        if !matches!(
            header,
            Some("markgo-appearance-v1" | "markgo-appearance-v2" | "markverse-appearance-v2")
        ) {
            return Err(io::Error::other("外观配置版本不受支持，保留原文件"));
        }
        let mut result = Self::default();
        let mut explicit_font = false;
        let mut explicit_appearance = false;
        let mut legacy_dark_theme = false;
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(io::Error::other("外观配置格式不正确"));
            };
            match key {
                "theme" => {
                    let Some((canonical, was_dark_only)) = normalize_legacy_theme(value) else {
                        return Err(io::Error::other("未知主题配置，保留原文件"));
                    };
                    result.theme = canonical.into();
                    legacy_dark_theme = was_dark_only;
                }
                "appearance" => {
                    result.appearance = AppearanceMode::parse(value)
                        .ok_or_else(|| io::Error::other("未知外观模式配置"))?;
                    result.system = result.appearance == AppearanceMode::System;
                    explicit_appearance = true;
                }
                "serif" => {
                    result.serif = value.parse().map_err(io::Error::other)?;
                    if !explicit_font {
                        result.prose_font = if result.serif {
                            ProseFont::Serif
                        } else {
                            ProseFont::System
                        };
                    }
                }
                "prose_font" => {
                    let font = ProseFont::parse(value)
                        .ok_or_else(|| io::Error::other("未知正文字体配置"))?;
                    result.prose_font = font;
                    result.serif = font == ProseFont::Serif;
                    explicit_font = true;
                }
                "system" => {
                    result.system = value.parse().map_err(io::Error::other)?;
                    if !explicit_appearance && result.system {
                        result.appearance = AppearanceMode::System;
                    }
                }
                "language" => {
                    result.language = UiLanguage::parse(value)
                        .ok_or_else(|| io::Error::other("未知界面语言配置"))?;
                }
                "ui_scale" => {
                    result.ui_scale = value.parse().map_err(io::Error::other)?;
                    if !(12..=14).contains(&result.ui_scale) {
                        return Err(io::Error::other("界面字号超出范围"));
                    }
                }
                "ui_font" => {
                    if !valid_font_name(value) {
                        return Err(io::Error::other("界面字体名称无效"));
                    }
                    result.ui_font = value.to_owned();
                }
                "prose_font_family" => {
                    if !valid_font_name(value) {
                        return Err(io::Error::other("正文字体名称无效"));
                    }
                    result.prose_font_family = value.to_owned();
                }
                "code_font_family" => {
                    if !valid_font_name(value) {
                        return Err(io::Error::other("代码字体名称无效"));
                    }
                    result.code_font_family = value.to_owned();
                }
                "prose" => {
                    result.prose = value.parse().map_err(io::Error::other)?;
                    if !(14..=24).contains(&result.prose) {
                        return Err(io::Error::other("字号超出范围"));
                    }
                }
                "line_height" => {
                    result.line_height_x100 = value.parse().map_err(io::Error::other)?;
                    if ![150, 168, 185].contains(&result.line_height_x100) {
                        return Err(io::Error::other("行高超出范围"));
                    }
                }
                "code_size" => {
                    result.code_size = value.parse().map_err(io::Error::other)?;
                    if !(12..=18).contains(&result.code_size) {
                        return Err(io::Error::other("代码字号超出范围"));
                    }
                }
                "column" => {
                    result.column = value.parse().map_err(io::Error::other)?;
                    if ![640, 720, 840, 960].contains(&result.column) {
                        return Err(io::Error::other("阅读宽度超出范围"));
                    }
                }
                "open_in_preview" => {
                    result.open_in_preview = value.parse().map_err(io::Error::other)?
                }
                "reading_ribbon" => {
                    result.reading_ribbon = value.parse().map_err(io::Error::other)?
                }
                "toc_auto_open" => {
                    result.toc_auto_open = value.parse().map_err(io::Error::other)?
                }
                "hide_md_ext" => result.hide_md_ext = value.parse().map_err(io::Error::other)?,
                "prune_empty_dirs" => {
                    result.prune_empty_dirs = value.parse().map_err(io::Error::other)?
                }
                "auto_quiet_chrome" => {
                    result.auto_quiet_chrome = value.parse().map_err(io::Error::other)?
                }
                "paragraph_focus" => {
                    result.paragraph_focus = value.parse().map_err(io::Error::other)?
                }
                "typewriter" => result.typewriter = value.parse().map_err(io::Error::other)?,
                "auto_pairs" => result.auto_pairs = value.parse().map_err(io::Error::other)?,
                "tab_size" => {
                    result.tab_size = value.parse().map_err(io::Error::other)?;
                    if ![2, 4].contains(&result.tab_size) {
                        return Err(io::Error::other("缩进宽度超出范围"));
                    }
                }
                "line_ending" => {
                    result.line_ending = LineEndingPref::parse(value)
                        .ok_or_else(|| io::Error::other("未知换行符配置"))?;
                }
                _ => return Err(io::Error::other("未知外观配置，保留原文件")),
            }
        }
        if !explicit_appearance && !result.system && legacy_dark_theme {
            result.appearance = AppearanceMode::Dark;
        }
        Ok(result)
    }

    pub fn encode(&self) -> Arc<str> {
        let prose_font = if self.serif && self.prose_font == ProseFont::System {
            ProseFont::Serif
        } else {
            self.prose_font
        };
        let serif = prose_font == ProseFont::Serif;
        let system = self.appearance == AppearanceMode::System;
        format!(
            "markverse-appearance-v2\n\
theme={}\n\
appearance={}\n\
system={}\n\
language={}\n\
ui_scale={}\n\
ui_font={}\n\
prose_font={}\n\
prose_font_family={}\n\
code_font_family={}\n\
serif={}\n\
prose={}\n\
line_height={}\n\
code_size={}\n\
column={}\n\
open_in_preview={}\n\
reading_ribbon={}\n\
toc_auto_open={}\n\
hide_md_ext={}\n\
prune_empty_dirs={}\n\
auto_quiet_chrome={}\n\
paragraph_focus={}\n\
typewriter={}\n\
auto_pairs={}\n\
tab_size={}\n\
line_ending={}\n",
            self.theme,
            self.appearance.as_str(),
            system,
            self.language.as_str(),
            self.ui_scale,
            sanitize_font_name(&self.ui_font),
            prose_font.as_str(),
            sanitize_font_name(&self.prose_font_family),
            sanitize_font_name(&self.code_font_family),
            serif,
            self.prose,
            self.line_height_x100,
            self.code_size,
            self.column,
            self.open_in_preview,
            self.reading_ribbon,
            self.toc_auto_open,
            self.hide_md_ext,
            self.prune_empty_dirs,
            self.auto_quiet_chrome,
            self.paragraph_focus,
            self.typewriter,
            self.auto_pairs,
            self.tab_size,
            self.line_ending.as_str(),
        )
        .into()
    }
}

fn valid_font_name(value: &str) -> bool {
    value.len() <= 96 && !value.chars().any(|c| c.is_control())
}

fn sanitize_font_name(value: &str) -> String {
    let cleaned: String = value.chars().filter(|c| !c.is_control()).take(96).collect();
    cleaned.trim().to_owned()
}

pub struct Store {
    path: PathBuf,
    snapshot: Option<FileSnapshot>,
}
impl Store {
    pub fn load_with_fallback(
        path: PathBuf,
        previous: Option<PathBuf>,
    ) -> io::Result<(Self, Preferences)> {
        let (store, preferences) = Self::load(path)?;
        if store.snapshot.is_none()
            && let Some(previous) = previous
        {
            if let Ok(snapshot) = storage::open_bounded(&previous, 64 * 1024)
                && let Ok(parsed) = Preferences::parse(&snapshot.source)
            {
                return Ok((store, parsed));
            }
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Appearance {
                theme: String,
                #[serde(rename = "fontSize")]
                prose: f32,
                width: f32,
                serif: bool,
            }
            let snapshot = match storage::open_bounded(&previous, 64 * 1024) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((store, preferences)),
                Err(e) => return Err(e),
            };
            let old: Appearance =
                serde_json::from_str(&snapshot.source).map_err(io::Error::other)?;
            if !(normalize_legacy_theme(old.theme.as_str()).is_some() || old.theme == "system")
                || !(14. ..=24.).contains(&old.prose)
                || ![640., 720., 840.].contains(&old.width)
            {
                return Err(io::Error::other("旧外观配置无效，已保留原文件"));
            }
            let (theme, appearance) = if old.theme == "system" {
                ("paper".into(), AppearanceMode::System)
            } else {
                let (canonical, dark) =
                    normalize_legacy_theme(&old.theme).unwrap_or(("paper", false));
                (
                    canonical.into(),
                    if dark {
                        AppearanceMode::Dark
                    } else {
                        AppearanceMode::Light
                    },
                )
            };
            return Ok((
                store,
                Preferences {
                    system: appearance == AppearanceMode::System,
                    appearance,
                    theme,
                    prose: old.prose.round() as u8,
                    column: old.width as u16,
                    serif: old.serif,
                    prose_font: if old.serif {
                        ProseFont::Serif
                    } else {
                        ProseFont::System
                    },
                    ..Preferences::default()
                },
            ));
        }
        Ok((store, preferences))
    }
    pub fn load(path: PathBuf) -> io::Result<(Self, Preferences)> {
        match storage::open(&path) {
            Ok(snapshot) => {
                let preferences = Preferences::parse(&snapshot.source)?;
                Ok((
                    Self {
                        path,
                        snapshot: Some(snapshot),
                    },
                    preferences,
                ))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok((
                Self {
                    path,
                    snapshot: None,
                },
                Preferences::default(),
            )),
            Err(error) => Err(error),
        }
    }
    pub fn write(mut self, preferences: Preferences) -> io::Result<Self> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let source = preferences.encode();
        self.snapshot = Some(if let Some(snapshot) = &self.snapshot {
            storage::save(snapshot, source)?
        } else {
            storage::create(&self.path, source)?
        });
        Ok(self)
    }
}
fn config_base() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|p| p.join("Library/Application Support"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".config"))
        });
    base
}

pub fn path() -> Option<PathBuf> {
    config_base().map(|p| p.join("MarkVerse/native/appearance.conf"))
}

/// Legacy MarkGo settings path checked read-only when upgrading to MarkVerse.
pub fn legacy_path() -> Option<PathBuf> {
    config_base().map(|p| p.join("MarkGo/native/appearance.conf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_and_v2_preferences_round_trip() {
        let v1 =
            "markgo-appearance-v1\ntheme=sakura\nprose=17\ncolumn=840\nserif=true\nsystem=false\n";
        let parsed = Preferences::parse(v1).unwrap();
        assert_eq!(parsed.theme, "sakura");
        assert_eq!(parsed.prose, 17);
        assert_eq!(parsed.column, 840);
        assert!(parsed.serif);
        assert_eq!(parsed.prose_font, ProseFont::Serif);

        let full = Preferences {
            theme: "sage".into(),
            appearance: AppearanceMode::Dark,
            language: UiLanguage::En,
            ui_scale: 14,
            ui_font: "Segoe UI".into(),
            prose_font: ProseFont::Mono,
            prose_font_family: "Source Han Serif SC".into(),
            code_font_family: "JetBrains Mono".into(),
            serif: false,
            prose: 16,
            line_height_x100: 185,
            code_size: 14,
            column: 960,
            open_in_preview: false,
            reading_ribbon: false,
            toc_auto_open: false,
            hide_md_ext: false,
            prune_empty_dirs: false,
            auto_quiet_chrome: false,
            paragraph_focus: true,
            typewriter: true,
            auto_pairs: false,
            tab_size: 4,
            line_ending: LineEndingPref::Lf,
            system: false,
        };
        let encoded = full.encode();
        assert_eq!(Preferences::parse(&encoded).unwrap(), full);

        // Legacy v1 dark theme migration (`pine` -> `sage` + Dark)
        let legacy_dark =
            "markgo-appearance-v1\ntheme=pine\nprose=16\ncolumn=720\nserif=false\nsystem=false\n";
        let migrated = Preferences::parse(legacy_dark).unwrap();
        assert_eq!(migrated.theme, "sage");
        assert_eq!(migrated.appearance, AppearanceMode::Dark);
    }
}

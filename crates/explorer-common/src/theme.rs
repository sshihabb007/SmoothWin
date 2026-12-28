// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

pub const APP_ID: &str = "Smooth.Explorer";
pub const THEME_MSG_NAME: &str = "SmoothExplorerTheme";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerTheme {
    pub dark: bool,
    pub accent: String,
    pub bg: String,
    pub surface: String,
    pub text: String,
    pub dim: String,
    pub border: String,
    pub language: String,
    pub motion: bool,
    pub corners: u32,
}

impl Default for ExplorerTheme {
    fn default() -> Self {
        Self {
            dark: true,
            accent: "#4cc2ff".into(),
            bg: "#1c1c1e".into(),
            surface: "#252528".into(),
            text: "#f5f5f7".into(),
            dim: "#a1a1aa".into(),
            border: "#3a3a3f".into(),
            language: "en".into(),
            motion: true,
            corners: 8,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    pub theme: ExplorerTheme,
    pub language_override: Option<String>,
}

const PORTABLE_MARKER: &str = "smooth-portable.txt";

fn portable_dir(exe_path: Option<&Path>) -> Option<PathBuf> {
    let dir = exe_path?.parent().filter(|p| !p.as_os_str().is_empty())?;
    dir.join(PORTABLE_MARKER).is_file().then(|| dir.join("data"))
}

fn is_portable_from(env_home: Option<PathBuf>, exe_path: Option<&Path>) -> bool {
    env_home.filter(|p| !p.as_os_str().is_empty()).is_none() && portable_dir(exe_path).is_some()
}

pub fn resolve_data_dir(env_home: Option<PathBuf>, exe_path: Option<&Path>, local_app_data: Option<PathBuf>) -> PathBuf {
    if let Some(p) = env_home.filter(|p| !p.as_os_str().is_empty()) {
        return p;
    }
    if let Some(p) = portable_dir(exe_path) {
        return p;
    }
    let base = local_app_data.filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(std::env::temp_dir);
    base.join("Smooth")
}

pub fn is_portable() -> bool {
    let exe = std::env::current_exe().ok();
    is_portable_from(std::env::var_os("SMOOTH_HOME").map(PathBuf::from), exe.as_deref())
}

pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    resolve_data_dir(std::env::var_os("SMOOTH_HOME").map(PathBuf::from), exe.as_deref(), std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
}

pub fn explorer_dir() -> PathBuf {
    data_dir().join("explorer")
}

pub fn theme_file() -> PathBuf {
    data_dir().join("explorer-theme.json")
}

pub fn parse_hex_color(s: &str) -> Option<u32> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    let r = (v >> 16) & 0xFF;
    let g = (v >> 8) & 0xFF;
    let b = v & 0xFF;
    Some(r | (g << 8) | (b << 16))
}

pub(crate) fn parse_snapshot_str(text: &str) -> Snapshot {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
        return Snapshot::default();
    };
    let explicit_lang = val.get("language").and_then(serde_json::Value::as_str).map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto")).map(str::to_string);
    let mut theme: ExplorerTheme = serde_json::from_value(val).unwrap_or_default();
    if theme.language.trim().is_empty() {
        theme.language = "en".into();
    }
    Snapshot { theme, language_override: explicit_lang }
}

pub(crate) fn read_snapshot_at(path: &Path) -> Snapshot {
    std::fs::read_to_string(path).map_or_else(|_| Snapshot::default(), |t| parse_snapshot_str(&t))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

static CACHED: Mutex<Option<Snapshot>> = Mutex::new(None);
static READ_AT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn snapshot() -> Snapshot {
    let now = now_ms();
    if let Ok(guard) = CACHED.lock() {
        if let Some(s) = guard.as_ref() {
            let at = READ_AT.load(Relaxed);
            if at != 0 && now.saturating_sub(at) <= 1000 {
                return s.clone();
            }
        }
    }
    let fresh = read_snapshot_at(&theme_file());
    if let Ok(mut guard) = CACHED.lock() {
        *guard = Some(fresh.clone());
        READ_AT.store(now.max(1), Relaxed);
    }
    fresh
}

pub fn theme() -> ExplorerTheme {
    snapshot().theme
}

pub fn reload() {
    READ_AT.store(0, Relaxed);
    if let Ok(mut guard) = CACHED.lock() {
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_schema_matches_contract() {
        let t = ExplorerTheme::default();
        assert!(t.dark);
        assert_eq!(t.accent, "#4cc2ff");
        assert_eq!(t.bg, "#1c1c1e");
        assert_eq!(t.surface, "#252528");
        assert_eq!(t.text, "#f5f5f7");
        assert_eq!(t.dim, "#a1a1aa");
        assert_eq!(t.border, "#3a3a3f");
        assert_eq!(t.language, "en");
        assert!(t.motion);
        assert_eq!(t.corners, 8);
    }

    #[test]
    fn parse_handles_full_partial_auto_and_corrupt_json() {
        let full = parse_snapshot_str(
            r##"{"dark":false,"accent":"#ff0055","bg":"#fafafa","surface":"#ffffff","text":"#111111","dim":"#666666","border":"#dddddd","language":"zh-cn","motion":false,"corners":0}"##,
        );
        assert!(!full.theme.dark);
        assert_eq!(full.theme.accent, "#ff0055");
        assert_eq!(full.theme.corners, 0);
        assert!(!full.theme.motion);
        assert_eq!(full.language_override.as_deref(), Some("zh-cn"));

        let partial = parse_snapshot_str(r##"{"dark":false,"accent":"#00ffaa"}"##);
        assert!(!partial.theme.dark);
        assert_eq!(partial.theme.accent, "#00ffaa");
        assert_eq!(partial.theme.bg, ExplorerTheme::default().bg);
        assert_eq!(partial.language_override, None);

        let auto_lang = parse_snapshot_str(r#"{"language":"auto"}"#);
        assert_eq!(auto_lang.language_override, None);

        let corrupt = parse_snapshot_str("{not valid json");
        assert_eq!(corrupt.theme, ExplorerTheme::default());
        assert_eq!(corrupt.language_override, None);

        let missing = read_snapshot_at(Path::new(r"Z:\definitely-missing-smooth-theme.json"));
        assert_eq!(missing.theme, ExplorerTheme::default());
        assert_eq!(missing.language_override, None);
    }

    #[test]
    fn parse_hex_color_outputs_win32_colorref() {
        assert_eq!(parse_hex_color("#4cc2ff"), Some(0x00FF_C24C));
        assert_eq!(parse_hex_color("1c1c1e"), Some(0x001E_1C1C));
        assert_eq!(parse_hex_color("#fff"), None);
        assert_eq!(parse_hex_color("#zzzzzz"), None);
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn smooth_home_redirects_data_and_explorer_dirs() {
        let dir = std::env::temp_dir().join(format!("smooth-theme-home-{}", std::process::id()));
        unsafe { std::env::set_var("SMOOTH_HOME", &dir) };
        let got_data = data_dir();
        let got_exp = explorer_dir();
        let got_file = theme_file();
        unsafe { std::env::remove_var("SMOOTH_HOME") };
        assert_eq!(got_data, dir);
        assert_eq!(got_exp, dir.join("explorer"));
        assert_eq!(got_file, dir.join("explorer-theme.json"));
    }

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("smooth-explorer-common-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolve_data_dir_follows_three_tier_precedence() {
        let tmp = TempDir::new("tiers");
        let exe = tmp.0.join("smooth-explorer.exe");
        let custom = PathBuf::from(r"C:\CustomSmoothHome");
        let local = PathBuf::from(r"C:\Users\test\AppData\Local");

        assert_eq!(resolve_data_dir(None, Some(&exe), Some(local.clone())), local.join("Smooth"));
        assert!(!is_portable_from(None, Some(&exe)));
        assert_eq!(resolve_data_dir(None, Some(&exe), None), std::env::temp_dir().join("Smooth"));
        assert_eq!(resolve_data_dir(None, Some(&exe), Some(PathBuf::new())), std::env::temp_dir().join("Smooth"));

        std::fs::write(tmp.0.join(PORTABLE_MARKER), b"").unwrap();
        let portable = resolve_data_dir(None, Some(&exe), Some(local.clone()));
        assert_eq!(portable, tmp.0.join("data"));
        assert_eq!(portable.join("explorer-theme.json"), tmp.0.join("data").join("explorer-theme.json"));
        assert_eq!(portable.join("explorer"), tmp.0.join("data").join("explorer"));
        assert!(is_portable_from(None, Some(&exe)));
        assert_eq!(resolve_data_dir(Some(PathBuf::new()), Some(&exe), Some(local.clone())), tmp.0.join("data"));
        assert!(is_portable_from(Some(PathBuf::new()), Some(&exe)));

        assert_eq!(resolve_data_dir(Some(custom.clone()), Some(&exe), Some(local)), custom);
        assert!(!is_portable_from(Some(custom), Some(&exe)));
    }
}

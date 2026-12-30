use smooth_core::color::{Color, Palette};
use smooth_core::config::{Config, Tool, Tools};
use smooth_core::store::write_atomic;
use smooth_platform::smoothwin::{resolve_app_shortcut, resolve_tool_path, spawn_companion, spawn_companion_raw};
use smooth_platform::util;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, RegisterWindowMessageW, HWND_BROADCAST};

const CAELESTIA_COLORS: &str = "caelestia-colors.txt";

pub const WINRUST_COMPANIONS: &[&str] = &["rust-explorer.exe", "rtaskmgr-win32.exe", "photoview.exe", "wiztree.exe", "rs-du.exe", "wintools.exe"];

fn over(top: Color, base: Color) -> Color {
    base.mix(top.alpha(1.0), top.a.clamp(0.0, 1.0))
}

fn hex6(c: Color) -> String {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02X}{:02X}{:02X}", q(c.r), q(c.g), q(c.b))
}

pub fn caelestia_colors_text(pal: Palette) -> String {
    let bg = pal.solid;
    let line = over(pal.line, bg);
    let hover = over(pal.glow, bg);
    let active = over(pal.track, bg);
    let accent = over(pal.accent, bg);
    let text = over(pal.text, bg);
    let dim = over(pal.dim, bg);
    format!("bg={}\nline={}\nhover={}\nactive={}\naccent={}\ntext={}\ndim={}\n", hex6(bg), hex6(line), hex6(hover), hex6(active), hex6(accent), hex6(text), hex6(dim))
}

fn caelestia_colors_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join(CAELESTIA_COLORS))
}

fn style_changed_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("WinRustStyleChanged")) })
}

fn broadcast_style_changed() {
    let msg = style_changed_msg();
    if msg != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND_BROADCAST), msg, WPARAM(0), LPARAM(0));
        }
    }
}

fn sync_theme_to(pal: Palette, path: &Path, cache: &Mutex<String>) -> bool {
    let text = caelestia_colors_text(pal);
    let mut last = cache.lock().unwrap_or_else(|e| e.into_inner());
    if *last == text {
        return false;
    }
    if write_atomic(path, text.as_bytes()).is_ok() {
        *last = text;
        true
    } else {
        false
    }
}

pub fn sync_theme(pal: Palette) {
    static LAST: OnceLock<Mutex<String>> = OnceLock::new();
    let Some(path) = caelestia_colors_path() else { return };
    if sync_theme_to(pal, &path, LAST.get_or_init(|| Mutex::new(String::new()))) {
        broadcast_style_changed();
    }
}

pub fn is_winrust_companion(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|name| WINRUST_COMPANIONS.iter().any(|c| name.eq_ignore_ascii_case(c)))
}

pub fn is_rust_explorer(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|name| name.eq_ignore_ascii_case("rust-explorer.exe"))
}

pub fn try_launch_app(id: &str) -> bool {
    let Some((exe, args)) = resolve_app_shortcut(id) else { return false };
    if !is_winrust_companion(&exe) || !exe.is_file() {
        return false;
    }
    spawn_companion_raw(&exe, &args)
}

pub fn try_launch(tools: &Tools, target: &str) -> bool {
    if target.eq_ignore_ascii_case("shell:RecycleBinFolder") {
        if let Some(raw) = tools.chosen(Tool::Files) {
            let exe = resolve_tool_path(raw);
            if is_rust_explorer(&exe) && exe.is_file() {
                return spawn_companion(&exe, &["--bin"]);
            }
        }
        return false;
    }

    let is_dir = Path::new(target).is_dir();
    if let Some((tool, words)) = Tool::of(target, is_dir) {
        if let Some(raw) = tools.chosen(tool) {
            let exe = resolve_tool_path(raw);
            if exe.is_file() {
                if is_winrust_companion(&exe) {
                    let args: &[&str] = match tool {
                        Tool::Files if is_dir => &[target],
                        Tool::Settings => &[target],
                        Tool::Files | Tool::TaskManager => &[],
                    };
                    return spawn_companion(&exe, args);
                }
                if !Path::new(raw).is_absolute() {
                    util::run(&exe.to_string_lossy(), &words, false);
                    return true;
                }
            }
        }
        return false;
    }

    let direct = resolve_tool_path(target);
    if is_winrust_companion(&direct) && direct.is_file() {
        return spawn_companion(&direct, &[]);
    }
    false
}

pub fn try_reveal(tools: &Tools, path: &str) -> bool {
    let Some(raw) = tools.chosen(Tool::Files) else { return false };
    let exe = resolve_tool_path(raw);
    if !is_rust_explorer(&exe) || !exe.is_file() {
        return false;
    }
    let arg = format!("/select,{path}");
    spawn_companion(&exe, &[&arg])
}

pub fn try_cli(first: Option<&str>, args: &[String]) -> bool {
    if first != Some("--explorer") {
        return false;
    }
    let target = args.get(1).map(|s| s.trim()).filter(|s| !s.is_empty());
    let cfg = Config::load(&crate::app::file("config.toml"));
    let chosen = cfg.tools.chosen(Tool::Files).map(resolve_tool_path).filter(|p| p.is_file()).or_else(|| {
        let sibling = resolve_tool_path("rust-explorer.exe");
        sibling.is_file().then_some(sibling)
    });
    if let Some(exe) = chosen {
        if is_winrust_companion(&exe) {
            let spawned = match target {
                Some(t) if t.eq_ignore_ascii_case("shell:RecycleBinFolder") && is_rust_explorer(&exe) => spawn_companion(&exe, &["--bin"]),
                Some(t) => spawn_companion(&exe, &[t]),
                None => spawn_companion(&exe, &[]),
            };
            if spawned {
                return true;
            }
        } else {
            let words = target.map(|t| format!("\"{t}{}\"", if t.ends_with('\\') { "\\" } else { "" })).unwrap_or_default();
            if util::run(&exe.to_string_lossy(), &words, false) {
                return true;
            }
        }
    }
    let fallback = target.map(|t| format!("\"{t}\"")).unwrap_or_default();
    util::run(&util::explorer(), &fallback, false);
    true
}

pub mod install {
    use smooth_platform::smoothwin::is_portable;
    use smooth_platform::util;
    use std::collections::BTreeSet;
    use std::path::{Component, Path};
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    pub const SMOOTH_EXE: &str = "smooth.exe";
    pub const SETUP_EXE: &str = "Smooth-Setup.exe";
    pub const INSTALLED_MANIFEST: &str = "installed.json";

    pub fn is_safe_owned_filename(name: &str) -> bool {
        if name.is_empty() || name.contains(['/', '\\', ':', '\0', '"', '&', '|', '<', '>', '^', '%', '\r', '\n']) {
            return false;
        }
        let mut comps = Path::new(name).components();
        matches!((comps.next(), comps.next()), (Some(Component::Normal(_)), None))
    }

    pub fn owned_files(dir: &Path) -> Vec<String> {
        let mut set: BTreeSet<String> = [SMOOTH_EXE, SETUP_EXE, INSTALLED_MANIFEST].into_iter().map(str::to_string).collect();
        if let Ok(text) = std::fs::read_to_string(dir.join(INSTALLED_MANIFEST)) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(items) = v.get("owned_files").and_then(|f| f.as_array()) {
                    for name in items.iter().filter_map(|i| i.as_str()) {
                        if is_safe_owned_filename(name) {
                            set.insert(name.to_string());
                        }
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    pub fn installed_size(dir: &Path) -> u32 {
        let bytes: u64 = owned_files(dir).iter().map(|name| dir.join(name).metadata().map_or(0, |m| m.len())).sum();
        (bytes / 1024) as u32
    }

    pub fn uninstall_entry_commands(smooth: &Path, setup: &Path) -> (String, Option<String>) {
        if setup.is_file() {
            let setup_path = setup.to_string_lossy();
            (format!("\"{setup_path}\" --uninstall"), Some(format!("\"{setup_path}\"")))
        } else {
            (format!("\"{}\" --uninstall", smooth.to_string_lossy()), None)
        }
    }

    pub fn register_setup(remove_key: &str, dir: &Path, smooth: &Path) -> windows::core::Result<()> {
        let (uninstall_cmd, modify_cmd) = uninstall_entry_commands(smooth, &dir.join(SETUP_EXE));
        util::reg_set_text(HKEY_CURRENT_USER, remove_key, "UninstallString", &uninstall_cmd)?;
        if let Some(modify) = modify_cmd {
            util::reg_set_text(HKEY_CURRENT_USER, remove_key, "ModifyPath", &modify)?;
            util::reg_delete(HKEY_CURRENT_USER, remove_key, "NoModify");
        } else {
            util::reg_delete(HKEY_CURRENT_USER, remove_key, "ModifyPath");
            util::reg_set_u32(HKEY_CURRENT_USER, remove_key, "NoModify", 1)?;
        }
        Ok(())
    }

    pub fn data_is_ours() -> bool {
        std::env::var_os("SMOOTH_HOME").filter(|p| !p.is_empty()).is_none() && !is_portable() && util::data_dir().exists()
    }

    pub fn self_delete_cmd(dir: &Path, files: &[String]) -> String {
        let mut cmd = String::from("/C ping -n 4 127.0.0.1 >nul");
        for name in files {
            if is_safe_owned_filename(name) {
                cmd.push_str(&format!(" & del /q \"{}\"", dir.join(name).display()));
            }
        }
        cmd.push_str(&format!(" & rmdir \"{}\"", dir.display()));
        cmd
    }

    pub fn cleanup_owned(dir: &Path) -> String {
        let files = owned_files(dir);
        for name in &files {
            if !name.eq_ignore_ascii_case(SMOOTH_EXE) {
                let _ = std::fs::remove_file(dir.join(name));
            }
        }
        self_delete_cmd(dir, &files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::smoothwin::resolve_tool_path_in;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("smoothwin-shell-{name}-{}", std::process::id()));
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
    fn caelestia_colors_text_formats_opaque_hex_dark_and_light() {
        let keys = ["bg", "line", "hover", "active", "accent", "text", "dim"];
        for dark in [true, false] {
            let pal = Palette::new(dark, smooth_core::color::rgb(0x7aa2f7), 0.62);
            let text = caelestia_colors_text(pal);
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), keys.len());
            for (line, key) in lines.iter().zip(keys) {
                let (k, v) = line.split_once('=').unwrap();
                assert_eq!(k, key);
                assert_eq!(v.len(), 6, "{line}");
                assert!(v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')), "{line}");
            }
            let bg = u32::from_str_radix(lines[0].split_once('=').unwrap().1, 16).unwrap();
            let sum = ((bg >> 16) & 255) + ((bg >> 8) & 255) + (bg & 255);
            assert_eq!(sum > 382, !dark, "dark={dark} bg={bg:06X}");
        }
    }

    #[test]
    fn sync_theme_skips_unchanged_writes() {
        let dir = TempDir::new("theme-sync");
        let path = dir.0.join(CAELESTIA_COLORS);
        let cache = Mutex::new(String::new());
        let dark = Palette::new(true, smooth_core::color::rgb(0x7aa2f7), 0.62);
        let light = Palette::new(false, smooth_core::color::rgb(0x7aa2f7), 0.62);

        assert!(sync_theme_to(dark, &path, &cache));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), caelestia_colors_text(dark));
        assert!(!sync_theme_to(dark, &path, &cache));
        assert!(sync_theme_to(light, &path, &cache));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), caelestia_colors_text(light));
    }

    #[test]
    fn recognizes_winrust_companions_case_insensitively() {
        for exe in [
            r"C:\Apps\rust-explorer.exe",
            r"D:\Tools\RTASKMGR-WIN32.EXE",
            "photoview.exe",
            r".\WizTree.exe",
            "rs-du.exe",
            r"C:\Smooth\WinTools.exe",
        ] {
            assert!(is_winrust_companion(Path::new(exe)), "{exe}");
        }
        for other in [r"C:\Windows\explorer.exe", r"C:\Windows\System32\taskmgr.exe", "smooth.exe", "notepad.exe", ""] {
            assert!(!is_winrust_companion(Path::new(other)), "{other}");
        }
        assert!(is_rust_explorer(Path::new(r"C:\Apps\Rust-Explorer.EXE")));
        assert!(!is_rust_explorer(Path::new(r"C:\Apps\rtaskmgr-win32.exe")));
    }

    #[test]
    fn resolves_relative_and_absolute_tool_paths() {
        let exe_dir = Path::new(r"E:\USB\SmoothWin");
        assert_eq!(resolve_tool_path_in("rust-explorer.exe", Some(exe_dir)), PathBuf::from(r"E:\USB\SmoothWin\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in(r".\rtaskmgr-win32.exe", Some(exe_dir)), PathBuf::from(r"E:\USB\SmoothWin\rtaskmgr-win32.exe"));
        assert_eq!(resolve_tool_path_in(r"C:\Custom\fm.exe", Some(exe_dir)), PathBuf::from(r"C:\Custom\fm.exe"));
    }

    #[test]
    fn install_commands_and_owned_manifest_cleanup_are_safe() {
        let dir = TempDir::new("install");
        let smooth = dir.0.join(install::SMOOTH_EXE);
        let setup = dir.0.join(install::SETUP_EXE);

        let (uninst, modify) = install::uninstall_entry_commands(&smooth, &setup);
        assert_eq!(uninst, format!("\"{}\" --uninstall", smooth.display()));
        assert_eq!(modify, None);

        std::fs::write(&smooth, vec![0u8; 4096]).unwrap();
        std::fs::write(&setup, vec![0u8; 2048]).unwrap();
        std::fs::write(dir.0.join("rust-explorer.exe"), vec![0u8; 3072]).unwrap();
        std::fs::write(dir.0.join("foreign.txt"), b"keep").unwrap();
        std::fs::write(
            dir.0.join(install::INSTALLED_MANIFEST),
            r#"{"owned_files":["smooth.exe","rust-explorer.exe","../escape.exe","sub/a.exe","bad&cmd.exe"]}"#,
        )
        .unwrap();

        let (uninst, modify) = install::uninstall_entry_commands(&smooth, &setup);
        assert_eq!(uninst, format!("\"{}\" --uninstall", setup.display()));
        assert_eq!(modify, Some(format!("\"{}\"", setup.display())));

        assert_eq!(install::installed_size(&dir.0), 9);

        let cmd = install::cleanup_owned(&dir.0);
        assert!(smooth.exists(), "running smooth.exe is deferred to cmd");
        assert!(!setup.exists());
        assert!(!dir.0.join("rust-explorer.exe").exists());
        assert!(!dir.0.join(install::INSTALLED_MANIFEST).exists());
        assert_eq!(std::fs::read_to_string(dir.0.join("foreign.txt")).unwrap(), "keep");
        assert!(cmd.contains(&format!(r#"del /q "{}""#, smooth.display())));
        assert!(cmd.contains(&format!(r#"del /q "{}""#, dir.0.join("rust-explorer.exe").display())));
        assert!(!cmd.contains("escape.exe"));
        assert!(!cmd.contains("bad&cmd.exe"));
        assert!(!cmd.contains("foreign.txt"));
        assert!(cmd.ends_with(&format!(r#"rmdir "{}""#, dir.0.display())));
        assert!(!cmd.contains("/s"));
    }
}

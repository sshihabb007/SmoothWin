use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use windows::core::{Interface, HSTRING};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{IShellItem, IShellItem2, SHCreateItemFromParsingName};

pub const PORTABLE_MARKER: &str = "smooth-portable.txt";

fn portable_dir(exe_path: Option<&Path>) -> Option<PathBuf> {
    let dir = exe_path?.parent().filter(|p| !p.as_os_str().is_empty())?;
    dir.join(PORTABLE_MARKER).is_file().then(|| dir.join("data"))
}

pub fn is_portable_from(env_home: Option<PathBuf>, exe_path: Option<&Path>) -> bool {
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
    base.join(smooth_core::APP)
}

pub fn is_portable() -> bool {
    let exe = std::env::current_exe().ok();
    is_portable_from(std::env::var_os("SMOOTH_HOME").map(PathBuf::from), exe.as_deref())
}

pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    resolve_data_dir(std::env::var_os("SMOOTH_HOME").map(PathBuf::from), exe.as_deref(), std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
}

pub fn resolve_tool_path_in(raw: &str, exe_dir: Option<&Path>) -> PathBuf {
    let clean = raw.trim().trim_matches('"').trim();
    if clean.is_empty() {
        return PathBuf::new();
    }
    let path = Path::new(clean);
    if path.is_absolute() || path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_))) {
        return path.to_path_buf();
    }
    let Some(dir) = exe_dir.filter(|p| !p.as_os_str().is_empty()) else {
        return path.to_path_buf();
    };
    let mut out = dir.to_path_buf();
    for comp in path.components() {
        if comp != Component::CurDir {
            out.push(comp);
        }
    }
    out
}

pub fn resolve_tool_path(raw: &str) -> PathBuf {
    let exe = std::env::current_exe().ok();
    resolve_tool_path_in(raw, exe.as_deref().and_then(Path::parent))
}

pub fn spawn_companion(exe: &Path, args: &[&str]) -> bool {
    let mut cmd = Command::new(exe);
    cmd.args(args).env("WINRUST_STYLE", "caelestia");
    if let Some(dir) = exe.parent().filter(|p| p.is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.spawn().is_ok()
}

pub fn spawn_companion_raw(exe: &Path, raw_args: &str) -> bool {
    let mut cmd = Command::new(exe);
    if !raw_args.trim().is_empty() {
        cmd.raw_arg(raw_args);
    }
    cmd.env("WINRUST_STYLE", "caelestia");
    if let Some(dir) = exe.parent().filter(|p| p.is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.spawn().is_ok()
}

struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn resolve_app_shortcut(id: &str) -> Option<(PathBuf, String)> {
    if id.is_empty() || id.starts_with("steam:") {
        return None;
    }
    if id.contains(":\\") && Path::new(id).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        return Some((PathBuf::from(id), String::new()));
    }
    let _com = ComGuard(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());
    let direct = id.contains(":\\") || id.starts_with("\\\\") || id.starts_with("::");
    let parsing = if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(&parsing), None).ok()?.cast().ok()? };
    let target = unsafe { item.GetString(&PKEY_Link_TargetParsingPath).map(crate::util::take).unwrap_or_default() };
    if target.is_empty() {
        return None;
    }
    let raw_args = unsafe { item.GetString(&PKEY_Link_Arguments).map(crate::util::take).unwrap_or_default() };
    let args = if raw_args.is_empty() {
        String::new()
    } else {
        let mut buf = vec![0u16; 32_768];
        let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(&raw_args), Some(&mut buf)) } as usize;
        if n > 0 && n <= buf.len() {
            crate::util::text(&buf[..n])
        } else {
            raw_args
        }
    };
    Some((PathBuf::from(target), args))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("smoothwin-platform-{name}-{}", std::process::id()));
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
    fn resolve_data_dir_three_tier_precedence() {
        let dir = TempDir::new("data-dir");
        let exe = dir.0.join("smooth.exe");
        let marker = dir.0.join(PORTABLE_MARKER);
        let local = dir.0.join("local");
        let home = dir.0.join("home");

        assert_eq!(resolve_data_dir(None, Some(&exe), Some(local.clone())), local.join(smooth_core::APP));
        assert!(!is_portable_from(None, Some(&exe)));

        std::fs::create_dir_all(&marker).unwrap();
        assert_eq!(resolve_data_dir(None, Some(&exe), Some(local.clone())), local.join(smooth_core::APP));
        assert!(!is_portable_from(None, Some(&exe)));
        std::fs::remove_dir(&marker).unwrap();

        std::fs::write(&marker, b"").unwrap();
        assert_eq!(resolve_data_dir(None, Some(&exe), Some(local.clone())), dir.0.join("data"));
        assert!(is_portable_from(None, Some(&exe)));
        assert_eq!(resolve_data_dir(Some(PathBuf::new()), Some(&exe), Some(local.clone())), dir.0.join("data"));
        assert!(is_portable_from(Some(PathBuf::new()), Some(&exe)));

        assert_eq!(resolve_data_dir(Some(home.clone()), Some(&exe), Some(local.clone())), home);
        assert!(!is_portable_from(Some(home), Some(&exe)));

        std::fs::remove_file(&marker).unwrap();
        assert_eq!(resolve_data_dir(None, Some(&exe), None), std::env::temp_dir().join(smooth_core::APP));
        assert_eq!(resolve_data_dir(None, Some(&exe), Some(PathBuf::new())), std::env::temp_dir().join(smooth_core::APP));
    }

    #[test]
    fn resolve_tool_path_handles_relative_quoted_and_absolute() {
        let base = Path::new(r"D:\Portable\Smooth");
        assert_eq!(resolve_tool_path_in("rust-explorer.exe", Some(base)), PathBuf::from(r"D:\Portable\Smooth\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in(r".\rust-explorer.exe", Some(base)), PathBuf::from(r"D:\Portable\Smooth\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in("./tools/rust-explorer.exe", Some(base)), PathBuf::from(r"D:\Portable\Smooth\tools\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in(" \"rust-explorer.exe\" ", Some(base)), PathBuf::from(r"D:\Portable\Smooth\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in(r"C:\Tools\rust-explorer.exe", Some(base)), PathBuf::from(r"C:\Tools\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in("\"C:\\Tools\\rust-explorer.exe\"", Some(base)), PathBuf::from(r"C:\Tools\rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in("rust-explorer.exe", None), PathBuf::from("rust-explorer.exe"));
        assert_eq!(resolve_tool_path_in("  \"\"  ", Some(base)), PathBuf::new());
    }

    #[test]
    fn resolve_app_shortcut_preserves_target_and_arguments() {
        let dir = TempDir::new("shortcut");
        let wintools = dir.0.join("wintools.exe");
        let explorer = dir.0.join("rust-explorer.exe");
        std::fs::write(&wintools, b"").unwrap();
        std::fs::write(&explorer, b"").unwrap();

        let _com = ComGuard(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());

        let notepad_lnk = dir.0.join("Smooth Notepad.lnk");
        crate::apps::write_link(&notepad_lnk, &wintools.to_string_lossy(), "notepad", "Smooth Notepad").unwrap();
        assert_eq!(resolve_app_shortcut(&notepad_lnk.to_string_lossy()), Some((wintools.clone(), "notepad".into())));

        let bin_lnk = dir.0.join("Smooth Bin.lnk");
        crate::apps::write_link(&bin_lnk, &explorer.to_string_lossy(), "--bin", "Recycle Bin").unwrap();
        assert_eq!(resolve_app_shortcut(&bin_lnk.to_string_lossy()), Some((explorer.clone(), "--bin".into())));

        let plain_lnk = dir.0.join("Smooth Explorer.lnk");
        crate::apps::write_link(&plain_lnk, &explorer.to_string_lossy(), "", "Smooth Explorer").unwrap();
        assert_eq!(resolve_app_shortcut(&plain_lnk.to_string_lossy()), Some((explorer.clone(), String::new())));

        assert_eq!(resolve_app_shortcut(&wintools.to_string_lossy()), Some((wintools, String::new())));
        assert_eq!(resolve_app_shortcut("steam:12345"), None);
        assert_eq!(resolve_app_shortcut(""), None);
    }
}

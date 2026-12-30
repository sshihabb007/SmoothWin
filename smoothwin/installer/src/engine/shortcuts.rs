use crate::engine::{owned, payload};
use crate::features::{COMPANIONS, CompanionId, FeatureSelection, SetupOptions, WinToolsOpts};
use std::fs;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_ANY, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::core::{HSTRING, Interface};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth";

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            Ok(Self(true))
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self(false))
        } else {
            Err(format!("CoInitializeEx failed: {hr:?}"))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn canonicalize_loose(p: &Path) -> PathBuf {
    if let Ok(c) = p.canonicalize() {
        return c;
    }
    let mut tail = Vec::new();
    let mut cur = p;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(mut base) = parent.canonicalize() {
            for comp in tail.into_iter().rev() {
                base.push(comp);
            }
            return base;
        }
        cur = parent;
    }
    p.to_path_buf()
}

pub fn is_under_temp_dir(path: &Path) -> bool {
    let temp = std::env::temp_dir();
    let norm = |p: &Path| {
        let s = canonicalize_loose(p).to_string_lossy().replace('/', "\\");
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        s.trim_end_matches('\\').to_lowercase()
    };
    let p = norm(path);
    let t = norm(&temp);
    !t.is_empty() && (p == t || p.starts_with(&format!("{t}\\")))
}

pub fn is_isolated(install_dir: &Path, register_system: bool) -> bool {
    !register_system || std::env::var_os("SMOOTH_TEST").is_some() || is_under_temp_dir(install_dir)
}

pub fn start_menu_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(|base| PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs"))
}

pub fn desktop_dir() -> Option<PathBuf> {
    let raw = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) }.ok();
    if let Some(pwstr) = raw {
        let text = unsafe {
            let s = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as _));
            s
        };
        if !text.is_empty() {
            return Some(PathBuf::from(text));
        }
    }
    std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()).map(|base| PathBuf::from(base).join("Desktop"))
}

pub fn smooth_start_menu_link() -> Option<PathBuf> {
    start_menu_dir().map(|d| d.join("Smooth.lnk"))
}

pub fn companion_start_menu_link(link_name: &str) -> Option<PathBuf> {
    start_menu_dir().map(|d| d.join(link_name))
}

pub fn smooth_desktop_link() -> Option<PathBuf> {
    desktop_dir().map(|d| d.join("Smooth.lnk"))
}

pub fn detect_wintools_shortcuts() -> WinToolsOpts {
    let Some(dir) = start_menu_dir() else {
        return WinToolsOpts::default();
    };
    let mut detected = WinToolsOpts { notepad: false, calc: false, player: false };
    for sc in CompanionId::WinTools.spec().shortcuts {
        if dir.join(sc.link_name).is_file() {
            match sc.sub_key {
                Some("notepad") => detected.notepad = true,
                Some("calc") => detected.calc = true,
                Some("player") => detected.player = true,
                _ => {}
            }
        }
    }
    if detected.any_enabled() { detected } else { WinToolsOpts::default() }
}

pub fn write_link(lnk_path: &Path, target: &Path, args: &str, working_dir: Option<&Path>, description: &str, icon_index: Option<i32>) -> Result<(), String> {
    let _com = ComGuard::init()?;
    if let Some(parent) = lnk_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| format!("IShellLinkW create failed: {e}"))?;
        link.SetPath(&HSTRING::from(target.as_os_str())).map_err(|e| format!("SetPath failed: {e}"))?;
        if !args.is_empty() {
            link.SetArguments(&HSTRING::from(args)).map_err(|e| format!("SetArguments failed: {e}"))?;
        }
        if let Some(dir) = working_dir {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(|e| format!("SetWorkingDirectory failed: {e}"))?;
        }
        if !description.is_empty() {
            link.SetDescription(&HSTRING::from(description)).map_err(|e| format!("SetDescription failed: {e}"))?;
        }
        if let Some(idx) = icon_index {
            link.SetIconLocation(&HSTRING::from(target.as_os_str()), idx).map_err(|e| format!("SetIconLocation failed: {e}"))?;
        }
        let persist: IPersistFile = link.cast().map_err(|e| format!("IPersistFile cast failed: {e}"))?;
        persist.Save(&HSTRING::from(lnk_path.as_os_str()), true).map_err(|e| format!("Save {} failed: {e}", lnk_path.display()))
    }
}

fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut buf = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(buf.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        buf.truncate(n as usize);
        Some(buf)
    }
}

fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let b = reg_bytes(root, path, name)?;
    let words: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
    Some(String::from_utf16_lossy(&words[..end]))
}

fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<(), String> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr() as _), (wide.len() * 2) as u32) }
        .ok()
        .map_err(|e| format!("registry write {path}\\{name}: {e}"))
}

fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<(), String> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4) }.ok().map_err(|e| format!("registry write {path}\\{name}: {e}"))
}

fn reg_delete_value(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}

pub fn detect_autostart() -> bool {
    let disabled = reg_bytes(HKEY_CURRENT_USER, APPROVED_KEY, smooth_core::APP).is_some_and(|b| b.first().is_some_and(|first| first & 1 != 0));
    !disabled && reg_text(HKEY_CURRENT_USER, RUN_KEY, smooth_core::APP).is_some()
}

pub fn detect_start_menu_shortcut() -> bool {
    smooth_start_menu_link().is_some_and(|p| p.is_file())
}

pub fn detect_desktop_shortcut() -> bool {
    smooth_desktop_link().is_some_and(|p| p.is_file())
}

pub fn detect_installed_dir_from_registry() -> Option<PathBuf> {
    reg_text(HKEY_CURRENT_USER, UNINSTALL_KEY, "InstallLocation").filter(|s| !s.trim().is_empty()).map(PathBuf::from).filter(|p| p.join(payload::SMOOTH_EXE).is_file())
}

pub fn detect_installed_version_from_registry() -> Option<String> {
    reg_text(HKEY_CURRENT_USER, UNINSTALL_KEY, "DisplayVersion").filter(|s| !s.trim().is_empty())
}

fn estimated_size_kb(install_dir: &Path) -> u32 {
    let total: u64 = owned::collect_owned_names(install_dir).into_iter().map(|name| install_dir.join(name).metadata().map_or(0, |m| m.len())).sum();
    (total / 1024) as u32
}

pub fn apply_system_integration(install_dir: &Path, options: &SetupOptions, selection: &FeatureSelection) -> Result<(), String> {
    if is_isolated(install_dir, options.register_system) {
        return Ok(());
    }

    let smooth_exe = install_dir.join(payload::SMOOTH_EXE);
    let setup_exe = install_dir.join(payload::SETUP_EXE);

    if let Some(lnk) = smooth_start_menu_link() {
        if options.start_menu_shortcut {
            write_link(&lnk, &smooth_exe, "", Some(install_dir), "Smooth — floating glass shell for Windows 11", None)?;
        } else {
            let _ = fs::remove_file(&lnk);
        }
    }

    for spec in &COMPANIONS {
        let exe_path = install_dir.join(spec.exe_name);
        let exe_present = exe_path.is_file();
        for sc in spec.shortcuts {
            let Some(lnk) = companion_start_menu_link(sc.link_name) else {
                continue;
            };
            if options.start_menu_shortcut && exe_present && selection.is_shortcut_enabled(spec.id, sc.sub_key) {
                write_link(&lnk, &exe_path, sc.args, Some(install_dir), sc.description, sc.icon_index)?;
            } else {
                let _ = fs::remove_file(&lnk);
            }
        }
    }

    if let Some(lnk) = smooth_desktop_link() {
        if options.desktop_shortcut {
            write_link(&lnk, &smooth_exe, "", Some(install_dir), "Smooth — floating glass shell for Windows 11", None)?;
        } else {
            let _ = fs::remove_file(&lnk);
        }
    }

    reg_delete_value(HKEY_CURRENT_USER, APPROVED_KEY, smooth_core::APP);
    if options.autostart {
        reg_set_text(HKEY_CURRENT_USER, RUN_KEY, smooth_core::APP, &format!("\"{}\"", smooth_exe.display()))?;
    } else {
        reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, smooth_core::APP);
    }

    let (uninstall_str, modify_path) = if setup_exe.is_file() {
        (format!("\"{}\" --uninstall", setup_exe.display()), Some(format!("\"{}\"", setup_exe.display())))
    } else {
        (format!("\"{}\" --uninstall", smooth_exe.display()), None)
    };

    for (k, v) in [
        ("DisplayName", smooth_core::APP.to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "Smooth contributors".to_string()),
        ("DisplayIcon", smooth_exe.to_string_lossy().into_owned()),
        ("InstallLocation", install_dir.to_string_lossy().into_owned()),
        ("UninstallString", uninstall_str),
    ] {
        reg_set_text(HKEY_CURRENT_USER, UNINSTALL_KEY, k, &v)?;
    }
    if let Some(modify) = modify_path {
        reg_set_text(HKEY_CURRENT_USER, UNINSTALL_KEY, "ModifyPath", &modify)?;
        reg_delete_value(HKEY_CURRENT_USER, UNINSTALL_KEY, "NoModify");
    } else {
        reg_set_u32(HKEY_CURRENT_USER, UNINSTALL_KEY, "NoModify", 1)?;
    }
    reg_set_u32(HKEY_CURRENT_USER, UNINSTALL_KEY, "EstimatedSize", estimated_size_kb(install_dir))?;
    reg_set_u32(HKEY_CURRENT_USER, UNINSTALL_KEY, "NoRepair", 1)?;

    Ok(())
}

pub fn remove_system_integration(install_dir: &Path, register_system: bool) -> Result<(), String> {
    if is_isolated(install_dir, register_system) {
        return Ok(());
    }
    reg_delete_value(HKEY_CURRENT_USER, APPROVED_KEY, smooth_core::APP);
    reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, smooth_core::APP);
    reg_delete_tree(HKEY_CURRENT_USER, UNINSTALL_KEY);
    if let Some(lnk) = smooth_start_menu_link() {
        let _ = fs::remove_file(lnk);
    }
    if let Some(lnk) = smooth_desktop_link() {
        let _ = fs::remove_file(lnk);
    }
    for spec in &COMPANIONS {
        for sc in spec.shortcuts {
            if let Some(lnk) = companion_start_menu_link(sc.link_name) {
                let _ = fs::remove_file(lnk);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::STGM_READ;

    #[test]
    fn write_link_creates_valid_com_shortcut_with_args_and_icon_index() {
        let dir = std::env::temp_dir().join(format!("smooth-lnk-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let target = PathBuf::from(&sys_root).join(r"System32\cmd.exe");
        let lnk = dir.join("SmoothTest.lnk");

        write_link(&lnk, &target, "notepad", Some(&dir), "Smooth test shortcut", Some(6)).unwrap();
        assert!(lnk.is_file());

        let _com = ComGuard::init().unwrap();
        let (loaded_target, loaded_args, loaded_icon_idx) = unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let persist: IPersistFile = link.cast().unwrap();
            persist.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).unwrap();
            let mut path_buf = [0u16; 512];
            link.GetPath(&mut path_buf, std::ptr::null_mut(), 0).unwrap();
            let mut args_buf = [0u16; 256];
            link.GetArguments(&mut args_buf).unwrap();
            let mut icon_buf = [0u16; 512];
            let mut icon_idx = 0i32;
            link.GetIconLocation(&mut icon_buf, &mut icon_idx).unwrap();
            let p_len = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
            let a_len = args_buf.iter().position(|&c| c == 0).unwrap_or(args_buf.len());
            (String::from_utf16_lossy(&path_buf[..p_len]), String::from_utf16_lossy(&args_buf[..a_len]), icon_idx)
        };
        assert_eq!(loaded_target.to_lowercase(), target.to_string_lossy().to_lowercase());
        assert_eq!(loaded_args, "notepad");
        assert_eq!(loaded_icon_idx, 6);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn isolation_guard_protects_temp_and_no_register_runs() {
        let tmp = std::env::temp_dir().join("smooth-isolated-check");
        assert!(is_isolated(&tmp, true));
        assert!(is_isolated(Path::new(r"C:\Users\demo\AppData\Local\Programs\Smooth"), false));
    }
}

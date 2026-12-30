use crate::engine::{payload, swap};
use crate::features::COMPANIONS;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub const MANIFEST_FILE: &str = "installed.json";

const CORE_OWNED: &[&str] = &[payload::SMOOTH_EXE, payload::SETUP_EXE, MANIFEST_FILE, "installed.tmp"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledManifest {
    pub version: String,
    pub install_dir: String,
    pub data_dir: String,
    pub owned_files: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemovalSummary {
    pub removed_files: Vec<PathBuf>,
    pub deferred_self: Option<PathBuf>,
    pub dir_pruned: bool,
    pub errors: Vec<String>,
}

pub fn is_safe_owned_filename(name: &str) -> bool {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) {
        return false;
    }
    let mut comps = Path::new(name).components();
    matches!((comps.next(), comps.next()), (Some(Component::Normal(_)), None))
}

pub fn read_manifest(install_dir: &Path) -> Option<InstalledManifest> {
    let path = install_dir.join(MANIFEST_FILE);
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_manifest(install_dir: &Path, manifest: &InstalledManifest) -> Result<(), String> {
    let mut sanitized = manifest.clone();
    sanitized.owned_files.retain(|n| is_safe_owned_filename(n));
    let json = serde_json::to_string_pretty(&sanitized).map_err(|e| e.to_string())?;
    smooth_core::store::write_atomic(&install_dir.join(MANIFEST_FILE), json.as_bytes()).map_err(|e| e.to_string())
}

pub fn build_owned_file_list(install_dir: &Path) -> Vec<String> {
    let mut set = BTreeSet::new();
    set.insert(payload::SMOOTH_EXE.to_string());
    set.insert(MANIFEST_FILE.to_string());
    if install_dir.join(payload::SETUP_EXE).is_file() {
        set.insert(payload::SETUP_EXE.to_string());
    }
    for spec in &COMPANIONS {
        if install_dir.join(spec.exe_name).is_file() {
            set.insert(spec.exe_name.to_string());
        }
        for &legacy in spec.legacy_exe_names {
            if install_dir.join(legacy).is_file() {
                set.insert(legacy.to_string());
            }
        }
    }
    set.into_iter().collect()
}

pub fn collect_owned_names(install_dir: &Path) -> Vec<String> {
    let mut set: BTreeSet<String> = CORE_OWNED.iter().map(|s| (*s).to_string()).collect();
    for spec in &COMPANIONS {
        set.insert(spec.exe_name.to_string());
        for &legacy in spec.legacy_exe_names {
            set.insert(legacy.to_string());
        }
    }
    if let Some(m) = read_manifest(install_dir) {
        for f in m.owned_files {
            if is_safe_owned_filename(&f) {
                set.insert(f);
            }
        }
    }
    set.into_iter().collect()
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

pub fn remove_owned_files(install_dir: &Path, self_exe: Option<&Path>) -> RemovalSummary {
    let mut summary = RemovalSummary::default();
    if !install_dir.is_dir() {
        return summary;
    }

    let names = collect_owned_names(install_dir);
    for name in names {
        let target = install_dir.join(&name);
        if self_exe.is_some_and(|me| same_path(me, &target)) {
            for extra in swap::target_files(&target) {
                if !same_path(&extra, &target) {
                    let _ = fs::remove_file(&extra);
                }
            }
            summary.deferred_self = Some(target);
            continue;
        }
        let had_any = !swap::target_files(&target).is_empty() || target.exists();
        if !had_any {
            continue;
        }
        match swap::remove_or_aside(&target) {
            Ok(_) => {
                swap::sweep_target(&target, false);
                summary.removed_files.push(target);
            }
            Err(e) => summary.errors.push(e),
        }
    }

    if summary.deferred_self.is_none() && fs::remove_dir(install_dir).is_ok() {
        summary.dir_pruned = true;
    }
    summary
}

pub fn schedule_self_delete(self_exe: &Path, install_dir: &Path) -> Result<(), String> {
    let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", self_exe.display(), install_dir.display());
    Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW).spawn().map(|_| ()).map_err(|e| format!("failed to schedule self-removal: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-owned-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn uninstall_removes_all_companions_and_never_touches_foreign_files() {
        let d = test_dir("foreign");
        fs::write(d.join("smooth.exe"), b"bin").unwrap();
        fs::write(d.join("smooth.exe.old"), b"old").unwrap();
        for spec in &COMPANIONS {
            fs::write(d.join(spec.exe_name), b"comp").unwrap();
        }
        fs::write(d.join("smooth-explorer.exe"), b"legacy").unwrap();
        fs::write(d.join("Smooth-Setup.exe"), b"setup").unwrap();
        fs::write(d.join("foreign-user-file.txt"), b"keep me").unwrap();
        fs::create_dir_all(d.join("user-subdir")).unwrap();
        fs::write(d.join("user-subdir").join("notes.txt"), b"keep").unwrap();

        let mut owned = build_owned_file_list(&d);
        owned.push("../escape.txt".into());
        owned.push("user-subdir/notes.txt".into());

        let manifest = InstalledManifest {
            version: "0.7.1".into(),
            install_dir: d.to_string_lossy().into_owned(),
            data_dir: d.to_string_lossy().into_owned(),
            owned_files: owned,
        };
        write_manifest(&d, &manifest).unwrap();

        let res = remove_owned_files(&d, None);
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        assert!(!res.dir_pruned);
        assert!(!d.join("smooth.exe").exists());
        assert!(!d.join("smooth.exe.old").exists());
        assert!(!d.join("smooth-explorer.exe").exists());
        for spec in &COMPANIONS {
            assert!(!d.join(spec.exe_name).exists(), "{} left behind", spec.exe_name);
        }
        assert!(!d.join("Smooth-Setup.exe").exists());
        assert!(!d.join(MANIFEST_FILE).exists());
        assert_eq!(fs::read_to_string(d.join("foreign-user-file.txt")).unwrap(), "keep me");
        assert_eq!(fs::read_to_string(d.join("user-subdir").join("notes.txt")).unwrap(), "keep");

        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn uninstall_prunes_install_dir_when_empty() {
        let d = test_dir("prune");
        fs::write(d.join("smooth.exe"), b"bin").unwrap();
        fs::write(d.join("rust-explorer.exe"), b"exp").unwrap();
        fs::write(d.join("wintools.exe"), b"wt").unwrap();
        fs::write(d.join(MANIFEST_FILE), b"{}").unwrap();

        let res = remove_owned_files(&d, None);
        assert!(res.errors.is_empty());
        assert!(res.dir_pruned);
        assert!(!d.exists());
    }

    #[test]
    fn rejects_unsafe_manifest_paths() {
        assert!(is_safe_owned_filename("smooth.exe"));
        assert!(is_safe_owned_filename("rust-explorer.exe"));
        assert!(is_safe_owned_filename("installed.json"));
        for bad in ["", ".", "..", "../a.exe", "sub/a.exe", r"sub\a.exe", r"C:\evil.exe"] {
            assert!(!is_safe_owned_filename(bad), "{bad}");
        }
    }
}

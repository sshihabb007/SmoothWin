use crate::engine::payload;
use crate::features::{COMPANIONS, Tool};
use crate::i18n;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

pub const PORTABLE_MARKER: &str = "smooth-portable.txt";

fn trial_dir_for_pid(base_temp: &Path, pid: u32) -> PathBuf {
    base_temp.join(format!("smooth-try-{pid}"))
}

fn pid_is_gone(pid: u32) -> bool {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return std::io::Error::last_os_error().raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32);
    }
    unsafe {
        CloseHandle(handle);
    }
    false
}

pub fn cleanup_stale_trial_dirs_in(base_temp: &Path) {
    let entries = match fs::read_dir(base_temp) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(pid_str) = name.strip_prefix("smooth-try-") else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == 0 || pid == std::process::id() {
            continue;
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) && pid_is_gone(pid) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn prepare_trial_dir(dir: &Path) -> Result<PathBuf, String> {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let smooth_exe = dir.join(payload::SMOOTH_EXE);
    payload::extract_to(payload::SMOOTH_EXE, &smooth_exe)?;

    let mut tools_lines = Vec::new();
    for spec in &COMPANIONS {
        if payload::has_payload(spec.exe_name) {
            let dst = dir.join(spec.exe_name);
            payload::extract_to(spec.exe_name, &dst)?;
            if let Some(slot) = spec.tool_slot {
                let key = match slot {
                    Tool::Files => "file_manager",
                    Tool::TaskManager => "task_manager",
                    Tool::Settings => "settings",
                };
                tools_lines.push(format!("{key} = \"{}\"", spec.exe_name));
            }
        }
    }

    fs::write(dir.join(PORTABLE_MARKER), b"").map_err(|e| format!("{}: {e}", dir.join(PORTABLE_MARKER).display()))?;
    if !tools_lines.is_empty() {
        let data_dir = dir.join("data");
        fs::create_dir_all(&data_dir).map_err(|e| format!("{}: {e}", data_dir.display()))?;
        let cfg = format!("[tools]\n{}\n", tools_lines.join("\n"));
        fs::write(data_dir.join("config.toml"), cfg).map_err(|e| format!("{}: {e}", data_dir.join("config.toml").display()))?;
    }
    Ok(smooth_exe)
}

fn remove_dir_with_retries(dir: &Path) {
    for _ in 0..20 {
        match fs::remove_dir_all(dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => thread::sleep(Duration::from_millis(150)),
        }
    }
}

pub fn run_trial_blocking() -> Result<String, String> {
    let base_temp = std::env::temp_dir();
    cleanup_stale_trial_dirs_in(&base_temp);
    let dir = trial_dir_for_pid(&base_temp, std::process::id());
    let smooth_exe = match prepare_trial_dir(&dir) {
        Ok(exe) => exe,
        Err(e) => {
            remove_dir_with_retries(&dir);
            return Err(e);
        }
    };

    let status = Command::new(&smooth_exe).arg("--try").current_dir(&dir).status().map_err(|e| format!("failed to launch trial {}: {e}", smooth_exe.display()));

    remove_dir_with_retries(&dir);
    status?;
    Ok(i18n::tr("Trial ended. No files were installed on your PC.").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_stale_trial_dirs_removes_dead_pid_and_keeps_current_pid() {
        let base = std::env::temp_dir().join(format!("smooth-trial-cleanup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let dead = trial_dir_for_pid(&base, u32::MAX);
        let live = trial_dir_for_pid(&base, std::process::id());
        let unrelated = base.join("smooth-try-notes");
        fs::create_dir_all(&dead).unwrap();
        fs::create_dir_all(&live).unwrap();
        fs::create_dir_all(&unrelated).unwrap();
        fs::write(dead.join(PORTABLE_MARKER), b"").unwrap();
        fs::write(live.join(PORTABLE_MARKER), b"").unwrap();

        cleanup_stale_trial_dirs_in(&base);

        assert!(!dead.exists());
        assert!(live.is_dir());
        assert!(unrelated.is_dir());
        let _ = fs::remove_dir_all(&base);
    }
}

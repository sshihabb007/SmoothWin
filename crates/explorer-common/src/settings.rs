// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::proc;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{FindWindowExW, GetShellWindow, GetWindowThreadProcessId},
};

const MAX_TRAY_WINDOWS: usize = 64;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn pid_of(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, &mut p) };
    p
}

fn is_explorer_exe(exe_path: &str, windows_dir: &str) -> bool {
    let root = windows_dir.trim().trim_end_matches(['\\', '/']);
    if root.is_empty() {
        return false;
    }
    exe_path.trim().eq_ignore_ascii_case(&format!(r"{root}\explorer.exe"))
}

pub fn explorer_shell() -> bool {
    let h = unsafe { GetShellWindow() };
    if h.is_null() {
        return false;
    }
    let pid = pid_of(h);
    proc::exe_path(pid).is_some_and(|p| is_explorer_exe(&p, &crate::launch::windows_dir()))
}

fn explorer_tray() -> bool {
    let windows_dir = crate::launch::windows_dir();
    let cls = w("Shell_TrayWnd");
    let mut h = std::ptr::null_mut();
    for _ in 0..MAX_TRAY_WINDOWS {
        h = unsafe { FindWindowExW(std::ptr::null_mut(), h, cls.as_ptr(), std::ptr::null()) };
        if h.is_null() {
            break;
        }
        let pid = pid_of(h);
        if pid != 0 && proc::exe_path(pid).is_some_and(|p| is_explorer_exe(&p, &windows_dir)) {
            return true;
        }
    }
    false
}

pub fn explorer_ready() -> bool {
    explorer_shell() && explorer_tray()
}

#[cfg(test)]
mod tests {
    use super::is_explorer_exe;

    #[test]
    fn explorer_exe_requires_windows_dir() {
        assert!(is_explorer_exe(r"C:\Windows\explorer.exe", r"C:\Windows"));
        assert!(!is_explorer_exe(r"C:\Temp\explorer.exe", r"C:\Windows"));
        assert!(!is_explorer_exe("explorer.exe", r"C:\Windows"));
    }
}

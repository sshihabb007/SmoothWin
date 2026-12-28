// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::path::Path;

pub fn windows_dir() -> String {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let mut buf = [0u16; 260];
        let n = unsafe { windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return r"C:\Windows".into();
        }
        String::from_utf16_lossy(&buf[..n])
    })
    .clone()
}

pub fn system32_dir() -> String {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let mut buf = [0u16; 260];
        let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return format!(r"{}\System32", windows_dir());
        }
        String::from_utf16_lossy(&buf[..n])
    })
    .clone()
}

pub fn syswow64_dir() -> Option<String> {
    static DIR: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let mut buf = [0u16; 260];
        let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemWow64DirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        (n > 0 && n < buf.len()).then(|| String::from_utf16_lossy(&buf[..n]))
    })
    .clone()
}

fn known_folder_opt(id: &windows_sys::core::GUID) -> Option<String> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::SHGetKnownFolderPath};
    let mut p: *mut u16 = std::ptr::null_mut();
    if unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) } != 0 || p.is_null() {
        return None;
    }
    let n = unsafe { (0..).take_while(|&i| *p.add(i) != 0).count() };
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    unsafe { CoTaskMemFree(p as *mut _) };
    Some(s)
}

fn known_folder(id: &windows_sys::core::GUID, fallback: &str) -> String {
    known_folder_opt(id).unwrap_or_else(|| fallback.into())
}

pub fn program_files_dir() -> String {
    use windows_sys::Win32::UI::Shell::FOLDERID_ProgramFiles;
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| known_folder(&FOLDERID_ProgramFiles, r"C:\Program Files")).clone()
}

pub fn program_files_x86_dir() -> Option<String> {
    use windows_sys::Win32::UI::Shell::FOLDERID_ProgramFilesX86;
    static DIR: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| known_folder_opt(&FOLDERID_ProgramFilesX86)).clone()
}

pub fn program_data_dir() -> String {
    use windows_sys::Win32::UI::Shell::FOLDERID_ProgramData;
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| known_folder(&FOLDERID_ProgramData, r"C:\ProgramData")).clone()
}

pub fn desktop_dir() -> String {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop, "")
}

pub fn downloads_dir() -> String {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Downloads, "")
}

pub fn system_program(prog: &str) -> String {
    system_program_with(prog, windows_dir, system32_dir, program_files_dir)
}

fn system_program_with(prog: &str, windows: impl FnOnce() -> String, system32: impl FnOnce() -> String, programs: impl FnOnce() -> String) -> String {
    if prog.contains(['\\', '/', ':']) {
        return prog.to_string();
    }
    let name = if Path::new(prog).extension().is_some() { prog.to_string() } else { format!("{prog}.exe") };
    if name.eq_ignore_ascii_case("explorer.exe") {
        format!(r"{}\explorer.exe", windows())
    } else if name.eq_ignore_ascii_case("regedit.exe") {
        format!(r"{}\regedit.exe", windows())
    } else if name.eq_ignore_ascii_case("powershell.exe") {
        format!(r"{}\WindowsPowerShell\v1.0\powershell.exe", system32())
    } else if name.eq_ignore_ascii_case("pwsh.exe") {
        format!(r"{}\PowerShell\7\pwsh.exe", programs())
    } else {
        format!(r"{}\{name}", system32())
    }
}

pub(super) fn args_cmdline(exe: &Path, args: &[&str]) -> String {
    let mut cmdline = quoted_arg(&exe.to_string_lossy());
    for arg in args {
        cmdline.push(' ');
        cmdline.push_str(&quoted_arg(arg));
    }
    cmdline
}

pub fn quoted_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        out.extend(std::iter::repeat_n('\\', if c == '"' { 2 * slashes + 1 } else { slashes }));
        out.push(c);
        slashes = 0;
    }
    out.extend(std::iter::repeat_n('\\', 2 * slashes));
    out.push('"');
    out
}

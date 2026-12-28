// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
mod job;
mod paths;
mod session;

pub use job::uac_disabled;
pub use paths::{desktop_dir, downloads_dir, program_data_dir, program_files_dir, program_files_x86_dir, quoted_arg, system_program, system32_dir, syswow64_dir, windows_dir};

use paths::args_cmdline;
use session::as_session_user;
use std::{path::Path, process::Command};

const NO_WINDOW: u32 = 0x0800_0000;

pub fn args() -> impl Iterator<Item = String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned())
}

pub fn executable_args(exe: &Path, args: &[&str]) -> bool {
    use std::process::Stdio;
    let dir = exe_dir(exe);
    if elevated() {
        let cmdline = args_cmdline(exe, args);
        return as_session_user(&cmdline, dir.as_deref()) || runas_basic(&cmdline, dir.as_deref());
    }
    let mut c = Command::new(exe);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = &dir {
        c.current_dir(d);
    }
    c.spawn().is_ok()
}

pub fn elevated() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

trait CommandDirExt {
    fn current_dir_opt(&mut self, dir: Option<&Path>) -> &mut Self;
}

impl CommandDirExt for Command {
    fn current_dir_opt(&mut self, dir: Option<&Path>) -> &mut Self {
        if let Some(d) = dir {
            self.current_dir(d);
        }
        self
    }
}

fn exe_dir(exe: &Path) -> Option<std::path::PathBuf> {
    if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("wscript.exe") || n.eq_ignore_ascii_case("mshta.exe"))
        && exe.parent().is_some_and(|p| p.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&system32_dir()))
    {
        return None;
    }
    if console_exe(exe) {
        return None;
    }
    exe.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
}

fn console_exe(exe: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(exe) else { return false };
    let mut dos = [0u8; 0x40];
    if f.read_exact(&mut dos).is_err() {
        return false;
    }
    let pe = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]) as u64;
    if f.seek(SeekFrom::Start(pe)).is_err() {
        return false;
    }
    let mut header = [0u8; 94];
    if f.read_exact(&mut header).is_err() {
        return false;
    }
    subsystem_at(&header) == Some(3)
}

fn subsystem_at(pe: &[u8]) -> Option<u16> {
    if pe.get(..4)? != b"PE\0\0" {
        return None;
    }
    let s = pe.get(92..94)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn runas_basic(arg: &str, dir: Option<&Path>) -> bool {
    use std::{os::windows::process::CommandExt, process::Stdio};
    any_machine(|machine| {
        let mut c = Command::new(system_program("runas"));
        c.args(machine).args(["/trustlevel:0x20000", arg]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        c.creation_flags(NO_WINDOW).current_dir_opt(dir).status().ok()?.code()
    })
}

fn any_machine(mut runas: impl FnMut(Option<&str>) -> Option<i32>) -> bool {
    [None, Some("/machine:arm64"), Some("/machine:amd64"), Some("/machine:x86")].into_iter().any(|m| runas(m).is_some_and(|code| code != 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_and_system_program_work() {
        assert_eq!(quoted_arg(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(quoted_arg(r#"a"b"#), r#""a\"b""#);
        assert!(Path::new(&system_program("cmd.exe")).is_file());
        assert!(console_exe(Path::new(&system_program("cmd.exe"))));
        assert_eq!(exe_dir(Path::new(&system_program("cmd.exe"))), None);
        assert!(any_machine(|m| Some(i32::from(m != Some("/machine:amd64")))));
    }
}

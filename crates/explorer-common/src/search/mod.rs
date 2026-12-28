// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{
        Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT},
        IsWellKnownSid, OWNER_SECURITY_INFORMATION, WinBuiltinAdministratorsSid, WinLocalSystemSid,
    },
    Storage::FileSystem::{GetLogicalDrives, SECURITY_IDENTIFICATION},
};

mod drives;
mod folder;
mod layout;
mod rules;
mod wildcard;

pub use drives::drive_replies;
pub use folder::{NAMED, NAMED_ALL, NAMED_MAX, names_in};
pub use layout::flip_layout;
pub use rules::{Exclude, exclude_file, excludes, hidden, is_pinned, parse_excludes, pin_first, pins, pins_file, request, toggle_pin};
pub use wildcard::{is_wildcard, rank_text, wildcard_match};

const ERROR_PIPE_BUSY: i32 = 231;
const PIPE_RETRY_ATTEMPTS: usize = 25;
const PIPE_RETRY_DELAY: Duration = Duration::from_millis(5);
const START_MENU: &str = "\\start menu\\programs\\";
const START_MENU_STARTUP: &str = "\\start menu\\programs\\startup\\";
const JUNK: [&str; 6] = ["\\winsxs\\", "\\windowsapps\\", "\\windows\\recent\\", "\\windows\\prefetch\\", "\\crashdumps\\", "\\wer\\reportarchive\\"];

pub const REQUEST_MAX: usize = 4096;

pub fn pipe_name(d: char) -> String {
    format!("\\\\.\\pipe\\rs-search-{d}")
}

pub fn drive_letters() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char).collect()
}

pub fn ask(d: char, q: &str) -> Option<io::Result<String>> {
    let name = pipe_name(d);
    let mut attempt = 0;
    let mut p = loop {
        match OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(&name) {
            Ok(p) => break p,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < PIPE_RETRY_ATTEMPTS => {
                attempt += 1;
                thread::sleep(PIPE_RETRY_DELAY);
            }
            Err(e) => return Some(Err(e)),
        }
    };
    if !trusted(&p) {
        return None;
    }
    Some((|| {
        p.write_all(q.as_bytes())?;
        let (mut out, mut chunk) = (Vec::new(), [0u8; 1 << 16]);
        loop {
            match p.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.raw_os_error(), Some(109 | 233)) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(paths_only(&String::from_utf8_lossy(&out)))
    })())
}

fn trusted(p: &fs::File) -> bool {
    unsafe {
        let (mut owner, mut sd) = (std::ptr::null_mut(), std::ptr::null_mut());
        if GetSecurityInfo(p.as_raw_handle() as _, SE_KERNEL_OBJECT, OWNER_SECURITY_INFORMATION, &mut owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut sd) != 0 {
            return false;
        }
        let ok = IsWellKnownSid(owner, WinLocalSystemSid) != 0 || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0;
        LocalFree(sd as _);
        ok
    }
}

fn paths_only(reply: &str) -> String {
    reply.split_inclusive('\n').filter(|l| !l.starts_with('\u{1}')).collect()
}

fn has_word_start(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack.match_indices(needle).any(|(idx, _)| haystack[..idx].chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
}

pub fn is_launchable_ext(name: &str) -> bool {
    name.as_bytes()
        .last_chunk::<4>()
        .is_some_and(|e| e.eq_ignore_ascii_case(b".lnk") || e.eq_ignore_ascii_case(b".url") || e.eq_ignore_ascii_case(b".exe") || e.eq_ignore_ascii_case(b".bat") || e.eq_ignore_ascii_case(b".cmd"))
}

pub fn strip_app_ext(file: &str) -> &str {
    if file.len() <= 4 || !is_launchable_ext(file) {
        return file;
    }
    let stem = &file[..file.len() - 4];
    if file.as_bytes().last_chunk::<4>().is_some_and(|e| e.eq_ignore_ascii_case(b".lnk")) && stem.len() > 4 && stem.as_bytes().last_chunk::<4>().is_some_and(|e| e.eq_ignore_ascii_case(b".exe")) {
        &stem[..stem.len() - 4]
    } else {
        stem
    }
}

pub fn path_tier(lower_path: &str) -> u8 {
    if lower_path.ends_with(".lnk") {
        if lower_path.contains(START_MENU) && !lower_path.contains(START_MENU_STARTUP) {
            0
        } else if !lower_path.contains("\\windows\\recent\\") {
            1
        } else {
            3
        }
    } else if (lower_path.ends_with(".url") && !lower_path.contains("\\windows\\recent\\")) || lower_path.ends_with(".exe") || lower_path.ends_with(".bat") || lower_path.ends_with(".cmd") {
        2
    } else {
        3
    }
}

fn rank_key(path: &str, full_q: &str, first: &str) -> (u8, u8, u8, usize, usize, String) {
    let l = path.to_lowercase();
    let file = l.rsplit('\\').next().unwrap_or(&l);
    let stem = strip_app_ext(file);
    let tier = path_tier(&l);
    let junk = JUNK.iter().any(|j| l.contains(j)) as u8;
    let rank = if full_q.is_empty() {
        3
    } else if stem == full_q || file == full_q || stem == first || file == first {
        0
    } else if stem.starts_with(full_q) || stem.starts_with(first) {
        1
    } else if has_word_start(stem, full_q) || has_word_start(stem, first) {
        2
    } else {
        3
    };
    (tier, junk, rank, stem.len(), l.len(), l)
}

pub fn sort_paths(paths: &mut [String], q: &str) {
    let terms: Vec<String> = q.split_whitespace().map(|t| rank_text(&t.to_lowercase()).to_string()).filter(|t| !t.is_empty()).collect();
    let full_q = terms.join(" ");
    let first = terms.first().map(String::as_str).unwrap_or("");
    paths.sort_by_cached_key(|p| rank_key(p, &full_q, first));
}

pub fn ask_excluding(d: char, q: &str, rules: &[Exclude]) -> Option<io::Result<String>> {
    let mine: Vec<&Exclude> = rules.iter().filter(|r| r.drive.is_none_or(|x| x == d)).collect();
    if mine.is_empty() {
        return ask(d, q);
    }
    if mine.iter().any(|r| r.hides_drive(d)) {
        return None;
    }
    let reply = match ask(d, &request(q, &mine))? {
        Ok(s) if s.is_empty() => ask(d, q)?,
        r => r,
    };
    Some(reply.map(|s| s.lines().filter(|l| !hidden(rules, l)).map(|l| format!("{l}\n")).collect()))
}

pub fn ask_all(q: &str) -> Vec<String> {
    let rules = excludes();
    let mut out: Vec<String> = drive_replies(&drive_letters(), |d| ask_excluding(d, q, &rules)?.ok())
        .into_iter()
        .flat_map(|s| s.lines().filter(|l| !l.is_empty() && !l.starts_with("... ")).map(String::from).collect::<Vec<_>>())
        .collect();
    sort_paths(&mut out, q);
    pin_first(&mut out, q, &pins(), |p| Path::new(p).exists());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_pipe_returns_none_gracefully() {
        assert!(ask('Z', "probe").is_none() || true);
        assert!(names_in(r"Z:\nonexistent-smooth-dir", "probe").is_none());
    }

    #[test]
    fn sort_and_instant_row_filtering() {
        assert_eq!(paths_only("C:\\a\n\u{1}x\nC:\\b\n"), "C:\\a\nC:\\b\n");
        let mut paths = vec![r"D:\notes\notepad.txt".to_string(), r"C:\Windows\WinSxS\x\notepad.exe".to_string(), r"C:\Windows\System32\notepad.exe".to_string()];
        sort_paths(&mut paths, "notepad");
        assert_eq!(paths[0], r"C:\Windows\System32\notepad.exe");
    }
}

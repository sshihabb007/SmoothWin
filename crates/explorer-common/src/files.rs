// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{path::Path, ptr};

pub fn name_key(s: &str) -> Vec<u8> {
    use windows_sys::Win32::Globalization::{LCMAP_SORTKEY, LCMapStringEx, NORM_IGNORECASE, SORT_DIGITSASNUMBERS};
    let u: Vec<u16> = s.encode_utf16().collect();
    let map = |to: *mut u8, n: usize| unsafe {
        LCMapStringEx(ptr::null(), LCMAP_SORTKEY | NORM_IGNORECASE | SORT_DIGITSASNUMBERS, u.as_ptr(), u.len() as i32, to.cast(), n as i32, ptr::null(), ptr::null(), 0).max(0) as usize
    };
    let mut b = [0u8; 1024];
    let n = map(b.as_mut_ptr(), b.len());
    if n > 0 || u.is_empty() {
        return b[..n].to_vec();
    }
    let mut v = vec![0; map(ptr::null_mut(), 0)];
    if !v.is_empty() {
        map(v.as_mut_ptr(), v.len());
    }
    v
}

pub fn is_device_name(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    matches!(n.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || n.strip_prefix("COM").or_else(|| n.strip_prefix("LPT")).is_some_and(|d| matches!(d, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

pub fn add_to_recent(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHAddToRecentDocs(flags: u32, pv: *const core::ffi::c_void);
    }
    const SHARD_PATHW: u32 = 3;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe { SHAddToRecentDocs(SHARD_PATHW, wide.as_ptr().cast()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_key_sorts_numbers_naturally() {
        assert!(name_key("file2.txt") < name_key("file10.txt"));
        assert_eq!(name_key("AbC"), name_key("abc"));
        assert!(name_key("").is_empty());
    }

    #[test]
    fn detects_reserved_windows_device_names() {
        for dev in ["CON", "nul", "COM1", "lpt9", "COM²"] {
            assert!(is_device_name(dev), "{dev}");
        }
        assert!(!is_device_name("CONSOLE"));
        assert!(!is_device_name("file.txt"));
    }
}

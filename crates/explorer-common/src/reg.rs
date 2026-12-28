// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
pub fn value(out: &str) -> Option<(&str, &str)> {
    out.lines().find_map(|l| {
        let mut f = l.strip_prefix("    ")?.splitn(3, "    ");
        let (_, ty) = (f.next()?, f.next()?);
        ty.starts_with("REG_").then(|| (ty, f.next().unwrap_or("").trim_end()))
    })
}

pub fn exists(path: &str, name: Option<&str>) -> bool {
    raw(path, name).is_some()
}

pub fn get_dword(path: &str, name: &str) -> Option<u32> {
    raw(path, Some(name)).and_then(|(ty, b)| (ty == 4 && b.len() >= 4).then(|| u32::from_le_bytes(b[..4].try_into().unwrap())))
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn subkeys(path: &str) -> Vec<String> {
    subkeys_up_to(path, u32::MAX)
}

pub fn has_subkeys(path: &str) -> bool {
    !subkeys_up_to(path, 1).is_empty()
}

fn subkeys_up_to(path: &str, limit: u32) -> Vec<String> {
    use windows_sys::Win32::System::Registry::*;
    let Some((root, sub)) = split(path) else { return vec![] };
    let mut out = vec![];
    let mut name = [0u16; 256];
    unsafe {
        let mut k = std::ptr::null_mut();
        if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut k) != 0 {
            return out;
        }
        for i in 0..limit {
            let mut len = name.len() as u32;
            if RegEnumKeyExW(k, i, name.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        RegCloseKey(k);
    }
    out
}

fn split(path: &str) -> Option<(windows_sys::Win32::System::Registry::HKEY, Vec<u16>)> {
    let sid = std::env::var(SID_ENV).ok().filter(|s| valid_sid(s));
    split_for(path, sid.as_deref())
}

fn split_for(path: &str, sid: Option<&str>) -> Option<(windows_sys::Win32::System::Registry::HKEY, Vec<u16>)> {
    use windows_sys::Win32::System::Registry::*;
    let mapped = sid.filter(|s| valid_sid(s)).map(|s| for_user(path, s));
    let path = mapped.as_deref().unwrap_or(path);
    let (root, sub) = path.split_once('\\').unwrap_or((path, ""));
    let root = match root.to_ascii_uppercase().as_str() {
        "HKLM" | "HKEY_LOCAL_MACHINE" => HKEY_LOCAL_MACHINE,
        "HKCU" | "HKEY_CURRENT_USER" => HKEY_CURRENT_USER,
        "HKU" | "HKEY_USERS" => HKEY_USERS,
        "HKCR" | "HKEY_CLASSES_ROOT" => HKEY_CLASSES_ROOT,
        _ => return None,
    };
    Some((root, w(sub)))
}

pub fn set_value(path: &str, name: &str, ty: u32, data: &[u8]) -> Result<(), u32> {
    use windows_sys::Win32::{Foundation::ERROR_INVALID_PARAMETER, System::Registry::RegSetKeyValueW};
    let Some((root, sub)) = split(path) else { return Err(ERROR_INVALID_PARAMETER) };
    let n = w(name);
    let n_ptr = if n[0] == 0 { std::ptr::null() } else { n.as_ptr() };
    let rc = unsafe { RegSetKeyValueW(root, sub.as_ptr(), n_ptr, ty, data.as_ptr().cast(), data.len() as u32) };
    if rc == 0 { Ok(()) } else { Err(rc) }
}

pub fn create_key(path: &str) -> Result<(), u32> {
    use windows_sys::Win32::{Foundation::ERROR_INVALID_PARAMETER, System::Registry::*};
    let Some((root, sub)) = split(path) else { return Err(ERROR_INVALID_PARAMETER) };
    let mut k = std::ptr::null_mut();
    let rc = unsafe { RegCreateKeyExW(root, sub.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut k, std::ptr::null_mut()) };
    if rc == 0 {
        unsafe { RegCloseKey(k) };
        Ok(())
    } else {
        Err(rc)
    }
}

pub fn delete_tree(path: &str) -> Result<(), u32> {
    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER, ERROR_PATH_NOT_FOUND},
        System::Registry::RegDeleteTreeW,
    };
    let Some((root, sub)) = split(path) else { return Err(ERROR_INVALID_PARAMETER) };
    match unsafe { RegDeleteTreeW(root, sub.as_ptr()) } {
        0 | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
        rc => Err(rc),
    }
}

pub fn set_dword_err(path: &str, name: &str, v: u32) -> Result<(), u32> {
    set_value(path, name, windows_sys::Win32::System::Registry::REG_DWORD, &v.to_le_bytes())
}

pub fn set_dword(path: &str, name: &str, v: u32) -> bool {
    set_dword_err(path, name, v).is_ok()
}

pub fn delete_existing_value(path: &str, name: &str) -> Result<bool, u32> {
    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER, ERROR_PATH_NOT_FOUND},
        System::Registry::RegDeleteKeyValueW,
    };
    let Some((root, sub)) = split(path) else { return Err(ERROR_INVALID_PARAMETER) };
    let rc = unsafe { RegDeleteKeyValueW(root, sub.as_ptr(), w(name).as_ptr()) };
    match rc {
        0 => Ok(true),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(false),
        _ => Err(rc),
    }
}

pub fn delete_value(path: &str, name: &str) -> bool {
    delete_existing_value(path, name).is_ok()
}

pub fn values(path: &str) -> Vec<(String, u32, Vec<u8>)> {
    use windows_sys::Win32::{Foundation::ERROR_MORE_DATA, System::Registry::*};
    let mut v = vec![];
    let Some((root, sub)) = split(path) else { return v };
    unsafe {
        let mut k = std::ptr::null_mut();
        if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut k) != 0 {
            return v;
        }
        let (mut name, mut data) = (vec![0u16; 16384], vec![0u8; 4096]);
        let mut i = 0;
        loop {
            let (mut nl, mut dl, mut ty) = (name.len() as u32, data.len() as u32, 0u32);
            let rc = RegEnumValueW(k, i, name.as_mut_ptr(), &mut nl, std::ptr::null(), &mut ty, data.as_mut_ptr(), &mut dl);
            if rc == ERROR_MORE_DATA {
                data.resize(dl as usize + 2, 0);
                continue;
            }
            if rc != 0 {
                break;
            }
            v.push((String::from_utf16_lossy(&name[..nl as usize]), ty, data[..dl as usize].to_vec()));
            i += 1;
        }
        RegCloseKey(k);
    }
    v
}

pub fn text(ty: u32, b: &[u8]) -> Option<String> {
    (ty == 1 || ty == 2).then(|| {
        let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u).trim_end_matches('\0').to_string()
    })
}

pub fn get_text(path: &str, name: &str) -> Option<String> {
    raw(path, Some(name)).and_then(|(ty, b)| text(ty, &b))
}

pub fn get_multi(path: &str, name: &str) -> Vec<String> {
    raw(path, Some(name)).filter(|(ty, _)| *ty == 7).map(|(_, b)| multi(&b)).unwrap_or_default()
}

fn multi(b: &[u8]) -> Vec<String> {
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    u.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

pub fn set_str_err(path: &str, name: &str, value: &str, expand: bool) -> Result<(), u32> {
    use windows_sys::Win32::System::Registry::{REG_EXPAND_SZ, REG_SZ};
    let bytes: Vec<u8> = w(value).into_iter().flat_map(u16::to_le_bytes).collect();
    set_value(path, name, if expand { REG_EXPAND_SZ } else { REG_SZ }, &bytes)
}

pub fn set_text(path: &str, name: &str, value: &str) -> bool {
    set_str_err(path, name, value, false).is_ok()
}

pub(crate) fn raw(path: &str, name: Option<&str>) -> Option<(u32, Vec<u8>)> {
    use windows_sys::Win32::System::Registry::*;
    let (root, sub) = split(path)?;
    unsafe {
        let mut k = std::ptr::null_mut();
        if RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut k) != 0 {
            return None;
        }
        let r = match name {
            None => Some((0, vec![])),
            Some(n) => {
                let n = w(n);
                let (mut ty, mut len) = (0u32, 0u32);
                if RegQueryValueExW(k, n.as_ptr(), std::ptr::null(), &mut ty, std::ptr::null_mut(), &mut len) != 0 {
                    None
                } else {
                    let mut b = vec![0u8; len as usize];
                    let ok = RegQueryValueExW(k, n.as_ptr(), std::ptr::null(), &mut ty, b.as_mut_ptr(), &mut len) == 0;
                    b.truncate(len as usize);
                    ok.then_some((ty, b))
                }
            }
        };
        RegCloseKey(k);
        r
    }
}

pub fn dword(out: &str) -> Option<u32> {
    match value(out)? {
        ("REG_DWORD", d) => u32::from_str_radix(d.trim_start_matches("0x"), 16).ok(),
        _ => None,
    }
}

pub const SID_ENV: &str = "WINRUST_SID";

pub fn valid_sid(s: &str) -> bool {
    s.strip_prefix("S-1-").is_some_and(|rest| rest.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
}

pub fn for_user(arg: &str, sid: &str) -> String {
    let rest = ["HKCU", "HKEY_CURRENT_USER"]
        .iter()
        .find_map(|p| (arg.len() >= p.len() && arg.is_char_boundary(p.len()) && arg[..p.len()].eq_ignore_ascii_case(p)).then(|| &arg[p.len()..]).filter(|r| r.is_empty() || r.starts_with('\\')));
    rest.map_or_else(|| arg.to_string(), |r| format!("HKU\\{sid}{r}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_and_routes_sid() {
        let bytes: Vec<u8> = "en-US\0ja\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(multi(&bytes), ["en-US", "ja"]);
        assert_eq!(for_user(r"HKCU\Software\X", "S-1-5-21-1-2-3-1001"), r"HKU\S-1-5-21-1-2-3-1001\Software\X");
        assert!(valid_sid("S-1-5-21-1-2-3-1001") && !valid_sid("S-1-5-x"));
    }

    #[test]
    fn native_read() {
        assert!(exists(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", Some("ProductName")));
        assert!(get_dword(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentMajorVersionNumber").is_some_and(|v| v >= 10));
        assert_eq!(get_dword(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductName"), None);
    }
}

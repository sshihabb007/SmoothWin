// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

pub fn read_or_missing(path: &Path) -> io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        r => r,
    }
}

fn split_atomic_target(path: &Path) -> io::Result<(&Path, &std::ffi::OsStr)> {
    let raw = path.as_os_str().as_encoded_bytes();
    let bad_tail = raw.last().is_some_and(|&b| std::path::is_separator(b as char)) || raw == b"." || raw.ends_with(b"/.") || (cfg!(windows) && raw.ends_with(b"\\."));
    let Some(name) = (!bad_tail).then(|| path.file_name()).flatten() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"));
    };
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    Ok((dir, name))
}

fn write_tmp(dir: &Path, name: &std::ffi::OsStr, bytes: &[u8]) -> io::Result<PathBuf> {
    use std::io::Write;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(format!(".{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Relaxed)));
    let tmp = dir.join(tmp_name);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    if let Err(e) = f.write_all(bytes) {
        drop(f);
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (dir, name) = split_atomic_target(path)?;
    if path.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = write_tmp(dir, name, bytes)?;
    let res = std::fs::rename(&tmp, path);
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

#[cfg(test)]
#[test]
fn write_atomic_bytes_replaces_and_rejects_bad_paths() {
    let dir = std::env::temp_dir().join(format!("smooth-explorer-atomic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let target = dir.join("sub").join("data.txt");
    write_atomic_bytes(&target, b"one").unwrap();
    write_atomic_bytes(&target, b"two").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"two");
    assert_eq!(write_atomic_bytes(Path::new(""), b"x").unwrap_err().kind(), io::ErrorKind::InvalidInput);
    let _ = std::fs::remove_dir_all(&dir);
}

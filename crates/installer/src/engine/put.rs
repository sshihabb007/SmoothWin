use crate::i18n;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

pub const SLOTS: u8 = 100;

fn owner_gone(pid: u32) -> bool {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return io::Error::last_os_error().raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32);
    }
    unsafe {
        CloseHandle(handle);
    }
    false
}

pub fn leftovers(dst: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(name)) = (dst.parent(), dst.file_name()) else {
        return Vec::new();
    };
    let prefix = format!("{}.install-", name.to_string_lossy()).to_lowercase();
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file_name = entry.file_name().to_string_lossy().to_lowercase();
            let suffix = file_name.strip_prefix(&prefix)?;
            let (pid_str, slot_str) = suffix.split_once('-')?;
            let pid = pid_str.parse::<u32>().ok()?;
            let slot = slot_str.parse::<u8>().ok()?;
            if pid == 0 || slot >= SLOTS || suffix != format!("{pid}-{slot}") {
                return None;
            }
            let is_file = entry.file_type().ok()?.is_file();
            (is_file && owner_gone(pid)).then(|| entry.path())
        })
        .collect()
}

pub fn staged(src: &Path) -> Result<(), String> {
    if src.is_file() {
        return Ok(());
    }
    let path_str = src.display().to_string();
    Err(i18n::tr_fmt("{}: the unpacked file is gone, an antivirus may have removed it", &[&path_str]))
}

pub(crate) fn retry<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..30 {
        match op() {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => thread::sleep(Duration::from_millis(200)),
            result => return result,
        }
    }
    op()
}

fn staging_path(dst: &Path, pid: u32, slot: u8) -> PathBuf {
    PathBuf::from(format!("{}.install-{pid}-{slot}", dst.display()))
}

fn reserve(dst: &Path) -> io::Result<PathBuf> {
    let pid = std::process::id();
    for slot in 0..SLOTS {
        let tmp = staging_path(dst, pid, slot);
        match fs::File::create_new(&tmp) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => return result.map(|_| tmp),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub fn put(src: &Path, dst: &Path) -> Result<(), String> {
    staged(src)?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    for stale in leftovers(dst) {
        let _ = retry(|| fs::remove_file(&stale));
    }
    let tmp = retry(|| reserve(dst)).map_err(|e| format!("{}: {e}", dst.display()))?;
    retry(|| fs::copy(src, &tmp))
        .map_err(|e| staged(src).err().unwrap_or_else(|| format!("{}: {e}", dst.display())))
        .and_then(|_| retry(|| fs::rename(&tmp, dst)).map_err(|e| format!("{}: {e}", dst.display())))
        .map_err(|mut err| {
            if let Err(e) = retry(|| fs::remove_file(&tmp))
                && e.kind() != io::ErrorKind::NotFound
            {
                err.push_str(&format!("; {}: {e}", tmp.display()));
            }
            err
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    fn test_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-put-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn put_copies_and_overwrites_atomically() {
        let d = test_dir("copy");
        let (src, dst) = (d.join("tmp.exe"), d.join("smooth.exe"));
        fs::write(&src, b"new-bytes").unwrap();
        fs::write(&dst, b"old-bytes").unwrap();
        put(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new-bytes");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_source_names_source_with_av_hint_and_keeps_dst() {
        let d = test_dir("gone");
        let (src, dst) = (d.join("stage").join("smooth.exe"), d.join("smooth.exe"));
        fs::write(&dst, b"installed").unwrap();
        i18n::set(i18n::Lang::En);
        let err = put(&src, &dst).unwrap_err();
        assert!(err.starts_with(&src.display().to_string()), "{err}");
        assert!(err.contains("antivirus"), "{err}");
        assert_eq!(fs::read(&dst).unwrap(), b"installed");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn blocked_rename_preserves_original_and_cleans_staging_copy() {
        let d = test_dir("blocked");
        let (src, dst) = (d.join("tmp.exe"), d.join("smooth.exe"));
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        let busy = fs::OpenOptions::new().read(true).share_mode(3).open(&dst).unwrap();
        assert!(put(&src, &dst).is_err());
        drop(busy);
        assert_eq!(fs::read(&dst).unwrap(), b"old");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn retry_succeeds_when_lock_releases_mid_loop() {
        let d = test_dir("retry");
        let (src, dst) = (d.join("tmp.exe"), d.join("smooth.exe"));
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        let busy = fs::OpenOptions::new().read(true).share_mode(3).open(&dst).unwrap();
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(350));
            drop(busy);
        });
        put(&src, &dst).unwrap();
        handle.join().unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn stale_leftovers_are_cleaned_while_active_pid_staging_is_skipped() {
        let d = test_dir("leftovers");
        let (src, dst) = (d.join("tmp.exe"), d.join("smooth.exe"));
        let active = staging_path(&dst, std::process::id(), 0);
        let abandoned = staging_path(&dst, u32::MAX, 0);
        fs::write(&active, b"live").unwrap();
        fs::write(&abandoned, b"stale").unwrap();
        fs::write(&src, b"new").unwrap();
        put(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        assert_eq!(fs::read(&active).unwrap(), b"live");
        assert!(!abandoned.exists());
        let _ = fs::remove_dir_all(&d);
    }
}

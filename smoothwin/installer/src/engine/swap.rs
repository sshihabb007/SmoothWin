use crate::engine::payload;
use crate::engine::put;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, STILL_ACTIVE};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, PostMessageW, RegisterWindowMessageW, WM_CLOSE};

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}.{ext}", p.display()))
}

fn positive_decimal(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn normalize_exe_path(raw: &str) -> String {
    let replaced = raw.trim().replace('/', "\\");
    let stripped = replaced.strip_prefix(r"\\?\").unwrap_or(&replaced);
    stripped.to_lowercase()
}

fn target_match_keys(exe: &Path) -> Vec<String> {
    let mut keys = Vec::new();
    let raw = normalize_exe_path(&exe.to_string_lossy());
    if !raw.is_empty() {
        keys.push(raw);
    }
    if let Ok(canon) = exe.canonicalize() {
        let c = normalize_exe_path(&canon.to_string_lossy());
        if !c.is_empty() && !keys.contains(&c) {
            keys.push(c);
        }
    }
    keys
}

pub fn olds(dst: &Path) -> Vec<(u64, PathBuf)> {
    let (Some(dir), Some(name)) = (dst.parent(), dst.file_name()) else {
        return Vec::new();
    };
    let prefix = format!("{}.old", name.to_string_lossy()).to_lowercase();
    let mut v: Vec<(u64, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let suffix = n.strip_prefix(&prefix)?;
            if (!suffix.is_empty() && !positive_decimal(suffix)) || !e.file_type().ok()?.is_file() {
                return None;
            }
            let num = if suffix.is_empty() { 0 } else { suffix.parse().ok()? };
            Some((num, e.path()))
        })
        .collect();
    v.sort();
    v
}

fn aside_name(dst: &Path) -> PathBuf {
    for (_, p) in olds(dst) {
        let _ = fs::remove_file(p);
    }
    let Some((last, _)) = olds(dst).pop() else {
        return with_ext(dst, "old");
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    with_ext(dst, &format!("old{}", now.max(last.saturating_add(1))))
}

pub fn target_files(dst: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = olds(dst).into_iter().map(|(_, p)| p).collect();
    files.extend(put::leftovers(dst));
    files.extend([with_ext(dst, "new"), dst.to_path_buf()].into_iter().filter(|p| p.is_file()));
    files
}

pub fn recover(dst: &Path) -> std::io::Result<()> {
    if !dst.try_exists()?
        && let Some((_, old)) = olds(dst).pop()
    {
        fs::rename(old, dst)?;
    }
    Ok(())
}

pub fn sweep_target(dst: &Path, restore: bool) {
    if restore && recover(dst).is_err() {
        return;
    }
    let backups = olds(dst);
    if restore && !backups.is_empty() && !dst.is_file() {
        return;
    }
    for (_, old) in backups {
        let _ = fs::remove_file(old);
    }
    let _ = fs::remove_file(with_ext(dst, "new"));
    for tmp in put::leftovers(dst) {
        let _ = fs::remove_file(tmp);
    }
}

pub fn swap_file(src: &Path, dst: &Path) -> Result<(), String> {
    put::staged(src)?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    if !dst.exists() {
        return put::put(src, dst);
    }
    let stage = with_ext(dst, "new");
    fs::copy(src, &stage).map_err(|e| put::staged(src).err().unwrap_or_else(|| format!("{}: {e}", dst.display())))?;
    let backup = aside_name(dst);
    if let Err(e) = fs::rename(dst, &backup) {
        let _ = fs::remove_file(&stage);
        return Err(format!("{}: {e}", dst.display()));
    }
    if let Err(e) = fs::rename(&stage, dst) {
        let _ = fs::rename(&backup, dst);
        let _ = fs::remove_file(&stage);
        return Err(format!("{}: {e}", dst.display()));
    }
    for (_, old) in olds(dst) {
        if old != backup {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

pub fn put_or_swap(src: &Path, dst: &Path) -> Result<(), String> {
    sweep_target(dst, true);
    match put::put(src, dst) {
        Ok(()) => Ok(()),
        Err(put_err) => {
            if dst.is_file() {
                swap_file(src, dst).map_err(|swap_err| format!("{put_err}; swap fallback failed: {swap_err}"))
            } else {
                Err(put_err)
            }
        }
    }
}

pub fn remove_or_aside(dst: &Path) -> Result<bool, String> {
    for (_, old) in olds(dst) {
        let _ = fs::remove_file(old);
    }
    let _ = fs::remove_file(with_ext(dst, "new"));
    for tmp in put::leftovers(dst) {
        let _ = fs::remove_file(tmp);
    }
    if !dst.exists() {
        return Ok(true);
    }
    for _ in 0..10 {
        match fs::remove_file(dst) {
            Ok(()) => return Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(true),
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("{}: {e}", dst.display())),
        }
    }
    let backup = aside_name(dst);
    fs::rename(dst, &backup).map_err(|e| format!("{}: {e}", dst.display()))?;
    Ok(false)
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn process_image_path(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe {
        CloseHandle(handle);
    }
    (ok != 0 && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

fn process_alive(pid: u32) -> bool {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let mut code = 0u32;
    let ok = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe {
        CloseHandle(handle);
    }
    ok != 0 && code == STILL_ACTIVE as u32
}

fn wait_until_all_free(pids: &[u32], exes: &[PathBuf], max_ms: u64) {
    let steps = (max_ms / 100).max(1);
    for _ in 0..steps {
        let any_alive = pids.iter().any(|&p| process_alive(p));
        let all_unlocked = exes.iter().all(|exe| !exe.exists() || fs::OpenOptions::new().write(true).open(exe).is_ok());
        if !any_alive && all_unlocked {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

struct StopSmoothCtx {
    target_keys: Vec<String>,
    data_dir_lower: String,
    call_msg: u32,
    pids: Vec<u32>,
}

unsafe extern "system" fn enum_smooth_hosts(hwnd: HWND, lparam: LPARAM) -> i32 {
    let ctx = unsafe { &mut *(lparam as *mut StopSmoothCtx) };
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32) };
    if n <= 0 || String::from_utf16_lossy(&cls[..n as usize]) != "SmoothShellHost" {
        return 1;
    }
    let mut title = [0u16; 512];
    let tn = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
    let title_lower = if tn > 0 { normalize_exe_path(&String::from_utf16_lossy(&title[..tn as usize])) } else { String::new() };
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    let path_matches = pid != 0 && process_image_path(pid).is_some_and(|p| ctx.target_keys.contains(&normalize_exe_path(&p)));
    let title_matches = !ctx.data_dir_lower.is_empty() && title_lower == ctx.data_dir_lower;
    if path_matches || title_matches {
        if ctx.call_msg != 0 {
            unsafe {
                PostMessageW(hwnd, ctx.call_msg, 2, 0);
            }
        }
        if pid != 0 && !ctx.pids.contains(&pid) {
            ctx.pids.push(pid);
        }
    }
    1
}

pub fn stop_smooth(install_dir: &Path, data_dir: &Path) {
    let target_exe = install_dir.join(payload::SMOOTH_EXE);
    let call_msg = unsafe { RegisterWindowMessageW(wide_z("SmoothShellCall").as_ptr()) };
    let mut ctx = StopSmoothCtx {
        target_keys: target_match_keys(&target_exe),
        data_dir_lower: normalize_exe_path(&data_dir.to_string_lossy()),
        call_msg,
        pids: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(enum_smooth_hosts), (&mut ctx as *mut StopSmoothCtx) as LPARAM);
    }
    if !ctx.pids.is_empty() {
        wait_until_all_free(&ctx.pids, &[target_exe], 3000);
    }
}

struct StopByExeCtx {
    target_keys: Vec<String>,
    pids: Vec<u32>,
}

unsafe extern "system" fn enum_windows_by_exe(hwnd: HWND, lparam: LPARAM) -> i32 {
    let ctx = unsafe { &mut *(lparam as *mut StopByExeCtx) };
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid != 0 && process_image_path(pid).is_some_and(|p| ctx.target_keys.contains(&normalize_exe_path(&p))) {
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        if !ctx.pids.contains(&pid) {
            ctx.pids.push(pid);
        }
    }
    1
}

pub fn stop_processes_by_exes(target_exes: &[PathBuf]) {
    let mut target_keys = Vec::new();
    for exe in target_exes {
        for key in target_match_keys(exe) {
            if !target_keys.contains(&key) {
                target_keys.push(key);
            }
        }
    }
    if target_keys.is_empty() {
        return;
    }
    let mut ctx = StopByExeCtx { target_keys, pids: Vec::new() };
    unsafe {
        EnumWindows(Some(enum_windows_by_exe), (&mut ctx as *mut StopByExeCtx) as LPARAM);
    }
    if !ctx.pids.is_empty() {
        wait_until_all_free(&ctx.pids, target_exes, 2500);
    }
}

pub fn stop_process_by_exe(target_exe: &Path) {
    stop_processes_by_exes(&[target_exe.to_path_buf()]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    fn test_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-swap-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn normalize_exe_path_handles_extended_prefix_and_slashes() {
        assert_eq!(normalize_exe_path(r"\\?\C:\Users\Demo/Smooth\rust-explorer.EXE"), r"c:\users\demo\smooth\rust-explorer.exe");
        assert_eq!(normalize_exe_path("  C:/Program Files/Smooth/wintools.exe "), r"c:\program files\smooth\wintools.exe");
    }

    #[test]
    fn stop_process_by_exe_handles_nonexistent_target_cleanly() {
        let missing = std::env::temp_dir().join("smooth-nonexistent-companion-99999.exe");
        stop_process_by_exe(&missing);
    }

    #[test]
    fn sweep_recovers_interrupted_swap_and_ignores_unrelated_files() {
        let d = test_dir("sweep");
        let t = d.join("smooth.exe");
        let old1 = d.join("smooth.exe.old");
        let old2 = d.join("smooth.exe.old42");
        let keep = d.join("smooth.exe.older");
        fs::write(&old1, b"v1").unwrap();
        fs::write(&old2, b"v2").unwrap();
        fs::write(&keep, b"foreign").unwrap();

        sweep_target(&t, true);
        assert_eq!(fs::read(&t).unwrap(), b"v2");
        assert!(!old1.exists() && !old2.exists());
        assert_eq!(fs::read(&keep).unwrap(), b"foreign");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn swap_file_replaces_running_like_handle_by_renaming_aside() {
        let d = test_dir("aside");
        let (src, dst) = (d.join("new.exe"), d.join("smooth.exe"));
        fs::write(&src, b"v2").unwrap();
        fs::write(&dst, b"v1").unwrap();
        let running = fs::OpenOptions::new().read(true).share_mode(5).open(&dst).unwrap();
        swap_file(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"v2");
        assert_eq!(fs::read(d.join("smooth.exe.old")).unwrap(), b"v1");
        drop(running);
        sweep_target(&dst, true);
        assert!(!d.join("smooth.exe.old").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn remove_or_aside_moves_locked_file_aside_and_clears_dst() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        let d = test_dir("remove-aside");
        let dst = d.join("rust-explorer.exe");
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let ping_src = PathBuf::from(sys_root).join(r"System32\ping.exe");
        fs::copy(&ping_src, &dst).unwrap();

        let mut child = Command::new(&dst).args(["127.0.0.1", "-n", "10"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();

        let deleted_now = remove_or_aside(&dst).unwrap();
        assert!(!deleted_now);
        assert!(!dst.exists());
        let backup = d.join("rust-explorer.exe.old");
        assert!(backup.is_file());

        let _ = child.kill();
        let _ = child.wait();
        sweep_target(&dst, false);
        assert!(!backup.exists());
        let _ = fs::remove_dir_all(&d);
    }
}

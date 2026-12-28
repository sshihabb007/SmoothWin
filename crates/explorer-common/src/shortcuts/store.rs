// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::{ALL, Action, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, Shortcut, Table, Tool, defaults, format_table, parse_table};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT},
        WindowsAndMessaging::{ChangeWindowMessageFilterEx, HWND_BROADCAST, MSGFLT_ALLOW, PostMessageW, RegisterWindowMessageW},
    },
};

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("WINRUST_SHORTCUTS") {
        return Some(p.into());
    }
    Some(crate::theme::explorer_dir().join("shortcuts.txt"))
}

static TABLE: [AtomicU32; ALL.len()] = [const { AtomicU32::new(u32::MAX) }; ALL.len()];
static READ_AT: AtomicU64 = AtomicU64::new(0);

fn store(t: &Table) {
    for (a, s) in TABLE.iter().zip(t) {
        a.store(s.pack(), Relaxed);
    }
    READ_AT.store(now_ms(), Relaxed);
}

pub fn reload() {
    match file().map(std::fs::read_to_string) {
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => {}
        r => store(&parse_table(&r.and_then(Result::ok).unwrap_or_default())),
    }
}

pub fn cached(a: Action) -> Shortcut {
    match TABLE[a as usize].load(Relaxed) {
        u32::MAX => a.default(),
        v => Shortcut::unpack(v),
    }
}

pub fn cached_table() -> Table {
    ALL.map(cached)
}

pub fn get(a: Action) -> Shortcut {
    if TABLE[0].load(Relaxed) == u32::MAX || now_ms().saturating_sub(READ_AT.load(Relaxed)) > 1000 {
        reload();
    }
    cached(a)
}

pub fn snapshot() -> Table {
    get(ALL[0]);
    ALL.map(cached)
}

pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = "SmoothExplorerShortcutsChanged\0".encode_utf16().collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}

pub fn allow_broadcast(hwnd: *mut core::ffi::c_void) {
    if !hwnd.is_null() {
        unsafe { ChangeWindowMessageFilterEx(hwnd, msg(), MSGFLT_ALLOW, std::ptr::null_mut()) };
    }
}

fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    crate::style::write_atomic_bytes(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn save_full(f: &std::path::Path, t: &Table) -> Result<(), String> {
    let text = format_table(t);
    if text.is_empty() {
        if let Err(e) = std::fs::remove_file(f) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("{}: {e}", f.display()));
            }
        }
    } else {
        write_atomic(f, &text)?;
    }
    Ok(())
}

struct SaveLock(*mut core::ffi::c_void);

impl Drop for SaveLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn lock_save() -> Result<SaveLock, String> {
    let name: Vec<u16> = "Local\\SmoothExplorer-ShortcutsSave\0".encode_utf16().collect();
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if h.is_null() {
        return Err("shortcuts save lock: CreateMutexW failed".into());
    }
    let rc = unsafe { WaitForSingleObject(h, 10_000) };
    if rc != WAIT_OBJECT_0 && rc != WAIT_ABANDONED {
        unsafe { CloseHandle(h) };
        return Err("shortcuts save lock: timed out".into());
    }
    Ok(SaveLock(h))
}

fn save(edit: impl FnOnce(&mut Table)) -> Result<(), String> {
    let f = file().ok_or("no explorer dir")?;
    let _lock = lock_save()?;
    let on_disk = match std::fs::read_to_string(&f) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", f.display())),
    };
    let mut t = parse_table(&on_disk);
    edit(&mut t);
    save_full(&f, &t)?;
    store(&t);
    unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
    Ok(())
}

pub fn set(a: Action, s: Shortcut) -> Result<(), String> {
    save(|t| t[a as usize] = s)
}

pub fn reset_tool(tool: Tool) -> Result<(), String> {
    save(|t| ALL.into_iter().filter(|a| a.tool() == tool).for_each(|a| t[a as usize] = a.default()))
}

pub fn reset_all() -> Result<(), String> {
    save(|t| *t = defaults())
}

pub fn current_mods() -> u32 {
    let down = |vk: u16| unsafe { GetKeyState(vk as i32) } < 0;
    (if down(VK_MENU) { MOD_ALT } else { 0 })
        | (if down(VK_CONTROL) { MOD_CONTROL } else { 0 })
        | (if down(VK_SHIFT) { MOD_SHIFT } else { 0 })
        | (if down(VK_LWIN) || down(VK_RWIN) { MOD_WIN } else { 0 })
}

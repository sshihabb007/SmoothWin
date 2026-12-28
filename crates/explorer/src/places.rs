use super::*;

thread_local! {
    static RESTORING_PLACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn place_file() -> PathBuf {
    smooth_explorer_common::explorer_dir().join("window.txt")
}

pub(super) fn parse_place(s: &str) -> Option<(bool, RECT)> {
    let mut it = s.split_whitespace();
    let max = match it.next()? {
        "max" => true,
        "normal" => false,
        _ => return None,
    };
    let n: Vec<i32> = it.map(str::parse).collect::<Result<_, _>>().ok()?;
    let [left, top, right, bottom] = n[..] else { return None };
    (right - left >= 200 && bottom - top >= 150).then_some((max, RECT { left, top, right, bottom }))
}

pub(super) fn save_place(h: HWND) {
    let mut wp: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    wp.length = size_of::<WINDOWPLACEMENT>() as u32;
    if unsafe { GetWindowPlacement(h, &mut wp) } == 0 {
        return;
    }
    let r = wp.rcNormalPosition;
    let f = place_file();
    let _ = fs::create_dir_all(f.parent().unwrap_or(&f));
    let _ = fs::write(f, format!("{} {} {} {} {}", if wp.showCmd == SW_SHOWMAXIMIZED as u32 { "max" } else { "normal" }, r.left, r.top, r.right, r.bottom));
}

pub(super) fn nav_file() -> PathBuf {
    place_file().with_file_name("nav.txt")
}

pub(super) fn load_nav_w() -> Option<i32> {
    fs::read_to_string(nav_file()).ok()?.trim().parse().ok()
}

pub(super) fn save_nav_w(w: i32) {
    let f = nav_file();
    let _ = fs::create_dir_all(f.parent().unwrap_or(&f));
    let _ = fs::write(f, w.to_string());
}

pub(super) fn parse_sort(s: &str) -> Option<(usize, bool)> {
    let (c, a) = s.trim().split_once(' ')?;
    let c: usize = c.parse().ok()?;
    (c <= 3).then_some((c, a == "1"))
}

pub(super) fn workspace_to_screen(r: RECT, monitor: RECT, work: RECT) -> smooth_explorer_common::place::Place {
    let dx = work.left.saturating_sub(monitor.left);
    let dy = work.top.saturating_sub(monitor.top);
    smooth_explorer_common::place::Place { x: r.left.saturating_add(dx), y: r.top.saturating_add(dy), w: r.right.saturating_sub(r.left), h: r.bottom.saturating_sub(r.top) }
}

pub(super) fn saved_place() -> Option<(bool, RECT, smooth_explorer_common::place::Place)> {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromRect};
    let (max, r) = parse_place(&fs::read_to_string(place_file()).ok()?)?;
    let mon = unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) };
    if mon.is_null() {
        return None;
    }
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let screen = if unsafe { GetMonitorInfoW(mon, &mut mi) } != 0 { workspace_to_screen(r, mi.rcMonitor, mi.rcWork) } else { workspace_to_screen(r, r, r) };
    Some((max, r, screen))
}

pub(super) fn restoring_place() -> bool {
    RESTORING_PLACE.get()
}

pub(super) fn with_restoring_place<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            RESTORING_PLACE.set(self.0);
        }
    }
    let _reset = Reset(RESTORING_PLACE.replace(true));
    f()
}

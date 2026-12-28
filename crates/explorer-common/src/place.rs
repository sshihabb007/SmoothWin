// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::mem::size_of;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint, MonitorFromWindow},
    UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsWindowVisible, IsZoomed, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos},
};

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Place {
    pub fn rect(self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.w, self.h)
    }
}

fn work_area() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut p) == 0 {
            return None;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return None;
        }
        let r = mi.rcWork;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }
}

pub fn centered(w: i32, h: i32) -> Place {
    let Some((left, top, aw, ah)) = work_area() else {
        return Place { x: 0, y: 0, w, h };
    };
    let m = (aw.min(ah) / 24).max(24);
    let max_w = (aw - 2 * m).max(aw / 2);
    let max_h = (ah - 2 * m).max(ah / 2);
    let w = w.clamp(1, max_w);
    let h = h.clamp(1, max_h);
    Place { x: left + (aw - w) / 2, y: top + (ah - h) / 2, w, h }
}

pub fn keep_on_screen_pos(win: (i32, i32, i32, i32), work: (i32, i32, i32, i32), always_center: bool) -> Option<(i32, i32)> {
    let (wl, wt, wr, wb) = win;
    let (ww, wh) = (wr - wl, wb - wt);
    let (al, at, ar, ab) = work;
    let (aw, ah) = (ar - al, ab - at);
    if ww <= 0 || wh <= 0 || aw <= 0 || ah <= 0 || ww > aw || wh > ah {
        return None;
    }
    let inside = wl >= al && wt >= at && wr <= ar && wb <= ab;
    if inside && !always_center {
        return None;
    }
    let x = (al + (aw - ww) / 2).clamp(al, ar - ww);
    let y = (at + (ah - wh) / 2).clamp(at, ab - wh);
    ((x, y) != (wl, wt)).then_some((x, y))
}

fn work_rect_of(mon: HMONITOR) -> Option<(i32, i32, i32, i32)> {
    if mon.is_null() {
        return None;
    }
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return None;
        }
        let r = mi.rcWork;
        Some((r.left, r.top, r.right, r.bottom))
    }
}

pub fn reposition_dialog(hwnd: HWND, always_center: bool) -> bool {
    unsafe {
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsZoomed(hwnd) != 0 {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return false;
        }
        let on_any = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        let mon = if !on_any.is_null() {
            on_any
        } else {
            let mut p = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut p) != 0 { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) } else { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
        };
        let Some(work) = work_rect_of(mon) else { return false };
        let Some((x, y)) = keep_on_screen_pos((r.left, r.top, r.right, r.bottom), work, always_center) else {
            return false;
        };
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, keep_on_screen_pos};

    #[test]
    fn keep_on_screen_centers_offscreen_and_clipped_dialogs() {
        assert_eq!(Place { x: 1, y: 2, w: 3, h: 4 }.rect(), (1, 2, 3, 4));
        let primary = (0, 0, 1920, 1038);
        let left_neg = (-1920, 0, 0, 1040);
        assert_eq!(keep_on_screen_pos((100, 100, 600, 500), primary, false), None);
        assert_eq!(keep_on_screen_pos((100, 100, 600, 500), primary, true), Some((710, 319)));
        assert_eq!(keep_on_screen_pos((1700, 100, 2200, 500), primary, false), Some((710, 319)));
        assert_eq!(keep_on_screen_pos((-2100, 200, -1600, 600), left_neg, false), Some((-1210, 320)));
        assert_eq!(keep_on_screen_pos((0, 0, 1920, 1080), primary, false), None);
    }
}

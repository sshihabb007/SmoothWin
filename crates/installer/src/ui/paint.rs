use super::desk::{clock, paint_desktop};
use super::draw::{ACCENT, BAD_SOFT, BORDER, BtnKind, CARD, CARD_HOT, DIM, HEAD, LIT, TEXT, Ui, argb, button, rgb};
use super::lang;
use super::layout::{DESK_H, WIN_H, WIN_W, context_link_box, lang_box, primary_box, secondary_box, setup_opts_box, tertiary_box, version_box};
use super::modals::paint_modal;
use super::{HitId, Page, UiState};
use crate::{engine, i18n};
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, EndPaint,
    FillRect, GetDC, GetDeviceCaps, GetMonitorInfoW, LOGPIXELSX, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
};
use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateFromHDC, GdipDeleteGraphics, GdipSetSmoothingMode, GpGraphics, SmoothingModeAntiAlias};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetSystemMetrics, SM_CYCAPTION, SM_CYFIXEDFRAME, SPI_GETWORKAREA, SystemParametersInfoW};

pub(crate) fn scale_for(hwnd: Option<HWND>) -> f32 {
    unsafe {
        let mut s = if let Some(h) = hwnd.filter(|h| !h.is_null()) {
            let dpi = GetDpiForWindow(h);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        } else {
            let dc = GetDC(null_mut());
            let d = GetDeviceCaps(dc, LOGPIXELSX as i32);
            ReleaseDC(null_mut(), dc);
            if d > 0 { d as f32 / 96.0 } else { 1.0 }
        };

        let mut wa: RECT = zeroed();
        let has_wa = if let Some(h) = hwnd.filter(|h| !h.is_null()) {
            let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
            if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
                wa = mi.rcWork;
                true
            } else {
                SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0
            }
        } else {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0
        };

        if has_wa {
            let frame = GetSystemMetrics(SM_CYCAPTION) + 2 * GetSystemMetrics(SM_CYFIXEDFRAME) + 12;
            let max_h = ((wa.bottom - wa.top - frame).max(200) as f32) / WIN_H;
            let max_w = ((wa.right - wa.left - 12).max(320) as f32) / WIN_W;
            s = s.min(max_h.min(max_w).max(0.5));
        }
        s.max(0.5)
    }
}

pub(crate) unsafe fn paint_scene(ui: &Ui, state: &UiState, logical_w: f32) {
    unsafe {
        paint_desktop(ui, state);
        paint_footer(ui, state);
        paint_modal(ui, state, logical_w);
    }
}

unsafe fn paint_footer(ui: &Ui, state: &UiState) {
    let hot = |id: HitId| state.hover == Some(id);
    let left = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

    unsafe {
        ui.shape([0.0, DESK_H, WIN_W, WIN_H + 1.0], 0.0, argb(HEAD, 255));
        ui.shape([0.0, DESK_H, WIN_W, DESK_H + 1.0], 0.0, argb(BORDER, 180));

        let ver = format!("Smooth v{}", engine::app_version());
        ui.text(&ver, version_box(), 12.5, 500, DIM, left);

        if state.page == Page::Working {
            let (a, b) = if state.step_total > 0 && !state.removing_all {
                let done = state.results.len() as f32;
                let frac = ((done + 0.45) / state.step_total as f32).clamp(0.08, 0.96);
                (0.0, frac)
            } else {
                let c = clock(1400);
                ((-0.3 + 1.3 * c).max(0.0), (1.3 * c).min(1.0))
            };
            ui.shape([0.0, DESK_H, WIN_W, DESK_H + 5.0], 0.0, argb(rgb(42, 54, 72), 255));
            ui.shape([WIN_W * a, DESK_H, WIN_W * b, DESK_H + 5.0], 0.0, argb(ACCENT, 255));
            return;
        }

        if state.page == Page::Choosing && !state.update_mode {
            let ob = setup_opts_box();
            let is_hot = hot(HitId::SetupOpts);
            ui.round(ob, 5.0, if is_hot { CARD_HOT } else { CARD }, if is_hot { ACCENT } else { BORDER });
            ui.icon("\u{E713}", [ob[0] + 6.0, ob[1], ob[0] + 24.0, ob[3]], 11.5, 400, if is_hot { ACCENT } else { LIT }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            ui.text(i18n::tr("Setup options…"), [ob[0] + 26.0, ob[1], ob[2] - 8.0, ob[3]], 12.0, 500, TEXT, left);

            if state.snapshot.is_installed() {
                let fg = if hot(HitId::ContextLink) { TEXT } else { BAD_SOFT };
                ui.text(i18n::tr("Remove Smooth"), context_link_box(), 13.0, 500, fg, left);
            } else {
                let fg = if hot(HitId::ContextLink) { TEXT } else { LIT };
                ui.text(i18n::tr("Try without installing"), context_link_box(), 13.0, 600, fg, left);
            }
        }

        let secondary = state.secondary_button();
        let tertiary = state.tertiary_button();
        let lb = lang_box(secondary.is_some(), tertiary.is_some());
        let open = lang::is_open();
        ui.round(lb, 6.0, if hot(HitId::LangBtn) || open { CARD_HOT } else { rgb(25, 31, 42) }, if open || hot(HitId::LangBtn) { ACCENT } else { BORDER });
        ui.text(i18n::current().native_name(), [lb[0] + 10.0, lb[1], lb[2] - 24.0, lb[3]], 12.5, 400, TEXT, left);
        ui.icon(if open { "\u{E70D}" } else { "\u{E70E}" }, [lb[2] - 22.0, lb[1], lb[2] - 8.0, lb[3]], 9.0, 400, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);

        if let Some((hit_id, label)) = tertiary {
            button(ui, tertiary_box(), label, BtnKind::Secondary, hot(hit_id));
        }
        if let Some((hit_id, label)) = secondary {
            button(ui, secondary_box(), label, BtnKind::Secondary, hot(hit_id));
        }
        let (label, kind) = state.primary_button();
        button(ui, primary_box(), &label, kind, hot(HitId::Primary));
    }
}

pub(crate) unsafe fn paint_hwnd(hwnd: HWND, state: &UiState) {
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        let (cw, ch) = (rc.right.max(1), rc.bottom.max(1));

        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, cw, ch);
        let old = SelectObject(mem, bmp);

        let bg = CreateSolidBrush(HEAD);
        FillRect(mem, &rc, bg);
        DeleteObject(bg);

        let s = scale_for(Some(hwnd));
        let mut g = null_mut::<GpGraphics>();
        GdipCreateFromHDC(mem, &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let ui = Ui { dc: mem, g, s };
        paint_scene(&ui, state, cw as f32 / s);

        GdipDeleteGraphics(g);
        BitBlt(hdc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }
}

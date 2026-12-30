use super::draw::{BORDER, LIT, PANEL, TEXT, icon_face, lerp, sans_face, wide};
use super::layout::{Box4, LANG_ITEM_H};
use crate::i18n::{self, Lang};
use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateFontW, CreateSolidBrush, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetDeviceCaps,
    InvalidateRect, LOGPIXELSX, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, IDC_ARROW, KillTimer, LWA_ALPHA, LoadCursorW, PostMessageW, RegisterClassW, SW_SHOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, WM_APP, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub(crate) const WM_LANG_DONE: u32 = WM_APP + 9;
const WM_MOUSELEAVE: u32 = 0x02A3;
const LANG_LIST_CLASS: &str = "SmoothSetupLangList";
const LANG_ANIM_MS: f32 = 160.0;

thread_local! {
    static LANG_OPEN: Cell<Option<HWND>> = const { Cell::new(None) };
    static LANG_PARENT: Cell<Option<HWND>> = const { Cell::new(None) };
    static LANG_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static LANG_ANIM: Cell<Option<(Instant, i32, i32)>> = const { Cell::new(None) };
}

pub(crate) fn is_open() -> bool {
    LANG_OPEN.get().is_some()
}

pub(crate) unsafe fn close_if_open() {
    if let Some(h) = LANG_OPEN.take() {
        unsafe { DestroyWindow(h) };
    }
}

unsafe fn lang_scale() -> f32 {
    unsafe {
        let dc = GetDC(null_mut());
        let s = GetDeviceCaps(dc, LOGPIXELSX as i32) as f32 / 96.0;
        ReleaseDC(null_mut(), dc);
        s.max(0.75)
    }
}

fn lang_item_at(y: i32, s: f32) -> Option<usize> {
    let pad = (4.0 * s) as i32;
    let h = (LANG_ITEM_H * s) as i32;
    let idx = (y - pad) / h.max(1);
    (y >= pad && (idx as usize) < Lang::ALL.len()).then_some(idx as usize)
}

unsafe fn paint_lang_list(h: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut rc: RECT = zeroed();
        GetClientRect(h, &mut rc);
        let s = lang_scale();

        let bg = CreateSolidBrush(PANEL);
        FillRect(dc, &rc, bg);
        DeleteObject(bg);

        let bw = (s.round() as i32).max(1);
        let border = CreateSolidBrush(BORDER);
        FillRect(dc, &RECT { right: rc.right, bottom: bw, ..rc }, border);
        FillRect(dc, &RECT { left: rc.left, top: rc.bottom - bw, right: rc.right, bottom: rc.bottom }, border);
        FillRect(dc, &RECT { left: rc.left, top: rc.top, right: bw, bottom: rc.bottom }, border);
        FillRect(dc, &RECT { left: rc.right - bw, top: rc.top, right: rc.right, bottom: rc.bottom }, border);
        DeleteObject(border);

        let pad = (4.0 * s) as i32;
        let ih = (LANG_ITEM_H * s) as i32;
        let hover = LANG_HOVER.get();
        let face = wide(sans_face());
        let font = CreateFontW(-(13.0 * s).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let if_w = wide(icon_face());
        let icon = CreateFontW(-(11.5 * s).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, if_w.as_ptr());

        for (i, lang) in Lang::ALL.iter().enumerate() {
            let r = RECT { left: (4.0 * s) as i32, top: pad + ih * i as i32, right: rc.right - (4.0 * s) as i32, bottom: pad + ih * (i as i32 + 1) };
            if i == hover {
                let hb = CreateSolidBrush(lerp(PANEL, TEXT, 0.10));
                FillRect(dc, &r, hb);
                DeleteObject(hb);
            }
            let cur = *lang == i18n::current();
            let old_f = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, if cur { LIT } else { TEXT });
            let mut tr = RECT { left: r.left + (8.0 * s) as i32, right: r.right - (22.0 * s) as i32, ..r };
            let name = wide(lang.native_name());
            DrawTextW(dc, name.as_ptr(), -1, &mut tr, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            if cur {
                let old_i = SelectObject(dc, icon);
                let mut ir = RECT { left: r.left, right: r.right - (7.0 * s) as i32, ..r };
                let tick = wide("\u{E73E}");
                DrawTextW(dc, tick.as_ptr(), -1, &mut ir, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
                SelectObject(dc, old_i);
            }
            SelectObject(dc, old_f);
        }

        DeleteObject(icon);
        DeleteObject(font);
        EndPaint(h, &ps);
    }
}

unsafe extern "system" fn lang_list_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                paint_lang_list(h);
                0
            }
            WM_MOUSEMOVE => {
                let s = lang_scale();
                let y = (lp >> 16) as i16 as i32;
                let idx = lang_item_at(y, s).unwrap_or(usize::MAX);
                if idx != LANG_HOVER.get() {
                    LANG_HOVER.set(idx);
                    InvalidateRect(h, null(), 0);
                }
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                0
            }
            WM_MOUSELEAVE => {
                LANG_HOVER.set(usize::MAX);
                InvalidateRect(h, null(), 0);
                0
            }
            WM_LBUTTONUP => {
                let s = lang_scale();
                let y = (lp >> 16) as i16 as i32;
                if let Some(idx) = lang_item_at(y, s) {
                    let chosen = Lang::ALL[idx];
                    i18n::set(chosen);
                    if let Some(parent) = LANG_PARENT.get() {
                        PostMessageW(parent, WM_LANG_DONE, chosen.index(), 0);
                    }
                }
                DestroyWindow(h);
                0
            }
            WM_KEYDOWN if wp as u16 == VK_ESCAPE => {
                DestroyWindow(h);
                0
            }
            WM_KILLFOCUS => {
                DestroyWindow(h);
                0
            }
            WM_TIMER => {
                if let Some((t0, x, y)) = LANG_ANIM.get() {
                    let t = (t0.elapsed().as_secs_f32() * 1000.0 / LANG_ANIM_MS).min(1.0);
                    let ease = 1.0 - (1.0 - t).powi(3);
                    SetLayeredWindowAttributes(h, 0, (255.0 * ease) as u8, LWA_ALPHA);
                    SetWindowPos(h, null_mut(), x, y + (8.0 * lang_scale() * (1.0 - ease)) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    if t >= 1.0 {
                        KillTimer(h, 1);
                        LANG_ANIM.set(None);
                    }
                }
                0
            }
            WM_DESTROY => {
                LANG_OPEN.set(None);
                LANG_ANIM.set(None);
                if let Some(parent) = LANG_PARENT.get() {
                    InvalidateRect(parent, null(), 0);
                }
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

pub(crate) unsafe fn open_lang_list(hwnd: HWND, anchor: Box4, win_scale: f32) {
    if LANG_OPEN.get().is_some() {
        return;
    }
    unsafe {
        let s = lang_scale();
        let hi = GetModuleHandleW(null());
        let cls = wide(LANG_LIST_CLASS);
        let wc = WNDCLASSW { lpfnWndProc: Some(lang_list_proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() };
        RegisterClassW(&wc);

        let w = ((anchor[2] - anchor[0]) * win_scale).round() as i32;
        let h = ((LANG_ITEM_H * Lang::ALL.len() as f32 + 8.0) * s).round() as i32;
        let mut pt = POINT { x: (anchor[0] * win_scale).round() as i32, y: (anchor[1] * win_scale).round() as i32 - 3 - h };
        ClientToScreen(hwnd, &mut pt);
        pt.y = pt.y.max(4);

        let list = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED, cls.as_ptr(), null(), WS_POPUP, pt.x, pt.y, w, h, null_mut(), null_mut(), hi, null());
        if list.is_null() {
            return;
        }
        LANG_HOVER.set(usize::MAX);
        LANG_PARENT.set(Some(hwnd));
        LANG_OPEN.set(Some(list));
        SetLayeredWindowAttributes(list, 0, 0, LWA_ALPHA);
        LANG_ANIM.set(Some((Instant::now(), pt.x, pt.y)));
        SetTimer(list, 1, 10, None);
        ShowWindow(list, SW_SHOW);
        SetForegroundWindow(list);
        InvalidateRect(hwnd, null(), 0);
    }
}

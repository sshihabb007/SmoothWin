// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::{BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsHungAppWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetForegroundWindow},
    },
};

pub const WM_FORCE: u32 = 0x0400 + 0x51;

fn should_attach(me: u32, ft: u32, fg_hung: bool) -> bool {
    ft != 0 && ft != me && !fg_hung
}

pub fn force(h: HWND) {
    if h.is_null() {
        return;
    }
    unsafe {
        if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h {
            SetFocus(h);
            return;
        }
        let me = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let ft = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
        let fg_hung = !fg.is_null() && IsHungAppWindow(fg) != 0;
        let attach = should_attach(me, ft, fg_hung) && AttachThreadInput(me, ft, 1) != 0;
        BringWindowToTop(h);
        SetForegroundWindow(h);
        if attach {
            AttachThreadInput(me, ft, 0);
        }
        if GetForegroundWindow() == h {
            SetFocus(h);
            return;
        }
        if GetWindowThreadProcessId(h, std::ptr::null_mut()) == me {
            let mut r: usize = 0;
            SendMessageTimeoutW(h, WM_FORCE, 0, 0, SMTO_ABORTIFHUNG, 60, &mut r);
        }
        SetFocus(h);
    }
}

#[cfg(test)]
mod tests {
    use super::should_attach;

    #[test]
    fn attach_policy_skips_same_zero_and_hung() {
        assert_eq!(super::WM_FORCE, 0x0451);
        assert!(should_attach(100, 200, false));
        assert!(!should_attach(100, 100, false));
        assert!(!should_attach(100, 0, false));
        assert!(!should_attach(100, 200, true));
    }
}

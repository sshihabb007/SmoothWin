// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Dwm::DwmSetWindowAttribute,
    UI::WindowsAndMessaging::{IsWindowVisible, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos},
};

const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

pub const fn dark_title_bar_attr(build: u32) -> Option<u32> {
    if build < 17763 {
        None
    } else if build < 19041 {
        Some(DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1)
    } else {
        Some(DWMWA_USE_IMMERSIVE_DARK_MODE)
    }
}

pub fn set_dark_title_bar(hwnd: HWND, dark: bool) {
    let Some(attr) = dark_title_bar_attr(crate::windows_build()) else {
        return;
    };
    let value: i32 = i32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, attr, (&raw const value).cast(), size_of::<i32>() as u32);
        if IsWindowVisible(hwnd) != 0 {
            let _ = SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
}

#[cfg(test)]
#[test]
fn dark_title_bar_attr_matches_builds() {
    assert_eq!(dark_title_bar_attr(17134), None);
    assert_eq!(dark_title_bar_attr(17763), Some(19));
    assert_eq!(dark_title_bar_attr(22621), Some(20));
}

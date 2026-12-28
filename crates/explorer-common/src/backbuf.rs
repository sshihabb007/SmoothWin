// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, HBITMAP, HDC, SRCCOPY, SelectObject};

pub struct BackBuffer(Cell<(HDC, HBITMAP, i32, i32)>);

impl Default for BackBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl BackBuffer {
    pub const fn new() -> Self {
        Self(Cell::new((null_mut(), null_mut(), 0, 0)))
    }

    /// # Safety
    /// `wdc` must be a valid DC of the window painted.
    pub unsafe fn get(&self, wdc: HDC, w: i32, h: i32) -> HDC {
        let (mut dc, old, ow, oh) = self.0.get();
        if !old.is_null() && w <= ow && h <= oh {
            return dc;
        }
        let (w, h) = (w.max(ow).max(1), h.max(oh).max(1));
        unsafe {
            if dc.is_null() {
                dc = CreateCompatibleDC(wdc);
            }
            let bmp = if dc.is_null() { null_mut() } else { CreateCompatibleBitmap(wdc, w, h) };
            if bmp.is_null() {
                self.0.set((dc, old, ow, oh));
                return null_mut();
            }
            SelectObject(dc, bmp);
            if !old.is_null() {
                DeleteObject(old);
            }
            self.0.set((dc, bmp, w, h));
        }
        dc
    }

    /// # Safety
    /// `wdc` must be a valid DC of the window painted.
    pub unsafe fn show(&self, wdc: HDC, r: &RECT) {
        unsafe { BitBlt(wdc, 0, 0, r.right, r.bottom, self.0.get().0, 0, 0, SRCCOPY) };
    }
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        let (dc, bmp, ..) = self.0.get();
        unsafe {
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC, SetPixel};

    #[test]
    fn is_kept_and_only_grows() {
        unsafe {
            let screen = GetDC(null_mut());
            let b = BackBuffer::new();
            let dc = b.get(screen, 40, 20);
            assert!(!dc.is_null());
            let first = b.0.get().1;
            assert_eq!((b.get(screen, 30, 10), b.0.get().1), (dc, first));
            assert_eq!(b.get(screen, 30, 50), dc);
            assert_eq!((b.0.get().2, b.0.get().3), (40, 50));
            SetPixel(dc, 39, 49, 0x0000_00FF);
            assert_eq!(GetPixel(dc, 39, 49), 0x0000_00FF);
            ReleaseDC(null_mut(), screen);
        }
    }
}

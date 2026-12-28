// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::sync::LazyLock;
use windows_sys::Win32::{
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};

const WIN10_1809_BUILD: u32 = 17763;
const WIN10_1903_BUILD: u32 = 18362;

pub fn high_contrast() -> bool {
    let mut c = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, (&raw mut c).cast(), 0) != 0 && c.dwFlags & HCF_HIGHCONTRASTON != 0 }
}

pub fn uxtheme_mode(build: u32, light: bool, high_contrast: bool) -> Option<i32> {
    if build >= WIN10_1903_BUILD {
        Some(if high_contrast {
            0
        } else if light {
            3
        } else {
            2
        })
    } else if build >= WIN10_1809_BUILD {
        Some(if high_contrast || light { 0 } else { 1 })
    } else {
        None
    }
}

pub fn set_menu_theme(light: bool) {
    let Some(mode) = uxtheme_mode(crate::windows_build(), light, high_contrast()) else { return };
    type SetMode = extern "system" fn(i32) -> i32;
    type Flush = extern "system" fn();
    static UXTHEME: LazyLock<Option<(SetMode, Option<Flush>)>> = LazyLock::new(|| unsafe {
        let m = LoadLibraryW(windows_sys::w!("uxtheme.dll"));
        if m.is_null() {
            return None;
        }
        let get = |n: usize| GetProcAddress(m, n as *const u8);
        let set = std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(get(135)?);
        let flush = get(136).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Flush>(f));
        Some((set, flush))
    });
    if let Some((set, flush)) = *UXTHEME {
        set(mode);
        if let Some(flush) = flush {
            flush();
        }
    }
}

pub const MENU_ROW_H: i32 = 38;
pub const MENU_SEP_H: i32 = 9;
pub const MENU_OUTER_MARGIN: i32 = 6;
pub const MENU_INNER_PAD: i32 = 14;
pub const MENU_ICON_SLOT: i32 = 26;
pub const MENU_RIGHT_SLOT: i32 = 24;
pub const MENU_SEP_INSET: i32 = 12;
pub const MENU_GLYPH_PX: i32 = 15;
pub const MENU_ICON_PX: i32 = 16;
pub const MENU_CORNER_D: i32 = 16;
pub const MENU_HOVER_R: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuMetrics {
    pub row_height: i32,
    pub sep_height: i32,
    pub outer_margin: i32,
    pub inner_pad: i32,
    pub content_margin: i32,
    pub icon_slot: i32,
    pub text_offset: i32,
    pub right_slot: i32,
    pub sep_inset: i32,
    pub glyph_px: i32,
    pub icon_px: i32,
    pub corner_diameter: i32,
    pub hover_radius: i32,
}

fn scale_dip(v: i32, dpi: u32) -> i32 {
    (v as f32 * dpi.max(96) as f32 / 96.0).round() as i32
}

pub fn menu_metrics_for(dpi: u32, square: bool) -> MenuMetrics {
    let sc = |v: i32| scale_dip(v, dpi);
    let outer_margin = sc(MENU_OUTER_MARGIN);
    let inner_pad = sc(MENU_INNER_PAD);
    let content_margin = outer_margin + inner_pad;
    let icon_slot = sc(MENU_ICON_SLOT);
    MenuMetrics {
        row_height: sc(MENU_ROW_H),
        sep_height: sc(MENU_SEP_H),
        outer_margin,
        inner_pad,
        content_margin,
        icon_slot,
        text_offset: content_margin + icon_slot,
        right_slot: sc(MENU_RIGHT_SLOT),
        sep_inset: sc(MENU_SEP_INSET),
        glyph_px: sc(MENU_GLYPH_PX),
        icon_px: sc(MENU_ICON_PX),
        corner_diameter: if square { 0 } else { sc(MENU_CORNER_D) },
        hover_radius: if square { 0 } else { sc(MENU_HOVER_R) },
    }
}

pub fn menu_metrics(dpi: u32) -> MenuMetrics {
    menu_metrics_for(dpi, super::style().square())
}

pub fn menus() {
    set_menu_theme(super::style().light());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_metrics_and_uxtheme_modes() {
        let m144 = menu_metrics_for(144, false);
        assert_eq!((m144.row_height, m144.content_margin, m144.icon_slot, m144.text_offset), (57, 30, 39, 69));
        assert_eq!(menu_metrics_for(192, true).corner_diameter, 0);
        assert_eq!(uxtheme_mode(17762, false, false), None);
        assert_eq!(uxtheme_mode(17763, true, false), Some(0));
        assert_eq!(uxtheme_mode(17763, false, false), Some(1));
        assert_eq!(uxtheme_mode(22000, true, false), Some(3));
        assert_eq!(uxtheme_mode(22000, false, false), Some(2));
    }
}

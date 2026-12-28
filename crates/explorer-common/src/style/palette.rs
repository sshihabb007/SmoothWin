// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::{ALL, Style, own, style};
use crate::theme::{ExplorerTheme, parse_hex_color, snapshot};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pal {
    pub bg: u32,
    pub line: u32,
    pub hover: u32,
    pub active: u32,
    pub accent: u32,
    pub text: u32,
    pub dim: u32,
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub const PALS: [Pal; 14] = [
    Pal { bg: rgb(22, 22, 24), line: rgb(46, 46, 50), hover: rgb(36, 36, 40), active: rgb(44, 44, 49), accent: rgb(10, 132, 255), text: rgb(245, 245, 247), dim: rgb(142, 142, 147) },
    Pal { bg: rgb(8, 11, 9), line: rgb(30, 48, 35), hover: rgb(16, 28, 20), active: rgb(22, 38, 27), accent: rgb(74, 222, 128), text: rgb(204, 232, 212), dim: rgb(98, 132, 108) },
    Pal { bg: rgb(17, 18, 25), line: rgb(40, 42, 56), hover: rgb(29, 31, 42), active: rgb(37, 40, 54), accent: rgb(124, 134, 255), text: rgb(240, 241, 246), dim: rgb(138, 142, 160) },
    Pal { bg: rgb(16, 17, 20), line: rgb(38, 40, 46), hover: rgb(27, 29, 34), active: rgb(35, 37, 43), accent: rgb(245, 182, 82), text: rgb(224, 226, 231), dim: rgb(120, 125, 138) },
    Pal { bg: rgb(247, 245, 240), line: rgb(226, 220, 207), hover: rgb(238, 233, 222), active: rgb(232, 225, 210), accent: rgb(176, 134, 52), text: rgb(28, 26, 22), dim: rgb(124, 117, 104) },
    Pal { bg: rgb(26, 7, 13), line: rgb(72, 22, 36), hover: rgb(46, 13, 24), active: rgb(60, 17, 31), accent: rgb(232, 52, 84), text: rgb(252, 238, 241), dim: rgb(178, 126, 139) },
    Pal { bg: rgb(192, 192, 192), line: rgb(128, 128, 128), hover: rgb(212, 208, 200), active: rgb(160, 160, 160), accent: rgb(0, 0, 128), text: rgb(0, 0, 0), dim: rgb(64, 64, 64) },
    Pal { bg: rgb(38, 62, 92), line: rgb(92, 122, 158), hover: rgb(58, 90, 128), active: rgb(78, 115, 158), accent: rgb(112, 200, 255), text: rgb(255, 255, 255), dim: rgb(184, 201, 222) },
    Pal { bg: rgb(18, 20, 26), line: rgb(46, 51, 63), hover: rgb(33, 37, 47), active: rgb(45, 51, 65), accent: rgb(88, 156, 255), text: rgb(243, 245, 249), dim: rgb(150, 158, 174) },
    Pal { bg: rgb(243, 243, 243), line: rgb(229, 229, 229), hover: rgb(234, 234, 234), active: rgb(214, 214, 214), accent: rgb(0, 103, 192), text: rgb(26, 26, 26), dim: rgb(97, 97, 97) },
    Pal { bg: rgb(32, 32, 32), line: rgb(59, 59, 59), hover: rgb(42, 42, 42), active: rgb(51, 51, 51), accent: rgb(96, 205, 255), text: rgb(255, 255, 255), dim: rgb(157, 157, 157) },
    Pal { bg: rgb(30, 30, 32), line: rgb(62, 62, 66), hover: rgb(50, 50, 54), active: rgb(64, 64, 68), accent: rgb(10, 132, 255), text: rgb(242, 242, 247), dim: rgb(152, 152, 158) },
    Pal { bg: rgb(253, 240, 245), line: rgb(243, 205, 220), hover: rgb(249, 226, 236), active: rgb(244, 212, 226), accent: rgb(214, 51, 121), text: rgb(58, 24, 40), dim: rgb(142, 92, 112) },
    Pal { bg: rgb(6, 30, 34), line: rgb(24, 74, 80), hover: rgb(12, 48, 54), active: rgb(18, 62, 69), accent: rgb(45, 212, 191), text: rgb(226, 250, 247), dim: rgb(128, 176, 178) },
];

pub const MAC_LIGHT: Pal =
    Pal { bg: rgb(236, 238, 242), line: rgb(204, 206, 212), hover: rgb(224, 226, 231), active: rgb(212, 215, 221), accent: rgb(0, 122, 255), text: rgb(28, 28, 30), dim: rgb(98, 100, 108) };

pub const GOOD: u32 = rgb(48, 209, 88);
pub const WARN: u32 = rgb(255, 214, 10);
pub const BAD: u32 = rgb(255, 69, 58);

fn theme_colors(t: &ExplorerTheme) -> (Pal, u32) {
    let def = ExplorerTheme::default();
    let c = |s: &str, fb: &str| parse_hex_color(s).or_else(|| parse_hex_color(fb)).unwrap_or(0);
    let bg = c(&t.bg, &def.bg);
    let text = c(&t.text, &def.text);
    let surface = c(&t.surface, &def.surface);
    let border = c(&t.border, &def.border);
    let accent = c(&t.accent, &def.accent);
    let dim = c(&t.dim, &def.dim);
    let pal = Pal { bg, line: border, hover: mix(bg, text, 0.07), active: mix(bg, text, 0.12), accent, text, dim };
    (pal, surface)
}

pub fn pal() -> &'static Pal {
    if let Some(s) = own::active() {
        return &PALS[ALL.iter().position(|&v| v == s).unwrap_or(0)];
    }
    let (p, _) = theme_colors(&snapshot().theme);
    static CACHE: Mutex<Vec<&'static Pal>> = Mutex::new(Vec::new());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = cache.iter().find(|&&e| *e == p) {
        return existing;
    }
    let leaked: &'static Pal = Box::leak(Box::new(p));
    cache.push(leaked);
    leaked
}

pub fn custom_colors() -> Option<[u32; 8]> {
    if own::active().is_some() {
        return None;
    }
    let (p, _) = theme_colors(&snapshot().theme);
    Some([p.bg, p.line, u32::MAX, u32::MAX, p.accent, p.text, p.dim, u32::MAX])
}

pub fn icon_ink() -> u32 {
    pal().text
}

pub fn card() -> u32 {
    if own::active().is_none() {
        return theme_colors(&snapshot().theme).1;
    }
    if style().light() { rgb(255, 255, 255) } else { mix(pal().bg, pal().text, 0.06) }
}

pub fn on_accent() -> u32 {
    if style().light() || matches!(style(), Style::Ruby | Style::Mac) || dark(pal().accent) { rgb(255, 255, 255) } else { pal().bg }
}

fn dark(accent: u32) -> bool {
    let [r, g, b, _] = accent.to_le_bytes().map(u32::from);
    r * 299 + g * 587 + b * 114 < 90_000
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t.clamp(0.0, 1.0)).round() as u32
    };
    ch(0) | ch(8) << 8 | ch(16) << 16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_colors_derive_hover_and_active_and_mix() {
        let (p, surface) = theme_colors(&ExplorerTheme::default());
        assert_eq!(p.bg, rgb(0x1c, 0x1c, 0x1e));
        assert_eq!(surface, rgb(0x25, 0x25, 0x28));
        assert_eq!(p.accent, rgb(0x4c, 0xc2, 0xff));
        assert_eq!(mix(rgb(0, 0, 0), rgb(200, 100, 50), 0.5), rgb(100, 50, 25));
        assert!(dark(rgb(0, 0, 160)));
        assert!(!dark(rgb(0, 200, 0)));
    }
}

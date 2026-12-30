use super::layout::Box4;
use crate::features::FeatureId;
use std::mem::zeroed;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, HDC, HFONT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateLineBrushFromRect, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeletePath, GdipDeletePen,
    GdipDrawArc, GdipDrawLines, GdipFillEllipse, GdipFillPath, GdipFillPolygon, GdipFillRectangle, GpBrush, GpGraphics, GpLineGradient, GpPath, GpPen, GpSolidFill, LinearGradientModeForwardDiagonal,
    PointF, RectF, UnitPixel, WrapModeTileFlipXY,
};

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub(crate) const fn argb(c: u32, a: u8) -> u32 {
    (a as u32) << 24 | (c & 255) << 16 | (c >> 8 & 255) << 8 | (c >> 16 & 255)
}

pub(crate) fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |sh: u32| (((a >> sh & 255) as f32) * (1.0 - t) + ((b >> sh & 255) as f32) * t).round() as u32;
    mix(0) | mix(8) << 8 | mix(16) << 16
}

pub(crate) const HEAD: u32 = rgb(18, 22, 31);
pub(crate) const WALL_TOP: u32 = rgb(18, 32, 51);
pub(crate) const WALL_BOT: u32 = rgb(31, 78, 120);
pub(crate) const PANEL: u32 = rgb(24, 29, 39);
pub(crate) const CARD: u32 = rgb(33, 40, 54);
pub(crate) const CARD_HOT: u32 = rgb(41, 50, 67);
pub(crate) const BORDER: u32 = rgb(49, 59, 79);

pub(crate) const ACCENT: u32 = rgb(76, 194, 255);
pub(crate) const ON_ACCENT: u32 = rgb(11, 18, 32);
pub(crate) const LIT: u32 = rgb(109, 208, 255);

pub(crate) const CARD_ON_BODY: u32 = rgb(28, 31, 36);
pub(crate) const CARD_OFF_BODY: u32 = rgb(233, 236, 239);
pub(crate) const CARD_OFF_CAP: u32 = rgb(213, 220, 228);

pub(crate) const TEXT: u32 = rgb(244, 247, 251);
pub(crate) const SOFT: u32 = rgb(214, 228, 245);
pub(crate) const DIM: u32 = rgb(154, 167, 184);
pub(crate) const INK: u32 = rgb(43, 51, 61);
pub(crate) const GREY: u32 = rgb(146, 156, 168);

pub(crate) const GOOD: u32 = rgb(48, 209, 88);
pub(crate) const BAD: u32 = rgb(255, 69, 58);
pub(crate) const BAD_LIGHT: u32 = rgb(185, 28, 28);
pub(crate) const BAD_SOFT: u32 = rgb(255, 146, 138);
pub(crate) const WARN: u32 = rgb(255, 159, 10);

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn has_font_file(name: &str) -> bool {
    std::env::var_os("WINDIR").is_some_and(|w| PathBuf::from(w).join("Fonts").join(name).is_file())
}

pub(crate) fn sans_face() -> &'static str {
    static FACE: OnceLock<&'static str> = OnceLock::new();
    FACE.get_or_init(|| if has_font_file("SegUIVar.ttf") { "Segoe UI Variable Text" } else { "Segoe UI" })
}

pub(crate) fn icon_face() -> &'static str {
    static FACE: OnceLock<&'static str> = OnceLock::new();
    FACE.get_or_init(|| if has_font_file("SegoeIcons.ttf") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" })
}

pub(crate) fn tile_color(id: FeatureId) -> u32 {
    match id {
        FeatureId::Taskbar => ACCENT,
        FeatureId::StartSearch => rgb(76, 194, 255),
        FeatureId::Explorer => rgb(255, 179, 64),
        FeatureId::Switcher => rgb(56, 189, 248),
        FeatureId::Clipboard => rgb(45, 212, 191),
        FeatureId::VolumeQuick => rgb(251, 113, 133),
        FeatureId::HomePanel => rgb(167, 139, 250),
        FeatureId::Islands => rgb(48, 209, 88),
        FeatureId::TaskManager => rgb(52, 211, 153),
        FeatureId::PhotoView => rgb(244, 114, 182),
        FeatureId::DiskTools => rgb(251, 146, 60),
        FeatureId::WinTools => rgb(129, 140, 248),
    }
}

pub(crate) struct Ui {
    pub(crate) dc: HDC,
    pub(crate) g: *mut GpGraphics,
    pub(crate) s: f32,
}

impl Ui {
    pub(crate) fn px(&self, v: f32) -> i32 {
        (v * self.s).round() as i32
    }

    pub(crate) unsafe fn shape(&self, b: Box4, rad: f32, color: u32) {
        let s = self.s;
        let (x, y, w, h) = (b[0] * s, b[1] * s, (b[2] - b[0]) * s, (b[3] - b[1]) * s);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let mut br = null_mut::<GpSolidFill>();
            GdipCreateSolidFill(color, &mut br);
            if rad <= 0.01 {
                GdipFillRectangle(self.g, br as *mut GpBrush, x, y, w, h);
            } else {
                let d = (rad * 2.0 * s).min(h).min(w).max(0.01);
                let mut path = null_mut::<GpPath>();
                GdipCreatePath(FillModeAlternate, &mut path);
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
                GdipFillPath(self.g, br as *mut GpBrush, path);
                GdipDeletePath(path);
            }
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }

    pub(crate) unsafe fn round(&self, b: Box4, rad: f32, fill: u32, line: u32) {
        unsafe {
            if line != fill {
                self.shape(b, rad, argb(line, 255));
                let inset = 1.0 / self.s;
                self.shape([b[0] + inset, b[1] + inset, b[2] - inset, b[3] - inset], (rad - inset).max(0.0), argb(fill, 255));
            } else {
                self.shape(b, rad, argb(fill, 255));
            }
        }
    }

    pub(crate) unsafe fn round_alpha(&self, b: Box4, rad: f32, fill: u32, fill_a: u8, line: u32, line_a: u8) {
        unsafe {
            self.shape(b, rad, argb(line, line_a));
            let inset = 1.0 / self.s;
            self.shape([b[0] + inset, b[1] + inset, b[2] - inset, b[3] - inset], (rad - inset).max(0.0), argb(fill, fill_a));
        }
    }

    pub(crate) unsafe fn gradient(&self, b: Box4, from: u32, to: u32) {
        let r = RectF { X: b[0] * self.s, Y: b[1] * self.s, Width: (b[2] - b[0]) * self.s, Height: (b[3] - b[1]) * self.s };
        unsafe {
            let mut br = null_mut::<GpLineGradient>();
            GdipCreateLineBrushFromRect(&r, argb(from, 255), argb(to, 255), LinearGradientModeForwardDiagonal, WrapModeTileFlipXY, &mut br);
            GdipFillRectangle(self.g, br as *mut GpBrush, r.X, r.Y, r.Width, r.Height);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }

    pub(crate) unsafe fn ellipse(&self, b: Box4, color: u32) {
        let s = self.s;
        let (x, y, w, h) = (b[0] * s, b[1] * s, (b[2] - b[0]) * s, (b[3] - b[1]) * s);
        unsafe {
            let mut br = null_mut::<GpSolidFill>();
            GdipCreateSolidFill(color, &mut br);
            GdipFillEllipse(self.g, br as *mut GpBrush, x, y, w, h);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }

    pub(crate) unsafe fn arc(&self, b: Box4, start_deg: f32, sweep_deg: f32, width: f32, color: u32) {
        let s = self.s;
        let (x, y, w, h) = (b[0] * s, b[1] * s, (b[2] - b[0]) * s, (b[3] - b[1]) * s);
        unsafe {
            let mut pen = null_mut::<GpPen>();
            GdipCreatePen1(color, width * s, UnitPixel, &mut pen);
            GdipDrawArc(self.g, pen, x, y, w, h, start_deg, sweep_deg);
            GdipDeletePen(pen);
        }
    }

    pub(crate) unsafe fn polygon(&self, pts: &[(f32, f32)], color: u32) {
        let p = self.points(pts);
        unsafe {
            let mut br = null_mut::<GpSolidFill>();
            GdipCreateSolidFill(color, &mut br);
            GdipFillPolygon(self.g, br as *mut GpBrush, p.as_ptr(), p.len() as i32, FillModeAlternate);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }

    pub(crate) unsafe fn polyline(&self, pts: &[(f32, f32)], width: f32, color: u32) {
        let p = self.points(pts);
        unsafe {
            let mut pen = null_mut::<GpPen>();
            GdipCreatePen1(color, width * self.s, UnitPixel, &mut pen);
            GdipDrawLines(self.g, pen, p.as_ptr(), p.len() as i32);
            GdipDeletePen(pen);
        }
    }

    fn points(&self, pts: &[(f32, f32)]) -> Vec<PointF> {
        pts.iter().map(|&(x, y)| PointF { X: x * self.s, Y: y * self.s }).collect()
    }

    pub(crate) unsafe fn font(&self, size: f32, weight: i32, face: &str) -> HFONT {
        let wface = wide(face);
        unsafe { CreateFontW(-self.px(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wface.as_ptr()) }
    }

    unsafe fn draw_text(&self, face: &str, s: &str, b: Box4, size: f32, weight: i32, color_flags: (u32, u32)) {
        let ws = wide(s);
        unsafe {
            let f = self.font(size, weight, face);
            let old = SelectObject(self.dc, f);
            SetTextColor(self.dc, color_flags.0);
            SetBkMode(self.dc, TRANSPARENT as i32);
            let mut r = RECT { left: self.px(b[0]), top: self.px(b[1]), right: self.px(b[2]), bottom: self.px(b[3]) };
            DrawTextW(self.dc, ws.as_ptr(), -1, &mut r, color_flags.1 | DT_NOPREFIX);
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }

    pub(crate) unsafe fn text(&self, s: &str, b: Box4, size: f32, weight: i32, color: u32, flags: u32) {
        unsafe { self.draw_text(sans_face(), s, b, size, weight, (color, flags)) };
    }

    pub(crate) unsafe fn icon(&self, glyph: &str, b: Box4, size: f32, weight: i32, color: u32, flags: u32) {
        unsafe { self.draw_text(icon_face(), glyph, b, size, weight, (color, flags)) };
    }

    pub(crate) unsafe fn width(&self, s: &str, size: f32, weight: i32) -> f32 {
        let ws = wide(s);
        unsafe {
            let f = self.font(size, weight, sans_face());
            let old = SelectObject(self.dc, f);
            let mut r: RECT = zeroed();
            DrawTextW(self.dc, ws.as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.dc, old);
            DeleteObject(f);
            r.right as f32 / self.s
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BtnKind {
    Primary,
    Secondary,
    Danger,
    Disabled,
}

pub(crate) unsafe fn button(ui: &Ui, b: Box4, label: &str, kind: BtnKind, hot: bool) {
    let (fill, line, fg, wt) = match kind {
        BtnKind::Primary => (ACCENT, ACCENT, ON_ACCENT, 700),
        BtnKind::Secondary => (rgb(34, 42, 56), rgb(82, 98, 122), TEXT, 600),
        BtnKind::Danger => (BAD, BAD, rgb(255, 255, 255), 700),
        BtnKind::Disabled => (rgb(42, 48, 59), rgb(55, 63, 77), DIM, 600),
    };
    let (fill, line) = if hot && kind != BtnKind::Disabled { (lerp(fill, rgb(255, 255, 255), 0.12), lerp(line, rgb(255, 255, 255), 0.22)) } else { (fill, line) };
    unsafe {
        ui.round(b, 6.0, fill, line);
        ui.text(label, [b[0] + 8.0, b[1], b[2] - 8.0, b[3]], 13.5, wt, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
}

pub(crate) unsafe fn switch(ui: &Ui, b: Box4, on: bool, dim: bool) {
    let track = if on { ACCENT } else { rgb(66, 76, 94) };
    let track = if dim { lerp(track, PANEL, 0.5) } else { track };
    let h = b[3] - b[1];
    let knob = h - 4.0;
    let x = if on { b[2] - 2.0 - knob } else { b[0] + 2.0 };
    let knob_fg = if on { ON_ACCENT } else { rgb(244, 247, 251) };
    unsafe {
        ui.round(b, h / 2.0, track, track);
        ui.round([x, b[1] + 2.0, x + knob, b[3] - 2.0], knob / 2.0, knob_fg, knob_fg);
    }
}

pub(crate) unsafe fn checkbox(ui: &Ui, b: Box4, checked: bool, hot: bool) {
    unsafe {
        if checked {
            let fill = if hot { lerp(ACCENT, rgb(255, 255, 255), 0.14) } else { ACCENT };
            ui.round(b, 4.0, fill, fill);
            ui.icon("\u{E73E}", b, 11.0, 700, ON_ACCENT, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        } else {
            let line = if hot { ACCENT } else { rgb(96, 110, 132) };
            ui.round(b, 4.0, rgb(24, 30, 41), line);
        }
    }
}

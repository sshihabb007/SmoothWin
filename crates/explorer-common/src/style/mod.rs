// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

mod backdrop;
mod classic;
mod dwm;
mod fonts;
mod menus;
mod own;
mod palette;
mod storage;

pub use backdrop::{backdrop, set_glass};
pub use classic::finish;
pub use dwm::{dark_title_bar_attr, set_dark_title_bar};
pub use fonts::{icon_face, sans_face, ui_face, ui_face_for};
pub use menus::{
    MENU_CORNER_D, MENU_GLYPH_PX, MENU_HOVER_R, MENU_ICON_PX, MENU_ICON_SLOT, MENU_INNER_PAD, MENU_OUTER_MARGIN, MENU_RIGHT_SLOT, MENU_ROW_H, MENU_SEP_H, MENU_SEP_INSET, MenuMetrics, high_contrast,
    menu_metrics, menu_metrics_for, menus, set_menu_theme, uxtheme_mode,
};
pub use own::{OwnStyle, set_own_style};
pub use palette::{BAD, GOOD, MAC_LIGHT, PALS, Pal, WARN, card, custom_colors, icon_ink, mix, on_accent, pal, rgb};
pub use storage::{read_or_missing, write_atomic_bytes};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Normal,
    Terminal,
    Dock,
    Tiling,
    Road,
    Ruby,
    Win98,
    Win7,
    Win7Dark,
    Win11Light,
    Win11Dark,
    Mac,
    Sakura,
    Lagoon,
}

pub const ALL: [Style; 14] = [
    Style::Normal,
    Style::Terminal,
    Style::Dock,
    Style::Tiling,
    Style::Road,
    Style::Ruby,
    Style::Win98,
    Style::Win7,
    Style::Win7Dark,
    Style::Win11Light,
    Style::Win11Dark,
    Style::Mac,
    Style::Sakura,
    Style::Lagoon,
];

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Normal => "normal",
            Style::Terminal => "terminal",
            Style::Dock => "dock",
            Style::Tiling => "tiling",
            Style::Road => "road",
            Style::Ruby => "ruby",
            Style::Sakura => "sakura",
            Style::Lagoon => "lagoon",
            Style::Win98 => "win98",
            Style::Win7 => "win7",
            Style::Win7Dark => "win7-dark",
            Style::Win11Light => "win11-light",
            Style::Win11Dark => "win11-dark",
            Style::Mac => "oxid",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Style::Normal => crate::t!("Обычный", "Normal", ar: "عادي", ja: "通常", pt: "Normal", zh: "正常", es: "Normal", tw: "標準", ko: "기본", uk: "Звичайний", de: "Normal", pl: "Zwykły"),
            Style::Terminal => {
                crate::t!("Терминал", "Terminal", ar: "الوحدة الطرفية", ja: "ターミナル", pt: "Terminal", zh: "终端", es: "Terminal", tw: "終端機", ko: "터미널", uk: "Термінал", de: "Terminal", pl: "Terminal")
            }
            Style::Dock => {
                crate::t!("Плавающий док", "Floating dock", ar: "رصيف عائم", ja: "フローティング ドック", pt: "Dock flutuante", zh: "悬浮停靠", es: "Dock flotante", de: "Schwebendes Dock", fr: "Dock flottant", tr: "Yüzen dock", tw: "浮動 Dock", ko: "플로팅 도크", uk: "Плавучий док", pl: "Pływający dok")
            }
            Style::Tiling => {
                crate::t!("Тайлинг", "Tiling", ar: "التجانب", ja: "タイル表示", pt: "Lado a lado", zh: "平铺", es: "Mosaico", de: "Kacheln", fr: "Mosaïque", tr: "Döşeme", tw: "並排", ko: "창 타일링", uk: "Тайлінг", pl: "Kafelkowy")
            }
            Style::Road => {
                crate::t!("Белая дорога", "White road", ar: "الطريق الأبيض", ja: "白い道", pt: "Estrada branca", zh: "白色道路", es: "Camino blanco", de: "Weiße Straße", fr: "Route blanche", tr: "Beyaz yol", tw: "白色道路", ko: "화이트 로드", uk: "Біла дорога", pl: "Biała droga")
            }
            Style::Ruby => {
                crate::t!("Рубин", "Ruby", ar: "ياقوتي", ja: "ルビー", pt: "Rubi", zh: "红宝石", es: "Rubí", de: "Rubin", fr: "Rubis", tr: "Yakut", tw: "紅寶石", ko: "루비", uk: "Рубін", pl: "Rubin")
            }
            Style::Win98 => "Windows 98",
            Style::Win7 => "Windows 7",
            Style::Win7Dark => {
                crate::t!("Windows 7 (тёмная)", "Windows 7 Dark", ar: "Windows 7 داكن", ja: "Windows 7 ダーク", pt: "Windows 7 escuro", zh: "Windows 7 深色", es: "Windows 7 oscuro", tw: "Windows 7 深色", uk: "Windows 7 (темна)", de: "Windows 7 (dunkel)", pl: "Windows 7 (ciemny)")
            }
            Style::Win11Light => {
                crate::t!("Windows 11 (светлая)", "Windows 11 Light", ar: "Windows 11 فاتح", ja: "Windows 11 ライト", pt: "Windows 11 claro", zh: "Windows 11 浅色", es: "Windows 11 claro", tw: "Windows 11 淺色", uk: "Windows 11 (світла)", de: "Windows 11 (hell)", pl: "Windows 11 (jasny)")
            }
            Style::Win11Dark => {
                crate::t!("Windows 11 (тёмная)", "Windows 11 Dark", ar: "Windows 11 داكن", ja: "Windows 11 ダーク", pt: "Windows 11 escuro", zh: "Windows 11 深色", es: "Windows 11 oscuro", tw: "Windows 11 深色", uk: "Windows 11 (темна)", de: "Windows 11 (dunkel)", pl: "Windows 11 (ciemny)")
            }
            Style::Mac => "Oxid",
            Style::Sakura => {
                crate::t!("Сакура", "Sakura", ar: "ساكورا", ja: "さくら", pt: "Sakura", zh: "樱花", es: "Sakura", tw: "櫻花", uk: "Сакура", fr: "Sakura", de: "Sakura", tr: "Sakura", ko: "벚꽃", pl: "Sakura")
            }
            Style::Lagoon => {
                crate::t!("Лагуна", "Lagoon", ar: "لاغون", ja: "ラグーン", pt: "Lagoa", zh: "泻湖", es: "Laguna", tw: "潟湖", uk: "Лагуна", fr: "Lagon", de: "Lagune", tr: "Lagün", ko: "라군", pl: "Laguna")
            }
        }
    }

    pub fn parse(s: &str) -> Style {
        if s.trim().eq_ignore_ascii_case("macos") {
            return Style::Mac;
        }
        ALL.into_iter().find(|v| v.name().eq_ignore_ascii_case(s.trim())).unwrap_or(Style::Normal)
    }

    pub fn square(self) -> bool {
        if own::active().is_none() {
            return crate::theme::snapshot().theme.corners == 0;
        }
        matches!(self, Style::Terminal | Style::Win98)
    }

    pub fn is_win7(self) -> bool {
        matches!(self, Style::Win7 | Style::Win7Dark)
    }

    pub fn glass(self) -> bool {
        self == Style::Mac
    }

    pub fn mono(self) -> bool {
        self == Style::Terminal
    }

    pub fn glows(self) -> Option<[u32; 3]> {
        match self {
            Style::Sakura => Some([rgb(255, 143, 189), rgb(196, 156, 255), rgb(255, 184, 150)]),
            Style::Lagoon => Some([rgb(20, 214, 190), rgb(36, 132, 224), rgb(110, 232, 170)]),
            _ => None,
        }
    }

    pub fn light(self) -> bool {
        matches!(self, Style::Road | Style::Win98 | Style::Win11Light | Style::Sakura)
    }
}

pub fn data_dir() -> Option<PathBuf> {
    Some(crate::theme::data_dir())
}

pub fn explorer_dir() -> Option<PathBuf> {
    Some(crate::theme::explorer_dir())
}

pub fn corners() -> u32 {
    crate::theme::snapshot().theme.corners
}

pub fn bar_style() -> Style {
    if crate::theme::snapshot().theme.dark { Style::Win11Dark } else { Style::Win11Light }
}

pub fn style() -> Style {
    own::active().unwrap_or_else(bar_style)
}

pub fn reload() {
    crate::theme::reload();
    crate::reload_lang();
    crate::motion::invalidate();
    fonts::invalidate_fonts();
}

pub fn refresh_windows_look() -> bool {
    if let Some(changed) = own::refresh() {
        return changed;
    }
    let before = crate::theme::snapshot().theme;
    reload();
    crate::theme::snapshot().theme != before
}

pub fn broadcast() {
    unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
}

pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    match M.load(Relaxed) {
        0 => {
            let n: Vec<u16> = crate::theme::THEME_MSG_NAME.encode_utf16().chain([0]).collect();
            let m = unsafe { RegisterWindowMessageW(n.as_ptr()) };
            M.store(m, Relaxed);
            m
        }
        m => m,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_msg_and_round_trip() {
        assert_ne!(msg(), 0);
        assert_eq!(PALS.len(), ALL.len());
        for s in ALL {
            assert_eq!(Style::parse(s.name()), s);
        }
        assert_eq!(Style::parse("MACOS"), Style::Mac);
        assert_eq!(Style::parse("unknown"), Style::Normal);
    }
}

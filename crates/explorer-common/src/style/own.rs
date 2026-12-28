// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::{ALL, Style};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OwnStyle {
    Bar,
    Windows,
    Fixed(Style),
}

impl OwnStyle {
    pub fn name(self) -> &'static str {
        match self {
            OwnStyle::Bar => "bar",
            OwnStyle::Windows => "windows",
            OwnStyle::Fixed(s) => s.name(),
        }
    }

    pub fn parse(s: &str) -> OwnStyle {
        let s = s.trim();
        if s.eq_ignore_ascii_case("windows") {
            return OwnStyle::Windows;
        }
        ALL.into_iter().find(|v| v.name().eq_ignore_ascii_case(s)).map_or(OwnStyle::Bar, OwnStyle::Fixed)
    }

    fn shown(self, light: impl FnOnce() -> bool) -> Option<Style> {
        match self {
            OwnStyle::Bar => None,
            OwnStyle::Windows => Some(if light() { Style::Win11Light } else { Style::Win11Dark }),
            OwnStyle::Fixed(s) => Some(s),
        }
    }
}

fn windows_is_light() -> bool {
    crate::reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").unwrap_or(1) != 0
}

static SHOWN: AtomicU8 = AtomicU8::new(u8::MAX);
static FOLLOWS: AtomicBool = AtomicBool::new(false);

pub(super) fn active() -> Option<Style> {
    ALL.get(SHOWN.load(Relaxed) as usize).copied()
}

pub fn set_own_style(own: OwnStyle) {
    let shown = own.shown(windows_is_light);
    SHOWN.store(shown.and_then(|s| ALL.iter().position(|&v| v == s)).map_or(u8::MAX, |i| i as u8), Relaxed);
    FOLLOWS.store(own == OwnStyle::Windows, Relaxed);
}

pub(super) fn refresh() -> Option<bool> {
    let before = active()?;
    if FOLLOWS.load(Relaxed) {
        set_own_style(OwnStyle::Windows);
    }
    Some(active() != Some(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for own in ALL.into_iter().map(OwnStyle::Fixed).chain([OwnStyle::Bar, OwnStyle::Windows]) {
            assert_eq!(OwnStyle::parse(own.name()), own);
        }
        assert_eq!(OwnStyle::parse("neon"), OwnStyle::Bar);
    }
}

// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::t;

mod catalog;
mod store;

pub use catalog::{ALL, Action, TOOLS, Table, Tool, conflict_for, defaults, format_table, parse_table, template_text};
pub use store::{allow_broadcast, cached, cached_table, current_mods, file, get, msg, reload, reset_all, reset_tool, set, snapshot};

pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;
pub const MOD_WIN: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shortcut {
    pub mods: u32,
    pub vk: u32,
}

pub const NONE: Shortcut = Shortcut { mods: 0, vk: 0 };

const fn sc(mods: u32, vk: u32) -> Shortcut {
    Shortcut { mods, vk }
}

const KEYS: [(&str, u32); 36] = [
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Tab", 0x09),
    ("Esc", 0x1B),
    ("Backspace", 0x08),
    ("Delete", 0x2E),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("PgUp", 0x21),
    ("PgDn", 0x22),
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Apps", 0x5D),
    ("PrtSc", 0x2C),
    ("Num*", 0x6A),
    ("Num+", 0x6B),
    ("Num-", 0x6D),
    ("Num.", 0x6E),
    ("Num/", 0x6F),
    ("`", 0xC0),
    ("-", 0xBD),
    ("=", 0xBB),
    ("[", 0xDB),
    ("]", 0xDD),
    ("\\", 0xDC),
    (";", 0xBA),
    ("'", 0xDE),
    (",", 0xBC),
    (".", 0xBE),
    ("/", 0xBF),
    ("Menu", 0x5D),
    ("Escape", 0x1B),
    ("Del", 0x2E),
];

fn key_vk(k: &str) -> Option<u32> {
    let l = k.to_ascii_lowercase();
    let b = l.as_bytes();
    if b.len() == 1 && b[0].is_ascii_alphanumeric() {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = l.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    if let Some(n) = l.strip_prefix("num").and_then(|n| n.parse::<u32>().ok()).filter(|n| *n <= 9) {
        return Some(0x60 + n);
    }
    if let Some(hex) = l.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16).ok().filter(|&v| (1..=0xFE).contains(&v) && !is_modifier_vk(v));
    }
    match l.as_str() {
        "+" => return Some(0xBB),
        "bksp" => return Some(0x08),
        "ins" => return Some(0x2D),
        "pageup" => return Some(0x21),
        "pagedown" => return Some(0x22),
        "printscreen" => return Some(0x2C),
        _ => {}
    }
    KEYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|&(_, v)| v)
}

fn vk_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        _ => KEYS.iter().find(|&&(_, v)| v == vk).map_or_else(|| format!("0x{vk:X}"), |&(n, _)| n.to_string()),
    }
}

pub fn is_modifier_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

impl Shortcut {
    pub const fn new(mods: u32, vk: u32) -> Self {
        Shortcut { mods: mods & 0xF, vk }
    }
    pub const fn is_none(self) -> bool {
        self.vk == 0
    }
    pub const fn pack(self) -> u32 {
        ((self.mods & 0xF) << 16) | (self.vk & 0xFFFF)
    }
    pub const fn unpack(v: u32) -> Self {
        Shortcut { mods: (v >> 16) & 0xF, vk: v & 0xFFFF }
    }
    pub fn matches(self, mods: u32, vk: u32) -> bool {
        !self.is_none() && self.mods == (mods & 0xF) && self.vk == vk
    }
    pub fn valid_global(self) -> bool {
        self.is_none() || self.mods != 0 || matches!(self.vk, 0x2C | 0x70..=0x87)
    }
    pub fn parse(s: &str, global: bool) -> Option<Shortcut> {
        let s = s.trim();
        if matches!(s.to_ascii_lowercase().as_str(), "none" | "off") || (global && s == "-") {
            return Some(NONE);
        }
        let (mut mods, mut vk) = (0, None);
        let mut rest = s;
        loop {
            let cut = rest.char_indices().find(|&(i, c)| c == '+' && i > 0 && !rest[..i].eq_ignore_ascii_case("num"));
            let (part, tail) = match cut {
                Some((i, _)) if i + 1 < rest.len() => (rest[..i].trim(), Some(&rest[i + 1..])),
                _ => (rest.trim(), None),
            };
            match part.to_ascii_lowercase().as_str() {
                "win" => mods |= MOD_WIN,
                "ctrl" | "control" => mods |= MOD_CONTROL,
                "alt" => mods |= MOD_ALT,
                "shift" => mods |= MOD_SHIFT,
                _ if vk.is_none() => vk = Some(key_vk(part)?),
                _ => return None,
            }
            match tail {
                Some(t) => rest = t,
                None => break,
            }
        }
        let r = Shortcut::new(mods, vk?);
        (!global || r.valid_global()).then_some(r)
    }
    pub fn parts(self) -> Vec<String> {
        if self.is_none() {
            return vec![];
        }
        let mut v = vec![];
        for (m, n) in [(MOD_WIN, "Win"), (MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift")] {
            if self.mods & m != 0 {
                v.push(n.to_string());
            }
        }
        v.push(vk_name(self.vk));
        v
    }
    pub fn format(self) -> String {
        if self.is_none() { "none".into() } else { self.parts().join("+") }
    }
    pub fn display(self) -> String {
        if self.is_none() {
            t!("Отключено", "Disabled", ar: "معطّل", ja: "無効", pt: "Desativado", zh: "已禁用", es: "Desactivado", tw: "已停用", uk: "Вимкнено", fr: "Désactivé", de: "Deaktiviert", tr: "Devre dışı", pl: "Wyłączone").to_string()
        } else {
            self.format()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips_all_actions() {
        assert_eq!(Shortcut::parse("Win+Shift+S", true), Some(sc(MOD_WIN | MOD_SHIFT, 0x53)));
        assert_eq!(Shortcut::parse("none", true), Some(NONE));
        assert_eq!(Shortcut::parse("Q", true), None);
        for a in ALL {
            let d = a.default();
            assert_eq!(Shortcut::parse(&d.format(), a.global()), Some(d), "{}", a.id());
            assert_eq!(Shortcut::unpack(d.pack()), d);
        }
    }

    #[test]
    fn table_keeps_only_changes() {
        assert_eq!(format_table(&defaults()), "");
        let mut t = defaults();
        t[Action::ExplorerRefresh as usize] = sc(0, 0x78);
        let text = format_table(&t);
        assert_eq!(text, "explorer.refresh = F9\n");
        assert_eq!(parse_table(&text), t);
    }
}

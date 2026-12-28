// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
    Ja,
    Pt,
    Zh,
    Cs,
    Es,
    De,
    Fr,
    Tr,
    ZhTw,
    Ko,
    Uk,
    Ar,
    Pl,
}

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::Ja => "日本語",
            Lang::Pt => "Português",
            Lang::Zh => "简体中文",
            Lang::Cs => "Čeština",
            Lang::ZhTw => "繁體中文（台灣）",
            Lang::Tr => "Türkçe",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Ko => "한국어",
            Lang::Uk => "Українська",
            Lang::Ar => "العربية",
            Lang::Pl => "Polski",
        }
    }

    pub fn next(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::Ja,
            Lang::Ja => Lang::Pt,
            Lang::Pt => Lang::Zh,
            Lang::Zh => Lang::Cs,
            Lang::Cs => Lang::Es,
            Lang::Es => Lang::De,
            Lang::De => Lang::Fr,
            Lang::Fr => Lang::Tr,
            Lang::Tr => Lang::ZhTw,
            Lang::ZhTw => Lang::Ko,
            Lang::Ko => Lang::Uk,
            Lang::Uk => Lang::Ar,
            Lang::Ar => Lang::Pl,
            Lang::Pl => Lang::En,
        }
    }

    pub fn parse(s: &str) -> Lang {
        let s = s.strip_prefix('\u{feff}').unwrap_or(s).trim().to_ascii_lowercase().replace('_', "-");
        if ["zh-tw", "zh-hk", "zh-mo", "zh-hant"].iter().any(|p| s.starts_with(p)) {
            return Lang::ZhTw;
        }
        match s.get(..2) {
            Some("ru") => Lang::Ru,
            Some("ja") => Lang::Ja,
            Some("pt") => Lang::Pt,
            Some("zh") => Lang::Zh,
            Some("cs") => Lang::Cs,
            Some("tr") => Lang::Tr,
            Some("fr") => Lang::Fr,
            Some("de") => Lang::De,
            Some("es") => Lang::Es,
            Some("ko") => Lang::Ko,
            Some("uk") => Lang::Uk,
            Some("ar") => Lang::Ar,
            Some("pl") => Lang::Pl,
            _ => Lang::En,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(u8::MAX);
static LANG_AT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn lang_from_code(v: u8) -> Option<Lang> {
    Some(match v {
        0 => Lang::En,
        1 => Lang::Ru,
        2 => Lang::Ja,
        3 => Lang::Pt,
        4 => Lang::Zh,
        5 => Lang::Cs,
        6 => Lang::Es,
        7 => Lang::De,
        8 => Lang::Fr,
        9 => Lang::Tr,
        10 => Lang::ZhTw,
        11 => Lang::Ko,
        12 => Lang::Uk,
        13 => Lang::Ar,
        14 => Lang::Pl,
        _ => return None,
    })
}

pub fn lang() -> Lang {
    let now = now_ms();
    if LANG.load(Relaxed) != u8::MAX && now.saturating_sub(LANG_AT.load(Relaxed)) <= 1000 {
        if let Some(l) = lang_from_code(LANG.load(Relaxed)) {
            return l;
        }
    }
    let l = crate::theme::snapshot().language_override.map_or_else(system_lang, |code| Lang::parse(&code));
    LANG.store(l as u8, Relaxed);
    LANG_AT.store(now.max(1), Relaxed);
    l
}

fn system_lang() -> Lang {
    lang_of_langid(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() })
}

fn lang_of_langid(id: u16) -> Lang {
    match id & 0x3FF {
        0x19 => Lang::Ru,
        0x11 => Lang::Ja,
        0x16 => Lang::Pt,
        0x04 if matches!(id >> 10, 1 | 3 | 5) => Lang::ZhTw,
        0x04 => Lang::Zh,
        0x05 => Lang::Cs,
        0x1F => Lang::Tr,
        0x0C => Lang::Fr,
        0x07 => Lang::De,
        0x0A => Lang::Es,
        0x12 => Lang::Ko,
        0x22 => Lang::Uk,
        0x01 => Lang::Ar,
        0x15 => Lang::Pl,
        _ => Lang::En,
    }
}

pub fn reload_lang() {
    LANG.store(u8::MAX, Relaxed);
    LANG_AT.store(0, Relaxed);
}

pub fn set_lang(l: Lang) -> bool {
    LANG.store(l as u8, Relaxed);
    LANG_AT.store(now_ms().max(1), Relaxed);
    true
}

pub fn oem_to_utf8(bytes: &[u8]) -> String {
    codepage_to_utf8(bytes, windows_sys::Win32::Globalization::CP_OEMCP)
}

fn codepage_to_utf8(bytes: &[u8], page: u32) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut wide = vec![0u16; bytes.len()];
    let n = unsafe { windows_sys::Win32::Globalization::MultiByteToWideChar(page, 0, bytes.as_ptr(), bytes.len() as i32, wide.as_mut_ptr(), wide.len() as i32) };
    String::from_utf16_lossy(&wide[..n.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_codes_and_untranslated_smooth_languages_fallback_to_english() {
        assert_eq!(Lang::parse(" pt-BR "), Lang::Pt);
        assert_eq!(Lang::parse("zh-cn"), Lang::Zh);
        assert_eq!(Lang::parse("zh_Hans"), Lang::Zh);
        assert_eq!(Lang::parse("\u{feff}zh-TW\r\n"), Lang::ZhTw);
        assert_eq!(Lang::parse("zh-Hant"), Lang::ZhTw);
        assert_eq!(Lang::parse("pl-PL"), Lang::Pl);
        assert_eq!(Lang::parse("it"), Lang::En);
        assert_eq!(Lang::parse("hu"), Lang::En);
        assert_eq!(Lang::parse("vi"), Lang::En);
        assert_eq!(Lang::parse("x"), Lang::En);
    }

    #[test]
    fn langid_maps_to_ui_language() {
        assert_eq!(lang_of_langid(0x0419), Lang::Ru);
        assert_eq!(lang_of_langid(0x0411), Lang::Ja);
        assert_eq!(lang_of_langid(0x0416), Lang::Pt);
        assert_eq!(lang_of_langid(0x0804), Lang::Zh);
        assert_eq!(lang_of_langid(0x0404), Lang::ZhTw);
        assert_eq!(lang_of_langid(0x0409), Lang::En);
        assert_eq!(lang_of_langid(0x0415), Lang::Pl);
    }

    #[test]
    fn codepage_decode_reads_console_output() {
        assert_eq!(oem_to_utf8(b""), "");
        assert_eq!(oem_to_utf8(b"ok"), "ok");
        let gbk: [u8; 16] = [180, 237, 206, 243, 58, 32, 190, 220, 190, 248, 183, 195, 206, 202, 161, 163];
        assert_eq!(codepage_to_utf8(&gbk, 936), "错误: 拒绝访问。");
    }
}

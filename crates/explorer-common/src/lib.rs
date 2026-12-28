// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
#![allow(
    clippy::collapsible_if,
    clippy::collapsible_match,
    clippy::field_reassign_with_default,
    clippy::if_same_then_else,
    clippy::manual_checked_ops,
    clippy::missing_transmute_annotations,
    clippy::needless_range_loop,
    clippy::not_unsafe_ptr_arg_deref,
    clippy::ptr_arg,
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::unnecessary_fold,
    clippy::unnecessary_sort_by,
    clippy::upper_case_acronyms
)]

pub mod backbuf;
pub mod crash;
pub mod edits;
pub mod fg;
pub mod files;
pub mod frames;
mod i18n;
pub mod icons;
pub mod launch;
pub mod motion;
pub mod msg;
pub mod place;
pub mod proc;
pub mod reg;
pub mod scrollbar;
pub mod search;
pub mod settings;
pub mod shortcuts;
pub mod storage;
pub mod store;
pub mod style;
pub mod theme;
pub mod touch;
mod utf16;
pub mod window_list;

pub use i18n::{Lang, lang, oem_to_utf8, reload_lang, set_lang};
pub use theme::{APP_ID, ExplorerTheme, THEME_MSG_NAME, data_dir, explorer_dir, theme_file};

pub const THIS_PC: &str = "shell:MyComputerFolder";

pub fn is_this_pc_address(address: &str) -> bool {
    [THIS_PC, "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"].iter().any(|known| address.eq_ignore_ascii_case(known))
}

pub const RECYCLE_BIN: &str = "shell:RecycleBinFolder";

pub fn is_recycle_bin_address(address: &str) -> bool {
    [RECYCLE_BIN, "::{645FF040-5081-101B-9F08-00AA002F954E}", "shell:::{645FF040-5081-101B-9F08-00AA002F954E}"].iter().any(|known| address.eq_ignore_ascii_case(known))
}

pub fn windows_build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| reg::get_text(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.trim().parse().ok()).unwrap_or(0))
}

pub fn win11() -> bool {
    windows_build() >= 22000
}

#[macro_export]
macro_rules! lang {
    () => {
        if cfg!(test) { $crate::Lang::Ru } else { $crate::lang() }
    };
}

#[macro_export]
macro_rules! en {
    () => {
        $crate::lang!() == $crate::Lang::En
    };
}

#[macro_export]
macro_rules! dot {
    () => {
        matches!($crate::lang!(), $crate::Lang::En | $crate::Lang::Ja | $crate::Lang::Zh | $crate::Lang::ZhTw | $crate::Lang::Ko | $crate::Lang::Ar)
    };
}

#[macro_export]
macro_rules! t {
    ($ru:expr, $en:expr $(, $k:ident : $v:expr)* $(,)?) => {{
        let l = $crate::lang!();
        #[allow(clippy::never_loop)]
        'text: loop {
            $( if l == $crate::__lang!($k) { break 'text $v; } )*
            break 'text if l == $crate::Lang::Ru { $ru } else { $en };
        }
    }};
}

#[macro_export]
macro_rules! tf {
    (@arms $ru:literal $en:literal [$($acc:tt)*] , $k:ident : $v:literal $($rest:tt)*) => {
        $crate::tf!(@arms $ru $en [$($acc)* ($k $v)] $($rest)*)
    };
    (@arms $ru:literal $en:literal $arms:tt $($args:tt)*) => {
        $crate::tf!(@pick $ru $en $arms [$($args)*])
    };
    (@pick $ru:literal $en:literal [$(($k:ident $v:literal))*] $args:tt) => {{
        let l = $crate::lang!();
        #[allow(clippy::never_loop)]
        'text: loop {
            $( if l == $crate::__lang!($k) { break 'text $crate::tf!(@fmt $v $args); } )*
            break 'text if l == $crate::Lang::Ru { $crate::tf!(@fmt $ru $args) } else { $crate::tf!(@fmt $en $args) };
        }
    }};
    (@fmt $f:literal [$(, $a:expr)* $(,)?]) => {
        format!($f $(, $a)*)
    };
    ($ru:literal, $en:literal $($rest:tt)*) => {
        $crate::tf!(@arms $ru $en [] $($rest)*)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __lang {
    (ja) => {
        $crate::Lang::Ja
    };
    (pt) => {
        $crate::Lang::Pt
    };
    (zh) => {
        $crate::Lang::Zh
    };
    (cs) => {
        $crate::Lang::Cs
    };
    (tw) => {
        $crate::Lang::ZhTw
    };
    (ko) => {
        $crate::Lang::Ko
    };
    (tr) => {
        $crate::Lang::Tr
    };
    (fr) => {
        $crate::Lang::Fr
    };
    (de) => {
        $crate::Lang::De
    };
    (es) => {
        $crate::Lang::Es
    };
    (uk) => {
        $crate::Lang::Uk
    };
    (ar) => {
        $crate::Lang::Ar
    };
    (pl) => {
        $crate::Lang::Pl
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_run_in_russian() {
        assert_eq!(t!("да", "yes", ar: "نعم", pl: "tak"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", ar: "{} قطعة", pl: "{} szt.", 3), "3 шт");
    }

    #[test]
    fn this_pc_and_recycle_bin_aliases_match() {
        for addr in [THIS_PC, "SHELL:mycomputerfolder", "::{20d04fe0-3aea-1069-a2d8-08002b30309d}", "shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"] {
            assert!(is_this_pc_address(addr), "{addr}");
        }
        for bin in [RECYCLE_BIN, "SHELL:recyclebinfolder", "::{645ff040-5081-101b-9f08-00aa002f954e}", "shell:::{645FF040-5081-101B-9F08-00AA002F954E}"] {
            assert!(is_recycle_bin_address(bin), "{bin}");
        }
        assert!(!is_this_pc_address(RECYCLE_BIN));
        assert!(!is_recycle_bin_address(THIS_PC));
    }

    #[test]
    fn the_build_number_is_read() {
        assert!(windows_build() >= 10240, "{}", windows_build());
        assert_eq!(win11(), windows_build() >= 22000);
    }
}

// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const APP_FRAME: u32 = 0x0008_0000 | 0x0002_0000;

pub fn listed(title: bool, ex: u32, style: u32) -> bool {
    title || ex & WS_EX_APPWINDOW != 0 || style & APP_FRAME == APP_FRAME
}

pub fn owner_allows(owned: bool, ex: u32) -> bool {
    !owned || ex & WS_EX_APPWINDOW != 0
}

#[derive(Clone, Copy, Default)]
pub struct OwnerFacts {
    pub visible: bool,
    pub iconic: bool,
    pub cloaked: bool,
    pub skipped: bool,
    pub helper: bool,
    pub ex: u32,
    pub width: i32,
    pub height: i32,
}

pub fn is_proxy_owner(o: &OwnerFacts) -> bool {
    if o.cloaked || o.skipped || o.helper || !app_style(o.ex) {
        return false;
    }
    if o.visible && (o.iconic || (o.width > 1 && o.height > 1)) {
        return false;
    }
    true
}

pub fn proxy_owner_chain(owners: &[OwnerFacts]) -> bool {
    !owners.is_empty() && owners.iter().all(is_proxy_owner)
}

pub fn app_style(ex: u32) -> bool {
    let overlay = ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_NOACTIVATE != 0;
    (ex & WS_EX_TOOLWINDOW == 0 || ex & WS_EX_APPWINDOW != 0) && !overlay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_listing_rules() {
        assert!(owner_allows(false, 0));
        assert!(!owner_allows(true, 0));
        assert!(owner_allows(true, WS_EX_APPWINDOW));
        assert!(app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW));
        assert!(!app_style(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW | WS_EX_NOACTIVATE));
        assert!(listed(false, WS_EX_APPWINDOW, 0));
        assert!(listed(false, 0x0100, 0x860f_0000));
        assert!(!listed(false, 0, 0));
        assert!(is_proxy_owner(&OwnerFacts { visible: true, width: 0, height: 0, ..Default::default() }));
        assert!(!is_proxy_owner(&OwnerFacts { visible: true, width: 800, height: 600, ..Default::default() }));
    }
}

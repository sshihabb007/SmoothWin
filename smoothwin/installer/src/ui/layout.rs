use crate::features::FeatureId;

pub(crate) type Box4 = [f32; 4];

pub(crate) const DESK_W: f32 = 980.0;
pub(crate) const DESK_H: f32 = 594.0;
pub(crate) const FOOT_H: f32 = 70.0;
pub(crate) const WIN_W: f32 = DESK_W;
pub(crate) const WIN_H: f32 = DESK_H + FOOT_H;
pub(crate) const BAR_T: f32 = 548.0;
pub(crate) const SAY_T: f32 = 456.0;

pub(crate) const PAD: f32 = 20.0;
pub(crate) const BTN_H: f32 = 38.0;
pub(crate) const BTN_Y: f32 = DESK_H + 16.0;
pub(crate) const PRIMARY_W: f32 = 196.0;
pub(crate) const SECONDARY_W: f32 = 152.0;
pub(crate) const TERTIARY_W: f32 = 126.0;
pub(crate) const LANG_W: f32 = 132.0;
pub(crate) const LANG_ITEM_H: f32 = 25.0;

const _: () = assert!(SAY_T < BAR_T && BAR_T < DESK_H);

pub(crate) fn place(id: FeatureId) -> Option<Box4> {
    let (l, t, w, h) = match id {
        FeatureId::Taskbar => return None,
        FeatureId::StartSearch => (20.0, 16.0, 226.0, 132.0),
        FeatureId::HomePanel => (258.0, 16.0, 226.0, 132.0),
        FeatureId::Islands => (496.0, 16.0, 226.0, 132.0),
        FeatureId::Switcher => (734.0, 16.0, 226.0, 132.0),
        FeatureId::Clipboard => (20.0, 160.0, 226.0, 132.0),
        FeatureId::VolumeQuick => (258.0, 160.0, 226.0, 132.0),
        FeatureId::Explorer => (496.0, 160.0, 226.0, 132.0),
        FeatureId::TaskManager => (734.0, 160.0, 226.0, 132.0),
        FeatureId::PhotoView => (20.0, 304.0, 305.0, 132.0),
        FeatureId::DiskTools => (337.0, 304.0, 306.0, 132.0),
        FeatureId::WinTools => (655.0, 304.0, 305.0, 132.0),
    };
    Some([l, t, l + w, t + h])
}

pub(crate) fn part_box(id: FeatureId) -> Box4 {
    place(id).unwrap_or([0.0, BAR_T, DESK_W, DESK_H])
}

pub(crate) fn gear_box(id: FeatureId) -> Box4 {
    match place(id) {
        Some(b) => [b[2] - 50.0, b[1] + 1.0, b[2] - 26.0, b[1] + 27.0],
        None => [DESK_W - 44.0, BAR_T + 7.0, DESK_W - 12.0, DESK_H - 7.0],
    }
}

pub(crate) fn version_box() -> Box4 {
    [PAD, DESK_H + 10.0, PAD + 104.0, DESK_H + 34.0]
}

pub(crate) fn setup_opts_box() -> Box4 {
    [PAD + 106.0, DESK_H + 9.0, PAD + 298.0, DESK_H + 35.0]
}

pub(crate) fn context_link_box() -> Box4 {
    [PAD, DESK_H + 39.0, PAD + 330.0, DESK_H + 62.0]
}

pub(crate) fn primary_box() -> Box4 {
    [WIN_W - PAD - PRIMARY_W, BTN_Y, WIN_W - PAD, BTN_Y + BTN_H]
}

pub(crate) fn secondary_box() -> Box4 {
    let p = primary_box();
    [p[0] - 10.0 - SECONDARY_W, p[1], p[0] - 10.0, p[3]]
}

pub(crate) fn tertiary_box() -> Box4 {
    let s = secondary_box();
    [s[0] - 10.0 - TERTIARY_W, s[1], s[0] - 10.0, s[3]]
}

pub(crate) fn lang_box(has_secondary: bool, has_tertiary: bool) -> Box4 {
    let right = if has_tertiary {
        tertiary_box()[0] - 10.0
    } else if has_secondary {
        secondary_box()[0] - 10.0
    } else {
        primary_box()[0] - 10.0
    };
    [right - LANG_W, BTN_Y + 3.0, right, BTN_Y + BTN_H - 3.0]
}

pub(crate) fn modal_shell(w: f32, dw: f32, dh: f32) -> (Box4, Box4, Box4) {
    let l = ((w - dw) / 2.0).max(16.0);
    let t = ((WIN_H - dh) / 2.0).max(16.0);
    let r = l + dw;
    let b = t + dh;
    let bt = b - 20.0 - BTN_H;
    let ok = [r - 24.0 - 150.0, bt, r - 24.0, bt + BTN_H];
    let cancel = [ok[0] - 10.0 - 140.0, bt, ok[0] - 10.0, bt + BTN_H];
    ([l, t, r, b], cancel, ok)
}

pub(crate) fn pt_in(b: Box4, x: f32, y: f32) -> bool {
    x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::FEATURE_COUNT;

    #[test]
    fn every_desktop_tile_stays_inside_canvas_and_never_overlaps() {
        let mut windows = Vec::new();
        let mut bottom_bars = 0usize;
        for id in FeatureId::ALL {
            match place(id) {
                Some(rect) => windows.push((id, rect)),
                None => {
                    assert!(id.is_bottom_bar(), "{id:?} has no desktop placement");
                    bottom_bars += 1;
                }
            }
        }
        assert_eq!(bottom_bars, 1);
        assert_eq!(windows.len(), FEATURE_COUNT - 1);

        for (i, (a_id, a)) in windows.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= DESK_W && a[3] <= SAY_T, "{a_id:?} rect {a:?} exceeds desktop bounds [0..{DESK_W}, 0..{SAY_T}]");
            assert!(a[2] > a[0] && a[3] > a[1], "{a_id:?} has non-positive dimensions");
            for (b_id, b) in &windows[i + 1..] {
                let separated = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                assert!(separated, "{a_id:?} {a:?} overlaps {b_id:?} {b:?}");
            }
        }
    }

    #[test]
    fn gear_boxes_stay_inside_their_tiles_and_footer_controls_do_not_overlap() {
        for id in FeatureId::ALL {
            if id.has_settings() {
                let tile = part_box(id);
                let gear = gear_box(id);
                assert!(gear[0] >= tile[0] && gear[1] >= tile[1] && gear[2] <= tile[2] && gear[3] <= tile[3], "gear {gear:?} leaves tile {id:?} {tile:?}");
            }
        }
        let ver = version_box();
        let opts = setup_opts_box();
        let link = context_link_box();
        let lang = lang_box(true, false);
        let sec = secondary_box();
        let pri = primary_box();
        assert!(ver[2] < opts[0]);
        assert!(opts[2] < lang[0]);
        assert!(link[2] < lang[0]);
        assert!(lang[2] < sec[0]);
        assert!(sec[2] < pri[0]);
        assert!(pri[2] <= WIN_W);
    }
}

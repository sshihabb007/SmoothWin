use super::art::draw_feature_art;
use super::draw::{ACCENT, BAD, BAD_LIGHT, BAD_SOFT, CARD_OFF_BODY, CARD_OFF_CAP, CARD_ON_BODY, GOOD, INK, LIT, ON_ACCENT, SOFT, TEXT, Ui, WALL_BOT, WALL_TOP, argb, lerp, rgb};
use super::layout::{BAR_T, Box4, DESK_H, DESK_W, SAY_T, gear_box, part_box, place};
use super::{HitId, Page, UiState};
use crate::features::{FeatureAction, FeatureId, Plan};
use crate::i18n;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_EDITCONTROL, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK};

#[derive(Clone, Copy, PartialEq, Eq)]
enum PillTone {
    Neutral,
    Accent,
    Good,
    Warn,
    Bad,
}

struct TileLook {
    on: bool,
    pill: Option<(&'static str, PillTone)>,
    faded: bool,
    active: bool,
    failed: bool,
}

pub(crate) fn clock(ms: u128) -> f32 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) % ms) as f32 / ms as f32
}

pub(crate) fn pulse() -> f32 {
    let t = clock(1200);
    if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 }
}

fn tile_look(state: &UiState, plan: &Plan, id: FeatureId) -> TileLook {
    let installed = state.snapshot.is_feature_installed(id);
    match state.page {
        Page::Choosing => {
            if state.update_mode {
                let stale = state.snapshot.is_feature_stale(id);
                let pill = if installed { if stale { Some((i18n::tr("Will be updated"), PillTone::Accent)) } else { Some((i18n::tr("Up to date"), PillTone::Good)) } } else { None };
                TileLook { on: installed, pill, faded: !stale, active: false, failed: false }
            } else {
                let on = state.selection.is_enabled(id);
                let pill = match plan.action(id) {
                    FeatureAction::Install => Some((i18n::tr("Will be installed"), PillTone::Accent)),
                    FeatureAction::Remove => Some((i18n::tr("Will be removed"), PillTone::Bad)),
                    FeatureAction::Update => Some((i18n::tr("Will be updated"), PillTone::Warn)),
                    FeatureAction::Unchanged if installed => Some((i18n::tr("Installed"), PillTone::Good)),
                    FeatureAction::Unchanged => None,
                };
                TileLook { on, pill, faded: false, active: false, failed: false }
            }
        }
        Page::Working | Page::Done => {
            if let Some(res) = state.results.iter().find(|r| r.feature == Some(id)) {
                let (word, tone, failed) = match (&res.error, res.action) {
                    (Some(_), _) => (i18n::tr("Failed"), PillTone::Bad, true),
                    (None, FeatureAction::Remove) => (i18n::tr("Removed"), PillTone::Neutral, false),
                    (None, _) => (i18n::tr("Installed"), PillTone::Good, false),
                };
                TileLook { on: if res.error.is_some() { installed } else { res.action != FeatureAction::Remove }, pill: Some((word, tone)), faded: false, active: false, failed }
            } else if state.page == Page::Working && (state.active_feature == Some(id) || (state.removing_all && installed)) {
                let act = state.job_steps.iter().find(|(f, _)| *f == id).map(|(_, a)| *a).unwrap_or(if state.removing_all { FeatureAction::Remove } else { FeatureAction::Install });
                let word = match act {
                    FeatureAction::Remove => i18n::tr("Removing…"),
                    FeatureAction::Update => i18n::tr("Updating…"),
                    _ => i18n::tr("Installing…"),
                };
                TileLook { on: !state.removing_all, pill: Some((word, PillTone::Accent)), faded: false, active: true, failed: false }
            } else if state.page == Page::Working && state.job_steps.iter().any(|(f, _)| *f == id) {
                TileLook { on: state.selection.is_enabled(id), pill: Some((i18n::tr("Queued"), PillTone::Neutral)), faded: false, active: false, failed: false }
            } else {
                let global_fail = state.page == Page::Done && state.results.iter().any(|r| r.feature.is_none() && r.error.is_some());
                TileLook {
                    on: installed,
                    pill: if global_fail && installed {
                        Some((i18n::tr("Failed"), PillTone::Bad))
                    } else if installed {
                        Some((i18n::tr("Installed"), PillTone::Good))
                    } else {
                        None
                    },
                    faded: false,
                    active: false,
                    failed: global_fail && installed,
                }
            }
        }
    }
}

pub(crate) unsafe fn paint_desktop(ui: &Ui, state: &UiState) {
    let plan = state.current_plan();
    unsafe {
        ui.gradient([0.0, 0.0, DESK_W, DESK_H], WALL_TOP, WALL_BOT);
        for step in 0..8 {
            let expand = step as f32 * 44.0;
            ui.ellipse([150.0 - expand, -200.0 - expand * 0.4, 830.0 + expand, 260.0 + expand * 0.5], argb(ACCENT, 4));
        }
        ui.shape([0.0, SAY_T - 12.0, DESK_W, BAR_T], 0.0, argb(rgb(10, 20, 34), 34));

        for id in FeatureId::ALL {
            if place(id).is_some() {
                let look = tile_look(state, &plan, id);
                let hot = state.hover == Some(HitId::Feature(id));
                let gear_hot = state.hover == Some(HitId::Gear(id));
                draw_window(ui, state, id, &look, hot, gear_hot);
            }
        }

        let bar_look = tile_look(state, &plan, FeatureId::Taskbar);
        draw_taskbar(ui, state, &bar_look);
        draw_headline(ui, state, &plan);
    }
}

unsafe fn draw_status_pill(ui: &Ui, b: Box4, word: &str, tone: PillTone, dark_card: bool) {
    let (fill, line, fg) = match (dark_card, tone) {
        (true, PillTone::Accent) => (rgb(20, 52, 74), rgb(52, 134, 178), rgb(146, 224, 255)),
        (true, PillTone::Good) => (rgb(18, 52, 34), rgb(44, 146, 78), rgb(118, 240, 156)),
        (true, PillTone::Warn) => (rgb(62, 43, 14), rgb(186, 122, 22), rgb(255, 206, 108)),
        (true, PillTone::Bad) => (rgb(70, 24, 26), rgb(206, 66, 62), rgb(255, 162, 156)),
        (true, PillTone::Neutral) => (rgb(42, 48, 59), rgb(74, 84, 102), SOFT),
        (false, PillTone::Accent) => (rgb(220, 240, 252), rgb(62, 164, 218), rgb(12, 74, 110)),
        (false, PillTone::Good) => (rgb(218, 248, 228), rgb(64, 184, 104), rgb(21, 104, 52)),
        (false, PillTone::Warn) => (rgb(254, 242, 212), rgb(218, 146, 36), rgb(146, 74, 12)),
        (false, PillTone::Bad) => (rgb(252, 224, 224), rgb(216, 88, 86), BAD_LIGHT),
        (false, PillTone::Neutral) => (rgb(214, 220, 228), rgb(172, 182, 194), INK),
    };
    unsafe {
        let max_w = (b[2] - b[0]).max(40.0);
        let text_w = ui.width(word, 10.5, 600);
        let pw = (text_w + 18.0).min(max_w);
        let cx = (b[0] + b[2]) / 2.0;
        let pill = [cx - pw / 2.0, b[1], cx + pw / 2.0, b[3]];
        ui.round(pill, (b[3] - b[1]) / 2.0, fill, line);
        ui.text(word, [pill[0] + 6.0, pill[1], pill[2] - 6.0, pill[3]], 10.5, 600, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
}

unsafe fn draw_window(ui: &Ui, state: &UiState, id: FeatureId, look: &TileLook, hot: bool, gear_hot: bool) {
    let b = part_box(id);
    let grow = |d: f32| [b[0] - d, b[1] - d, b[2] + d, b[3] + d];
    let bad_outline = look.failed || look.pill.is_some_and(|(_, t)| t == PillTone::Bad);

    unsafe {
        ui.shape([b[0] - 1.0, b[1] + 4.0, b[2] + 2.0, b[3] + 7.0], 9.0, argb(0, 82));

        if look.active {
            let p = if state.preview_mode { 0.85 } else { pulse() };
            ui.shape(grow(3.5), 10.0, argb(ACCENT, 110 + (145.0 * p) as u8));
        } else if bad_outline {
            ui.shape(grow(2.5), 9.5, argb(BAD, 235));
        } else if hot || gear_hot {
            ui.shape(grow(2.5), 9.5, argb(rgb(255, 255, 255), 215));
        }

        let (body, cap, fg) = if look.on { (CARD_ON_BODY, ACCENT, ON_ACCENT) } else { (CARD_OFF_BODY, CARD_OFF_CAP, INK) };
        let show_gear = id.has_settings() && state.page == Page::Choosing && !state.update_mode;
        let title = id.title();
        let cap_r = b[2] - if show_gear { 52.0 } else { 26.0 };
        let cap_h = if ui.width(title, 12.0, 600) > cap_r - b[0] - 10.0 { 39.0 } else { 28.0 };

        ui.shape([b[0], b[1] + 10.0, b[2], b[3]], 8.0, argb(body, 255));
        ui.shape([b[0], b[1], b[2], b[1] + cap_h], 8.0, argb(cap, 255));
        ui.shape([b[0], b[1] + 10.0, b[2], b[1] + cap_h], 0.0, argb(cap, 255));

        let flags = if cap_h > 32.0 { DT_WORDBREAK | DT_EDITCONTROL } else { DT_SINGLELINE | DT_VCENTER };
        let top = if cap_h > 32.0 { 3.5 } else { 0.0 };
        ui.text(title, [b[0] + 10.0, b[1] + top, cap_r, b[1] + cap_h], 12.0, 600, fg, DT_LEFT | DT_END_ELLIPSIS | flags);

        let mark = if look.on { "\u{E73E}" } else { "\u{E710}" };
        ui.icon(mark, [b[2] - 26.0, b[1], b[2] - 6.0, b[1] + 28.0], 11.5, 600, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        if show_gear {
            let gb = gear_box(id);
            if gear_hot {
                let hover_fill = if look.on { argb(ON_ACCENT, 38) } else { argb(INK, 30) };
                ui.shape([gb[0] + 1.0, gb[1] + 2.0, gb[2] - 1.0, gb[3] - 2.0], 5.0, hover_fill);
            }
            ui.icon("\u{E713}", gb, 12.0, 400, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }

        let foot = if look.pill.is_some() { 28.0 } else { 10.0 };
        draw_feature_art(ui, id, [b[0] + 10.0, b[1] + cap_h + 7.0, b[2] - 10.0, b[3] - foot], look.on);

        if let Some((word, tone)) = look.pill {
            draw_status_pill(ui, [b[0] + 8.0, b[3] - 25.0, b[2] - 8.0, b[3] - 6.0], word, tone, look.on);
        }

        if look.faded {
            ui.shape(b, 8.0, argb(rgb(18, 40, 66), 160));
        }
    }
}

unsafe fn draw_taskbar(ui: &Ui, state: &UiState, look: &TileLook) {
    let b = part_box(FeatureId::Taskbar);
    let hot = state.hover == Some(HitId::Feature(FeatureId::Taskbar));
    let gear_hot = state.hover == Some(HitId::Gear(FeatureId::Taskbar));
    let show_gear = state.page == Page::Choosing && !state.update_mode;

    let (bg, fg, sub_fg) = if look.on { (rgb(20, 25, 35), TEXT, LIT) } else { (rgb(220, 226, 234), INK, INK) };
    let bg = if hot { lerp(bg, if look.on { rgb(76, 194, 255) } else { rgb(255, 255, 255) }, 0.12) } else { bg };

    unsafe {
        ui.shape(b, 0.0, argb(bg, 255));
        let top_line = if look.active {
            let p = if state.preview_mode { 0.85 } else { pulse() };
            argb(ACCENT, 120 + (135.0 * p) as u8)
        } else if look.failed || look.pill.is_some_and(|(_, t)| t == PillTone::Bad) {
            argb(BAD, 240)
        } else if hot {
            argb(ACCENT, 210)
        } else if look.on {
            argb(rgb(48, 62, 84), 255)
        } else {
            argb(rgb(184, 194, 206), 255)
        };
        ui.shape([b[0], b[1], b[2], b[1] + if look.active { 3.0 } else { 1.5 }], 0.0, top_line);

        let mark = if look.on { "\u{E73E}" } else { "\u{E710}" };
        ui.icon(mark, [14.0, b[1], 34.0, b[3]], 12.5, 600, sub_fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        let mode_tag = if look.on { "Smooth" } else { "Windows" };
        let title = format!("{} · {}", FeatureId::Taskbar.title(), mode_tag);
        ui.text(&title, [38.0, b[1], 386.0, b[3]], 12.5, 600, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        let cx = DESK_W / 2.0 + 26.0;
        let cy = (b[1] + b[3]) / 2.0;
        if look.on {
            let pill = [cx - 122.0, cy - 15.0, cx + 122.0, cy + 15.0];
            ui.round_alpha(pill, 15.0, rgb(30, 38, 54), 245, ACCENT, 115);
            ui.ellipse([pill[0] + 11.0, cy - 5.0, pill[0] + 21.0, cy + 5.0], argb(ACCENT, 255));
            ui.shape([pill[0] + 26.0, cy - 2.5, pill[0] + 54.0, cy + 2.5], 2.5, argb(rgb(180, 214, 240), 175));
            let dot_colors = [rgb(76, 194, 255), rgb(255, 179, 64), rgb(167, 139, 250), rgb(48, 209, 88), rgb(251, 113, 133)];
            for (k, dc) in dot_colors.into_iter().enumerate() {
                let ix = cx - 42.0 + k as f32 * 22.0;
                ui.shape([ix, cy - 7.0, ix + 14.0, cy + 7.0], 4.0, argb(dc, 235));
            }
            ui.shape([pill[2] - 58.0, cy - 5.0, pill[2] - 32.0, cy + 5.0], 5.0, argb(GOOD, 195));
            ui.ellipse([pill[2] - 24.0, cy - 5.0, pill[2] - 14.0, cy + 5.0], argb(rgb(192, 132, 252), 235));
        } else {
            for (k, g) in ["\u{E80A}", "\u{E721}", "\u{E8B7}", "\u{E774}", "\u{E715}"].into_iter().enumerate() {
                let x = cx + (k as f32 - 2.0) * 34.0;
                ui.icon(g, [x - 14.0, b[1], x + 14.0, b[3]], 16.0, 400, INK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
        }

        let gb = gear_box(FeatureId::Taskbar);
        if let Some((word, tone)) = look.pill {
            let pill_r = if show_gear { gb[0] - 10.0 } else { DESK_W - 18.0 };
            let pill_w = (ui.width(word, 10.5, 600) + 18.0).min(180.0);
            draw_status_pill(ui, [pill_r - pill_w, cy - 10.0, pill_r, cy + 10.0], word, tone, look.on);
        }

        if look.faded {
            ui.shape(b, 0.0, argb(rgb(18, 40, 66), 160));
        }

        if show_gear {
            if gear_hot {
                let hover_fill = if look.on { argb(ACCENT, 42) } else { argb(INK, 26) };
                ui.shape([gb[0] + 2.0, gb[1] + 2.0, gb[2] - 2.0, gb[3] - 2.0], 6.0, hover_fill);
            }
            ui.icon("\u{E713}", gb, 15.0, 400, if gear_hot { ACCENT } else { fg }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }
}

fn hovered_feature(hover: Option<HitId>) -> Option<FeatureId> {
    match hover {
        Some(HitId::Feature(id) | HitId::Gear(id)) => Some(id),
        _ => None,
    }
}

unsafe fn draw_headline(ui: &Ui, state: &UiState, plan: &Plan) {
    let over = hovered_feature(state.hover);
    let (head, sub, sub_color): (String, String, u32) = match state.page {
        Page::Choosing => {
            if let Some(id) = over {
                (id.title().to_string(), id.description().to_string(), SOFT)
            } else if state.update_mode {
                (i18n::tr("Update Smooth").to_string(), i18n::tr("Selected components will be updated from this installer. Your settings are preserved.").to_string(), SOFT)
            } else if let Some((msg, ok)) = &state.status_msg {
                (i18n::tr("Click features to include in Smooth").to_string(), msg.clone(), if *ok { SOFT } else { BAD_SOFT })
            } else {
                let head = i18n::tr("Click features to include in Smooth").to_string();
                let mut parts = Vec::new();
                if !plan.to_install.is_empty() && state.snapshot.is_installed() {
                    let list: Vec<&str> = plan.to_install.iter().map(|f| f.title()).collect();
                    parts.push(i18n::tr_fmt("Will install: {}", &[&list.join(", ")]));
                }
                if !plan.to_remove.is_empty() {
                    let list: Vec<&str> = plan.to_remove.iter().map(|f| f.title()).collect();
                    parts.push(i18n::tr_fmt("Will remove: {}", &[&list.join(", ")]));
                }
                if !plan.to_update.is_empty() {
                    let list: Vec<&str> = plan.to_update.iter().map(|f| f.title()).collect();
                    parts.push(i18n::tr_fmt("Will update: {}", &[&list.join(", ")]));
                }
                let sub = if !parts.is_empty() {
                    parts.join("   •   ")
                } else {
                    format!(
                        "{}\n{}",
                        i18n::tr("Point at any feature to see what it changes, or click the gear icon to customize it."),
                        i18n::tr("All files install per-user without administrator rights. Everything can be changed or removed anytime.")
                    )
                };
                (head, sub, SOFT)
            }
        }
        Page::Working => {
            let head = if state.removing_all {
                i18n::tr("Removing Smooth")
            } else if state.update_mode {
                i18n::tr("Updating Smooth")
            } else {
                i18n::tr("Installing Smooth")
            };
            let detail = if state.removing_all {
                i18n::tr("Restoring your Windows taskbar and removing Smooth files…").to_string()
            } else if let Some(active) = state.active_feature {
                let idx = (state.step_index + 1).min(state.step_total.max(1));
                let tot = state.step_total.max(1);
                format!("{}  ({idx} / {tot})\n{}", active.title(), i18n::tr("Keep this window open until setup finishes."))
            } else {
                i18n::tr("Keep this window open until setup finishes.").to_string()
            };
            (head.to_string(), detail, SOFT)
        }
        Page::Done => {
            let report = state.last_report.as_ref();
            let ok = report.map(|r| r.ok).unwrap_or(true);
            if !ok {
                if let Some(id) = over {
                    if let Some(err) = state.results.iter().find(|r| r.feature == Some(id)).and_then(|r| r.error.as_ref()) {
                        (id.title().to_string(), err.clone(), BAD_SOFT)
                    } else {
                        (i18n::tr("Finished, but not everything worked").to_string(), report.map(|r| r.summary.clone()).unwrap_or_default(), BAD_SOFT)
                    }
                } else {
                    (i18n::tr("Finished, but not everything worked").to_string(), report.map(|r| r.summary.clone()).unwrap_or_default(), BAD_SOFT)
                }
            } else if state.removing_all {
                (i18n::tr("Smooth has been removed").to_string(), i18n::tr("Your personal settings in Smooth were kept. You can reinstall anytime.").to_string(), SOFT)
            } else {
                let summary = report.map(|r| r.summary.as_str()).unwrap_or("");
                let ready = i18n::tr("Smooth is ready to use. Click Launch Smooth or close this window.");
                let sub = if summary.is_empty() || summary == i18n::tr("Smooth setup has finished") { ready.to_string() } else { format!("{ready}\n{summary}") };
                (i18n::tr("Smooth setup has finished").to_string(), sub, SOFT)
            }
        }
    };

    unsafe {
        ui.text(&head, [40.0, SAY_T + 2.0, DESK_W - 40.0, SAY_T + 32.0], 20.5, 600, TEXT, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        ui.text(&sub, [60.0, SAY_T + 35.0, DESK_W - 60.0, BAR_T - 6.0], 13.0, 400, sub_color, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
    }
}

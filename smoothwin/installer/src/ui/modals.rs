use super::draw::{ACCENT, BAD, BORDER, BtnKind, CARD, CARD_HOT, DIM, ON_ACCENT, PANEL, SOFT, TEXT, Ui, WARN, argb, button, checkbox, lerp, rgb, switch};
use super::layout::{Box4, WIN_H, modal_shell, pt_in};
use super::{ConfirmDialog, HitId, Modal, UiState};
use crate::features::{Edge, FeatureId, Hide, Island, OPTIONAL_ISLANDS};
use crate::i18n;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND as WinHwnd;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
use windows::core::HSTRING;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_EDITCONTROL, DT_END_ELLIPSIS, DT_LEFT, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK};

pub(crate) fn island_label(island: Island) -> &'static str {
    let key = match island {
        Island::Memory => "Memory",
        Island::Cpu => "CPU",
        Island::Disk => "Disk",
        Island::Network => "Network",
        Island::Ai => "AI limits",
        Island::Github => "GitHub",
        Island::ScreenTime => "Screen time",
        Island::ShowDesktop => "Show desktop",
        _ => "Memory",
    };
    i18n::tr(key)
}

fn home_panel_labels() -> [&'static str; 5] {
    [i18n::tr("Media player"), i18n::tr("Focus timer"), i18n::tr("To-do list"), i18n::tr("Notifications"), i18n::tr("Calendar")]
}

fn wintools_labels() -> [&'static str; 3] {
    [i18n::tr("Smooth Notepad"), i18n::tr("Smooth Calculator"), i18n::tr("Smooth Media Player")]
}

fn setup_option_labels() -> [&'static str; 4] {
    [i18n::tr("Start with Windows"), i18n::tr("Start Menu shortcut"), i18n::tr("Desktop shortcut"), i18n::tr("Launch Smooth after install")]
}

fn modal_dimensions(modal: &Modal) -> (f32, f32) {
    match modal {
        Modal::None => (0.0, 0.0),
        Modal::Feature(FeatureId::Taskbar) => (640.0, 362.0),
        Modal::Feature(FeatureId::Explorer) => (620.0, 224.0),
        Modal::Feature(FeatureId::TaskManager) => (620.0, 224.0),
        Modal::Feature(FeatureId::WinTools) => (580.0, 318.0),
        Modal::Feature(FeatureId::HomePanel) => (580.0, 418.0),
        Modal::Feature(FeatureId::Islands) => (620.0, 368.0),
        Modal::Feature(_) => (560.0, 240.0),
        Modal::SetupOptions => (640.0, 444.0),
        Modal::Confirm(d) => {
            let lines: usize = d
                .body
                .lines()
                .map(|l| {
                    let units: usize = l.chars().map(|c| if c >= '\u{2E80}' { 2 } else { 1 }).sum();
                    units.div_ceil(72).max(1)
                })
                .sum();
            let extra = if d.show_delete_data { 54.0 } else { 0.0 };
            let h = (lines as f32 * 19.0 + 160.0 + extra).clamp(244.0, WIN_H - 40.0);
            (620.0, h)
        }
    }
}

pub(crate) fn modal_rect(w: f32, modal: &Modal) -> Box4 {
    let (dw, dh) = modal_dimensions(modal);
    modal_shell(w, dw, dh).0
}

fn segmented_boxes(card: Box4, count: usize) -> Vec<Box4> {
    let gap = 8.0;
    let inner_l = card[0] + 14.0;
    let inner_r = card[2] - 14.0;
    let total_w = inner_r - inner_l;
    let seg_w = (total_w - gap * (count.saturating_sub(1) as f32)) / (count.max(1) as f32);
    let y0 = card[1] + 32.0;
    let y1 = card[3] - 10.0;
    (0..count)
        .map(|i| {
            let x = inner_l + i as f32 * (seg_w + gap);
            [x, y0, x + seg_w, y1]
        })
        .collect()
}

fn taskbar_layout(d: Box4) -> ([Box4; 3], Vec<Box4>, Vec<Box4>) {
    let c0 = [d[0] + 24.0, d[1] + 68.0, d[2] - 24.0, d[1] + 136.0];
    let c1 = [d[0] + 24.0, c0[3] + 10.0, d[2] - 24.0, c0[3] + 78.0];
    let c2 = [d[0] + 24.0, c1[3] + 10.0, d[2] - 24.0, c1[3] + 64.0];
    let edges = segmented_boxes(c0, 2);
    let hides = segmented_boxes(c1, 3);
    ([c0, c1, c2], edges, hides)
}

fn row_cards(d: Box4, top: f32, count: usize, row_h: f32, gap: f32) -> Vec<Box4> {
    (0..count)
        .map(|i| {
            let y = top + i as f32 * (row_h + gap);
            [d[0] + 24.0, y, d[2] - 24.0, y + row_h]
        })
        .collect()
}

fn island_cell_box(d: Box4, idx: usize) -> Box4 {
    let col = (idx / 4) as f32;
    let row = (idx % 4) as f32;
    let gap_x = 12.0;
    let gap_y = 10.0;
    let cell_w = (d[2] - d[0] - 48.0 - gap_x) / 2.0;
    let cell_h = 46.0;
    let x = d[0] + 24.0 + col * (cell_w + gap_x);
    let y = d[1] + 70.0 + row * (cell_h + gap_y);
    [x, y, x + cell_w, y + cell_h]
}

fn setup_folder_boxes(d: Box4) -> (Box4, Box4, Box4) {
    let card = [d[0] + 24.0, d[1] + 68.0, d[2] - 24.0, d[1] + 148.0];
    let browse = [card[2] - 14.0 - 108.0, card[1] + 34.0, card[2] - 14.0, card[3] - 12.0];
    let field = [card[0] + 14.0, card[1] + 34.0, browse[0] - 10.0, card[3] - 12.0];
    (card, field, browse)
}

fn confirm_delete_box(d: Box4, cancel: Box4) -> Box4 {
    [d[0] + 24.0, cancel[1] - 54.0, d[2] - 24.0, cancel[1] - 12.0]
}

fn switch_rect(card: Box4) -> Box4 {
    let cy = (card[1] + card[3]) / 2.0;
    [card[2] - 14.0 - 42.0, cy - 11.5, card[2] - 14.0, cy + 11.5]
}

pub(crate) fn hit_modal(state: &UiState, w: f32, x: f32, y: f32) -> Option<HitId> {
    let (dw, dh) = modal_dimensions(&state.modal);
    if dw <= 0.0 {
        return None;
    }
    let (d, cancel, ok) = modal_shell(w, dw, dh);
    match &state.modal {
        Modal::None => None,
        Modal::Confirm(dlg) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            if pt_in(cancel, x, y) {
                return Some(HitId::ModalCancel);
            }
            if dlg.show_delete_data && pt_in(confirm_delete_box(d, cancel), x, y) {
                return Some(HitId::ModalItem(0));
            }
            None
        }
        Modal::Feature(FeatureId::Taskbar) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            let (cards, edges, hides) = taskbar_layout(d);
            for (i, b) in edges.iter().enumerate() {
                if pt_in(*b, x, y) {
                    return Some(HitId::ModalItem(i));
                }
            }
            for (i, b) in hides.iter().enumerate() {
                if pt_in(*b, x, y) {
                    return Some(HitId::ModalItem(2 + i));
                }
            }
            if pt_in(cards[2], x, y) {
                return Some(HitId::ModalItem(5));
            }
            None
        }
        Modal::Feature(FeatureId::Explorer | FeatureId::TaskManager) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            for (i, card) in row_cards(d, d[1] + 72.0, 1, 56.0, 10.0).into_iter().enumerate() {
                if pt_in(card, x, y) {
                    return Some(HitId::ModalItem(i));
                }
            }
            None
        }
        Modal::Feature(FeatureId::WinTools) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            for (i, card) in row_cards(d, d[1] + 68.0, 3, 46.0, 8.0).into_iter().enumerate() {
                if pt_in(card, x, y) {
                    return Some(HitId::ModalItem(i));
                }
            }
            None
        }
        Modal::Feature(FeatureId::HomePanel) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            for (i, card) in row_cards(d, d[1] + 68.0, 5, 46.0, 8.0).into_iter().enumerate() {
                if pt_in(card, x, y) {
                    return Some(HitId::ModalItem(i));
                }
            }
            None
        }
        Modal::Feature(FeatureId::Islands) => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            for idx in 0..OPTIONAL_ISLANDS.len() {
                if pt_in(island_cell_box(d, idx), x, y) {
                    return Some(HitId::ModalItem(idx));
                }
            }
            None
        }
        Modal::Feature(_) => pt_in(ok, x, y).then_some(HitId::ModalOk),
        Modal::SetupOptions => {
            if pt_in(ok, x, y) {
                return Some(HitId::ModalOk);
            }
            let (_, _, browse) = setup_folder_boxes(d);
            if pt_in(browse, x, y) {
                return Some(HitId::ModalBrowse);
            }
            for (i, card) in row_cards(d, d[1] + 158.0, 4, 46.0, 8.0).into_iter().enumerate() {
                if pt_in(card, x, y) {
                    return Some(HitId::ModalItem(i));
                }
            }
            None
        }
    }
}

pub(crate) fn apply_modal_item(state: &mut UiState, idx: usize) {
    match &state.modal {
        Modal::Feature(FeatureId::Taskbar) => match idx {
            0 => state.selection.taskbar.edge = Edge::Bottom,
            1 => state.selection.taskbar.edge = Edge::Top,
            2 => state.selection.taskbar.hide = Hide::Never,
            3 => state.selection.taskbar.hide = Hide::Covered,
            4 => state.selection.taskbar.hide = Hide::Always,
            5 => state.selection.taskbar.all_screens = !state.selection.taskbar.all_screens,
            _ => {}
        },
        Modal::Feature(FeatureId::Explorer) => {
            if idx == 0 {
                state.selection.explorer.set_default = !state.selection.explorer.set_default;
            }
        }
        Modal::Feature(FeatureId::TaskManager) => {
            if idx == 0 {
                state.selection.task_manager.set_default = !state.selection.task_manager.set_default;
            }
        }
        Modal::Feature(FeatureId::WinTools) => {
            match idx {
                0 => state.selection.wintools.notepad = !state.selection.wintools.notepad,
                1 => state.selection.wintools.calc = !state.selection.wintools.calc,
                2 => state.selection.wintools.player = !state.selection.wintools.player,
                _ => return,
            }
            state.selection.sync_wintools_toggle();
        }
        Modal::Feature(FeatureId::HomePanel) => {
            match idx {
                0 => state.selection.home_panel.media = !state.selection.home_panel.media,
                1 => state.selection.home_panel.timer = !state.selection.home_panel.timer,
                2 => state.selection.home_panel.todo = !state.selection.home_panel.todo,
                3 => state.selection.home_panel.notifications = !state.selection.home_panel.notifications,
                4 => state.selection.home_panel.calendar = !state.selection.home_panel.calendar,
                _ => return,
            }
            state.selection.sync_home_panel_toggle();
        }
        Modal::Feature(FeatureId::Islands) => {
            if let Some(&island) = OPTIONAL_ISLANDS.get(idx) {
                let next = !state.selection.islands.get(island);
                state.selection.islands.set(island, next);
                state.selection.sync_islands_toggle();
            }
        }
        Modal::SetupOptions => match idx {
            0 => state.options.autostart = !state.options.autostart,
            1 => state.options.start_menu_shortcut = !state.options.start_menu_shortcut,
            2 => state.options.desktop_shortcut = !state.options.desktop_shortcut,
            3 => state.options.launch_after = !state.options.launch_after,
            _ => {}
        },
        Modal::Confirm(d) if d.show_delete_data && idx == 0 => {
            state.options.delete_data_on_uninstall = !state.options.delete_data_on_uninstall;
        }
        _ => {}
    }
}

pub(crate) fn pick_install_folder(hwnd: HWND, current: &Path) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        let title = HSTRING::from(i18n::tr("Choose Smooth install folder"));
        let _ = dialog.SetTitle(&title);
        if current.is_dir() {
            let cur_h = HSTRING::from(current.as_os_str());
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&cur_h, None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        dialog.Show(Some(WinHwnd(hwnd))).ok()?;
        let result = dialog.GetResult().ok()?;
        let raw = result.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let chosen = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as _));
        chosen
    }
}

pub(crate) unsafe fn paint_modal(ui: &Ui, state: &UiState, w: f32) {
    if matches!(state.modal, Modal::None) {
        return;
    }
    let (dw, dh) = modal_dimensions(&state.modal);
    let (d, cancel, ok) = modal_shell(w, dw, dh);
    let hot = |id: HitId| state.hover == Some(id);

    unsafe {
        ui.shape([0.0, 0.0, w, WIN_H + 1.0], 0.0, argb(0, 160));
        ui.shape([d[0] - 2.0, d[1] + 6.0, d[2] + 2.0, d[3] + 10.0], 11.0, argb(0, 110));
        ui.round(d, 9.0, PANEL, BORDER);
        let stripe_c = match &state.modal {
            Modal::Confirm(dlg) if dlg.danger => BAD,
            _ => ACCENT,
        };
        ui.shape([d[0] + 8.0, d[1] + 1.0, d[2] - 8.0, d[1] + 4.0], 1.5, argb(stripe_c, 255));

        match &state.modal {
            Modal::None => {}
            Modal::Confirm(dlg) => paint_confirm(ui, state, dlg, d, cancel, ok, hot),
            Modal::Feature(id) => paint_feature_modal(ui, state, *id, d, ok, hot),
            Modal::SetupOptions => paint_setup_options(ui, state, d, ok, hot),
        }
    }
}

unsafe fn paint_confirm(ui: &Ui, state: &UiState, dlg: &ConfirmDialog, d: Box4, cancel: Box4, ok: Box4, hot: impl Fn(HitId) -> bool) {
    unsafe {
        let title_l = if dlg.danger {
            ui.icon("\u{E7BA}", [d[0] + 24.0, d[1] + 20.0, d[0] + 52.0, d[1] + 52.0], 20.0, 400, WARN, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            d[0] + 56.0
        } else {
            d[0] + 24.0
        };
        ui.text(&dlg.title, [title_l, d[1] + 20.0, d[2] - 24.0, d[1] + 52.0], 17.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        let body_bottom = if dlg.show_delete_data { confirm_delete_box(d, cancel)[1] - 12.0 } else { cancel[1] - 16.0 };
        ui.text(&dlg.body, [d[0] + 24.0, d[1] + 62.0, d[2] - 24.0, body_bottom], 13.0, 400, SOFT, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);

        if dlg.show_delete_data {
            let row = confirm_delete_box(d, cancel);
            let is_hot = hot(HitId::ModalItem(0));
            ui.round(row, 6.0, if is_hot { CARD_HOT } else { CARD }, if is_hot { rgb(82, 98, 122) } else { BORDER });
            let cy = (row[1] + row[3]) / 2.0;
            let cb = [row[0] + 12.0, cy - 9.0, row[0] + 30.0, cy + 9.0];
            checkbox(ui, cb, state.options.delete_data_on_uninstall, is_hot);
            ui.text(
                i18n::tr("Also delete personal settings, notes, and lists"),
                [row[0] + 40.0, row[1], row[2] - 12.0, row[3]],
                12.5,
                500,
                TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        button(ui, cancel, i18n::tr("Cancel"), BtnKind::Secondary, hot(HitId::ModalCancel));
        button(ui, ok, &dlg.ok_label, if dlg.danger { BtnKind::Danger } else { BtnKind::Primary }, hot(HitId::ModalOk));
    }
}

unsafe fn paint_segmented_row(ui: &Ui, card: Box4, label: &str, choices: &[(&str, bool, HitId)], boxes: &[Box4], hot: &impl Fn(HitId) -> bool) {
    unsafe {
        ui.round(card, 7.0, CARD, BORDER);
        ui.text(label, [card[0] + 14.0, card[1] + 8.0, card[2] - 14.0, card[1] + 28.0], 12.5, 600, DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        for (&(text, active, hit_id), &b) in choices.iter().zip(boxes.iter()) {
            let is_hot = hot(hit_id);
            let (fill, line, fg, wt) = if active {
                (if is_hot { lerp(ACCENT, rgb(255, 255, 255), 0.12) } else { ACCENT }, ACCENT, ON_ACCENT, 700)
            } else {
                (if is_hot { rgb(46, 56, 74) } else { rgb(25, 31, 42) }, if is_hot { rgb(90, 108, 134) } else { BORDER }, TEXT, 500)
            };
            ui.round(b, 5.0, fill, line);
            ui.text(text, [b[0] + 6.0, b[1], b[2] - 6.0, b[3]], 12.5, wt, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
    }
}

unsafe fn paint_toggle_row(ui: &Ui, card: Box4, label: &str, on: bool, is_hot: bool, dim: bool) {
    unsafe {
        let fill = if is_hot { CARD_HOT } else { CARD };
        let line = if is_hot { rgb(82, 98, 122) } else { BORDER };
        ui.round(card, 7.0, fill, line);
        let sw = switch_rect(card);
        ui.text(label, [card[0] + 14.0, card[1], sw[0] - 12.0, card[3]], 13.5, 500, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        switch(ui, sw, on, dim);
    }
}

unsafe fn paint_feature_modal(ui: &Ui, state: &UiState, id: FeatureId, d: Box4, ok: Box4, hot: impl Fn(HitId) -> bool) {
    unsafe {
        ui.text(id.title(), [d[0] + 24.0, d[1] + 20.0, d[2] - 24.0, d[1] + 52.0], 17.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        match id {
            FeatureId::Taskbar => {
                let (cards, edges, hides) = taskbar_layout(d);
                paint_segmented_row(
                    ui,
                    cards[0],
                    i18n::tr("Bar edge"),
                    &[(i18n::tr("Bottom"), state.selection.taskbar.edge == Edge::Bottom, HitId::ModalItem(0)), (i18n::tr("Top"), state.selection.taskbar.edge == Edge::Top, HitId::ModalItem(1))],
                    &edges,
                    &hot,
                );
                paint_segmented_row(
                    ui,
                    cards[1],
                    i18n::tr("Auto-hide bar"),
                    &[
                        (i18n::tr("Never"), state.selection.taskbar.hide == Hide::Never, HitId::ModalItem(2)),
                        (i18n::tr("When covered"), state.selection.taskbar.hide == Hide::Covered, HitId::ModalItem(3)),
                        (i18n::tr("Always"), state.selection.taskbar.hide == Hide::Always, HitId::ModalItem(4)),
                    ],
                    &hides,
                    &hot,
                );
                paint_toggle_row(ui, cards[2], i18n::tr("Show bar on all monitors"), state.selection.taskbar.all_screens, hot(HitId::ModalItem(5)), state.busy);
            }
            FeatureId::Explorer => {
                let cards = row_cards(d, d[1] + 72.0, 1, 56.0, 10.0);
                paint_toggle_row(ui, cards[0], i18n::tr("Set as default file manager (Win+E & folders)"), state.selection.explorer.set_default, hot(HitId::ModalItem(0)), state.busy);
            }
            FeatureId::TaskManager => {
                let cards = row_cards(d, d[1] + 72.0, 1, 56.0, 10.0);
                paint_toggle_row(ui, cards[0], i18n::tr("Set as default Task Manager (Ctrl+Shift+Esc)"), state.selection.task_manager.set_default, hot(HitId::ModalItem(0)), state.busy);
            }
            FeatureId::WinTools => {
                let labels = wintools_labels();
                let vals = [state.selection.wintools.notepad, state.selection.wintools.calc, state.selection.wintools.player];
                let cards = row_cards(d, d[1] + 68.0, 3, 46.0, 8.0);
                for (i, ((card, label), on)) in cards.into_iter().zip(labels).zip(vals).enumerate() {
                    paint_toggle_row(ui, card, label, on, hot(HitId::ModalItem(i)), state.busy);
                }
            }
            FeatureId::HomePanel => {
                let labels = home_panel_labels();
                let vals = [
                    state.selection.home_panel.media,
                    state.selection.home_panel.timer,
                    state.selection.home_panel.todo,
                    state.selection.home_panel.notifications,
                    state.selection.home_panel.calendar,
                ];
                let cards = row_cards(d, d[1] + 68.0, 5, 46.0, 8.0);
                for (i, ((card, label), on)) in cards.into_iter().zip(labels).zip(vals).enumerate() {
                    paint_toggle_row(ui, card, label, on, hot(HitId::ModalItem(i)), state.busy);
                }
            }
            FeatureId::Islands => {
                for (idx, island) in OPTIONAL_ISLANDS.into_iter().enumerate() {
                    let cell = island_cell_box(d, idx);
                    let checked = state.selection.islands.get(island);
                    let is_hot = hot(HitId::ModalItem(idx));
                    let fill = if is_hot { CARD_HOT } else { CARD };
                    let line = if checked {
                        lerp(ACCENT, fill, 0.42)
                    } else if is_hot {
                        rgb(86, 102, 126)
                    } else {
                        BORDER
                    };
                    ui.round(cell, 7.0, fill, line);

                    let cy = (cell[1] + cell[3]) / 2.0;
                    let cb = [cell[0] + 14.0, cy - 9.0, cell[0] + 32.0, cy + 9.0];
                    checkbox(ui, cb, checked, is_hot);
                    ui.text(
                        island_label(island),
                        [cell[0] + 44.0, cell[1], cell[2] - 12.0, cell[3]],
                        13.5,
                        if checked { 600 } else { 500 },
                        TEXT,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
            }
            _ => {}
        }

        button(ui, ok, i18n::tr("Done"), BtnKind::Primary, hot(HitId::ModalOk));
    }
}

unsafe fn paint_setup_options(ui: &Ui, state: &UiState, d: Box4, ok: Box4, hot: impl Fn(HitId) -> bool) {
    unsafe {
        ui.text(i18n::tr("Setup options"), [d[0] + 24.0, d[1] + 20.0, d[2] - 24.0, d[1] + 52.0], 17.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        let (folder_card, field, browse) = setup_folder_boxes(d);
        ui.round(folder_card, 7.0, CARD, BORDER);
        ui.text(
            i18n::tr("Install folder"),
            [folder_card[0] + 14.0, folder_card[1] + 8.0, folder_card[2] - 14.0, folder_card[1] + 28.0],
            12.5,
            600,
            DIM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        ui.round(field, 5.0, rgb(18, 22, 31), BORDER);
        let path_str = state.options.install_dir.to_string_lossy();
        ui.text(&path_str, [field[0] + 10.0, field[1], field[2] - 10.0, field[3]], 12.5, 400, SOFT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_PATH_ELLIPSIS);
        button(ui, browse, i18n::tr("Change…"), BtnKind::Secondary, hot(HitId::ModalBrowse));

        let labels = setup_option_labels();
        let vals = [state.options.autostart, state.options.start_menu_shortcut, state.options.desktop_shortcut, state.options.launch_after];
        let cards = row_cards(d, d[1] + 158.0, 4, 46.0, 8.0);
        for (i, ((card, label), on)) in cards.into_iter().zip(labels).zip(vals).enumerate() {
            paint_toggle_row(ui, card, label, on, hot(HitId::ModalItem(i)), state.busy);
        }

        button(ui, ok, i18n::tr("Done"), BtnKind::Primary, hot(HitId::ModalOk));
    }
}

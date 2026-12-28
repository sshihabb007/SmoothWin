use super::draw::BtnKind;
use super::lang::{self, WM_LANG_DONE};
use super::layout::{context_link_box, gear_box, lang_box, part_box, primary_box, pt_in, secondary_box, setup_opts_box, tertiary_box};
use super::modals::{apply_modal_item, hit_modal, modal_rect, pick_install_folder};
use super::paint::{paint_hwnd, scale_for};
use super::{ConfirmAction, ConfirmDialog, HitId, Modal, Page, TRIAL_RESULT, UI_STATE, UiState, WM_DONE, WM_PROGRESS, WM_TRIAL_DONE, WORKER_EVENTS, WORKER_REPORT};
use crate::engine::{self, ProgressEvent};
use crate::features::{FeatureAction, FeatureId, PlanKind};
use crate::i18n::{self, Lang};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::thread;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetClientRect, HTCLIENT, IDC_ARROW, IDC_HAND, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
    SetCursor, SetTimer, SetWindowPos, ShowWindow, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_TIMER,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

fn logical_cursor(hwnd: HWND, lp: LPARAM) -> (f32, f32, f32) {
    unsafe {
        let s = scale_for(Some(hwnd));
        let x = ((lp & 0xFFFF) as i16 as f32) / s;
        let y = (((lp >> 16) & 0xFFFF) as i16 as f32) / s;
        let mut rc: RECT = zeroed();
        GetClientRect(hwnd, &mut rc);
        (x, y, rc.right as f32 / s)
    }
}

fn hit_test(state: &UiState, w: f32, x: f32, y: f32) -> Option<HitId> {
    if !matches!(state.modal, Modal::None) {
        return hit_modal(state, w, x, y);
    }
    if state.busy {
        return None;
    }

    let secondary = state.secondary_button();
    let tertiary = state.tertiary_button();
    if pt_in(lang_box(secondary.is_some(), tertiary.is_some()), x, y) {
        return Some(HitId::LangBtn);
    }

    match state.page {
        Page::Choosing => {
            if !state.update_mode {
                for id in FeatureId::ALL {
                    if id.has_settings() && pt_in(gear_box(id), x, y) {
                        return Some(HitId::Gear(id));
                    }
                }
            }
            for id in FeatureId::ALL {
                if pt_in(part_box(id), x, y) {
                    if !state.update_mode {
                        return Some(HitId::Feature(id));
                    }
                    return None;
                }
            }
            if !state.update_mode {
                if pt_in(setup_opts_box(), x, y) {
                    return Some(HitId::SetupOpts);
                }
                if pt_in(context_link_box(), x, y) {
                    return Some(HitId::ContextLink);
                }
            }
            if let Some((id, _)) = secondary
                && pt_in(secondary_box(), x, y)
            {
                return Some(id);
            }
            let (_, kind) = state.primary_button();
            if kind != BtnKind::Disabled && pt_in(primary_box(), x, y) {
                return Some(HitId::Primary);
            }
            None
        }
        Page::Done => {
            for id in FeatureId::ALL {
                if pt_in(part_box(id), x, y) {
                    let failed = state.results.iter().any(|r| r.feature == Some(id) && r.error.is_some());
                    if failed {
                        return Some(HitId::Feature(id));
                    }
                }
            }
            if let Some((id, _)) = tertiary
                && pt_in(tertiary_box(), x, y)
            {
                return Some(id);
            }
            if let Some((id, _)) = secondary
                && pt_in(secondary_box(), x, y)
            {
                return Some(id);
            }
            if pt_in(primary_box(), x, y) {
                return Some(HitId::Primary);
            }
            None
        }
        Page::Working => None,
    }
}

pub(crate) fn build_uninstall_confirm() -> ConfirmDialog {
    ConfirmDialog {
        title: i18n::tr("Confirm removal").to_string(),
        body: i18n::tr("Remove Smooth from this computer? Your personal config and lists will be kept unless you delete them.").to_string(),
        ok_label: i18n::tr("Remove").to_string(),
        danger: true,
        action: ConfirmAction::UninstallAll,
        show_delete_data: true,
    }
}

fn build_apply_confirm(state: &UiState) -> ConfirmDialog {
    let plan = state.current_plan();
    let mut lines = Vec::new();
    if !plan.to_install.is_empty() {
        let names: Vec<&str> = plan.to_install.iter().map(|f| f.title()).collect();
        lines.push(i18n::tr_fmt("Will install: {}", &[&names.join(", ")]));
    }
    if !plan.to_update.is_empty() {
        let names: Vec<&str> = plan.to_update.iter().map(|f| f.title()).collect();
        lines.push(i18n::tr_fmt("Will update: {}", &[&names.join(", ")]));
    }
    if !plan.to_remove.is_empty() {
        let names: Vec<&str> = plan.to_remove.iter().map(|f| f.title()).collect();
        lines.push(i18n::tr_fmt("Will remove: {}", &[&names.join(", ")]));
    }
    if state.selection.is_enabled(FeatureId::Taskbar) && (plan.action(FeatureId::Taskbar) == FeatureAction::Install || plan.action(FeatureId::Taskbar) == FeatureAction::Update) {
        lines.push(String::new());
        lines.push(i18n::tr("Taskbar replacement can always be undone by exiting Smooth or running smooth.exe --restore.").to_string());
    }
    lines.push(String::new());
    lines.push(format!("{}: {}", i18n::tr("Install folder"), state.options.install_dir.display()));

    let (title, ok_label, danger) = match plan.kind {
        PlanKind::Install => (i18n::tr("Confirm changes"), i18n::tr("Install"), false),
        PlanKind::Update => (i18n::tr("Update Smooth"), i18n::tr("Update"), false),
        PlanKind::Uninstall => return build_uninstall_confirm(),
        PlanKind::Apply if plan.to_install.is_empty() && plan.to_update.is_empty() && !plan.to_remove.is_empty() => (i18n::tr("Confirm removal"), i18n::tr("Remove"), true),
        _ => (i18n::tr("Confirm changes"), i18n::tr("Apply"), false),
    };

    ConfirmDialog { title: title.to_string(), body: lines.join("\n"), ok_label: ok_label.to_string(), danger, action: ConfirmAction::ExecutePlan, show_delete_data: false }
}

fn start_worker(hwnd: HWND, action: ConfirmAction) {
    let (snapshot, selection, options, plan, lang_code) = UI_STATE.with_borrow_mut(|state| {
        let plan = match action {
            ConfirmAction::ExecutePlan => state.current_plan(),
            ConfirmAction::UninstallAll => crate::features::Plan::uninstall(&state.snapshot),
        };
        let steps: Vec<(FeatureId, FeatureAction)> = FeatureId::ALL
            .into_iter()
            .filter_map(|id| match plan.action(id) {
                FeatureAction::Unchanged => None,
                act => Some((id, act)),
            })
            .collect();

        state.busy = true;
        state.removing_all = matches!(action, ConfirmAction::UninstallAll) || plan.kind == PlanKind::Uninstall;
        state.page = Page::Working;
        state.modal = Modal::None;
        state.hover = None;
        state.status_msg = None;
        state.job_steps = steps;
        state.step_index = 0;
        state.step_total = state.job_steps.len().max(1);
        state.active_feature = None;
        state.results.clear();
        state.last_report = None;

        (state.snapshot.clone(), state.selection.clone(), state.options.clone(), plan, i18n::current().code().to_string())
    });

    if let Ok(mut evs) = WORKER_EVENTS.lock() {
        evs.clear();
    }
    if let Ok(mut rep) = WORKER_REPORT.lock() {
        *rep = None;
    }

    unsafe {
        SetTimer(hwnd, 1, 40, None);
        InvalidateRect(hwnd, null(), 0);
    }

    let hwnd_raw = hwnd as usize;
    thread::spawn(move || {
        let mut on_progress = |ev: ProgressEvent| {
            if let Ok(mut q) = WORKER_EVENTS.lock() {
                q.push(ev);
            }
            unsafe {
                PostMessageW(hwnd_raw as HWND, WM_PROGRESS, 0, 0);
            }
        };
        let report = match action {
            ConfirmAction::ExecutePlan => engine::execute_plan(&snapshot, &selection, &options, &plan, Some(&lang_code), &mut on_progress),
            ConfirmAction::UninstallAll => engine::uninstall(&options.install_dir, &snapshot.data_dir, &options, &mut on_progress),
        };
        if let Ok(mut slot) = WORKER_REPORT.lock() {
            *slot = Some(report);
        }
        unsafe {
            PostMessageW(hwnd_raw as HWND, WM_DONE, 0, 0);
        }
    });
}

fn start_trial(hwnd: HWND) {
    let already = UI_STATE.with_borrow_mut(|state| {
        if state.trial_running {
            state.status_msg = Some((i18n::tr("Smooth is already running in trial mode.").to_string(), true));
            true
        } else {
            state.trial_running = true;
            state.status_msg = None;
            false
        }
    });
    if already {
        unsafe { InvalidateRect(hwnd, null(), 0) };
        return;
    }
    unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
    let hwnd_raw = hwnd as usize;
    thread::spawn(move || {
        let res = engine::run_trial_blocking();
        if let Ok(mut slot) = TRIAL_RESULT.lock() {
            *slot = Some(res);
        }
        unsafe {
            PostMessageW(hwnd_raw as HWND, WM_TRIAL_DONE, 0, 0);
        }
    });
}

fn handle_click(hwnd: HWND, id: HitId) {
    let modal_active = UI_STATE.with_borrow(|s| !matches!(s.modal, Modal::None));
    if modal_active {
        match id {
            HitId::ModalCancel => {
                UI_STATE.with_borrow_mut(|s| {
                    s.modal = Modal::None;
                    s.hover = None;
                });
                unsafe { InvalidateRect(hwnd, null(), 0) };
            }
            HitId::ModalOk => {
                let confirm_act = UI_STATE.with_borrow_mut(|s| {
                    let act = match &s.modal {
                        Modal::Confirm(d) => Some(d.action),
                        _ => None,
                    };
                    if act.is_none() {
                        s.modal = Modal::None;
                        s.hover = None;
                    }
                    act
                });
                if let Some(act) = confirm_act {
                    start_worker(hwnd, act);
                } else {
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
            }
            HitId::ModalBrowse => {
                let cur_dir = UI_STATE.with_borrow(|s| s.options.install_dir.clone());
                if let Some(chosen) = pick_install_folder(hwnd, &cur_dir) {
                    UI_STATE.with_borrow_mut(|s| {
                        s.options.install_dir = chosen;
                    });
                }
                unsafe { InvalidateRect(hwnd, null(), 0) };
            }
            HitId::ModalItem(idx) => {
                UI_STATE.with_borrow_mut(|s| apply_modal_item(s, idx));
                unsafe { InvalidateRect(hwnd, null(), 0) };
            }
            _ => {}
        }
        return;
    }

    let is_busy = UI_STATE.with_borrow(|s| s.busy);
    if is_busy {
        return;
    }

    match id {
        HitId::LangBtn => {
            let (has_sec, has_ter) = UI_STATE.with_borrow(|s| (s.secondary_button().is_some(), s.tertiary_button().is_some()));
            let anchor = lang_box(has_sec, has_ter);
            UI_STATE.with_borrow_mut(|s| s.hover = None);
            unsafe {
                lang::open_lang_list(hwnd, anchor, scale_for(Some(hwnd)));
                InvalidateRect(hwnd, null(), 0);
            }
        }
        HitId::SetupOpts => {
            UI_STATE.with_borrow_mut(|s| {
                s.modal = Modal::SetupOptions;
                s.hover = None;
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        HitId::Gear(feat) => {
            UI_STATE.with_borrow_mut(|s| {
                s.modal = Modal::Feature(feat);
                s.hover = None;
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        HitId::Feature(feat) => {
            UI_STATE.with_borrow_mut(|s| {
                if s.page == Page::Choosing && !s.update_mode {
                    s.selection.toggle(feat);
                    s.status_msg = None;
                }
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        HitId::ContextLink => {
            let installed = UI_STATE.with_borrow(|s| s.snapshot.is_installed());
            if installed {
                UI_STATE.with_borrow_mut(|s| {
                    s.modal = Modal::Confirm(build_uninstall_confirm());
                    s.hover = None;
                });
                unsafe { InvalidateRect(hwnd, null(), 0) };
            } else {
                start_trial(hwnd);
            }
        }
        HitId::Tertiary => {
            UI_STATE.with_borrow_mut(|s| {
                if s.page == Page::Done {
                    s.reset_to_choosing();
                }
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        HitId::Secondary => {
            enum SecAct {
                None,
                BackFromUpdate,
                EnterUpdate,
                BackToOptions,
                Launch(std::path::PathBuf),
            }
            let act = UI_STATE.with_borrow(|s| match s.page {
                Page::Choosing if s.update_mode => SecAct::BackFromUpdate,
                Page::Choosing if s.snapshot.any_stale() => SecAct::EnterUpdate,
                Page::Done if s.snapshot.is_installed() => SecAct::Launch(s.options.install_dir.clone()),
                Page::Done => SecAct::BackToOptions,
                _ => SecAct::None,
            });
            match act {
                SecAct::BackFromUpdate => {
                    UI_STATE.with_borrow_mut(|s| {
                        s.update_mode = false;
                        s.hover = None;
                    });
                }
                SecAct::EnterUpdate => {
                    UI_STATE.with_borrow_mut(|s| {
                        s.update_mode = true;
                        s.status_msg = None;
                        s.hover = None;
                    });
                }
                SecAct::BackToOptions => {
                    UI_STATE.with_borrow_mut(|s| s.reset_to_choosing());
                }
                SecAct::Launch(dir) => {
                    if let Err(e) = engine::launch_smooth(&dir) {
                        UI_STATE.with_borrow_mut(|s| {
                            s.status_msg = Some((i18n::tr_fmt("Error: {}", &[&e]), false));
                        });
                    }
                }
                SecAct::None => {}
            }
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        HitId::Primary => {
            enum PriAct {
                None,
                Close,
                EnterUpdate,
                Confirm(ConfirmDialog),
            }
            let act = UI_STATE.with_borrow(|s| match s.page {
                Page::Done => PriAct::Close,
                Page::Choosing if !s.update_mode && s.current_plan().kind == PlanKind::Update => PriAct::EnterUpdate,
                Page::Choosing => {
                    if s.primary_button().1 == BtnKind::Disabled {
                        PriAct::None
                    } else {
                        PriAct::Confirm(build_apply_confirm(s))
                    }
                }
                Page::Working => PriAct::None,
            });
            match act {
                PriAct::Close => unsafe {
                    DestroyWindow(hwnd);
                },
                PriAct::EnterUpdate => {
                    UI_STATE.with_borrow_mut(|s| {
                        s.update_mode = true;
                        s.status_msg = None;
                        s.hover = None;
                    });
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
                PriAct::Confirm(dlg) => {
                    UI_STATE.with_borrow_mut(|s| {
                        s.modal = Modal::Confirm(dlg);
                        s.hover = None;
                    });
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
                PriAct::None => {}
            }
        }
        HitId::ModalOk | HitId::ModalCancel | HitId::ModalItem(_) | HitId::ModalBrowse => {}
    }
}

pub(crate) unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                UI_STATE.with_borrow(|state| paint_hwnd(hwnd, state));
                0
            }
            WM_ERASEBKGND => 1,
            WM_MOUSEMOVE => {
                let (x, y, w) = logical_cursor(hwnd, lp);
                let changed = UI_STATE.with_borrow_mut(|state| {
                    let next = hit_test(state, w, x, y);
                    if next != state.hover {
                        state.hover = next;
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    InvalidateRect(hwnd, null(), 0);
                }
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                0
            }
            WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
                let has_hover = UI_STATE.with_borrow(|s| s.hover.is_some());
                SetCursor(LoadCursorW(null_mut(), if has_hover { IDC_HAND } else { IDC_ARROW }));
                1
            }
            WM_MOUSELEAVE => {
                let changed = UI_STATE.with_borrow_mut(|s| s.hover.take().is_some());
                if changed {
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_LBUTTONUP => {
                let (x, y, w) = logical_cursor(hwnd, lp);
                let hit = UI_STATE.with_borrow(|s| hit_test(s, w, x, y));
                if let Some(id) = hit {
                    handle_click(hwnd, id);
                } else {
                    let dismissed = UI_STATE.with_borrow_mut(|s| {
                        if !matches!(s.modal, Modal::None) && !pt_in(modal_rect(w, &s.modal), x, y) {
                            s.modal = Modal::None;
                            s.hover = None;
                            true
                        } else {
                            false
                        }
                    });
                    if dismissed {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                0
            }
            WM_KEYDOWN => {
                let key = wp as u16;
                if key == VK_ESCAPE {
                    let closed = UI_STATE.with_borrow_mut(|s| {
                        if !matches!(s.modal, Modal::None) {
                            s.modal = Modal::None;
                            s.hover = None;
                            true
                        } else {
                            false
                        }
                    });
                    if closed {
                        InvalidateRect(hwnd, null(), 0);
                    }
                } else if key == VK_RETURN {
                    let action = UI_STATE.with_borrow(|s| match &s.modal {
                        Modal::Confirm(d) if !d.danger => Some(d.action),
                        _ => None,
                    });
                    if let Some(act) = action {
                        start_worker(hwnd, act);
                    }
                }
                0
            }
            WM_LANG_DONE => {
                if let Some(&chosen) = Lang::ALL.get(wp) {
                    i18n::set(chosen);
                    UI_STATE.with_borrow_mut(|s| {
                        let _ = engine::persist_language(&s.snapshot.data_dir, chosen);
                        s.status_msg = Some((i18n::tr("Language switched.").to_string(), true));
                    });
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_PROGRESS => {
                let events: Vec<ProgressEvent> = WORKER_EVENTS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
                if !events.is_empty() {
                    UI_STATE.with_borrow_mut(|state| {
                        for ev in events {
                            match ev {
                                ProgressEvent::Preparing => {}
                                ProgressEvent::StepStarted { feature, index, total, .. } => {
                                    state.active_feature = feature;
                                    state.step_index = index;
                                    state.step_total = total.max(1);
                                }
                                ProgressEvent::StepFinished { feature, action, error } => {
                                    state.results.push(engine::StepOutcome { feature, action, error });
                                }
                            }
                        }
                    });
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_DONE => {
                KillTimer(hwnd, 1);
                let report = WORKER_REPORT.lock().ok().and_then(|mut r| r.take());
                UI_STATE.with_borrow_mut(|state| {
                    state.busy = false;
                    state.active_feature = None;
                    state.page = Page::Done;
                    state.hover = None;
                    if let Some(rep) = report {
                        state.results = rep.outcomes.clone();
                        let dir = rep.install_dir.clone();
                        let data = rep.data_dir.clone();
                        state.snapshot = engine::detect(Some(&dir), Some(&data));
                        state.selection = state.snapshot.initial_selection();
                        state.last_report = Some(rep);
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_TRIAL_DONE => {
                let res = TRIAL_RESULT.lock().ok().and_then(|mut r| r.take());
                UI_STATE.with_borrow_mut(|state| {
                    state.trial_running = false;
                    if let Some(r) = res {
                        state.status_msg = Some(match r {
                            Ok(m) => (m, true),
                            Err(e) => (i18n::tr_fmt("Error: {}", &[&e]), false),
                        });
                    }
                });
                ShowWindow(hwnd, SW_RESTORE);
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_TIMER if wp == 1 => {
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_DPICHANGED => {
                let suggested = lp as *const RECT;
                if !suggested.is_null() {
                    let r = *suggested;
                    SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_CLOSE => {
                let busy = UI_STATE.with_borrow(|s| s.busy);
                if busy {
                    0
                } else {
                    DestroyWindow(hwnd);
                    0
                }
            }
            WM_DESTROY => {
                lang::close_if_open();
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

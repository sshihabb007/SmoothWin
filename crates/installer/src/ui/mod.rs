mod art;
mod desk;
mod draw;
mod input;
mod lang;
mod layout;
mod modals;
mod paint;
mod render;

pub use render::render_preview;

use crate::engine::{self, ApplyReport, ProgressEvent, StepOutcome};
use crate::features::{FeatureAction, FeatureId, FeatureSelection, InstallSnapshot, Plan, PlanKind, SetupOptions};
use crate::i18n;
use draw::{BtnKind, HEAD, wide};
use input::{build_uninstall_confirm, wnd_proc};
use layout::{WIN_H, WIN_W};
use paint::scale_for;
use smooth_core::config::Config;
use std::cell::RefCell;
use std::mem::zeroed;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CreateWindowExW, DispatchMessageW, GetMessageW, GetSystemMetrics, ICON_BIG, ICON_SMALL, IDC_ARROW, IMAGE_ICON, LR_SHARED, LoadCursorW, LoadImageW, MSG, RegisterClassW,
    SM_CXICON, SM_CXSMICON, SPI_GETWORKAREA, SW_SHOW, SendMessageW, ShowWindow, SystemParametersInfoW, TranslateMessage, WM_APP, WM_SETICON, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU,
};

pub(crate) const WM_PROGRESS: u32 = WM_APP + 2;
pub(crate) const WM_DONE: u32 = WM_APP + 3;
pub(crate) const WM_TRIAL_DONE: u32 = WM_APP + 4;

const DWMWA_USE_IMMERSIVE_DARK_MODE_OLD: u32 = 19;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_CAPTION_COLOR: u32 = 35;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Choosing,
    Working,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitId {
    Feature(FeatureId),
    Gear(FeatureId),
    SetupOpts,
    ContextLink,
    LangBtn,
    Primary,
    Secondary,
    Tertiary,
    ModalOk,
    ModalCancel,
    ModalItem(usize),
    ModalBrowse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    ExecutePlan,
    UninstallAll,
}

pub(crate) struct ConfirmDialog {
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) ok_label: String,
    pub(crate) danger: bool,
    pub(crate) action: ConfirmAction,
    pub(crate) show_delete_data: bool,
}

pub(crate) enum Modal {
    None,
    Feature(FeatureId),
    SetupOptions,
    Confirm(ConfirmDialog),
}

pub(crate) struct UiState {
    pub(crate) page: Page,
    pub(crate) update_mode: bool,
    pub(crate) snapshot: InstallSnapshot,
    pub(crate) selection: FeatureSelection,
    pub(crate) options: SetupOptions,
    pub(crate) hover: Option<HitId>,
    pub(crate) modal: Modal,
    pub(crate) status_msg: Option<(String, bool)>,
    pub(crate) busy: bool,
    pub(crate) removing_all: bool,
    pub(crate) trial_running: bool,
    pub(crate) job_steps: Vec<(FeatureId, FeatureAction)>,
    pub(crate) active_feature: Option<FeatureId>,
    pub(crate) step_index: usize,
    pub(crate) step_total: usize,
    pub(crate) results: Vec<StepOutcome>,
    pub(crate) last_report: Option<ApplyReport>,
    pub(crate) preview_mode: bool,
}

impl UiState {
    pub(crate) fn new(snapshot: InstallSnapshot) -> Self {
        let selection = snapshot.initial_selection();
        let options = snapshot.initial_setup_options();
        Self {
            page: Page::Choosing,
            update_mode: false,
            snapshot,
            selection,
            options,
            hover: None,
            modal: Modal::None,
            status_msg: None,
            busy: false,
            removing_all: false,
            trial_running: false,
            job_steps: Vec::new(),
            active_feature: None,
            step_index: 0,
            step_total: 0,
            results: Vec::new(),
            last_report: None,
            preview_mode: false,
        }
    }

    pub(crate) fn reset_to_choosing(&mut self) {
        self.snapshot = engine::detect(Some(&self.options.install_dir), Some(&self.snapshot.data_dir));
        self.selection = self.snapshot.initial_selection();
        self.options = self.snapshot.initial_setup_options();
        self.page = Page::Choosing;
        self.update_mode = false;
        self.hover = None;
        self.modal = Modal::None;
        self.status_msg = None;
        self.removing_all = false;
        self.results.clear();
        self.last_report = None;
    }

    pub(crate) fn current_plan(&self) -> Plan {
        Plan::compute(&self.snapshot, &self.selection, &self.options, self.update_mode)
    }

    pub(crate) fn primary_button(&self) -> (String, BtnKind) {
        match self.page {
            Page::Done => (i18n::tr("Close").to_string(), BtnKind::Primary),
            Page::Working => (String::new(), BtnKind::Disabled),
            Page::Choosing if self.update_mode => {
                let n = self.current_plan().to_update.len();
                if n == 0 { (i18n::tr("Up to date").to_string(), BtnKind::Disabled) } else { (i18n::tr_fmt("Update ({})", &[&n.to_string()]), BtnKind::Primary) }
            }
            Page::Choosing => {
                let plan = self.current_plan();
                match plan.kind {
                    PlanKind::UpToDate if !self.snapshot.is_installed() => (i18n::tr("Nothing selected").to_string(), BtnKind::Disabled),
                    PlanKind::UpToDate => (i18n::tr("Up to date").to_string(), BtnKind::Disabled),
                    PlanKind::Update => (i18n::tr("Update…").to_string(), BtnKind::Primary),
                    PlanKind::Install => (i18n::tr_fmt("Install ({})", &[&plan.to_install.len().to_string()]), BtnKind::Primary),
                    PlanKind::Uninstall => (i18n::tr("Remove Smooth").to_string(), BtnKind::Danger),
                    PlanKind::Apply => match (plan.to_remove.len(), plan.to_install.len()) {
                        (r, a) if r > 0 && a > 0 => (i18n::tr_fmt("Apply +{} −{}", &[&a.to_string(), &r.to_string()]), BtnKind::Primary),
                        (r, 0) if plan.to_update.is_empty() => (i18n::tr_fmt("Remove ({})", &[&r.to_string()]), BtnKind::Danger),
                        (0, a) if plan.to_update.is_empty() => (i18n::tr_fmt("Install ({})", &[&a.to_string()]), BtnKind::Primary),
                        _ => (i18n::tr("Apply changes").to_string(), BtnKind::Primary),
                    },
                }
            }
        }
    }

    pub(crate) fn secondary_button(&self) -> Option<(HitId, &'static str)> {
        match self.page {
            Page::Done => {
                if self.snapshot.is_installed() {
                    Some((HitId::Secondary, i18n::tr("Launch Smooth")))
                } else {
                    Some((HitId::Secondary, i18n::tr("Options")))
                }
            }
            Page::Choosing if self.update_mode => Some((HitId::Secondary, i18n::tr("Back"))),
            Page::Choosing => {
                let plan = self.current_plan();
                if self.snapshot.any_stale() && plan.kind != PlanKind::Update { Some((HitId::Secondary, i18n::tr("Update…"))) } else { None }
            }
            Page::Working => None,
        }
    }

    pub(crate) fn tertiary_button(&self) -> Option<(HitId, &'static str)> {
        if self.page == Page::Done && self.snapshot.is_installed() { Some((HitId::Tertiary, i18n::tr("Options"))) } else { None }
    }
}

thread_local! {
    pub(crate) static UI_STATE: RefCell<UiState> = RefCell::new(UiState::new(InstallSnapshot::fresh(
        crate::features::default_install_dir(),
        crate::features::default_data_dir(),
    )));
}

pub(crate) static WORKER_EVENTS: Mutex<Vec<ProgressEvent>> = Mutex::new(Vec::new());
pub(crate) static WORKER_REPORT: Mutex<Option<ApplyReport>> = Mutex::new(None);
pub(crate) static TRIAL_RESULT: Mutex<Option<Result<String, String>>> = Mutex::new(None);

pub fn run_gui() {
    run_gui_inner(false, None);
}

pub fn run_gui_uninstall(dir: Option<PathBuf>) {
    run_gui_inner(true, dir);
}

fn apply_window_icon(hwnd: HWND) {
    unsafe {
        let hi = GetModuleHandleW(null());
        for (which, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            let icon = LoadImageW(hi, std::ptr::without_provenance::<u16>(1), IMAGE_ICON, size, size, LR_SHARED);
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, which as usize, icon as isize);
            }
        }
    }
}

fn apply_dwm_chrome(hwnd: HWND) {
    unsafe {
        let dark: i32 = 1;
        if DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4) != 0 {
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE_OLD, (&raw const dark).cast(), 4);
        }
        let caption: u32 = HEAD;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&raw const caption).cast(), 4);
    }
}

fn run_gui_inner(initial_uninstall: bool, dir: Option<PathBuf>) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let snapshot = engine::detect(dir.as_deref(), None);
    let cfg_lang = {
        let cfg_path = snapshot.data_dir.join("config.toml");
        if cfg_path.is_file() { Some(Config::load(&cfg_path).general.language) } else { None }
    };
    i18n::init_default(cfg_lang.as_deref());

    UI_STATE.with_borrow_mut(|state| {
        *state = UiState::new(snapshot);
        if initial_uninstall {
            state.modal = Modal::Confirm(build_uninstall_confirm());
        }
    });

    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut token = 0usize;
        let mut gdi_input: GdiplusStartupInput = zeroed();
        gdi_input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &gdi_input, null_mut());

        let hi = GetModuleHandleW(null());
        let cls = wide("SmoothSetupWindow");
        let wc = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() };
        RegisterClassW(&wc);

        let s = scale_for(None);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: (WIN_W * s).round() as i32, bottom: (WIN_H * s).round() as i32 };
        AdjustWindowRect(&mut r, style, 0);
        let win_w = r.right - r.left;
        let win_h = r.bottom - r.top;

        let mut wa: RECT = zeroed();
        let (x, y) = if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0) != 0 {
            let cx = wa.left + ((wa.right - wa.left - win_w) / 2).max(0);
            let cy = wa.top + ((wa.bottom - wa.top - win_h) / 2).max(0);
            (cx, cy)
        } else {
            (100, 100)
        };

        let title = wide(i18n::tr("Smooth Setup"));
        let hwnd = CreateWindowExW(0, cls.as_ptr(), title.as_ptr(), style, x, y, win_w, win_h, null_mut(), null_mut(), hi, null());
        if !hwnd.is_null() {
            apply_window_icon(hwnd);
            apply_dwm_chrome(hwnd);
            ShowWindow(hwnd, SW_SHOW);

            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        GdiplusShutdown(token);
        if com_ok {
            CoUninitialize();
        }
    }
}

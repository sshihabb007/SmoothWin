#![windows_subsystem = "windows"]
use smooth_explorer_common::{THIS_PC, is_this_pc_address, t, tf};
use std::{
    cell::RefCell,
    env, fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{ClientToScreen, GetStockObject, InvalidateRect, ScreenToClient},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::*,
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetCapture, GetFocus, GetKeyState, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
mod everything;
mod handlers;
use handlers::*;
mod actions;
mod appchooser;
mod ask_delete;
mod batch_rename;
mod checksum;
mod copy_conflicts;
mod date_format;
mod desk_arrow;
mod drop_effect;
mod exact;
mod explorer_pins;
mod home;
mod icon_bmp;
mod icons_only;
mod in_use;
mod item_tip;
mod jobs;
mod jump_list;
mod labels;
mod listing;
mod media_meta;
mod menu;
mod menus;
mod navigate;
mod newfile;
mod openwith;
mod pins;
mod places;
mod preview;
mod progress;
mod recycle;
mod shellwin;
mod startup;
mod task_dialog;
mod ui;
mod undo;
mod zipx;
use home::{HOME, home_label, is_home, is_home_address};
mod clipboard_file;
mod clipcue;
mod compact;
mod details;
mod edits;
mod finding;
mod folder_dates;
mod folders;
mod ownstyle;
mod rowicons;
mod runtime_guard;
mod selmenu;
mod share;
mod shellbags;
mod thumbicons;
mod thumbq;
mod viewmode;
mod wm;
use actions::*;
use edits::*;
use finding::*;
use listing::*;
use menus::*;
pub(crate) use navigate::*;
use places::*;
use rowicons::*;
use startup::*;
use undo::*;
use wm::{
    WM_DIRSIZE, WM_GO, WM_JOB, WM_LABEL_FULL, WM_LOOK, WM_NAV, WM_NET, WM_PICTURE, WM_RENAMED, WM_RETRY, WM_SEARCH, WM_SELECT, WM_TAB, WM_TAB_DRAG, WM_TAB_DRAG_LEAVE, WM_TAB_MOVE, WM_THUMB,
    WM_THUMB_ICON,
};

mod state;
use state::*;
mod wndproc;
use wndproc::proc;
mod main_helpers;
use main_helpers::*;
#[cfg(test)]
mod main_tests;
mod sh;

const HELP: &str = "smooth-explorer [options] [path]

Options:
  --new-window      Open in a new window
  --select <path>   Open the parent folder and select <path>
  --bin             Open the Recycle Bin window
  --help, -h        Show this help message
  --version, -V     Show version information";

fn write_cli_line(text: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn main() {
    let first_arg = smooth_explorer_common::launch::args().nth(1);
    match first_arg.as_deref() {
        Some("--help" | "-h") => {
            write_cli_line(HELP);
            return;
        }
        Some("--version" | "-V") => {
            write_cli_line(&format!("smooth-explorer {}", env!("CARGO_PKG_VERSION")));
            return;
        }
        _ => {}
    }
    runtime_guard::install();
    let bin = bin_wanted();
    if let Some(t) = namespace_target().filter(|t| !bin && !is_this_pc_address(t) && !is_network_address(t) && !is_home_address(t)) {
        if env::var_os("RX_NS_HOP").is_none() {
            let addr = if t.starts_with("::") { format!("shell:{t}") } else { t };
            unsafe { env::set_var("RX_NS_HOP", "1") };
            let (f, v) = (w(&addr), w("explore"));
            let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
            sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
            sei.fMask = 0x0000_0100 | 0x0000_0400;
            sei.lpVerb = v.as_ptr();
            sei.lpFile = f.as_ptr();
            sei.nShow = SW_SHOWNORMAL;
            unsafe { ShellExecuteExW(&mut sei) };
        }
        return;
    }
    if !bin && startup::stop_for_forwarding() {
        return;
    }
    let new_window = smooth_explorer_common::launch::args().skip(1).any(|arg| arg == "--new-window");
    if !bin && !new_window && single_marker().exists() && startup::hand_over_start() {
        return;
    }
    sh::init();
    if !bin {
        pins::import_explorer_once(&pins::known_folders());
    }
    unsafe {
        ui::init_scale();
        ui::gdiplus_start();
        smooth_explorer_common::reload_lang();
        ownstyle::load();
        icons_only::reload();
        desk_arrow::reload();
        date_format::reload();
        ui::dark_mode();
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
        if bin {
            sh::init();
            return recycle::run();
        }
        let inst = GetModuleHandleW(ptr::null());
        let cls = w("RustExplorer");
        let bg = windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(ui::pal().bg);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ui::proc), hInstance: inst, lpszClassName: w("RxChrome").as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ui::nav_proc), hInstance: inst, lpszClassName: w("RxNav").as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(details::proc), hInstance: inst, lpszClassName: w("RxDetails").as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            lpszClassName: cls.as_ptr(),
            hCursor: LoadCursorW(0 as _, IDC_ARROW),
            hIcon: LoadIconW(inst, 1 as _),
            hbrBackground: bg,
            ..std::mem::zeroed()
        });
        shellbags::warmup();
        let saved = saved_place();
        let p = saved.map_or_else(|| smooth_explorer_common::place::centered(ui::sc(1000), ui::sc(660)), |(_, _, p)| p);
        let win = CreateWindowExW(0, cls.as_ptr(), ptr::null(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, p.x, p.y, p.w, p.h, 0 as _, 0 as _, inst, ptr::null());
        set_app_user_model_id(win);
        smooth_explorer_common::icons::apply_explorer(win);
        ui::show_painted(win, || match saved {
            Some((max, r, _)) => {
                let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
                wp.length = size_of::<WINDOWPLACEMENT>() as u32;
                wp.showCmd = if max { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL } as u32;
                wp.rcNormalPosition = r;
                with_restoring_place(|| {
                    SetWindowPlacement(win, &wp);
                });
            }
            None => {
                ShowWindow(win, SW_SHOWNORMAL);
            }
        });
        if IsIconic(win) == 0 && GetForegroundWindow() != win {
            smooth_explorer_common::fg::force(win);
        }
        jump_list::refresh();
        let browser = win;
        let mut msg = std::mem::zeroed();
        while runtime_guard::next_message(&mut msg) {
            let list = ST.with_borrow(|st| st.list);
            if (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN) && !browser.is_null() && GetAncestor(msg.hwnd, GA_ROOT) == browser && IsWindowEnabled(browser) != 0 {
                let mods = smooth_explorer_common::shortcuts::current_mods();
                if handlers::allow_close_tab_globally(msg.hwnd == list, mods)
                    && smooth_explorer_common::shortcuts::get(smooth_explorer_common::shortcuts::Action::ExplorerCloseTab).matches(mods, msg.wParam as u32)
                {
                    if msg.lParam & (1 << 30) == 0 {
                        tab_close(browser);
                    }
                    continue;
                }
                if handlers::allow_close_tab_globally(msg.hwnd == list, mods)
                    && smooth_explorer_common::shortcuts::get(smooth_explorer_common::shortcuts::Action::ExplorerReopenTab).matches(mods, msg.wParam as u32)
                {
                    if msg.lParam & (1 << 30) == 0 {
                        tab_reopen(browser);
                    }
                    continue;
                }
            }
            if (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN) && !browser.is_null() && GetAncestor(msg.hwnd, GA_ROOT) == browser {
                let mods = smooth_explorer_common::shortcuts::current_mods();
                let vk = msg.wParam as u32;
                if smooth_explorer_common::shortcuts::get(smooth_explorer_common::shortcuts::Action::ExplorerFullscreen).matches(mods, vk)
                    && handlers::allow_fullscreen_key(focus_is_text_input(browser), mods, vk)
                {
                    if msg.lParam & (1 << 30) == 0 {
                        toggle_fullscreen(browser);
                    }
                    continue;
                }
            }
            if msg.message == WM_CHAR && msg.wParam == b'`' as usize && !msg.hwnd.is_null() {
                let list = ST.with_borrow(|st| st.list);
                let root = GetAncestor(list, GA_ROOT);
                let dir = cur_dir();
                if msg.hwnd == list && dir.is_absolute() && !this_pc(&dir) && !sh::is_portable(&dir) {
                    if msg.lParam & (1 << 30) == 0 {
                        open_term(root, &dir);
                    }
                    continue;
                }
            }
            if matches!(msg.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) && folder_wheel(&msg) {
                continue;
            }
            if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                let mods = smooth_explorer_common::shortcuts::current_mods();
                let is_undo = smooth_explorer_common::shortcuts::get(smooth_explorer_common::shortcuts::Action::ExplorerUndo).matches(mods, msg.wParam as u32);
                let is_redo = smooth_explorer_common::shortcuts::get(smooth_explorer_common::shortcuts::Action::ExplorerRedo).matches(mods, msg.wParam as u32);
                if is_undo || is_redo {
                    let root = GetAncestor(msg.hwnd, GA_ROOT);
                    if !browser.is_null() && root == browser && IsWindowEnabled(browser) != 0 && !focus_is_text_input(browser) {
                        if msg.lParam & (1 << 30) == 0 {
                            if is_undo {
                                undo_last(browser);
                            } else {
                                redo_last(browser);
                            }
                        }
                        continue;
                    }
                }
            }
            if wndproc::dispatch_loop_key(&msg, list) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    undo::wait_for_deletes();
}

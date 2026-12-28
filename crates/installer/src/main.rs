#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod cli;
pub mod engine;
pub mod features;
pub mod i18n;
pub mod ui;

use cli::Action;
use smooth_core::config::Config;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

fn init_language() {
    let cfg_path = features::default_data_dir().join("config.toml");
    let cfg_lang = if cfg_path.is_file() { Some(Config::load(&cfg_path).general.language) } else { None };
    i18n::init_default(cfg_lang.as_deref());
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    init_language();

    let action = match cli::parse_args(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n\n{}", cli::HELP_TEXT);
            std::process::exit(2);
        }
    };

    let code = match action {
        Action::Gui => {
            ui::run_gui();
            0
        }
        Action::GuiUninstall { dir } => {
            ui::run_gui_uninstall(dir);
            0
        }
        Action::Help => {
            println!("{}", cli::HELP_TEXT);
            0
        }
        Action::Version => {
            println!("Smooth Setup {}", engine::app_version());
            0
        }
        Action::List { dir, json } => cli::run_list(dir.as_deref(), json),
        Action::Install(cmd) => cli::run_install(cmd),
        Action::Uninstall(cmd) => cli::run_uninstall(cmd),
        Action::Try => match engine::run_trial_blocking() {
            Ok(msg) => {
                println!("{msg}");
                0
            }
            Err(e) => {
                eprintln!("error: {e}");
                1
            }
        },
        Action::Render { out, preview_modal, lang } => match ui::render_preview(&out, preview_modal, lang.as_deref()) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("render error: {e}");
                1
            }
        },
    };
    if code != 0 {
        std::process::exit(code);
    }
}

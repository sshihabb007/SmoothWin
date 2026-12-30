use crate::engine::{self, ApplyReport};
use crate::features::{FeatureId, FeatureSelection, InstallSnapshot, Plan, SetupOptions, default_data_dir};
use crate::i18n;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Gui,
    GuiUninstall { dir: Option<PathBuf> },
    Help,
    Version,
    List { dir: Option<PathBuf>, json: bool },
    Install(InstallCmd),
    Uninstall(UninstallCmd),
    Try,
    Render { out: PathBuf, preview_modal: bool, lang: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallCmd {
    pub dir: Option<PathBuf>,
    pub selection: FeatureSelection,
    pub autostart: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub launch_after: bool,
    pub register_system: bool,
    pub dry_run: bool,
    pub json: bool,
    pub lang: Option<String>,
}

impl Default for InstallCmd {
    fn default() -> Self {
        Self {
            dir: None,
            selection: FeatureSelection::default_fresh(),
            autostart: true,
            start_menu_shortcut: true,
            desktop_shortcut: false,
            launch_after: true,
            register_system: true,
            dry_run: false,
            json: false,
            lang: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UninstallCmd {
    pub dir: Option<PathBuf>,
    pub delete_data: bool,
    pub yes: bool,
    pub register_system: bool,
    pub dry_run: bool,
    pub json: bool,
    pub lang: Option<String>,
}

pub const HELP_TEXT: &str = "\
Smooth Setup — per-user installer for SmoothWin

Usage:
  Smooth-Setup.exe                           Open the interactive setup window
  Smooth-Setup.exe --help                    Show this help text
  Smooth-Setup.exe --version                 Show installer version
  Smooth-Setup.exe --list [--dir <path>] [--json]
  Smooth-Setup.exe --install [options]
  Smooth-Setup.exe --uninstall [options]
  Smooth-Setup.exe --try                     Run Smooth in temporary portable trial mode
  Smooth-Setup.exe --render <path> [--preview-modal] [--lang <code>]

Install options:
  --dir <path>           Custom install directory (default: %LOCALAPPDATA%\\Programs\\Smooth)
  --no-explorer          Do not install Smooth Explorer (rust-explorer.exe)
  --no-task-manager      Do not install Smooth Task Manager (rtaskmgr-win32.exe)
  --no-photoview         Do not install Smooth PhotoView (photoview.exe)
  --no-disk-tools        Do not install Smooth Disk Analyzer (wiztree.exe) and rs-du.exe
  --no-wintools          Do not install Smooth WinTools (Notepad, Calculator, Media Player)
  --no-companions        Install Smooth shell only, without any optional companion apps
  --no-taskbar           Do not replace the Windows taskbar
  --no-win-key           Do not bind the Windows key to Smooth Start & Search
  --no-alt-tab           Do not replace Alt+Tab window switcher
  --no-clips             Disable Win+V clipboard history & Home stash
  --no-media             Disable Smooth volume/brightness/media OSD
  --no-home              Disable Home panel widgets
  --no-islands           Disable optional system & AI islands on the bar
  --autostart=true|false Configure starting Smooth with Windows (default: true)
  --desktop-shortcut     Create a Desktop shortcut
  --no-shortcuts         Do not create Start Menu or Desktop shortcuts
  --no-launch            Do not launch Smooth after installing
  --no-register          Skip HKCU Run/Uninstall registration & system shortcuts
  --no-system-hooks      Alias for --no-register
  --dry-run              Show the planned changes without modifying files
  --json                 Emit machine-readable JSON output
  --lang <code>          Override installer language (e.g. en, de, fr, ja, zh-cn)

Uninstall options:
  --dir <path>           Custom install directory to remove
  --delete-data          Also delete personal config, notes, and lists
  --yes                  Run uninstall non-interactively without opening the GUI
  --no-register          Skip HKCU/shortcut cleanup
  --dry-run              Show what would be removed without modifying files
  --json                 Emit machine-readable JSON output";

pub fn parse_args(args: &[String]) -> Result<Action, String> {
    if args.is_empty() {
        return Ok(Action::Gui);
    }

    let mut mode: Option<&str> = None;
    let mut dir: Option<PathBuf> = None;
    let mut json = false;
    let mut dry_run = false;
    let mut lang: Option<String> = None;
    let mut preview_modal = false;
    let mut render_out: Option<PathBuf> = None;

    let mut install = InstallCmd::default();
    let mut uninstall = UninstallCmd { register_system: true, ..UninstallCmd::default() };

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--help" | "-h" | "/?" => return Ok(Action::Help),
            "--version" | "-V" => return Ok(Action::Version),
            "--list" => mode = Some("list"),
            "--install" => mode = Some("install"),
            "--uninstall" => mode = Some("uninstall"),
            "--try" => mode = Some("try"),
            "--render" => {
                mode = Some("render");
                i += 1;
                let Some(path) = args.get(i) else {
                    return Err("--render requires an output PNG path".into());
                };
                render_out = Some(PathBuf::from(path));
            }
            "--preview-modal" => preview_modal = true,
            "--dir" => {
                i += 1;
                let Some(path) = args.get(i) else {
                    return Err("--dir requires a directory path".into());
                };
                dir = Some(PathBuf::from(path));
            }
            "--lang" => {
                i += 1;
                let Some(code) = args.get(i) else {
                    return Err("--lang requires a language code".into());
                };
                lang = Some(code.clone());
            }
            "--no-explorer" => install.selection.set_enabled(FeatureId::Explorer, false),
            "--no-task-manager" => install.selection.set_enabled(FeatureId::TaskManager, false),
            "--no-photoview" => install.selection.set_enabled(FeatureId::PhotoView, false),
            "--no-disk-tools" => install.selection.set_enabled(FeatureId::DiskTools, false),
            "--no-wintools" => install.selection.set_enabled(FeatureId::WinTools, false),
            "--no-companions" => {
                for id in FeatureId::ALL {
                    if id.is_companion() {
                        install.selection.set_enabled(id, false);
                    }
                }
            }
            "--no-taskbar" => install.selection.set_enabled(FeatureId::Taskbar, false),
            "--no-win-key" => install.selection.set_enabled(FeatureId::StartSearch, false),
            "--no-alt-tab" => install.selection.set_enabled(FeatureId::Switcher, false),
            "--no-clips" => install.selection.set_enabled(FeatureId::Clipboard, false),
            "--no-media" => install.selection.set_enabled(FeatureId::VolumeQuick, false),
            "--no-home" => install.selection.set_enabled(FeatureId::HomePanel, false),
            "--no-islands" => install.selection.set_enabled(FeatureId::Islands, false),
            "--autostart" => install.autostart = true,
            "--no-autostart" => install.autostart = false,
            "--desktop-shortcut" => install.desktop_shortcut = true,
            "--no-shortcuts" => {
                install.start_menu_shortcut = false;
                install.desktop_shortcut = false;
            }
            "--no-launch" => install.launch_after = false,
            "--no-register" | "--no-system-hooks" => {
                install.register_system = false;
                uninstall.register_system = false;
            }
            "--delete-data" => uninstall.delete_data = true,
            "--yes" | "-y" => uninstall.yes = true,
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            other => {
                if let Some(val) = other.strip_prefix("--autostart=") {
                    match val.to_ascii_lowercase().as_str() {
                        "true" | "1" | "yes" => install.autostart = true,
                        "false" | "0" | "no" => install.autostart = false,
                        _ => return Err(format!("invalid boolean for --autostart: {val}")),
                    }
                } else if let Some(val) = other.strip_prefix("--dir=") {
                    dir = Some(PathBuf::from(val));
                } else if let Some(val) = other.strip_prefix("--lang=") {
                    lang = Some(val.to_string());
                } else {
                    return Err(format!("unknown option: {other}"));
                }
            }
        }
        i += 1;
    }

    match mode {
        Some("list") => Ok(Action::List { dir, json }),
        Some("install") => {
            install.dir = dir;
            install.dry_run = dry_run;
            install.json = json;
            install.lang = lang;
            Ok(Action::Install(install))
        }
        Some("uninstall") => {
            uninstall.dir = dir;
            uninstall.dry_run = dry_run;
            uninstall.json = json;
            uninstall.lang = lang;
            if !uninstall.yes && !uninstall.dry_run && !uninstall.json && std::env::var_os("SMOOTH_TEST").is_none() {
                return Ok(Action::GuiUninstall { dir: uninstall.dir });
            }
            Ok(Action::Uninstall(uninstall))
        }
        Some("try") => Ok(Action::Try),
        Some("render") => {
            let Some(out) = render_out else {
                return Err("--render requires an output PNG path".into());
            };
            Ok(Action::Render { out, preview_modal, lang })
        }
        None => {
            if let Some(code) = lang {
                let _ = i18n::set_code(&code);
            }
            Ok(Action::Gui)
        }
        Some(other) => Err(format!("unsupported mode: {other}")),
    }
}

#[derive(Serialize)]
struct FeatureListItem {
    key: &'static str,
    title: &'static str,
    description: &'static str,
    has_settings: bool,
    installed: bool,
    stale: bool,
}

#[derive(Serialize)]
struct ListOutput {
    version: &'static str,
    install_dir: PathBuf,
    data_dir: PathBuf,
    installed: bool,
    payload_available: bool,
    features: Vec<FeatureListItem>,
}

#[derive(Serialize)]
struct DryRunOutput<'a> {
    dry_run: bool,
    snapshot: &'a InstallSnapshot,
    plan: &'a Plan,
    options: &'a SetupOptions,
}

pub fn run_list(dir: Option<&Path>, json: bool) -> i32 {
    let snap = engine::detect(dir, None);
    let features: Vec<FeatureListItem> = FeatureId::ALL
        .into_iter()
        .map(|id| FeatureListItem {
            key: id.key(),
            title: id.title(),
            description: id.description(),
            has_settings: id.has_settings(),
            installed: snap.is_feature_installed(id),
            stale: snap.is_feature_stale(id),
        })
        .collect();
    if json {
        let payload = ListOutput {
            version: engine::app_version(),
            install_dir: snap.install_dir,
            data_dir: snap.data_dir,
            installed: snap.smooth_installed,
            payload_available: engine::payload_available(),
            features,
        };
        println!("{}", serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into()));
        return 0;
    }
    println!("Smooth Setup {}", engine::app_version());
    println!("Install dir: {}", snap.install_dir.display());
    println!("Data dir:    {}", snap.data_dir.display());
    println!("Installed:   {}", if snap.smooth_installed { "yes" } else { "no" });
    println!();
    for f in features {
        let status = if f.installed { if f.stale { "installed (update available)" } else { "installed" } } else { "not installed" };
        println!("  {:<14} [{}] — {}", f.key, status, f.title);
    }
    0
}

pub fn run_install(cmd: InstallCmd) -> i32 {
    if let Some(code) = &cmd.lang {
        let _ = i18n::set_code(code);
    }
    let data_dir = default_data_dir();
    let snap = engine::detect(cmd.dir.as_deref(), Some(&data_dir));
    let opts = SetupOptions {
        install_dir: cmd.dir.unwrap_or_else(|| snap.install_dir.clone()),
        autostart: cmd.autostart,
        start_menu_shortcut: cmd.start_menu_shortcut,
        desktop_shortcut: cmd.desktop_shortcut,
        launch_after: cmd.launch_after,
        register_system: cmd.register_system,
        delete_data_on_uninstall: false,
    };
    let plan = Plan::compute(&snap, &cmd.selection, &opts, false);

    if cmd.dry_run {
        if cmd.json {
            let out = DryRunOutput { dry_run: true, snapshot: &snap, plan: &plan, options: &opts };
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".into()));
        } else {
            let inst_exes: Vec<&str> = plan.install_companions.iter().map(|c| c.spec().exe_name).collect();
            let rem_exes: Vec<&str> = plan.remove_companions.iter().map(|c| c.spec().exe_name).collect();
            println!("Dry run ({:?}) -> {}", plan.kind, opts.install_dir.display());
            println!("  install_smooth:     {}", plan.install_smooth);
            println!("  install_companions: {}", if inst_exes.is_empty() { "none".to_string() } else { inst_exes.join(", ") });
            println!("  remove_companions:  {}", if rem_exes.is_empty() { "none".to_string() } else { rem_exes.join(", ") });
            println!("  write_config:       {}", plan.write_config);
        }
        return 0;
    }

    let report = engine::execute_plan(&snap, &cmd.selection, &opts, &plan, cmd.lang.as_deref(), &mut |_| {});
    print_report(&report, cmd.json)
}

pub fn run_uninstall(cmd: UninstallCmd) -> i32 {
    if let Some(code) = &cmd.lang {
        let _ = i18n::set_code(code);
    }
    if !cmd.yes && !cmd.dry_run {
        eprintln!("Refusing headless uninstall without --yes.");
        return 2;
    }
    let data_dir = default_data_dir();
    let snap = engine::detect(cmd.dir.as_deref(), Some(&data_dir));
    let opts = SetupOptions {
        install_dir: cmd.dir.unwrap_or_else(|| snap.install_dir.clone()),
        autostart: false,
        start_menu_shortcut: false,
        desktop_shortcut: false,
        launch_after: false,
        register_system: cmd.register_system,
        delete_data_on_uninstall: cmd.delete_data,
    };
    let plan = Plan::uninstall(&snap);

    if cmd.dry_run {
        if cmd.json {
            let out = DryRunOutput { dry_run: true, snapshot: &snap, plan: &plan, options: &opts };
            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".into()));
        } else {
            let rem_exes: Vec<&str> = plan.remove_companions.iter().map(|c| c.spec().exe_name).collect();
            println!("Dry run (Uninstall) -> {}", opts.install_dir.display());
            println!("  remove_smooth:     {}", plan.remove_smooth);
            println!("  remove_companions: {}", if rem_exes.is_empty() { "none".to_string() } else { rem_exes.join(", ") });
            println!("  delete_data:       {}", opts.delete_data_on_uninstall);
        }
        return 0;
    }

    let report = engine::uninstall(&opts.install_dir, &snap.data_dir, &opts, &mut |_| {});
    print_report(&report, cmd.json)
}

fn print_report(report: &ApplyReport, json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(report).unwrap_or_else(|_| "{}".into()));
    } else {
        println!("{}", report.summary);
        for w in &report.warnings {
            eprintln!("warning: {w}");
        }
    }
    if report.ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_core_cli_flags_and_companion_toggles() {
        assert_eq!(parse_args(&[]), Ok(Action::Gui));
        assert_eq!(parse_args(&vec_s(&["--help"])), Ok(Action::Help));
        assert_eq!(parse_args(&vec_s(&["--version"])), Ok(Action::Version));
        assert_eq!(parse_args(&vec_s(&["--try"])), Ok(Action::Try));
        assert_eq!(parse_args(&vec_s(&["--list", "--json"])), Ok(Action::List { dir: None, json: true }));

        let Action::Install(cmd) = parse_args(&vec_s(&[
            "--install",
            "--dir",
            r"C:\Temp\SmoothTest",
            "--no-explorer",
            "--no-task-manager",
            "--no-disk-tools",
            "--no-alt-tab",
            "--autostart=false",
            "--desktop-shortcut",
            "--no-launch",
            "--no-register",
            "--dry-run",
            "--json",
        ]))
        .unwrap() else {
            panic!("expected Install");
        };
        assert_eq!(cmd.dir, Some(PathBuf::from(r"C:\Temp\SmoothTest")));
        assert!(!cmd.selection.is_enabled(FeatureId::Explorer));
        assert!(!cmd.selection.is_enabled(FeatureId::TaskManager));
        assert!(!cmd.selection.is_enabled(FeatureId::DiskTools));
        assert!(cmd.selection.is_enabled(FeatureId::PhotoView));
        assert!(cmd.selection.is_enabled(FeatureId::WinTools));
        assert!(!cmd.selection.is_enabled(FeatureId::Switcher));
        assert!(cmd.selection.is_enabled(FeatureId::Taskbar));
        assert!(!cmd.autostart);
        assert!(cmd.desktop_shortcut);
        assert!(!cmd.launch_after);
        assert!(!cmd.register_system);
        assert!(cmd.dry_run);
        assert!(cmd.json);

        let Action::Install(core_only) = parse_args(&vec_s(&["--install", "--no-companions"])).unwrap() else {
            panic!("expected Install");
        };
        for id in FeatureId::ALL {
            assert_eq!(core_only.selection.is_enabled(id), !id.is_companion(), "{id:?}");
        }
    }

    #[test]
    fn parses_uninstall_and_render_flags() {
        let Action::Uninstall(u) = parse_args(&vec_s(&["--uninstall", "--dir", r"C:\Temp\S", "--delete-data", "--yes", "--no-register"])).unwrap() else {
            panic!("expected Uninstall");
        };
        assert_eq!(u.dir, Some(PathBuf::from(r"C:\Temp\S")));
        assert!(u.delete_data && u.yes && !u.register_system);

        let Action::Render { out, preview_modal, lang } = parse_args(&vec_s(&["--render", "out.png", "--preview-modal", "--lang", "de"])).unwrap() else {
            panic!("expected Render");
        };
        assert_eq!(out, PathBuf::from("out.png"));
        assert!(preview_modal);
        assert_eq!(lang.as_deref(), Some("de"));

        assert!(parse_args(&vec_s(&["--unknown-flag"])).is_err());
        assert!(parse_args(&vec_s(&["--autostart=maybe"])).is_err());
        assert!(parse_args(&vec_s(&["--render"])).is_err());
    }
}

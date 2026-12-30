pub mod config_merge;
pub mod owned;
pub mod payload;
pub mod put;
pub mod shortcuts;
pub mod swap;
pub mod trial;

use crate::features::{
    COMPANIONS, COMPANION_COUNT, CompanionState, FEATURE_COUNT, FeatureAction, FeatureId, FeatureSelection, InstallSnapshot, Plan, PlanKind, SetupOptions, WinToolsOpts, default_data_dir,
    default_install_dir,
};
use crate::i18n::{self, Lang};
use serde::{Deserialize, Serialize};
use smooth_core::config::Config;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgressEvent {
    Preparing,
    StepStarted { feature: Option<FeatureId>, action: FeatureAction, index: usize, total: usize },
    StepFinished { feature: Option<FeatureId>, action: FeatureAction, error: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepOutcome {
    pub feature: Option<FeatureId>,
    pub action: FeatureAction,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyReport {
    pub kind: PlanKind,
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub outcomes: Vec<StepOutcome>,
    pub warnings: Vec<String>,
    pub launched: bool,
    pub ok: bool,
    pub summary: String,
}

pub fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn payload_available() -> bool {
    payload::has_payload(payload::SMOOTH_EXE)
}

pub fn system_hooks_allowed(install_dir: &Path, register_system: bool) -> bool {
    !shortcuts::is_isolated(install_dir, register_system)
}

pub fn detect(install_dir: Option<&Path>, data_dir: Option<&Path>) -> InstallSnapshot {
    let custom_dir = install_dir.is_some();
    let dir = install_dir
        .map(Path::to_path_buf)
        .or_else(|| if std::env::var_os("SMOOTH_TEST").is_some() { None } else { shortcuts::detect_installed_dir_from_registry() })
        .unwrap_or_else(default_install_dir);
    let data = data_dir.map(Path::to_path_buf).unwrap_or_else(default_data_dir);

    let smooth_exe = dir.join(payload::SMOOTH_EXE);
    let setup_exe = dir.join(payload::SETUP_EXE);
    let config_path = data.join("config.toml");

    let smooth_installed = smooth_exe.is_file();
    let setup_installed = setup_exe.is_file();
    let config_exists = config_path.is_file();
    let smooth_stale = smooth_installed && payload::is_file_stale(payload::SMOOTH_EXE, &smooth_exe);

    let companions: [CompanionState; COMPANION_COUNT] = std::array::from_fn(|i| {
        let spec = &COMPANIONS[i];
        let exe_path = dir.join(spec.exe_name);
        if exe_path.is_file() {
            CompanionState { installed: true, stale: payload::is_file_stale(spec.exe_name, &exe_path) }
        } else if spec.legacy_exe_names.iter().any(|legacy| dir.join(legacy).is_file()) {
            CompanionState { installed: true, stale: payload::has_payload(spec.exe_name) }
        } else {
            CompanionState { installed: false, stale: false }
        }
    });

    let isolated = shortcuts::is_isolated(&dir, true);
    let foreign_custom = custom_dir && shortcuts::detect_installed_dir_from_registry().as_deref() != Some(dir.as_path());
    let (autostart, start_menu_shortcut, desktop_shortcut, wintools_opts) = if isolated || foreign_custom {
        (false, false, false, WinToolsOpts::default())
    } else {
        (shortcuts::detect_autostart(), shortcuts::detect_start_menu_shortcut(), shortcuts::detect_desktop_shortcut(), shortcuts::detect_wintools_shortcuts())
    };

    let installed_features = if smooth_installed {
        let cfg = if config_exists { Config::load(&config_path) } else { Config::default() };
        FeatureSelection::from_installed(&cfg, &companions, wintools_opts)
    } else {
        FeatureSelection::default_fresh()
    };

    let installed_version = owned::read_manifest(&dir).map(|m| m.version).or_else(|| if isolated || foreign_custom { None } else { shortcuts::detect_installed_version_from_registry() });

    InstallSnapshot {
        install_dir: dir,
        data_dir: data,
        smooth_installed,
        setup_installed,
        smooth_stale,
        companions,
        config_exists,
        autostart,
        start_menu_shortcut,
        desktop_shortcut,
        installed_version,
        installed_features,
    }
}

pub fn persist_language(data_dir: &Path, lang: Lang) -> bool {
    let config_path = data_dir.join("config.toml");
    if !config_path.is_file() {
        return false;
    }
    let mut cfg = Config::load(&config_path);
    cfg.general.language = lang.code().to_string();
    cfg.save(&config_path).is_ok()
}

pub fn launch_smooth(install_dir: &Path) -> Result<(), String> {
    let exe = install_dir.join(payload::SMOOTH_EXE);
    if !exe.is_file() {
        return Err(format!("{} not found", exe.display()));
    }
    Command::new(&exe).current_dir(install_dir).spawn().map(|_| ()).map_err(|e| format!("failed to launch {}: {e}", exe.display()))
}

pub fn run_trial_blocking() -> Result<String, String> {
    trial::run_trial_blocking()
}

fn push_error(slot: &mut Option<String>, err: String) {
    match slot {
        Some(existing) => {
            existing.push_str("; ");
            existing.push_str(&err);
        }
        None => *slot = Some(err),
    }
}

pub fn execute_plan(
    snapshot: &InstallSnapshot,
    selection: &FeatureSelection,
    options: &SetupOptions,
    plan: &Plan,
    lang_override: Option<&str>,
    on_progress: &mut dyn FnMut(ProgressEvent),
) -> ApplyReport {
    if plan.kind == PlanKind::Uninstall {
        return uninstall(&options.install_dir, &snapshot.data_dir, options, on_progress);
    }

    let mut report = ApplyReport {
        kind: plan.kind,
        install_dir: options.install_dir.clone(),
        data_dir: snapshot.data_dir.clone(),
        outcomes: Vec::new(),
        warnings: Vec::new(),
        launched: false,
        ok: true,
        summary: String::new(),
    };

    if plan.is_noop() {
        report.summary = i18n::tr("Up to date").to_string();
        return report;
    }

    on_progress(ProgressEvent::Preparing);

    let step_features: Vec<(FeatureId, FeatureAction)> = FeatureId::ALL
        .into_iter()
        .filter_map(|id| match plan.action(id) {
            FeatureAction::Unchanged => None,
            act => Some((id, act)),
        })
        .collect();
    let total = step_features.len().max(1);

    let install_dir = &options.install_dir;
    if let Err(e) = std::fs::create_dir_all(install_dir) {
        report.ok = false;
        report.summary = format!("{}: {e}", install_dir.display());
        report.outcomes.push(StepOutcome { feature: None, action: FeatureAction::Install, error: Some(report.summary.clone()) });
        return report;
    }

    let smooth_dst = install_dir.join(payload::SMOOTH_EXE);
    let setup_dst = install_dir.join(payload::SETUP_EXE);

    swap::sweep_target(&smooth_dst, true);
    swap::sweep_target(&setup_dst, true);
    for spec in &COMPANIONS {
        swap::sweep_target(&install_dir.join(spec.exe_name), true);
        for &legacy in spec.legacy_exe_names {
            swap::sweep_target(&install_dir.join(legacy), false);
        }
    }

    if plan.install_smooth || plan.remove_smooth {
        swap::stop_smooth(install_dir, &snapshot.data_dir);
        if snapshot.install_dir != *install_dir {
            swap::stop_smooth(&snapshot.install_dir, &snapshot.data_dir);
        }
    }

    let mut exes_to_stop = Vec::new();
    for &cid in plan.install_companions.iter().chain(plan.remove_companions.iter()) {
        let spec = cid.spec();
        exes_to_stop.push(install_dir.join(spec.exe_name));
        for &legacy in spec.legacy_exe_names {
            exes_to_stop.push(install_dir.join(legacy));
        }
        if snapshot.install_dir != *install_dir {
            exes_to_stop.push(snapshot.install_dir.join(spec.exe_name));
            for &legacy in spec.legacy_exe_names {
                exes_to_stop.push(snapshot.install_dir.join(legacy));
            }
        }
    }
    if !exes_to_stop.is_empty() {
        swap::stop_processes_by_exes(&exes_to_stop);
    }

    let stage_dir = std::env::temp_dir().join(format!("smooth-setup-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage_dir);
    let stage_created = std::fs::create_dir_all(&stage_dir).map_err(|e| format!("{}: {e}", stage_dir.display()));

    let mut smooth_err: Option<String> = None;
    let mut feature_errs: [Option<String>; FEATURE_COUNT] = std::array::from_fn(|_| None);
    let mut started_steps = [false; FEATURE_COUNT];

    let first_core_idx = step_features.iter().position(|(f, _)| !f.is_companion());

    if let Err(e) = stage_created {
        smooth_err = Some(e);
    } else {
        if plan.install_smooth {
            if let Some(idx) = first_core_idx {
                let (feat, act) = step_features[idx];
                started_steps[feat.index()] = true;
                on_progress(ProgressEvent::StepStarted { feature: Some(feat), action: act, index: idx, total });
            }
            let staged_smooth = stage_dir.join(payload::SMOOTH_EXE);
            if let Err(e) = payload::extract_to(payload::SMOOTH_EXE, &staged_smooth).and_then(|_| swap::put_or_swap(&staged_smooth, &smooth_dst)) {
                smooth_err = Some(e);
            }
        }

        for &cid in &plan.install_companions {
            let spec = cid.spec();
            if !started_steps[spec.feature.index()]
                && let Some(idx) = step_features.iter().position(|(f, _)| *f == spec.feature)
            {
                let (feat, act) = step_features[idx];
                started_steps[feat.index()] = true;
                on_progress(ProgressEvent::StepStarted { feature: Some(feat), action: act, index: idx, total });
            }
            let staged = stage_dir.join(spec.exe_name);
            let dst = install_dir.join(spec.exe_name);
            match payload::extract_to(spec.exe_name, &staged).and_then(|_| swap::put_or_swap(&staged, &dst)) {
                Ok(()) => {
                    for &legacy in spec.legacy_exe_names {
                        let legacy_path = install_dir.join(legacy);
                        if legacy_path.exists() {
                            let _ = swap::remove_or_aside(&legacy_path);
                            swap::sweep_target(&legacy_path, false);
                        }
                    }
                }
                Err(e) => push_error(&mut feature_errs[spec.feature.index()], e),
            }
        }

        for &cid in &plan.remove_companions {
            let spec = cid.spec();
            if !started_steps[spec.feature.index()]
                && let Some(idx) = step_features.iter().position(|(f, _)| *f == spec.feature)
            {
                let (feat, act) = step_features[idx];
                started_steps[feat.index()] = true;
                on_progress(ProgressEvent::StepStarted { feature: Some(feat), action: act, index: idx, total });
            }
            let dst = install_dir.join(spec.exe_name);
            match swap::remove_or_aside(&dst) {
                Ok(_) => swap::sweep_target(&dst, false),
                Err(e) => push_error(&mut feature_errs[spec.feature.index()], e),
            }
            for &legacy in spec.legacy_exe_names {
                let legacy_path = install_dir.join(legacy);
                if legacy_path.exists() {
                    let _ = swap::remove_or_aside(&legacy_path);
                    swap::sweep_target(&legacy_path, false);
                }
            }
        }

        if smooth_err.is_none()
            && let Ok(self_exe) = std::env::current_exe()
            && !same_path(&self_exe, &setup_dst)
            && self_exe.is_file()
            && let Err(e) = swap::put_or_swap(&self_exe, &setup_dst)
        {
            report.warnings.push(format!("Could not copy {}: {e}", payload::SETUP_EXE));
        }
    }

    let _ = std::fs::remove_dir_all(&stage_dir);

    let mut config_err: Option<String> = None;
    if plan.write_config && smooth_err.is_none() {
        let config_path = snapshot.data_dir.join("config.toml");
        if let Err(e) = config_merge::load_and_merge_save(&config_path, selection, install_dir, lang_override) {
            config_err = Some(e);
        }
    }

    if smooth_err.is_none() {
        let manifest = owned::InstalledManifest {
            version: app_version().to_string(),
            install_dir: install_dir.to_string_lossy().into_owned(),
            data_dir: snapshot.data_dir.to_string_lossy().into_owned(),
            owned_files: owned::build_owned_file_list(install_dir),
        };
        if let Err(e) = owned::write_manifest(install_dir, &manifest) {
            report.warnings.push(format!("manifest write failed: {e}"));
        }
    }

    if plan.update_shortcuts && smooth_err.is_none()
        && let Err(e) = shortcuts::apply_system_integration(install_dir, options, selection)
    {
        report.warnings.push(e);
    }

    for (idx, (feature, action)) in step_features.iter().copied().enumerate() {
        if !started_steps[feature.index()] {
            on_progress(ProgressEvent::StepStarted { feature: Some(feature), action, index: idx, total });
        }
        let err = feature_errs[feature.index()].clone().or_else(|| smooth_err.clone()).or_else(|| config_err.clone());
        if err.is_some() {
            report.ok = false;
        }
        on_progress(ProgressEvent::StepFinished { feature: Some(feature), action, error: err.clone() });
        report.outcomes.push(StepOutcome { feature: Some(feature), action, error: err });
    }

    if step_features.is_empty() {
        let err = smooth_err.or_else(|| feature_errs.into_iter().flatten().next()).or(config_err);
        if let Some(e) = err {
            report.ok = false;
            report.outcomes.push(StepOutcome { feature: None, action: FeatureAction::Update, error: Some(e) });
        }
    }

    if report.ok && options.launch_after && !shortcuts::is_isolated(install_dir, options.register_system) {
        match launch_smooth(install_dir) {
            Ok(()) => report.launched = true,
            Err(e) => report.warnings.push(e),
        }
    }

    report.summary = format_report_summary(&report);
    report
}

pub fn uninstall(install_dir: &Path, data_dir: &Path, options: &SetupOptions, on_progress: &mut dyn FnMut(ProgressEvent)) -> ApplyReport {
    let mut report = ApplyReport {
        kind: PlanKind::Uninstall,
        install_dir: install_dir.to_path_buf(),
        data_dir: data_dir.to_path_buf(),
        outcomes: Vec::new(),
        warnings: Vec::new(),
        launched: false,
        ok: true,
        summary: String::new(),
    };

    on_progress(ProgressEvent::Preparing);
    on_progress(ProgressEvent::StepStarted { feature: None, action: FeatureAction::Remove, index: 0, total: 1 });

    swap::stop_smooth(install_dir, data_dir);
    let mut companion_exes = Vec::new();
    for spec in &COMPANIONS {
        companion_exes.push(install_dir.join(spec.exe_name));
        for &legacy in spec.legacy_exe_names {
            companion_exes.push(install_dir.join(legacy));
        }
    }
    swap::stop_processes_by_exes(&companion_exes);

    if let Err(e) = shortcuts::remove_system_integration(install_dir, options.register_system) {
        report.warnings.push(e);
    }

    let self_exe = std::env::current_exe().ok();
    let removed = owned::remove_owned_files(install_dir, self_exe.as_deref());
    for err in &removed.errors {
        report.ok = false;
        report.outcomes.push(StepOutcome { feature: None, action: FeatureAction::Remove, error: Some(err.clone()) });
    }
    if let Some(deferred) = removed.deferred_self
        && let Err(e) = owned::schedule_self_delete(&deferred, install_dir)
    {
        report.warnings.push(e);
    }

    if options.delete_data_on_uninstall && data_dir.is_dir() {
        if let Err(e) = std::fs::remove_dir_all(data_dir) {
            report.warnings.push(format!("Could not delete {}: {e}", data_dir.display()));
        }
    } else if data_dir.is_dir() {
        if let Err(e) = config_merge::clear_managed_tools_in_config(&data_dir.join("config.toml")) {
            report.warnings.push(e);
        }
        smooth_core::store::forget(data_dir);
    }

    let final_err = if report.ok { None } else { Some(removed.errors.join("; ")) };
    on_progress(ProgressEvent::StepFinished { feature: None, action: FeatureAction::Remove, error: final_err });

    if report.ok {
        report.outcomes.push(StepOutcome { feature: None, action: FeatureAction::Remove, error: None });
        report.summary = i18n::tr("Smooth has been removed").to_string();
    } else {
        report.summary = removed.errors.join("; ");
    }

    report
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

fn format_report_summary(report: &ApplyReport) -> String {
    let mut installed = Vec::new();
    let mut updated = Vec::new();
    let mut removed = Vec::new();
    let mut failed = Vec::new();

    for out in &report.outcomes {
        let label = out.feature.map(|f| f.title()).unwrap_or("Smooth");
        if let Some(err) = &out.error {
            failed.push(format!("{label}: {err}"));
        } else {
            match out.action {
                FeatureAction::Install => installed.push(label),
                FeatureAction::Update => updated.push(label),
                FeatureAction::Remove => removed.push(label),
                FeatureAction::Unchanged => {}
            }
        }
    }

    let mut parts = Vec::new();
    if !installed.is_empty() {
        parts.push(i18n::tr_fmt("Installed: {}", &[&installed.join(", ")]));
    }
    if !updated.is_empty() {
        parts.push(i18n::tr_fmt("Updated: {}", &[&updated.join(", ")]));
    }
    if !removed.is_empty() {
        parts.push(i18n::tr_fmt("Removed: {}", &[&removed.join(", ")]));
    }
    if !failed.is_empty() {
        let joined = failed.join("; ");
        return if parts.is_empty() { joined } else { format!("{joined}. {}", parts.join(". ")) };
    }
    if parts.is_empty() { i18n::tr("Smooth setup has finished").to_string() } else { parts.join(". ") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::CompanionId;
    use std::fs;

    #[test]
    fn detect_modify_and_uninstall_preserve_foreign_files_and_user_config() {
        let root = std::env::temp_dir().join(format!("smooth-engine-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let install_dir = root.join("install");
        let data_dir = root.join("data");
        fs::create_dir_all(&install_dir).unwrap();
        fs::create_dir_all(&data_dir).unwrap();

        let snap0 = detect(Some(&install_dir), Some(&data_dir));
        assert!(!snap0.smooth_installed);
        assert!(!snap0.is_companion_installed(CompanionId::Explorer));

        fs::write(install_dir.join(payload::SMOOTH_EXE), b"fake-smooth").unwrap();
        fs::write(install_dir.join("rtaskmgr-win32.exe"), b"fake-tm").unwrap();
        fs::write(install_dir.join("photoview.exe"), b"fake-pv").unwrap();
        fs::write(install_dir.join("foreign.txt"), b"do-not-delete").unwrap();
        let tm_path = install_dir.join("rtaskmgr-win32.exe").to_string_lossy().replace('\\', "\\\\");
        fs::write(
            data_dir.join("config.toml"),
            format!("[general]\nname = \"KeepMe\"\nalt_tab = true\n\n[tools]\nfile_manager = \"C:\\\\Apps\\\\OneCommander.exe\"\ntask_manager = \"{tm_path}\"\n"),
        )
        .unwrap();

        let snap1 = detect(Some(&install_dir), Some(&data_dir));
        assert!(snap1.smooth_installed);
        assert!(!snap1.is_companion_installed(CompanionId::Explorer));
        assert!(snap1.is_companion_installed(CompanionId::TaskManager));
        assert!(snap1.is_companion_installed(CompanionId::PhotoView));
        assert!(snap1.is_feature_installed(FeatureId::Switcher));
        assert!(snap1.is_feature_installed(FeatureId::TaskManager));
        assert!(snap1.is_feature_installed(FeatureId::PhotoView));
        assert!(!snap1.is_feature_installed(FeatureId::Explorer));

        let mut desired = snap1.initial_selection();
        desired.set_enabled(FeatureId::Switcher, false);
        desired.set_enabled(FeatureId::PhotoView, false);
        let mut opts = SetupOptions::default_with_dir(install_dir.clone());
        opts.register_system = false;
        opts.launch_after = false;

        let mut plan = Plan::compute(&snap1, &desired, &opts, false);
        plan.install_smooth = false;
        plan.install_companions.clear();
        assert_eq!(plan.kind, PlanKind::Apply);
        assert_eq!(plan.remove_companions, vec![CompanionId::PhotoView]);

        let mut events = Vec::new();
        let report = execute_plan(&snap1, &desired, &opts, &plan, None, &mut |ev| events.push(ev));
        assert!(report.ok, "{report:?}");
        assert!(!events.is_empty());
        assert!(!install_dir.join("photoview.exe").exists());
        assert!(install_dir.join("rtaskmgr-win32.exe").is_file());

        let reloaded = Config::load(&data_dir.join("config.toml"));
        assert_eq!(reloaded.general.name, "KeepMe");
        assert!(!reloaded.general.alt_tab);
        assert_eq!(reloaded.tools.file_manager, r"C:\Apps\OneCommander.exe");
        assert_eq!(reloaded.tools.task_manager, install_dir.join("rtaskmgr-win32.exe").to_string_lossy());

        let urep = uninstall(&install_dir, &data_dir, &opts, &mut |_| {});
        assert!(urep.ok, "{urep:?}");
        assert!(!install_dir.join(payload::SMOOTH_EXE).exists());
        assert!(!install_dir.join("rtaskmgr-win32.exe").exists());
        assert!(!install_dir.join(owned::MANIFEST_FILE).exists());
        assert_eq!(fs::read_to_string(install_dir.join("foreign.txt")).unwrap(), "do-not-delete");

        let after_uninstall = Config::load(&data_dir.join("config.toml"));
        assert_eq!(after_uninstall.general.name, "KeepMe");
        assert_eq!(after_uninstall.tools.file_manager, r"C:\Apps\OneCommander.exe");
        assert!(after_uninstall.tools.task_manager.is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}

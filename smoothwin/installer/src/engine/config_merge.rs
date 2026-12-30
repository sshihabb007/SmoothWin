use crate::features::{COMPANIONS, FeatureId, FeatureSelection, OPTIONAL_ISLANDS};
use smooth_core::config::Config;
use std::path::Path;

pub fn merge_into_config(cfg: &mut Config, sel: &FeatureSelection, install_dir: &Path) {
    cfg.general.replace_taskbar = sel.is_enabled(FeatureId::Taskbar);
    cfg.bar.edge = sel.taskbar.edge;
    cfg.bar.hide = sel.taskbar.hide;
    cfg.bar.all_screens = sel.taskbar.all_screens;

    cfg.general.win_key = sel.is_enabled(FeatureId::StartSearch);

    for spec in &COMPANIONS {
        let Some(tool) = spec.tool_slot else {
            continue;
        };
        if sel.wants_tool_default(spec.id) {
            *cfg.tools.slot(tool) = install_dir.join(spec.exe_name).to_string_lossy().into_owned();
        } else if cfg.tools.chosen(tool).is_some_and(|p| spec.matches_managed_tool_path(p)) {
            cfg.tools.slot(tool).clear();
        }
    }

    cfg.general.alt_tab = sel.is_enabled(FeatureId::Switcher);

    let clip = sel.is_enabled(FeatureId::Clipboard);
    cfg.general.clips_key = clip;
    cfg.feeds.clipboard = clip;
    cfg.home.stash = clip;

    cfg.general.media_keys = sel.is_enabled(FeatureId::VolumeQuick);

    if sel.is_enabled(FeatureId::HomePanel) {
        cfg.home.media = sel.home_panel.media;
        cfg.home.timer = sel.home_panel.timer;
        cfg.home.todo = sel.home_panel.todo;
        cfg.home.notifications = sel.home_panel.notifications;
        cfg.home.calendar = sel.home_panel.calendar;
    } else {
        cfg.home.media = false;
        cfg.home.timer = false;
        cfg.home.todo = false;
        cfg.home.notifications = false;
        cfg.home.calendar = false;
    }

    if sel.is_enabled(FeatureId::Islands) {
        sel.islands.apply_to_order(&mut cfg.bar.order);
    } else {
        cfg.bar.order.retain(|island| !OPTIONAL_ISLANDS.contains(island));
    }

    cfg.repair();
}

pub fn clear_managed_tools_in_config(config_path: &Path) -> Result<bool, String> {
    if !config_path.is_file() {
        return Ok(false);
    }
    let mut cfg = Config::load(config_path);
    let mut changed = false;
    for spec in &COMPANIONS {
        let Some(tool) = spec.tool_slot else {
            continue;
        };
        if cfg.tools.chosen(tool).is_some_and(|p| spec.matches_managed_tool_path(p)) {
            cfg.tools.slot(tool).clear();
            changed = true;
        }
    }
    if !changed {
        return Ok(false);
    }
    cfg.repair();
    let text = toml::to_string_pretty(&cfg).map_err(|e| format!("failed to serialize config.toml: {e}"))?;
    smooth_core::store::write_atomic(config_path, text.as_bytes()).map_err(|e| format!("{}: {e}", config_path.display()))?;
    Ok(true)
}

pub fn load_and_merge_save(config_path: &Path, sel: &FeatureSelection, install_dir: &Path, lang_override: Option<&str>) -> Result<(), String> {
    let mut cfg = Config::load(config_path);
    merge_into_config(&mut cfg, sel, install_dir);
    if let Some(code) = lang_override
        && smooth_core::i18n::find(code).is_some()
    {
        cfg.general.language = code.to_string();
    }
    cfg.repair();
    let text = toml::to_string_pretty(&cfg).map_err(|e| format!("failed to serialize config.toml: {e}"))?;
    smooth_core::store::write_atomic(config_path, text.as_bytes()).map_err(|e| format!("{}: {e}", config_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{Edge, Hide, Island};
    use std::fs;
    use std::path::PathBuf;

    fn temp_config(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-cfgmerge-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d.join("config.toml")
    }

    #[test]
    fn merge_writes_native_tools_and_preserves_third_party_tools_when_deselected() {
        let path = temp_config("preserve");
        let install_dir = PathBuf::from(r"C:\Users\Demo\AppData\Local\Programs\Smooth");
        fs::write(
            &path,
            "[general]\nname = \"KeepMe\"\nwelcomed = true\n\n[look]\naccent = \"#112233\"\ntint = 0.8\n\n[bar]\norder = [\"tray\", \"disk\", \"status\", \"pill\", \"apps\", \"wallpaper\"]\ntray_pins = [\"guid:1\"]\n\n[feeds]\ngithub = \"octocat\"\n\n[tools]\nfile_manager = \"C:\\\\Program Files\\\\Files\\\\Files.exe\"\ntask_manager = \"C:\\\\Tools\\\\SystemInformer.exe\"\nsettings = \"C:\\\\Tools\\\\Settings.exe\"\n",
        )
        .unwrap();

        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Explorer, false);
        sel.set_enabled(FeatureId::TaskManager, false);
        sel.set_enabled(FeatureId::Switcher, false);
        sel.taskbar.edge = Edge::Top;
        sel.taskbar.hide = Hide::Covered;
        sel.taskbar.all_screens = false;
        sel.islands.network = true;
        sel.islands.cpu = false;

        load_and_merge_save(&path, &sel, &install_dir, None).unwrap();

        let loaded = Config::load(&path);
        assert_eq!(loaded.general.name, "KeepMe");
        assert!(loaded.general.welcomed);
        assert_eq!(loaded.look.accent, "#112233");
        assert!((loaded.look.tint - 0.8).abs() < 1e-5);
        assert_eq!(loaded.feeds.github, "octocat");
        assert_eq!(loaded.bar.tray_pins, vec!["guid:1"]);
        assert_eq!(loaded.tools.file_manager, r"C:\Program Files\Files\Files.exe");
        assert_eq!(loaded.tools.task_manager, r"C:\Tools\SystemInformer.exe");
        assert_eq!(loaded.tools.settings, r"C:\Tools\Settings.exe");
        assert!(!loaded.general.alt_tab);
        assert_eq!(loaded.bar.edge, Edge::Top);
        assert_eq!(loaded.bar.hide, Hide::Covered);
        assert!(!loaded.bar.all_screens);
        assert!(loaded.bar.order.contains(&Island::Network));
        assert!(!loaded.bar.order.contains(&Island::Cpu));

        sel.set_enabled(FeatureId::Explorer, true);
        sel.set_enabled(FeatureId::TaskManager, true);
        load_and_merge_save(&path, &sel, &install_dir, None).unwrap();
        let reloaded = Config::load(&path);
        assert_eq!(reloaded.tools.file_manager, install_dir.join("rust-explorer.exe").to_string_lossy());
        assert_eq!(reloaded.tools.task_manager, install_dir.join("rtaskmgr-win32.exe").to_string_lossy());
        assert_eq!(reloaded.tools.settings, r"C:\Tools\Settings.exe");

        sel.set_enabled(FeatureId::Explorer, false);
        sel.task_manager.set_default = false;
        load_and_merge_save(&path, &sel, &install_dir, None).unwrap();
        let cleared = Config::load(&path);
        assert!(cleared.tools.file_manager.is_empty());
        assert!(cleared.tools.task_manager.is_empty());
        assert_eq!(cleared.tools.settings, r"C:\Tools\Settings.exe");

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn clear_managed_tools_clears_legacy_and_current_only() {
        let path = temp_config("clear-managed");
        fs::write(
            &path,
            "[tools]\nfile_manager = \"C:\\\\Smooth\\\\smooth-explorer.exe\"\ntask_manager = \"C:\\\\Tools\\\\CustomTM.exe\"\n",
        )
        .unwrap();

        assert!(clear_managed_tools_in_config(&path).unwrap());
        let loaded = Config::load(&path);
        assert!(loaded.tools.file_manager.is_empty());
        assert_eq!(loaded.tools.task_manager, r"C:\Tools\CustomTM.exe");
        assert!(!clear_managed_tools_in_config(&path).unwrap());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn disabling_islands_and_home_panel_keeps_fixed_bar_islands_intact() {
        let mut cfg = Config::default();
        cfg.bar.order.push(Island::Wallpaper);
        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Islands, false);
        sel.set_enabled(FeatureId::HomePanel, false);
        sel.set_enabled(FeatureId::Clipboard, false);

        merge_into_config(&mut cfg, &sel, Path::new(r"C:\Smooth"));

        assert!(cfg.bar.order.contains(&Island::Status));
        assert!(cfg.bar.order.contains(&Island::Pill));
        assert!(cfg.bar.order.contains(&Island::Apps));
        assert!(cfg.bar.order.contains(&Island::Wallpaper));
        for opt in OPTIONAL_ISLANDS {
            assert!(!cfg.bar.order.contains(&opt));
        }
        assert!(!cfg.home.media && !cfg.home.timer && !cfg.home.todo && !cfg.home.notifications && !cfg.home.calendar && !cfg.home.stash);
        assert!(!cfg.general.clips_key && !cfg.feeds.clipboard);
    }
}

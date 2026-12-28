use crate::features::{FeatureId, FeatureSelection, OPTIONAL_ISLANDS};
use smooth_core::config::Config;
use std::path::Path;

pub fn merge_into_config(cfg: &mut Config, sel: &FeatureSelection) {
    cfg.general.replace_taskbar = sel.is_enabled(FeatureId::Taskbar);
    cfg.bar.edge = sel.taskbar.edge;
    cfg.bar.hide = sel.taskbar.hide;
    cfg.bar.all_screens = sel.taskbar.all_screens;

    cfg.general.win_key = sel.is_enabled(FeatureId::StartSearch);

    if sel.is_enabled(FeatureId::Explorer) {
        cfg.general.explorer_key = sel.explorer.win_e;
        cfg.general.explorer_default = sel.explorer.open_folders;
    } else {
        cfg.general.explorer_key = false;
        cfg.general.explorer_default = false;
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

pub fn load_and_merge_save(config_path: &Path, sel: &FeatureSelection, lang_override: Option<&str>) -> Result<(), String> {
    let mut cfg = Config::load(config_path);
    merge_into_config(&mut cfg, sel);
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
    fn merge_preserves_untouched_user_settings_and_applies_selected_features() {
        let path = temp_config("preserve");
        fs::write(
            &path,
            "[general]\nname = \"KeepMe\"\nwelcomed = true\n\n[look]\naccent = \"#112233\"\ntint = 0.8\n\n[bar]\norder = [\"tray\", \"disk\", \"status\", \"pill\", \"apps\", \"wallpaper\"]\ntray_pins = [\"guid:1\"]\n\n[feeds]\ngithub = \"octocat\"\n",
        )
        .unwrap();

        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Explorer, false);
        sel.set_enabled(FeatureId::Switcher, false);
        sel.taskbar.edge = Edge::Top;
        sel.taskbar.hide = Hide::Covered;
        sel.taskbar.all_screens = false;
        sel.islands.network = true;
        sel.islands.cpu = false;

        load_and_merge_save(&path, &sel, None).unwrap();

        let loaded = Config::load(&path);
        assert_eq!(loaded.general.name, "KeepMe");
        assert!(loaded.general.welcomed);
        assert_eq!(loaded.look.accent, "#112233");
        assert!((loaded.look.tint - 0.8).abs() < 1e-5);
        assert_eq!(loaded.feeds.github, "octocat");
        assert_eq!(loaded.bar.tray_pins, vec!["guid:1"]);
        assert!(loaded.bar.order.contains(&Island::Tray));
        assert!(loaded.bar.order.contains(&Island::Wallpaper));
        assert!(!loaded.general.explorer_key);
        assert!(!loaded.general.explorer_default);
        assert!(!loaded.general.alt_tab);
        assert_eq!(loaded.bar.edge, Edge::Top);
        assert_eq!(loaded.bar.hide, Hide::Covered);
        assert!(!loaded.bar.all_screens);
        assert!(loaded.bar.order.contains(&Island::Network));
        assert!(!loaded.bar.order.contains(&Island::Cpu));

        sel.set_enabled(FeatureId::Explorer, true);
        load_and_merge_save(&path, &sel, None).unwrap();
        let reloaded = Config::load(&path);
        assert_eq!(reloaded.general.name, "KeepMe");
        assert!(reloaded.general.explorer_key);
        assert!(reloaded.general.explorer_default);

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

        merge_into_config(&mut cfg, &sel);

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

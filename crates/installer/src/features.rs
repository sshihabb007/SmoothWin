use serde::{Deserialize, Serialize};
use smooth_core::config::Config;
pub use smooth_core::config::{Edge, Hide, Island};
use std::path::PathBuf;

pub const FEATURE_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(usize)]
pub enum FeatureId {
    Taskbar = 0,
    StartSearch = 1,
    Explorer = 2,
    Switcher = 3,
    Clipboard = 4,
    VolumeQuick = 5,
    HomePanel = 6,
    Islands = 7,
}

impl FeatureId {
    pub const ALL: [FeatureId; FEATURE_COUNT] =
        [FeatureId::Taskbar, FeatureId::StartSearch, FeatureId::Explorer, FeatureId::Switcher, FeatureId::Clipboard, FeatureId::VolumeQuick, FeatureId::HomePanel, FeatureId::Islands];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_index(i: usize) -> Option<FeatureId> {
        match i {
            0 => Some(FeatureId::Taskbar),
            1 => Some(FeatureId::StartSearch),
            2 => Some(FeatureId::Explorer),
            3 => Some(FeatureId::Switcher),
            4 => Some(FeatureId::Clipboard),
            5 => Some(FeatureId::VolumeQuick),
            6 => Some(FeatureId::HomePanel),
            7 => Some(FeatureId::Islands),
            _ => None,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            FeatureId::Taskbar => "taskbar",
            FeatureId::StartSearch => "start-search",
            FeatureId::Explorer => "explorer",
            FeatureId::Switcher => "switcher",
            FeatureId::Clipboard => "clipboard",
            FeatureId::VolumeQuick => "volume-quick",
            FeatureId::HomePanel => "home-panel",
            FeatureId::Islands => "islands",
        }
    }

    pub fn from_key(s: &str) -> Option<FeatureId> {
        let lower = s.trim().to_ascii_lowercase();
        FeatureId::ALL.into_iter().find(|f| f.key() == lower)
    }

    pub const fn has_settings(self) -> bool {
        matches!(self, FeatureId::Taskbar | FeatureId::Explorer | FeatureId::HomePanel | FeatureId::Islands)
    }

    pub const fn is_bottom_bar(self) -> bool {
        matches!(self, FeatureId::Taskbar)
    }

    pub fn title(self) -> &'static str {
        let key = match self {
            FeatureId::Taskbar => "Floating Bar & Taskbar",
            FeatureId::StartSearch => "Start & Search",
            FeatureId::Explorer => "Smooth Explorer",
            FeatureId::Switcher => "Window Switcher",
            FeatureId::Clipboard => "Clipboard & Stash",
            FeatureId::VolumeQuick => "Volume & Quick",
            FeatureId::HomePanel => "Home Panel & Pill",
            FeatureId::Islands => "System & AI Islands",
        };
        crate::i18n::tr(key)
    }

    pub fn description(self) -> &'static str {
        let key = match self {
            FeatureId::Taskbar => "Replaces the Windows taskbar with Smooth's floating glass bar. Restores automatically on exit.",
            FeatureId::StartSearch => "Opens Smooth's fast Start menu and app/file/web search when pressing the Windows key.",
            FeatureId::Explorer => "Installs Smooth Explorer, a fast dark-mode file manager with tabs, dual pane, and Win+E support.",
            FeatureId::Switcher => "Replaces Alt+Tab with Smooth's live visual window switcher.",
            FeatureId::Clipboard => "Turns on Win+V clipboard history and the Home panel quick-drop stash.",
            FeatureId::VolumeQuick => "Shows Smooth's sleek OSD for volume, brightness, and media keys.",
            FeatureId::HomePanel => "Enables media controls, focus timer, to-do list, notifications, and calendar in the Home panel.",
            FeatureId::Islands => "Shows live system monitors (CPU, memory, disk, network) and AI usage rings right on the bar.",
        };
        crate::i18n::tr(key)
    }
}

pub const OPTIONAL_ISLANDS: [Island; 8] = [Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::ShowDesktop];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskbarOpts {
    pub edge: Edge,
    pub hide: Hide,
    pub all_screens: bool,
}

impl Default for TaskbarOpts {
    fn default() -> Self {
        Self { edge: Edge::Bottom, hide: Hide::Never, all_screens: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerOpts {
    pub win_e: bool,
    pub open_folders: bool,
}

impl Default for ExplorerOpts {
    fn default() -> Self {
        Self { win_e: true, open_folders: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomePanelOpts {
    pub media: bool,
    pub timer: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
}

impl Default for HomePanelOpts {
    fn default() -> Self {
        Self { media: true, timer: true, todo: true, notifications: true, calendar: true }
    }
}

impl HomePanelOpts {
    pub fn any_enabled(&self) -> bool {
        self.media || self.timer || self.todo || self.notifications || self.calendar
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IslandsOpts {
    pub memory: bool,
    pub cpu: bool,
    pub disk: bool,
    pub network: bool,
    pub ai: bool,
    pub github: bool,
    pub screen_time: bool,
    pub show_desktop: bool,
}

impl Default for IslandsOpts {
    fn default() -> Self {
        Self { memory: true, cpu: true, disk: true, network: false, ai: true, github: false, screen_time: false, show_desktop: false }
    }
}

impl IslandsOpts {
    pub fn from_order(order: &[Island]) -> Self {
        Self {
            memory: order.contains(&Island::Memory),
            cpu: order.contains(&Island::Cpu),
            disk: order.contains(&Island::Disk),
            network: order.contains(&Island::Network),
            ai: order.contains(&Island::Ai),
            github: order.contains(&Island::Github),
            screen_time: order.contains(&Island::ScreenTime),
            show_desktop: order.contains(&Island::ShowDesktop),
        }
    }

    pub fn get(&self, island: Island) -> bool {
        match island {
            Island::Memory => self.memory,
            Island::Cpu => self.cpu,
            Island::Disk => self.disk,
            Island::Network => self.network,
            Island::Ai => self.ai,
            Island::Github => self.github,
            Island::ScreenTime => self.screen_time,
            Island::ShowDesktop => self.show_desktop,
            _ => false,
        }
    }

    pub fn set(&mut self, island: Island, on: bool) {
        match island {
            Island::Memory => self.memory = on,
            Island::Cpu => self.cpu = on,
            Island::Disk => self.disk = on,
            Island::Network => self.network = on,
            Island::Ai => self.ai = on,
            Island::Github => self.github = on,
            Island::ScreenTime => self.screen_time = on,
            Island::ShowDesktop => self.show_desktop = on,
            _ => {}
        }
    }

    pub fn any_enabled(&self) -> bool {
        OPTIONAL_ISLANDS.into_iter().any(|i| self.get(i))
    }

    pub fn apply_to_order(&self, order: &mut Vec<Island>) {
        order.retain(|i| !OPTIONAL_ISLANDS.contains(i) || self.get(*i));
        let left_group = [Island::Disk, Island::Memory, Island::Cpu, Island::Network];
        let right_group = [Island::Ai, Island::Github, Island::ScreenTime, Island::ShowDesktop];

        for island in left_group {
            if self.get(island) && !order.contains(&island) {
                let pos = order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                order.insert(pos, island);
            }
        }
        for island in right_group {
            if self.get(island) && !order.contains(&island) {
                order.push(island);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureSelection {
    pub enabled: [bool; FEATURE_COUNT],
    pub taskbar: TaskbarOpts,
    pub explorer: ExplorerOpts,
    pub home_panel: HomePanelOpts,
    pub islands: IslandsOpts,
}

impl Default for FeatureSelection {
    fn default() -> Self {
        Self::default_fresh()
    }
}

impl FeatureSelection {
    pub fn default_fresh() -> Self {
        Self { enabled: [true; FEATURE_COUNT], taskbar: TaskbarOpts::default(), explorer: ExplorerOpts::default(), home_panel: HomePanelOpts::default(), islands: IslandsOpts::default() }
    }

    pub fn from_installed(cfg: &Config, has_explorer_exe: bool) -> Self {
        let taskbar = TaskbarOpts { edge: cfg.bar.edge, hide: cfg.bar.hide, all_screens: cfg.bar.all_screens };
        let explorer = if has_explorer_exe { ExplorerOpts { win_e: cfg.general.explorer_key, open_folders: cfg.general.explorer_default } } else { ExplorerOpts::default() };
        let home_panel = HomePanelOpts { media: cfg.home.media, timer: cfg.home.timer, todo: cfg.home.todo, notifications: cfg.home.notifications, calendar: cfg.home.calendar };
        let islands = IslandsOpts::from_order(&cfg.bar.order);
        let enabled = [
            cfg.general.replace_taskbar,
            cfg.general.win_key,
            has_explorer_exe,
            cfg.general.alt_tab,
            cfg.general.clips_key || cfg.feeds.clipboard || cfg.home.stash,
            cfg.general.media_keys,
            home_panel.any_enabled(),
            islands.any_enabled(),
        ];
        Self { enabled, taskbar, explorer, home_panel, islands }
    }

    pub fn is_enabled(&self, id: FeatureId) -> bool {
        self.enabled[id.index()]
    }

    pub fn set_enabled(&mut self, id: FeatureId, on: bool) {
        self.enabled[id.index()] = on;
        if on {
            match id {
                FeatureId::HomePanel if !self.home_panel.any_enabled() => {
                    self.home_panel = HomePanelOpts::default();
                }
                FeatureId::Islands if !self.islands.any_enabled() => {
                    self.islands = IslandsOpts::default();
                }
                _ => {}
            }
        }
    }

    pub fn toggle(&mut self, id: FeatureId) -> bool {
        let next = !self.is_enabled(id);
        self.set_enabled(id, next);
        next
    }

    pub fn sync_home_panel_toggle(&mut self) {
        self.enabled[FeatureId::HomePanel.index()] = self.home_panel.any_enabled();
    }

    pub fn sync_islands_toggle(&mut self) {
        self.enabled[FeatureId::Islands.index()] = self.islands.any_enabled();
    }

    pub fn enabled_count(&self) -> usize {
        self.enabled.iter().filter(|&&b| b).count()
    }

    pub fn any_enabled(&self) -> bool {
        self.enabled.iter().any(|&b| b)
    }

    pub fn sub_options_differ(&self, other: &Self, id: FeatureId) -> bool {
        if !self.is_enabled(id) || !other.is_enabled(id) {
            return false;
        }
        match id {
            FeatureId::Taskbar => self.taskbar != other.taskbar,
            FeatureId::Explorer => self.explorer != other.explorer,
            FeatureId::HomePanel => self.home_panel != other.home_panel,
            FeatureId::Islands => self.islands != other.islands,
            _ => false,
        }
    }
}

pub fn default_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join(smooth_core::APP)
}

pub fn default_data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SMOOTH_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(smooth_core::APP)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupOptions {
    pub install_dir: PathBuf,
    pub autostart: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub launch_after: bool,
    pub register_system: bool,
    pub delete_data_on_uninstall: bool,
}

impl Default for SetupOptions {
    fn default() -> Self {
        Self::default_with_dir(default_install_dir())
    }
}

impl SetupOptions {
    pub fn default_with_dir(install_dir: PathBuf) -> Self {
        Self { install_dir, autostart: true, start_menu_shortcut: true, desktop_shortcut: false, launch_after: true, register_system: true, delete_data_on_uninstall: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallSnapshot {
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub smooth_installed: bool,
    pub explorer_installed: bool,
    pub setup_installed: bool,
    pub smooth_stale: bool,
    pub explorer_stale: bool,
    pub config_exists: bool,
    pub autostart: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub installed_version: Option<String>,
    pub installed_features: FeatureSelection,
}

impl InstallSnapshot {
    pub fn fresh(install_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            install_dir,
            data_dir,
            smooth_installed: false,
            explorer_installed: false,
            setup_installed: false,
            smooth_stale: false,
            explorer_stale: false,
            config_exists: false,
            autostart: false,
            start_menu_shortcut: false,
            desktop_shortcut: false,
            installed_version: None,
            installed_features: FeatureSelection::default_fresh(),
        }
    }

    pub fn is_installed(&self) -> bool {
        self.smooth_installed
    }

    pub fn any_stale(&self) -> bool {
        (self.smooth_installed && self.smooth_stale) || (self.explorer_installed && self.explorer_stale)
    }

    pub fn is_feature_installed(&self, id: FeatureId) -> bool {
        self.smooth_installed && self.installed_features.is_enabled(id)
    }

    pub fn is_feature_stale(&self, id: FeatureId) -> bool {
        if !self.is_feature_installed(id) {
            return false;
        }
        match id {
            FeatureId::Explorer => self.explorer_installed && self.explorer_stale,
            _ => self.smooth_stale,
        }
    }

    pub fn initial_selection(&self) -> FeatureSelection {
        if self.smooth_installed { self.installed_features.clone() } else { FeatureSelection::default_fresh() }
    }

    pub fn initial_setup_options(&self) -> SetupOptions {
        if self.smooth_installed {
            SetupOptions {
                install_dir: self.install_dir.clone(),
                autostart: self.autostart,
                start_menu_shortcut: self.start_menu_shortcut,
                desktop_shortcut: self.desktop_shortcut,
                launch_after: true,
                register_system: true,
                delete_data_on_uninstall: false,
            }
        } else {
            SetupOptions::default_with_dir(self.install_dir.clone())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanKind {
    Install,
    Apply,
    Update,
    Uninstall,
    UpToDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FeatureAction {
    Unchanged,
    Install,
    Remove,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub kind: PlanKind,
    pub install_smooth: bool,
    pub remove_smooth: bool,
    pub install_explorer: bool,
    pub remove_explorer: bool,
    pub write_config: bool,
    pub update_shortcuts: bool,
    pub actions: [FeatureAction; FEATURE_COUNT],
    pub to_install: Vec<FeatureId>,
    pub to_remove: Vec<FeatureId>,
    pub to_update: Vec<FeatureId>,
}

impl Plan {
    pub fn is_noop(&self) -> bool {
        self.kind == PlanKind::UpToDate
    }

    pub fn action(&self, id: FeatureId) -> FeatureAction {
        self.actions[id.index()]
    }

    pub fn uninstall(snapshot: &InstallSnapshot) -> Self {
        let mut actions = [FeatureAction::Unchanged; FEATURE_COUNT];
        let mut to_remove = Vec::new();
        for id in FeatureId::ALL {
            if snapshot.is_feature_installed(id) {
                actions[id.index()] = FeatureAction::Remove;
                to_remove.push(id);
            }
        }
        Self {
            kind: PlanKind::Uninstall,
            install_smooth: false,
            remove_smooth: snapshot.smooth_installed,
            install_explorer: false,
            remove_explorer: snapshot.explorer_installed,
            write_config: false,
            update_shortcuts: true,
            actions,
            to_install: Vec::new(),
            to_remove,
            to_update: Vec::new(),
        }
    }

    pub fn compute(snapshot: &InstallSnapshot, desired: &FeatureSelection, options: &SetupOptions, update_mode: bool) -> Self {
        let mut actions = [FeatureAction::Unchanged; FEATURE_COUNT];
        let mut to_install = Vec::new();
        let mut to_remove = Vec::new();
        let mut to_update = Vec::new();

        if !snapshot.smooth_installed {
            if !desired.any_enabled() {
                return Self {
                    kind: PlanKind::UpToDate,
                    install_smooth: false,
                    remove_smooth: false,
                    install_explorer: false,
                    remove_explorer: false,
                    write_config: false,
                    update_shortcuts: false,
                    actions,
                    to_install,
                    to_remove,
                    to_update,
                };
            }
            for id in FeatureId::ALL {
                if desired.is_enabled(id) {
                    actions[id.index()] = FeatureAction::Install;
                    to_install.push(id);
                }
            }
            return Self {
                kind: PlanKind::Install,
                install_smooth: true,
                remove_smooth: false,
                install_explorer: desired.is_enabled(FeatureId::Explorer),
                remove_explorer: false,
                write_config: true,
                update_shortcuts: true,
                actions,
                to_install,
                to_remove,
                to_update,
            };
        }

        if update_mode {
            let install_smooth = snapshot.smooth_stale;
            let install_explorer = snapshot.explorer_installed && snapshot.explorer_stale;
            for id in FeatureId::ALL {
                if snapshot.is_feature_stale(id) {
                    actions[id.index()] = FeatureAction::Update;
                    to_update.push(id);
                }
            }
            let kind = if install_smooth || install_explorer { PlanKind::Update } else { PlanKind::UpToDate };
            return Self {
                kind,
                install_smooth,
                remove_smooth: false,
                install_explorer,
                remove_explorer: false,
                write_config: false,
                update_shortcuts: install_smooth || install_explorer,
                actions,
                to_install,
                to_remove,
                to_update,
            };
        }

        if !desired.any_enabled() {
            return Self::uninstall(snapshot);
        }

        let dir_changed = options.install_dir != snapshot.install_dir;
        for id in FeatureId::ALL {
            let was = snapshot.installed_features.is_enabled(id);
            let now = desired.is_enabled(id);
            match (was, now) {
                (false, true) => {
                    actions[id.index()] = FeatureAction::Install;
                    to_install.push(id);
                }
                (true, false) => {
                    actions[id.index()] = FeatureAction::Remove;
                    to_remove.push(id);
                }
                (true, true) if desired.sub_options_differ(&snapshot.installed_features, id) || dir_changed => {
                    actions[id.index()] = FeatureAction::Update;
                    to_update.push(id);
                }
                _ => {}
            }
        }

        let explorer_newly_added = desired.is_enabled(FeatureId::Explorer) && !snapshot.explorer_installed;
        let install_explorer = desired.is_enabled(FeatureId::Explorer) && (!snapshot.explorer_installed || snapshot.explorer_stale || dir_changed);
        let remove_explorer = !desired.is_enabled(FeatureId::Explorer) && snapshot.explorer_installed;
        let install_smooth = snapshot.smooth_stale || dir_changed;
        let opts_changed = dir_changed
            || (options.register_system
                && (options.autostart != snapshot.autostart || options.start_menu_shortcut != snapshot.start_menu_shortcut || options.desktop_shortcut != snapshot.desktop_shortcut));

        let has_feature_or_opt_change = !to_install.is_empty() || !to_remove.is_empty() || !to_update.is_empty() || explorer_newly_added || remove_explorer || opts_changed;

        if has_feature_or_opt_change {
            Self {
                kind: PlanKind::Apply,
                install_smooth,
                remove_smooth: false,
                install_explorer,
                remove_explorer,
                write_config: true,
                update_shortcuts: true,
                actions,
                to_install,
                to_remove,
                to_update,
            }
        } else if snapshot.any_stale() {
            for id in FeatureId::ALL {
                if snapshot.is_feature_stale(id) {
                    actions[id.index()] = FeatureAction::Update;
                    to_update.push(id);
                }
            }
            Self {
                kind: PlanKind::Update,
                install_smooth: snapshot.smooth_stale,
                remove_smooth: false,
                install_explorer: snapshot.explorer_installed && snapshot.explorer_stale,
                remove_explorer: false,
                write_config: false,
                update_shortcuts: true,
                actions,
                to_install,
                to_remove,
                to_update,
            }
        } else {
            Self {
                kind: PlanKind::UpToDate,
                install_smooth: false,
                remove_smooth: false,
                install_explorer: false,
                remove_explorer: false,
                write_config: false,
                update_shortcuts: false,
                actions,
                to_install,
                to_remove,
                to_update,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed_snapshot(explorer: bool, stale: bool) -> InstallSnapshot {
        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Explorer, explorer);
        InstallSnapshot {
            install_dir: PathBuf::from(r"C:\Test\Smooth"),
            data_dir: PathBuf::from(r"C:\Test\Data"),
            smooth_installed: true,
            explorer_installed: explorer,
            setup_installed: true,
            smooth_stale: stale,
            explorer_stale: explorer && stale,
            config_exists: true,
            autostart: true,
            start_menu_shortcut: true,
            desktop_shortcut: false,
            installed_version: Some("0.6.0".into()),
            installed_features: sel,
        }
    }

    #[test]
    fn feature_round_trip_keys_and_indices() {
        for (i, id) in FeatureId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(FeatureId::from_index(i), Some(id));
            assert_eq!(FeatureId::from_key(id.key()), Some(id));
        }
        assert_eq!(FeatureId::from_index(FEATURE_COUNT), None);
        assert_eq!(FeatureId::from_key("unknown"), None);
    }

    #[test]
    fn fresh_plan_installs_selected_features_and_respects_explorer_toggle() {
        let snap = InstallSnapshot::fresh(PathBuf::from(r"C:\Test\Smooth"), PathBuf::from(r"C:\Test\Data"));
        let opts = SetupOptions::default_with_dir(snap.install_dir.clone());

        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Explorer, false);
        let plan = Plan::compute(&snap, &sel, &opts, false);
        assert_eq!(plan.kind, PlanKind::Install);
        assert!(plan.install_smooth);
        assert!(!plan.install_explorer);
        assert!(plan.write_config);
        assert_eq!(plan.action(FeatureId::Explorer), FeatureAction::Unchanged);
        assert_eq!(plan.action(FeatureId::Taskbar), FeatureAction::Install);
        assert_eq!(plan.to_install.len(), FEATURE_COUNT - 1);

        let none = FeatureSelection { enabled: [false; FEATURE_COUNT], ..FeatureSelection::default_fresh() };
        let empty = Plan::compute(&snap, &none, &opts, false);
        assert_eq!(empty.kind, PlanKind::UpToDate);
        assert!(!empty.install_smooth);
    }

    #[test]
    fn installed_plan_computes_exact_delta_and_sub_option_updates() {
        let snap = installed_snapshot(false, false);
        let opts = snap.initial_setup_options();
        let mut desired = snap.initial_selection();

        assert_eq!(Plan::compute(&snap, &desired, &opts, false).kind, PlanKind::UpToDate);

        desired.set_enabled(FeatureId::Explorer, true);
        desired.set_enabled(FeatureId::Switcher, false);
        desired.taskbar.edge = Edge::Top;

        let plan = Plan::compute(&snap, &desired, &opts, false);
        assert_eq!(plan.kind, PlanKind::Apply);
        assert!(plan.install_explorer);
        assert!(!plan.remove_explorer);
        assert!(plan.write_config);
        assert_eq!(plan.to_install, vec![FeatureId::Explorer]);
        assert_eq!(plan.to_remove, vec![FeatureId::Switcher]);
        assert_eq!(plan.to_update, vec![FeatureId::Taskbar]);
    }

    #[test]
    fn installed_plan_detects_staleness_and_full_uninstall() {
        let snap = installed_snapshot(true, true);
        let opts = snap.initial_setup_options();
        let desired = snap.initial_selection();

        let update = Plan::compute(&snap, &desired, &opts, false);
        assert_eq!(update.kind, PlanKind::Update);
        assert!(update.install_smooth && update.install_explorer);
        assert!(!update.write_config);
        assert_eq!(update.to_update.len(), FEATURE_COUNT);

        let none = FeatureSelection { enabled: [false; FEATURE_COUNT], ..desired };
        let uninstall = Plan::compute(&snap, &none, &opts, false);
        assert_eq!(uninstall.kind, PlanKind::Uninstall);
        assert!(uninstall.remove_smooth && uninstall.remove_explorer);
        assert_eq!(uninstall.to_remove.len(), FEATURE_COUNT);
    }

    #[test]
    fn islands_apply_preserves_fixed_and_unmanaged_islands() {
        let mut order = vec![Island::Tray, Island::Disk, Island::Status, Island::Pill, Island::Apps, Island::Wallpaper];
        let opts = IslandsOpts { memory: true, cpu: false, disk: false, network: true, ai: true, github: false, screen_time: false, show_desktop: true };
        opts.apply_to_order(&mut order);
        assert!(order.contains(&Island::Tray));
        assert!(order.contains(&Island::Wallpaper));
        assert!(order.contains(&Island::Status));
        assert!(order.contains(&Island::Pill));
        assert!(order.contains(&Island::Apps));
        assert!(!order.contains(&Island::Disk));
        assert!(order.contains(&Island::Memory));
        assert!(order.contains(&Island::Network));
        assert!(order.contains(&Island::Ai));
        assert!(order.contains(&Island::ShowDesktop));
    }

    #[test]
    fn toggling_home_or_islands_restores_defaults_when_all_sub_opts_false() {
        let mut sel = FeatureSelection::default_fresh();
        sel.home_panel = HomePanelOpts { media: false, timer: false, todo: false, notifications: false, calendar: false };
        sel.sync_home_panel_toggle();
        assert!(!sel.is_enabled(FeatureId::HomePanel));
        sel.set_enabled(FeatureId::HomePanel, true);
        assert!(sel.home_panel.any_enabled());

        sel.islands = IslandsOpts { memory: false, cpu: false, disk: false, network: false, ai: false, github: false, screen_time: false, show_desktop: false };
        sel.sync_islands_toggle();
        assert!(!sel.is_enabled(FeatureId::Islands));
        sel.set_enabled(FeatureId::Islands, true);
        assert!(sel.islands.any_enabled());
    }
}

use serde::{Deserialize, Serialize};
use smooth_core::config::Config;
pub use smooth_core::config::{Edge, Hide, Island, Tool};
use std::path::PathBuf;

pub const FEATURE_COUNT: usize = 12;
pub const COMPANION_COUNT: usize = 6;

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
    TaskManager = 8,
    PhotoView = 9,
    DiskTools = 10,
    WinTools = 11,
}

impl FeatureId {
    pub const ALL: [FeatureId; FEATURE_COUNT] = [
        FeatureId::Taskbar,
        FeatureId::StartSearch,
        FeatureId::Explorer,
        FeatureId::Switcher,
        FeatureId::Clipboard,
        FeatureId::VolumeQuick,
        FeatureId::HomePanel,
        FeatureId::Islands,
        FeatureId::TaskManager,
        FeatureId::PhotoView,
        FeatureId::DiskTools,
        FeatureId::WinTools,
    ];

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
            8 => Some(FeatureId::TaskManager),
            9 => Some(FeatureId::PhotoView),
            10 => Some(FeatureId::DiskTools),
            11 => Some(FeatureId::WinTools),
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
            FeatureId::TaskManager => "task-manager",
            FeatureId::PhotoView => "photoview",
            FeatureId::DiskTools => "disk-tools",
            FeatureId::WinTools => "wintools",
        }
    }

    pub fn from_key(s: &str) -> Option<FeatureId> {
        let lower = s.trim().to_ascii_lowercase();
        FeatureId::ALL.into_iter().find(|f| f.key() == lower)
    }

    pub const fn has_settings(self) -> bool {
        matches!(
            self,
            FeatureId::Taskbar | FeatureId::Explorer | FeatureId::TaskManager | FeatureId::WinTools | FeatureId::HomePanel | FeatureId::Islands
        )
    }

    pub const fn is_bottom_bar(self) -> bool {
        matches!(self, FeatureId::Taskbar)
    }

    pub const fn is_companion(self) -> bool {
        matches!(self, FeatureId::Explorer | FeatureId::TaskManager | FeatureId::PhotoView | FeatureId::DiskTools | FeatureId::WinTools)
    }

    pub fn companions(self) -> impl Iterator<Item = &'static CompanionSpec> {
        COMPANIONS.iter().filter(move |c| c.feature == self)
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
            FeatureId::TaskManager => "Task Manager",
            FeatureId::PhotoView => "PhotoView",
            FeatureId::DiskTools => "Disk Tools",
            FeatureId::WinTools => "WinTools Suite",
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
            FeatureId::TaskManager => "Installs Smooth Task Manager (rtaskmgr-win32), a fast native process monitor with optional Ctrl+Shift+Esc binding.",
            FeatureId::PhotoView => "Installs Smooth PhotoView, a fast native image viewer synced with your Smooth theme.",
            FeatureId::DiskTools => "Installs Smooth Disk Analyzer (WizTree) and the rs-du CLI for instant NTFS disk usage inspection.",
            FeatureId::WinTools => "Installs Smooth Notepad, Calculator, and Media Player as lightweight per-user WinTools companions.",
        };
        crate::i18n::tr(key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(usize)]
pub enum CompanionId {
    Explorer = 0,
    TaskManager = 1,
    PhotoView = 2,
    WizTree = 3,
    RsDu = 4,
    WinTools = 5,
}

impl CompanionId {
    pub const ALL: [CompanionId; COMPANION_COUNT] = [
        CompanionId::Explorer,
        CompanionId::TaskManager,
        CompanionId::PhotoView,
        CompanionId::WizTree,
        CompanionId::RsDu,
        CompanionId::WinTools,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn spec(self) -> &'static CompanionSpec {
        &COMPANIONS[self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutSpec {
    pub link_name: &'static str,
    pub args: &'static str,
    pub description: &'static str,
    pub icon_index: Option<i32>,
    pub sub_key: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompanionSpec {
    pub id: CompanionId,
    pub exe_name: &'static str,
    pub feature: FeatureId,
    pub tool_slot: Option<Tool>,
    pub legacy_exe_names: &'static [&'static str],
    pub shortcuts: &'static [ShortcutSpec],
    pub default_enabled: bool,
}

impl CompanionSpec {
    pub fn matches_managed_tool_path(&self, raw: &str) -> bool {
        let trimmed = raw.trim().trim_matches('"').trim();
        if trimmed.is_empty() {
            return false;
        }
        let file_name = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
        file_name.eq_ignore_ascii_case(self.exe_name) || self.legacy_exe_names.iter().any(|legacy| file_name.eq_ignore_ascii_case(legacy))
    }
}

pub const COMPANIONS: [CompanionSpec; COMPANION_COUNT] = [
    CompanionSpec {
        id: CompanionId::Explorer,
        exe_name: "rust-explorer.exe",
        feature: FeatureId::Explorer,
        tool_slot: Some(Tool::Files),
        legacy_exe_names: &["smooth-explorer.exe"],
        shortcuts: &[ShortcutSpec {
            link_name: "Smooth Explorer.lnk",
            args: "",
            description: "Smooth Explorer — fast dark-mode file manager",
            icon_index: None,
            sub_key: None,
        }],
        default_enabled: true,
    },
    CompanionSpec {
        id: CompanionId::TaskManager,
        exe_name: "rtaskmgr-win32.exe",
        feature: FeatureId::TaskManager,
        tool_slot: Some(Tool::TaskManager),
        legacy_exe_names: &[],
        shortcuts: &[ShortcutSpec {
            link_name: "Smooth Task Manager.lnk",
            args: "",
            description: "Smooth Task Manager — fast native process and performance monitor",
            icon_index: None,
            sub_key: None,
        }],
        default_enabled: true,
    },
    CompanionSpec {
        id: CompanionId::PhotoView,
        exe_name: "photoview.exe",
        feature: FeatureId::PhotoView,
        tool_slot: None,
        legacy_exe_names: &[],
        shortcuts: &[ShortcutSpec {
            link_name: "Smooth PhotoView.lnk",
            args: "",
            description: "Smooth PhotoView — fast native image viewer",
            icon_index: None,
            sub_key: None,
        }],
        default_enabled: true,
    },
    CompanionSpec {
        id: CompanionId::WizTree,
        exe_name: "wiztree.exe",
        feature: FeatureId::DiskTools,
        tool_slot: None,
        legacy_exe_names: &[],
        shortcuts: &[ShortcutSpec {
            link_name: "Smooth Disk Analyzer.lnk",
            args: "",
            description: "Smooth Disk Analyzer — instant NTFS disk space analyzer",
            icon_index: None,
            sub_key: None,
        }],
        default_enabled: true,
    },
    CompanionSpec {
        id: CompanionId::RsDu,
        exe_name: "rs-du.exe",
        feature: FeatureId::DiskTools,
        tool_slot: None,
        legacy_exe_names: &[],
        shortcuts: &[],
        default_enabled: true,
    },
    CompanionSpec {
        id: CompanionId::WinTools,
        exe_name: "wintools.exe",
        feature: FeatureId::WinTools,
        tool_slot: None,
        legacy_exe_names: &[],
        shortcuts: &[
            ShortcutSpec {
                link_name: "Smooth Notepad.lnk",
                args: "notepad",
                description: "Smooth Notepad — fast lightweight text editor",
                icon_index: Some(0),
                sub_key: Some("notepad"),
            },
            ShortcutSpec {
                link_name: "Smooth Calculator.lnk",
                args: "calc",
                description: "Smooth Calculator — quick native calculator",
                icon_index: Some(1),
                sub_key: Some("calc"),
            },
            ShortcutSpec {
                link_name: "Smooth Media Player.lnk",
                args: "player",
                description: "Smooth Media Player — lightweight media player",
                icon_index: Some(6),
                sub_key: Some("player"),
            },
        ],
        default_enabled: true,
    },
];

pub fn companion_by_exe(exe_name: &str) -> Option<&'static CompanionSpec> {
    COMPANIONS.iter().find(|c| c.exe_name.eq_ignore_ascii_case(exe_name))
}

pub fn companion_for_tool(tool: Tool) -> Option<&'static CompanionSpec> {
    COMPANIONS.iter().find(|c| c.tool_slot == Some(tool))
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
    pub set_default: bool,
}

impl Default for ExplorerOpts {
    fn default() -> Self {
        Self { set_default: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskManagerOpts {
    pub set_default: bool,
}

impl Default for TaskManagerOpts {
    fn default() -> Self {
        Self { set_default: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WinToolsOpts {
    pub notepad: bool,
    pub calc: bool,
    pub player: bool,
}

impl Default for WinToolsOpts {
    fn default() -> Self {
        Self { notepad: true, calc: true, player: true }
    }
}

impl WinToolsOpts {
    pub fn any_enabled(&self) -> bool {
        self.notepad || self.calc || self.player
    }

    pub fn shortcut_enabled(&self, sub_key: Option<&str>) -> bool {
        match sub_key {
            Some("notepad") => self.notepad,
            Some("calc") => self.calc,
            Some("player") => self.player,
            _ => true,
        }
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionState {
    pub installed: bool,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureSelection {
    pub enabled: [bool; FEATURE_COUNT],
    pub taskbar: TaskbarOpts,
    pub explorer: ExplorerOpts,
    pub task_manager: TaskManagerOpts,
    pub wintools: WinToolsOpts,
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
        let mut enabled = [true; FEATURE_COUNT];
        for spec in &COMPANIONS {
            enabled[spec.feature.index()] = spec.default_enabled;
        }
        Self {
            enabled,
            taskbar: TaskbarOpts::default(),
            explorer: ExplorerOpts::default(),
            task_manager: TaskManagerOpts::default(),
            wintools: WinToolsOpts::default(),
            home_panel: HomePanelOpts::default(),
            islands: IslandsOpts::default(),
        }
    }

    pub fn from_installed(cfg: &Config, companions: &[CompanionState; COMPANION_COUNT], detected_wintools: WinToolsOpts) -> Self {
        let taskbar = TaskbarOpts { edge: cfg.bar.edge, hide: cfg.bar.hide, all_screens: cfg.bar.all_screens };
        let has_explorer = companions[CompanionId::Explorer.index()].installed;
        let has_taskmgr = companions[CompanionId::TaskManager.index()].installed;
        let has_photoview = companions[CompanionId::PhotoView.index()].installed;
        let has_disk_tools = companions[CompanionId::WizTree.index()].installed || companions[CompanionId::RsDu.index()].installed;
        let has_wintools = companions[CompanionId::WinTools.index()].installed;

        let explorer = if has_explorer {
            ExplorerOpts {
                set_default: cfg.tools.chosen(Tool::Files).is_some_and(|p| CompanionId::Explorer.spec().matches_managed_tool_path(p)),
            }
        } else {
            ExplorerOpts::default()
        };
        let task_manager = if has_taskmgr {
            TaskManagerOpts {
                set_default: cfg.tools.chosen(Tool::TaskManager).is_some_and(|p| CompanionId::TaskManager.spec().matches_managed_tool_path(p)),
            }
        } else {
            TaskManagerOpts::default()
        };
        let wintools = if has_wintools && detected_wintools.any_enabled() { detected_wintools } else { WinToolsOpts::default() };

        let home_panel = HomePanelOpts { media: cfg.home.media, timer: cfg.home.timer, todo: cfg.home.todo, notifications: cfg.home.notifications, calendar: cfg.home.calendar };
        let islands = IslandsOpts::from_order(&cfg.bar.order);

        let mut enabled = [false; FEATURE_COUNT];
        enabled[FeatureId::Taskbar.index()] = cfg.general.replace_taskbar;
        enabled[FeatureId::StartSearch.index()] = cfg.general.win_key;
        enabled[FeatureId::Explorer.index()] = has_explorer;
        enabled[FeatureId::Switcher.index()] = cfg.general.alt_tab;
        enabled[FeatureId::Clipboard.index()] = cfg.general.clips_key || cfg.feeds.clipboard || cfg.home.stash;
        enabled[FeatureId::VolumeQuick.index()] = cfg.general.media_keys;
        enabled[FeatureId::HomePanel.index()] = home_panel.any_enabled();
        enabled[FeatureId::Islands.index()] = islands.any_enabled();
        enabled[FeatureId::TaskManager.index()] = has_taskmgr;
        enabled[FeatureId::PhotoView.index()] = has_photoview;
        enabled[FeatureId::DiskTools.index()] = has_disk_tools;
        enabled[FeatureId::WinTools.index()] = has_wintools;

        Self { enabled, taskbar, explorer, task_manager, wintools, home_panel, islands }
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
                FeatureId::WinTools if !self.wintools.any_enabled() => {
                    self.wintools = WinToolsOpts::default();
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

    pub fn sync_wintools_toggle(&mut self) {
        self.enabled[FeatureId::WinTools.index()] = self.wintools.any_enabled();
    }

    pub fn wants_tool_default(&self, cid: CompanionId) -> bool {
        match cid {
            CompanionId::Explorer => self.is_enabled(FeatureId::Explorer) && self.explorer.set_default,
            CompanionId::TaskManager => self.is_enabled(FeatureId::TaskManager) && self.task_manager.set_default,
            _ => false,
        }
    }

    pub fn is_shortcut_enabled(&self, cid: CompanionId, sub_key: Option<&str>) -> bool {
        match cid {
            CompanionId::WinTools => self.is_enabled(FeatureId::WinTools) && self.wintools.shortcut_enabled(sub_key),
            _ => self.is_enabled(cid.spec().feature),
        }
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
            FeatureId::TaskManager => self.task_manager != other.task_manager,
            FeatureId::WinTools => self.wintools != other.wintools,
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
    pub setup_installed: bool,
    pub smooth_stale: bool,
    pub companions: [CompanionState; COMPANION_COUNT],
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
            setup_installed: false,
            smooth_stale: false,
            companions: std::array::from_fn(|_| CompanionState::default()),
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

    pub fn is_companion_installed(&self, id: CompanionId) -> bool {
        self.companions[id.index()].installed
    }

    pub fn is_companion_stale(&self, id: CompanionId) -> bool {
        let state = &self.companions[id.index()];
        state.installed && state.stale
    }

    pub fn any_stale(&self) -> bool {
        (self.smooth_installed && self.smooth_stale) || CompanionId::ALL.into_iter().any(|c| self.is_companion_stale(c))
    }

    pub fn is_feature_installed(&self, id: FeatureId) -> bool {
        self.smooth_installed && self.installed_features.is_enabled(id)
    }

    pub fn is_feature_stale(&self, id: FeatureId) -> bool {
        if !self.is_feature_installed(id) {
            return false;
        }
        if id.is_companion() {
            id.companions().any(|c| self.is_companion_stale(c.id))
        } else {
            self.smooth_stale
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
    pub install_companions: Vec<CompanionId>,
    pub remove_companions: Vec<CompanionId>,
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
        let remove_companions = CompanionId::ALL.into_iter().filter(|&cid| snapshot.is_companion_installed(cid)).collect();
        Self {
            kind: PlanKind::Uninstall,
            install_smooth: false,
            remove_smooth: snapshot.smooth_installed,
            install_companions: Vec::new(),
            remove_companions,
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
                    install_companions: Vec::new(),
                    remove_companions: Vec::new(),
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
            let install_companions = COMPANIONS.iter().filter(|c| desired.is_enabled(c.feature)).map(|c| c.id).collect();
            return Self {
                kind: PlanKind::Install,
                install_smooth: true,
                remove_smooth: false,
                install_companions,
                remove_companions: Vec::new(),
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
            let install_companions: Vec<CompanionId> = CompanionId::ALL.into_iter().filter(|&cid| snapshot.is_companion_stale(cid)).collect();
            for id in FeatureId::ALL {
                if snapshot.is_feature_stale(id) {
                    actions[id.index()] = FeatureAction::Update;
                    to_update.push(id);
                }
            }
            let kind = if install_smooth || !install_companions.is_empty() { PlanKind::Update } else { PlanKind::UpToDate };
            return Self {
                kind,
                install_smooth,
                remove_smooth: false,
                install_companions,
                remove_companions: Vec::new(),
                write_config: false,
                update_shortcuts: kind == PlanKind::Update,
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

        let mut install_companions = Vec::new();
        let mut remove_companions = Vec::new();
        let mut companion_delta = false;
        for spec in &COMPANIONS {
            let want = desired.is_enabled(spec.feature);
            let have = snapshot.is_companion_installed(spec.id);
            if want && (!have || snapshot.is_companion_stale(spec.id) || dir_changed) {
                install_companions.push(spec.id);
                if !have {
                    companion_delta = true;
                    if actions[spec.feature.index()] == FeatureAction::Unchanged {
                        actions[spec.feature.index()] = FeatureAction::Update;
                        to_update.push(spec.feature);
                    }
                }
            } else if !want && have {
                remove_companions.push(spec.id);
                companion_delta = true;
            }
        }

        let install_smooth = snapshot.smooth_stale || dir_changed;
        let opts_changed = dir_changed
            || (options.register_system
                && (options.autostart != snapshot.autostart || options.start_menu_shortcut != snapshot.start_menu_shortcut || options.desktop_shortcut != snapshot.desktop_shortcut));

        let has_feature_or_opt_change = !to_install.is_empty() || !to_remove.is_empty() || !to_update.is_empty() || companion_delta || opts_changed;

        if has_feature_or_opt_change {
            Self {
                kind: PlanKind::Apply,
                install_smooth,
                remove_smooth: false,
                install_companions,
                remove_companions,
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
            let stale_companions = CompanionId::ALL.into_iter().filter(|&cid| snapshot.is_companion_stale(cid)).collect();
            Self {
                kind: PlanKind::Update,
                install_smooth: snapshot.smooth_stale,
                remove_smooth: false,
                install_companions: stale_companions,
                remove_companions: Vec::new(),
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
                install_companions: Vec::new(),
                remove_companions: Vec::new(),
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

    fn installed_snapshot(enabled_companions: &[CompanionId], stale: bool) -> InstallSnapshot {
        let mut companions = std::array::from_fn(|_| CompanionState::default());
        for &cid in enabled_companions {
            companions[cid.index()] = CompanionState { installed: true, stale };
        }
        let mut sel = FeatureSelection::default_fresh();
        for id in FeatureId::ALL {
            if id.is_companion() {
                let any = id.companions().any(|c| companions[c.id.index()].installed);
                sel.set_enabled(id, any);
            }
        }
        InstallSnapshot {
            install_dir: PathBuf::from(r"C:\Test\Smooth"),
            data_dir: PathBuf::from(r"C:\Test\Data"),
            smooth_installed: true,
            setup_installed: true,
            smooth_stale: stale,
            companions,
            config_exists: true,
            autostart: true,
            start_menu_shortcut: true,
            desktop_shortcut: false,
            installed_version: Some("0.7.1".into()),
            installed_features: sel,
        }
    }

    #[test]
    fn feature_and_companion_tables_round_trip_cleanly() {
        for (i, id) in FeatureId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(FeatureId::from_index(i), Some(id));
            assert_eq!(FeatureId::from_key(id.key()), Some(id));
        }
        assert_eq!(FeatureId::from_index(FEATURE_COUNT), None);
        assert_eq!(FeatureId::from_key("unknown"), None);

        for (i, cid) in CompanionId::ALL.into_iter().enumerate() {
            assert_eq!(cid.index(), i);
            assert_eq!(COMPANIONS[i].id, cid);
            assert_eq!(companion_by_exe(COMPANIONS[i].exe_name).map(|s| s.id), Some(cid));
        }
        assert_eq!(companion_for_tool(Tool::Files).map(|s| s.exe_name), Some("rust-explorer.exe"));
        assert_eq!(companion_for_tool(Tool::TaskManager).map(|s| s.exe_name), Some("rtaskmgr-win32.exe"));
        assert_eq!(FeatureId::DiskTools.companions().count(), 2);
    }

    #[test]
    fn fresh_plan_installs_selected_features_and_all_companion_binaries() {
        let snap = InstallSnapshot::fresh(PathBuf::from(r"C:\Test\Smooth"), PathBuf::from(r"C:\Test\Data"));
        let opts = SetupOptions::default_with_dir(snap.install_dir.clone());

        let mut sel = FeatureSelection::default_fresh();
        sel.set_enabled(FeatureId::Explorer, false);
        sel.set_enabled(FeatureId::DiskTools, false);
        let plan = Plan::compute(&snap, &sel, &opts, false);
        assert_eq!(plan.kind, PlanKind::Install);
        assert!(plan.install_smooth);
        assert!(!plan.install_companions.contains(&CompanionId::Explorer));
        assert!(!plan.install_companions.contains(&CompanionId::WizTree));
        assert!(!plan.install_companions.contains(&CompanionId::RsDu));
        assert!(plan.install_companions.contains(&CompanionId::TaskManager));
        assert!(plan.install_companions.contains(&CompanionId::PhotoView));
        assert!(plan.install_companions.contains(&CompanionId::WinTools));
        assert!(plan.write_config);
        assert_eq!(plan.to_install.len(), FEATURE_COUNT - 2);

        let none = FeatureSelection { enabled: [false; FEATURE_COUNT], ..FeatureSelection::default_fresh() };
        let empty = Plan::compute(&snap, &none, &opts, false);
        assert_eq!(empty.kind, PlanKind::UpToDate);
        assert!(!empty.install_smooth);
    }

    #[test]
    fn installed_plan_computes_exact_companion_delta_and_sub_option_updates() {
        let snap = installed_snapshot(&[CompanionId::TaskManager], false);
        let opts = snap.initial_setup_options();
        let mut desired = snap.initial_selection();

        assert_eq!(Plan::compute(&snap, &desired, &opts, false).kind, PlanKind::UpToDate);

        desired.set_enabled(FeatureId::Explorer, true);
        desired.set_enabled(FeatureId::DiskTools, true);
        desired.set_enabled(FeatureId::TaskManager, false);
        desired.set_enabled(FeatureId::Switcher, false);
        desired.taskbar.edge = Edge::Top;

        let plan = Plan::compute(&snap, &desired, &opts, false);
        assert_eq!(plan.kind, PlanKind::Apply);
        assert_eq!(plan.install_companions, vec![CompanionId::Explorer, CompanionId::WizTree, CompanionId::RsDu]);
        assert_eq!(plan.remove_companions, vec![CompanionId::TaskManager]);
        assert!(plan.write_config);
        assert_eq!(plan.to_install, vec![FeatureId::Explorer, FeatureId::DiskTools]);
        assert_eq!(plan.to_remove, vec![FeatureId::Switcher, FeatureId::TaskManager]);
        assert_eq!(plan.to_update, vec![FeatureId::Taskbar]);
    }

    #[test]
    fn installed_plan_detects_staleness_and_full_uninstall() {
        let snap = installed_snapshot(&CompanionId::ALL, true);
        let opts = snap.initial_setup_options();
        let desired = snap.initial_selection();

        let update = Plan::compute(&snap, &desired, &opts, false);
        assert_eq!(update.kind, PlanKind::Update);
        assert!(update.install_smooth);
        assert_eq!(update.install_companions.len(), COMPANION_COUNT);
        assert!(!update.write_config);
        assert_eq!(update.to_update.len(), FEATURE_COUNT);

        let none = FeatureSelection { enabled: [false; FEATURE_COUNT], ..desired };
        let uninstall = Plan::compute(&snap, &none, &opts, false);
        assert_eq!(uninstall.kind, PlanKind::Uninstall);
        assert!(uninstall.remove_smooth);
        assert_eq!(uninstall.remove_companions.len(), COMPANION_COUNT);
        assert_eq!(uninstall.to_remove.len(), FEATURE_COUNT);
    }

    #[test]
    fn managed_tool_path_matching_handles_current_legacy_and_third_party() {
        let exp = CompanionId::Explorer.spec();
        assert!(exp.matches_managed_tool_path(r"C:\Users\me\AppData\Local\Programs\Smooth\rust-explorer.exe"));
        assert!(exp.matches_managed_tool_path(r#"".\rust-explorer.exe""#));
        assert!(exp.matches_managed_tool_path(r"C:\Smooth\smooth-explorer.exe"));
        assert!(!exp.matches_managed_tool_path(r"C:\Program Files\Files\Files.exe"));
        assert!(!exp.matches_managed_tool_path(""));

        let tm = CompanionId::TaskManager.spec();
        assert!(tm.matches_managed_tool_path(r"C:\Smooth\rtaskmgr-win32.exe"));
        assert!(!tm.matches_managed_tool_path(r"C:\Tools\SystemInformer.exe"));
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
    fn toggling_sub_option_features_restores_defaults_when_all_sub_opts_false() {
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

        sel.wintools = WinToolsOpts { notepad: false, calc: false, player: false };
        sel.sync_wintools_toggle();
        assert!(!sel.is_enabled(FeatureId::WinTools));
        sel.set_enabled(FeatureId::WinTools, true);
        assert!(sel.wintools.any_enabled());
    }
}

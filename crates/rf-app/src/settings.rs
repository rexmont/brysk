//! Persistent user settings (`~/Library/Application Support/Chanta/settings.toml` on macOS,
//! `%APPDATA%\Chanta\settings.toml` on Windows) as a GPUI global.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    /// Aero glass theme (default).
    #[default]
    Aero,
    System,
    Light,
    Dark,
    /// Pure black for OLED screens: black surfaces, white text, no see-through material (issue 45: "A true black background
    /// (#000000). Pure white text (#FFFFFF)").
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DefaultView {
    Details,
    Grid,
    Columns,
    /// Picks per folder, like Explorer's folder types: mostly pictures/videos → grid, Pictures
    /// and Videos → grid, Downloads → newest first in date groups, otherwise details.
    #[default]
    Adaptive,
}

/// Checking copies after they are written (our engine).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CopyVerify {
    #[default]
    Off,
    /// Size and modification time.
    Quick,
    /// Every byte, read back from the disk.
    Full,
}

impl CopyVerify {
    pub fn engine(self) -> rf_win::fastcopy::Verify {
        match self {
            CopyVerify::Off => rf_win::fastcopy::Verify::Off,
            CopyVerify::Quick => rf_win::fastcopy::Verify::Quick,
            CopyVerify::Full => rf_win::fastcopy::Verify::Full,
        }
    }
}

/// Where the progress of a running copy, move or delete is shown besides the Status Center
/// (whose button always has a progress ring).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransferProgress {
    /// A strip in the status bar of every window.
    StatusBar,
    /// A card at the bottom right corner of the window's content.
    #[serde(rename = "card")]
    FloatingCard,
    /// Only in the Status Center (how it was before).
    #[serde(rename = "statuscenter")]
    StatusCenter,
    /// A Windows 7 style dialog in the middle of the window: every running transfer in one
    /// panel, with its bars, speed chart, places and pause.
    #[default]
    #[serde(rename = "dialog")]
    Dialog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DatePref {
    /// "5 dakika önce" for recent items.
    #[default]
    Application,
    System,
    Universal,
}

/// A window's tabs saved under a name, to open again later in a window of their own (issue 41: "a feature to save or load sessions
/// (similar to the Lister feature in Directory Opus)"). Written as the last session is: `session_tabs`, `session_panes`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedSession {
    pub name: String,
    pub tabs: Vec<String>,
    pub panes: Vec<SessionPane>,
    pub active: usize,
}

/// The second pane of a tab in the saved session (issue 20: a window split in two came back with one pane, at the left pane's
/// folder; only the left pane of each tab was written).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionPane {
    /// The tab it belongs to: an index into `session_tabs`.
    pub tab: usize,
    /// Where it was, written the way a tab of `session_tabs` is ("" = Home).
    pub location: String,
    /// It was the pane with the focus (the toolbar, the sidebar and the status bar acted on it).
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StartupPref {
    /// Reopen last session's tabs.
    #[default]
    Continue,
    /// One Home tab.
    NewTab,
    /// The folders in `startup_pages`.
    Pages,
}

/// Settings → Appearance → Animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AnimPref {
    /// Follow the system's animation setting (Windows' "Animation effects"; macOS always reports animations on).
    #[default]
    System,
    On,
    Off,
}

/// Settings -> Dock: how much the dock's icons grow under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockMagnify {
    /// They stay as they are.
    Off,
    /// The icon under the pointer grows to 1.25 times.
    Subtle,
    /// To 1.55 times, like the Mac's dock.
    #[default]
    Full,
}

impl DockMagnify {
    /// What the dock's magnification takes.
    pub fn strength(self) -> rf_win::dock::magnify::Strength {
        use rf_win::dock::magnify::Strength;
        match self {
            DockMagnify::Off => Strength::Off,
            DockMagnify::Subtle => Strength::Subtle,
            DockMagnify::Full => Strength::Full,
        }
    }
}

/// Settings -> Dock: the left island's search, as Windows 11's taskbar offers it (issue 41: "Add an option to show/hide search bar
/// on taskbar"). `Icon` is the button a narrow secondary monitor already gets; `Hidden` leaves the Start logo (and, on the primary
/// monitor, the weather).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockSearch {
    #[default]
    Field,
    Icon,
    Hidden,
}

/// Settings -> Dock: which dock shows which running app when there is a dock on every monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockAppsWhere {
    /// Every dock shows the pinned apps and every running app.
    #[default]
    All,
    /// The pins are on every dock; a running app that is not pinned is only on the dock of the monitor its window is on, and a pinned
    /// app's running mark only there.
    Window,
}

impl DockAppsWhere {
    /// The rule `rf_win::dock::monitors` works with.
    pub fn rule(self) -> rf_win::dock::monitors::AppsWhere {
        match self {
            DockAppsWhere::All => rf_win::dock::monitors::AppsWhere::Everywhere,
            DockAppsWhere::Window => rf_win::dock::monitors::AppsWhere::WindowMonitor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackdropPref {
    /// Default, like Explorer: a quiet desktop tint.
    #[default]
    Mica,
    /// Files' default: a more colorful variant of Mica.
    MicaAlt,
    Acrylic,
    Solid,
    /// Experimental: the screen behind the window, bent and frosted like glass (rf_win::glass).
    /// An older version does not know this value and reads the field as the default (Mica);
    /// the other settings are kept (see `parse_lenient`).
    Glass,
}

/// Hızlı Bakış penceresinin arka planı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LookBackdrop {
    #[default]
    Mica,
    Acrylic,
    Tabbed,
    /// Düz renk (tema rengi ya da `look_backdrop_color`).
    None,
}

/// Hızlı Bakış resim görüntüleyicisinin zemini.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LookImageTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeletePref {
    Always,
    /// Only for permanent deletes (the Recycle Bin can undo the rest) — Explorer's behaviour.
    #[default]
    PermanentOnly,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ClickPref {
    #[default]
    Never,
    Folders,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IdePref {
    #[default]
    GitRepos,
    Always,
    Never,
}

/// Which of our own entries the context menu shows (Settings → General → Context menu).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuPrefs {
    pub open_in_new_tab: bool,
    pub open_in_new_window: bool,
    pub copy_path: bool,
    pub create_shortcut: bool,
    pub pin: bool,
    pub compress: bool,
    pub tags: bool,
    pub shelf: bool,
    pub terminal: bool,
    /// Shell extensions under "Show more options" (off = listed at the bottom of the menu).
    pub shell_submenu: bool,
}

impl Default for MenuPrefs {
    fn default() -> Self {
        Self {
            open_in_new_tab: true,
            open_in_new_window: true,
            copy_path: true,
            create_shortcut: true,
            pin: true,
            compress: true,
            tags: true,
            shelf: true,
            terminal: true,
            shell_submenu: true,
        }
    }
}

/// Details-view columns that can be hidden (name is always shown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPrefs {
    pub modified: bool,
    pub created: bool,
    pub kind: bool,
    pub size: bool,
    /// Widths (px) of modified, created, type, size; dragged in the header.
    pub widths: [u16; 4],
    /// Files' "File tag", "Git status" and "Sync status" columns. Git shows only inside a
    /// repository, sync only in folders with cloud files.
    pub tags: bool,
    pub git: bool,
    pub sync: bool,
    /// Widths of tags, git, sync.
    pub extra_widths: [u16; 3],
    /// Files' commit columns (inside a repository): last commit message, author, date, hash.
    pub git_message: bool,
    pub git_author: bool,
    pub git_date: bool,
    pub git_hash: bool,
    pub git_widths: [u16; 4],
    /// Columns for Windows properties the user added ("Diğer sütunlar…"): `System.Media.Duration:140`
    /// (canonical name, width), in the order they show after the fixed columns. Empty = none, and
    /// then nothing of the property columns runs and the file has no such key.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    /// The Name column's width once a divider was dragged (issue 135: dividers work as in Explorer, the columns stand from the left
    /// and the room left over is at the right end). 0: the Name column takes whatever the others leave, as before any drag.
    #[serde(skip_serializing_if = "is_zero_u16")]
    pub name_width: u16,
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

impl Default for ColumnPrefs {
    fn default() -> Self {
        Self {
            modified: true,
            created: false,
            kind: true,
            size: true,
            widths: [150, 150, 150, 100],
            tags: true,
            git: true,
            sync: true,
            extra_widths: [130, 120, 150],
            git_message: false,
            git_author: false,
            git_date: false,
            git_hash: false,
            git_widths: [240, 130, 140, 90],
            properties: Vec::new(),
            name_width: 0,
        }
    }
}

/// Where the quick search's "search the web" row sends the query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WebSearch {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
    Yandex,
}

/// The renderer mode a process runs in. The dock (a process of its own, three small windows) is kept on the graphics card when the
/// setting is Auto: under Auto a card that another program keeps busy (a video render) makes the renderer build a software device and
/// move the islands to it, which costs seconds of CPU for windows that are a few hundred pixels wide. A user who chose the software
/// renderer on purpose keeps it.
pub(crate) fn renderer_mode(pref: RendererPref, dock: bool) -> gpui_windows::hybrid::RendererMode {
    use gpui_windows::hybrid::RendererMode;
    match pref {
        RendererPref::Auto if dock => RendererMode::Gpu,
        RendererPref::Auto => RendererMode::Auto,
        RendererPref::Gpu => RendererMode::Gpu,
        RendererPref::Cpu => RendererMode::Cpu,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RendererPref {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

fn is_default_preview_height(h: &f32) -> bool {
    *h == rf_core::previewpane::BOTTOM_DEFAULT_H
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemePref,
    /// UI language (`system` follows the system's display language).
    pub language: Lang,
    pub default_view: DefaultView,
    pub show_hidden: bool,
    pub preview_open: bool,
    pub sidebar_open: bool,
    /// The sidebar as a narrow strip of icons (drag it narrow to get there).
    pub sidebar_rail: bool,
    /// Pane widths (drag the pane edge to resize).
    pub sidebar_width: f32,
    /// Sidebar sections the user turned off ("drives", "cloud", "libraries", "network", "tags").
    pub sidebar_hidden: Vec<String>,
    /// Sections of the Home page that are hidden: "quick", "drives", "devices", "tags",
    /// "network", "recent".
    pub home_hidden: Vec<String>,
    /// "Clear" on Home's recent items: only items used after this moment are listed (Windows'
    /// own list of recent items is left alone).
    pub recent_cleared_ms: i64,
    /// The last searches run with Enter (newest first, ten at most): offered under the empty
    /// search box.
    pub search_history: Vec<String>,
    /// Apps picked for "Open with", per file extension (lower case, newest first): the submenu
    /// offers them before the ones configured in Settings > File types.
    pub open_with_history: std::collections::BTreeMap<String, Vec<String>>,
    /// Buttons of the command bar that are hidden ("new", "cut", "copy", "paste", "rename",
    /// "share", "delete", "props", "filter", "sort", "view", "preview").
    pub toolbar_hidden: Vec<String>,
    /// Buttons of the command bar that are off unless asked for ("newfolder", "terminal",
    /// "hidden", "refresh").
    pub toolbar_extra: Vec<String>,
    pub preview_width: f32,
    /// Where the preview pane sits: at the right of the list (the default) or under it. The key is written only for "bottom".
    #[serde(skip_serializing_if = "rf_core::previewpane::PreviewPos::is_right")]
    pub preview_position: rf_core::previewpane::PreviewPos,
    /// The pane's height at the bottom (drag its top edge). Written only once the user has moved it.
    #[serde(skip_serializing_if = "is_default_preview_height")]
    pub preview_height: f32,
    pub renderer: RendererPref,
    pub restore_session: bool,
    /// Last session's tab locations ("" = Home).
    pub session_tabs: Vec<String>,
    pub session_active: usize,
    /// The tabs of the last session that were split in two: the second pane of each (see [`SessionPane`]). A tab that is not named
    /// here had one pane.
    pub session_panes: Vec<SessionPane>,
    /// Sessions saved by name (the tab strip's menu: "Save session…", "Open session").
    pub saved_sessions: Vec<NamedSession>,
    /// User pins. `None` = the default known folders.
    pub pinned: Option<Vec<PathBuf>>,
    /// The macOS Applications folder was put at the top of the user's own pins once. A later
    /// removal is kept: the migration never puts it back.
    #[serde(default)]
    pub apps_pinned: bool,
    /// The macOS home folder was pinned below Applications once; later changes are kept.
    #[serde(default)]
    pub home_pinned: bool,

    /// One-time migration: switch old default transfer progress (StatusBar) to Dialog.
    #[serde(default)]
    pub transfer_dialog_defaulted: bool,
    /// Folder aliases: `@name` in the address box (Files' folder aliases).
    pub folder_aliases: std::collections::BTreeMap<String, PathBuf>,
    /// The drives that are not listed (the sidebar, the Home page, the address bar's list of drives), as letters ("V"). A drive
    /// Explorer hides by its own policy is hidden too, without being named here (`rf_win::drives::visible_drives`). Windows only:
    /// macOS volumes are mount points, and the hidden-drives card is not shown there.
    pub hidden_drives: Vec<String>,
    /// The accent colour of Çanta as "#RRGGBB"; empty: the system's own accent (Windows' Settings > Appearance, macOS' System
    /// Settings > Appearance).
    pub accent_color: String,
    /// The user's own programs for kinds of files (Settings > File types; `rf_core::openrules`): the first program of a list opens
    /// such a file on a double click, all of them stand first under "Open with". Only Çanta follows them.
    pub open_rules: Vec<rf_core::openrules::OpenRule>,
    /// Closing the last window keeps Çanta running: the next window opens instantly.
    pub run_in_background: bool,
    /// macOS only: show the menu-bar icon independently of background mode. Opt-in.
    pub show_menu_bar_icon: bool,
    /// macOS only: a separate helper redirects plain Finder Dock clicks, including after Quit. Opt-in.
    pub finder_dock_redirect: bool,
    /// Status bar: listing time and the GPU/CPU renderer badge (developer info).
    pub show_perf_info: bool,
    /// A notification when a long operation finishes while Çanta is not in front (Windows only: `rf-mac`'s notification call is
    /// still a stub).
    pub notify_long_ops: bool,
    /// Updates (GitHub Releases) are looked for and downloaded in the background.
    pub auto_update: bool,
    /// Beta versions (GitHub pre-releases) are taken as updates too. Off by default: a copy never moves to a beta by itself. A copy
    /// that IS a beta takes the next betas whatever this says (`installer::takes_betas`): whoever installed one by hand is in the
    /// beta program until a release arrives, which is newer than its betas.
    pub beta_updates: bool,
    /// The one-time "star it on GitHub" strip: first start (Unix ms), starts so far, and
    /// whether it was answered (starred or dismissed).
    pub first_start_ms: i64,
    pub starts: u32,
    pub star_asked: bool,
    /// The "buy me a coffee" strip, now and then: not before this time (Unix ms; 0 = by the
    /// first-start rule), never again once turned off, and how many times it was answered (its
    /// message changes each time).
    pub donate_next_ms: i64,
    pub donate_never: bool,
    pub donate_seen: u32,
    /// The one-time move from "details" to "adaptive" (0.3.3) has been made.
    pub adaptive_offered: bool,
    pub show_extensions: bool,
    /// Custom shortcuts: keystroke → action, e.g. `"ctrl-k" = "NewFolder"` (names as in the
    /// command palette's actions; `Çanta::` prefix optional). Applied at startup.
    pub keybindings: std::collections::BTreeMap<String, String>,
    /// Last window placement: [x, y, width, height, maximized (0/1)].
    pub window: Option<[f32; 5]>,

    // ---- General
    pub date_format: DatePref,
    pub startup: StartupPref,
    pub startup_pages: Vec<String>,
    /// Switch to tabs opened with Ctrl+click / middle click / "Open in new tab".
    pub focus_new_tab: bool,
    /// New tabs start split in two panes.
    pub dual_pane_new_tabs: bool,
    /// Dual pane side by side (true) or stacked (false).
    pub dual_pane_vertical: bool,
    /// The share of the tab the first pane takes (the left one, or the upper one when stacked): the divider
    /// between the two panes is dragged. 0.5 is the middle.
    pub dual_pane_split: f32,
    pub menu: MenuPrefs,
    pub smooth_scroll: bool,

    // ---- Appearance
    /// A scrollbar over the Details and Grid lists.
    pub show_scrollbar: bool,
    pub animations: AnimPref,
    pub backdrop: BackdropPref,
    /// Windows 7 Aero glass look: a frosted glass window frame and header, with our own Windows 7
    /// caption buttons instead of the system's. `None` = the platform's default (on for macOS).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aero7: Option<bool>,
    /// Windows 7 Aero glass strength (0..=100): how much of the desktop shows through the window
    /// veil and the sidebar glass. `None` = the default (`AERO_GLASS_DEFAULT`): 0 is solid, 100
    /// is the clearest glass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aero_glass: Option<u8>,
    /// Blur of the Aero glass (0..=100): 0 is no blur, 50 is the system's own, 100 twice that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aero_blur: Option<u8>,
    /// Opacity of the Aero window's glass surfaces (0..=100): a multiplier over the strength's
    /// alphas, 100 the look the strength gives, 0 a fully see-through window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aero_opacity: Option<u8>,
    /// Aero window/sidebar tint (0xRRGGBB): `None` = the Aero blue (`0x22364B` dark, `0xAFD3F3`
    /// light).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aero_color: Option<u32>,
    /// Aero command bar gradient top color (0xRRGGBB): `#73A8B8` by default.
    // (not an Option: the two ends of the gradient are always both in the file, so a save from
    // another process can never drop one of them as "set back to its default")
    #[serde(default = "default_aero_bar_top")]
    pub aero_bar_top: u32,
    /// Aero command bar gradient bottom color (0xRRGGBB): `#125C77` by default.
    #[serde(default = "default_aero_bar_bottom")]
    pub aero_bar_bottom: u32,
    /// Background tint color (0xRRGGBB), `None` = the backdrop as is.
    pub tint: Option<u32>,
    pub background_image: Option<PathBuf>,
    /// 0.05 … 0.6
    pub background_opacity: f32,
    /// HyperGlass look (Settings > Appearance, shown while the backdrop is Glass), each 0..=100; a value outside is cut to that when it is
    /// used. See `rf_win::glass::LookParams` for what the first four do; the surface value is the app's own two washes over the glass.
    pub hg_frost: u8,
    pub hg_tint: u8,
    pub hg_refraction: u8,
    pub hg_saturation: u8,
    pub hg_surface: u8,
    /// Freeze the glass of this app's windows while they are not in front: the last picture stays and nothing is captured or drawn for
    /// the window until it is in front again or the pointer is over it (`rf_win::glass::set_freeze_when_behind`). Off by default.
    pub hg_freeze_behind: bool,
    /// UI font family; `None` = Segoe UI Variable / system.
    pub font: Option<String>,
    /// UI text size in points; `None` = the theme's own (16).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u32>,
    /// The text colour of the interface (0xRRGGBB): `None` = the theme's own (white on the dark
    /// themes, near-black on the light one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_color: Option<u32>,
    /// A font file the user added (copied into the app's `fonts` folder), loaded at startup
    /// so `font` stays available after a restart.
    pub custom_font: Option<std::path::PathBuf>,
    /// The terminal panel's font family; `None` = Menlo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_font: Option<String>,
    /// The terminal panel's text size in points; `None` = 12.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_font_size: Option<u32>,
    /// The terminal panel's height in px (its top edge is dragged); `None` = 24 rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal_height: Option<u32>,
    pub show_toolbar: bool,
    pub show_statusbar: bool,

    // ---- Layout
    /// One layout/sort for every folder (off = each folder remembers its own).
    pub sync_layout: bool,
    pub default_sort: rf_core::SortKey,
    pub default_sort_desc: bool,
    pub default_group: String,
    pub folders_first: bool,
    /// Files before folders (ignored while `folders_first` is on).
    pub files_first: bool,
    pub columns: ColumnPrefs,

    // ---- Files & folders
    pub show_system_files: bool,
    /// Names starting with "." count as hidden when off.
    pub show_dot_files: bool,
    pub show_thumbnails: bool,
    pub show_checkboxes: bool,
    pub single_click: ClickPref,
    pub open_folders_in_new_tab: bool,
    pub confirm_delete: DeletePref,
    pub warn_extension_change: bool,
    pub select_on_hover: bool,
    pub double_click_up: bool,
    pub select_previous_on_up: bool,
    /// Decimal units (1 KB = 1000 bytes) rather than binary (1024). macOS starts on decimal,
    /// like Finder; Windows keeps binary.
    pub decimal_sizes: bool,
    /// The user picked a size format themselves, so the platform's starting choice is not
    /// applied over it on the next load.
    #[serde(default)]
    pub size_format_chosen: bool,
    pub calculate_folder_sizes: bool,
    /// Folders show their size on disk (files rounded up to whole clusters) instead of the sum
    /// of their file sizes.
    pub folder_size_on_disk: bool,
    /// Our own parallel engine for copies, moves to other drives and permanent deletes
    /// (off: Windows' engine for everything, like Explorer).
    pub fast_file_ops: bool,
    /// Mounts NTFS volumes read/write through `ntfsmac` when they are plugged in (macOS mounts
    /// them read-only). The administrator is asked once per mount; macOS only.
    pub auto_mount_ntfs: bool,
    /// Check copies after writing them.
    pub copy_verify: CopyVerify,
    /// Copy speed limit in MB/s (0 = none).
    pub copy_speed_limit: u32,
    /// Where a running operation's progress is shown (see [`TransferProgress`]).
    pub transfer_progress: TransferProgress,
    /// The thumbnail cache's limit in MB (the cache is in memory); `None` = the default, 64 MB, and no key in the file.
    pub thumb_cache_mb: Option<u32>,
    pub show_libraries: bool,
    /// A "Klasörler" section in the sidebar: the folder tree (drives and the profile folder as roots). Off by default.
    pub sidebar_tree: bool,
    /// The tree opens the branch to the open folder, marks it and scrolls it into view after every navigation.
    pub sidebar_tree_follow: bool,
    /// Text typed into the address field that names no place that exists is tried as a program (`cmd`, `wt`, `"C:\Tools\x.exe" /s`) and
    /// started in the open folder, as Explorer does (see `workspace/address_cmd.rs`). On by default, as in Explorer (the issue that asked
    /// for it expects it to work); only a name that IS a program on the search path starts anything, and the switch turns it off.
    pub address_commands: bool,
    /// Double-clicking a ZIP/7z/tar opens it like a folder (read-only).
    pub browse_archives: bool,
    /// After extracting an archive into a new folder, that folder opens in a tab.
    pub open_after_extract: bool,
    /// Search through the Windows Search index (contents, AQS) where the folder is indexed. Windows only; false on macOS.
    pub search_index: bool,
    /// Our own name index of the local drives: searching in subfolders takes milliseconds.
    pub name_index: bool,
    /// Folders left out of the name index (searching inside them walks the disk).
    pub index_excluded: Vec<String>,

    // ---- Developer tools
    pub ide_button: IdePref,
    /// Editor to open folders with ("code" when empty and VS Code is installed).
    pub ide_path: String,

    // ---- Advanced
    pub show_flatten: bool,

    // ---- DirectLook (Hızlı Bakış, ayrı program): ayarları kendi dosyasında (`look::config`)
    /// DirectLook kullanılsın mı (kapalıyken Çanta onu başlatmaz, Boşluk bir şey yapmaz).
    pub directlook_enabled: bool,

    // ---- Quick search (quick_search.rs)
    /// A global shortcut opens the quick search: apps, files, bookmarks, the web.
    pub quick_search: bool,
    /// Its shortcut, in GPUI's syntax ("alt-space").
    pub quick_search_keys: String,
    pub web_search: WebSearch,
    /// Chrome's and Edge's bookmarks are searched too (read on this PC only).
    pub quick_search_bookmarks: bool,
    /// With nothing typed, HyperSearch lists what was opened lately; off: it shows nothing until something is typed (issue 41:
    /// "Add an option to show/hide recent searches").
    pub quick_search_recent: bool,

    // ---- Dock (dock/: `Çanta --dock`, a separate process; experimental)
    /// The dock runs: started with Çanta and when this is switched on, stopped when it is switched off.
    pub dock_enabled: bool,
    /// The dock keeps other windows from going under it (it registers as an application desktop toolbar).
    pub dock_reserve: bool,
    /// The city the dock's weather is for. Empty: no weather and no network request.
    pub dock_weather_city: String,
    /// The dock's weather is for the PC's approximate position from Windows' location service (off by default). The order: the position
    /// when this is on and Windows gives it, else the city above, else no weather (see `rf_win::weather_location`). The position is
    /// never stored here or anywhere else.
    pub dock_weather_location: bool,
    /// The dock's logo opens our own Start panel and its search field our own search (on). Off: the old behaviour, the logo sends the
    /// Windows key and the field opens the quick search window.
    pub dock_own_start: bool,
    /// The dock's network and volume symbols open our own control centre (on). Off: the old behaviour, they send Win+A (Windows' quick
    /// settings).
    pub dock_own_control_centre: bool,
    /// The parts of our control centre the user hid (Settings > Dock): names of `dock::cc_model::PARTS` (a tile, a card, the row of
    /// quick buttons) and of single quick buttons (`Quick::key`). Empty: everything the machine has is shown.
    pub dock_cc_hidden: Vec<String>,
    /// The dock's clock opens our own calendar panel (on). Off: the old behaviour, it sends Win+N (Windows' notification centre and calendar).
    pub dock_own_calendar: bool,
    /// The dock's bell opens our own notification panel and wears a dot while there are notifications (on). Off: the old behaviour,
    /// it sends Win+N.
    pub dock_own_notifications: bool,
    /// The order of the right island's own buttons, as keys ("eject", "security", "network", "volume"); empty: the usual order. A list
    /// that names only some, or names a key this version does not know, is completed (`rf_win::dock::status_order`).
    pub dock_status_order: Vec<String>,
    /// Which of those buttons the user hid (the same keys); empty: all are shown.
    pub dock_status_hidden: Vec<String>,
    /// The left and the right island are as tall as the middle one (off: they are lower, as they always were). While the dock is thin
    /// under a maximised window all three are the thin height either way.
    pub dock_side_tall: bool,
    /// The left island's search: a field, its button only, or none (`DockSearch`).
    pub dock_search: DockSearch,
    /// The tray icons of the right island stand closer together (18 px a cell instead of 24; off). Issue 34.
    pub dock_tray_compact: bool,
    /// Turning the mouse wheel over a running app's icon in the dock turns that app's own sound level up or down (on; issue 21).
    pub dock_scroll_volume: bool,
    /// How much the dock's icons grow under the pointer (off / subtle / full).
    pub dock_magnify: DockMagnify,
    /// The growth snaps to the icon under the pointer and slides from icon to icon (`magnify::Glide`); off: it follows the pointer
    /// smoothly, as the Mac's does. On by default.
    pub dock_magnify_snap: bool,
    /// Resting the pointer on a running app's icon in the dock shows a preview of its windows (on; the dock itself is opt-in). Off: nothing.
    pub dock_hover_previews: bool,
    /// A right click on an app's icon in the dock opens the dock's own app menu (on). Off: it does nothing, as before.
    pub dock_app_menu: bool,
    /// While a window is maximised on the dock's monitor the middle island drops to the side islands' height, the band it reserves
    /// shrinks with it, and it grows back when the pointer comes near (on; the dock itself is opt-in). Off: the dock of before.
    pub dock_thin_when_maximized: bool,
    /// The Start panel shows "Önerilenler" (the documents opened most recently) under the pinned apps (on). Off: the section is not
    /// drawn and the pinned grid takes its room.
    pub dock_start_recommended: bool,
    /// The Start panel grows out of the left island: the island's glass widens upwards into the panel and shrinks back into the island
    /// when it closes (`dock/grow_host.rs`). On by default; off: the panel opens above the island as a window of its own, as it always did.
    pub dock_start_grow: bool,
    /// How big the whole dock is (small / medium / large / extra large; medium is the dock as it always was).
    #[cfg(windows)]
    pub dock_size: crate::dock::size_pref::DockSizePref,
    /// A dock on every monitor, not only the primary one (on by default: the user asked for it; the dock itself is opt-in). The other
    /// monitors' docks hold the Start logo and search, the apps, and the clock and bell. Off, or with one monitor: the single dock of before.
    pub dock_all_monitors: bool,
    /// With a dock on every monitor: whether every dock shows every running app, or an app only where its window is.
    pub dock_apps_where: DockAppsWhere,

    // ---- The dock's parts (shell/: `Çanta --shell`, the dock's process). ONE switch starts them all: `dock_enabled` (Settings ->
    // Dock). These five are the parts' own values, kept in the file under their old names as TROUBLESHOOTING OVERRIDES that the page
    // shows no switch for: a part runs when `dock_enabled` is on AND its own value is not false (`dock/parts.rs` is the rule). Their
    // default is true. Files written before the one switch hold `false` here (the old default was written into every saved file):
    // a false is read as "held off", the Dock page says so in one line and "Hepsini aç" clears it.
    /// Our desktop (the wallpaper, the icons) is drawn over Explorer's, one window per monitor, while the shell host runs. Explorer's
    /// desktop stays underneath and is visible again when the host stops.
    pub shell_desktop_cover: bool,
    /// A tap of the Windows key alone opens Çanta' Start panel instead of Windows' (the shell host listens to the keyboard with a
    /// system-wide hook while this or `shell_own_switcher` runs; see `shell/keylayer.rs`).
    pub shell_win_key: bool,
    /// Alt+Tab opens Çanta' window switcher instead of Windows' (same hook).
    pub shell_own_switcher: bool,
    /// The shell host owns a window of class `Shell_TrayWnd` in front of Explorer's, takes the icons programs send to the notification
    /// area, and passes every message on to Explorer's own window unchanged (see `shell/trayhost.rs`, `docs/design/tray-host.md`).
    pub shell_tray_host: bool,
    /// Explorer's taskbar windows (and with them its notification icons) are hidden while the dock runs and shown again when it stops;
    /// only with rustyfiles-shellguard.exe running as the safety net (see `shell/taskbar_hide.rs`).
    pub shell_hide_taskbar: bool,
    /// Every screen snip is also saved to Pictures\Screenshots without asking (off: it is only copied to the clipboard, and the
    /// notice's Kaydet button saves it by hand). See `snip/`.
    pub snip_autosave: bool,
    /// Set once a build with the one switch has read the file (`dock/parts.rs`, FILES FROM BEFORE). While the file does not have it and
    /// has the dock on, the parts it does not name are held off (see [`Settings::migrate`]); the first save writes it, together with the
    /// held values, so that the hold survives the marker.
    pub dock_one_switch: bool,
    /// Not in the file. The parts' own values the file did not name, when it came from before the one switch with the dock on: what
    /// [`Settings::migrate`] turns into held-off values. Empty for every other file.
    #[serde(skip)]
    pub parts_unnamed_in_old_file: Vec<String>,

    // ---- Desktop (shell/desktop/; Settings -> "Masaüstü"; experimental, it only matters while the desktop part runs)
    // Each system icon of the desktop (and "show desktop icons" as a whole) follows Windows' own setting by default; "show" and "hide"
    // are this app's own choice and are never written to Windows' settings (see `rf_core::desktop::virtuals`).
    pub desktop_icon_this_pc: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_user_files: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_network: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_recycle_bin: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_control_panel: rf_core::desktop::virtuals::IconChoice,
    /// "Show desktop icons" as a whole: follow Windows, always show, or hide every icon (files included).
    pub desktop_show_icons: rf_core::desktop::virtuals::IconChoice,
    /// The desktop's wallpaper is drawn with rounded corners of this radius (logical px; 0, the default: square, as it always was).
    /// All four corners of every monitor, black behind them (`rf_core::desktop::corners` for the bottom pixel row). An experiment
    /// the user asked for, to go with the dock's round islands.
    pub desktop_corner_radius: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemePref::Aero,
            language: Lang::System,
            default_view: DefaultView::Adaptive,
            show_hidden: false,
            preview_open: true,
            sidebar_open: true,
            sidebar_rail: false,
            sidebar_width: 232.,
            sidebar_hidden: Vec::new(),
            home_hidden: Vec::new(),
            recent_cleared_ms: 0,
            search_history: Vec::new(),
            open_with_history: Default::default(),
            toolbar_hidden: Vec::new(),
            toolbar_extra: Vec::new(),
            preview_width: 300.,
            preview_position: rf_core::previewpane::PreviewPos::Right,
            preview_height: rf_core::previewpane::BOTTOM_DEFAULT_H,
            renderer: RendererPref::Auto,
            restore_session: true,
            session_tabs: Vec::new(),
            session_panes: Vec::new(),
            session_active: 0,
            saved_sessions: Vec::new(),
            pinned: None,
            apps_pinned: false,
            home_pinned: false,
            transfer_dialog_defaulted: false,
            folder_aliases: Default::default(),
            hidden_drives: Vec::new(),
            accent_color: String::new(),
            open_rules: Vec::new(),
            run_in_background: false,
            show_menu_bar_icon: false,
            finder_dock_redirect: false,
            show_perf_info: false,
            notify_long_ops: cfg!(windows),
            auto_update: true,
            beta_updates: false,
            first_start_ms: 0,
            starts: 0,
            star_asked: false,
            donate_next_ms: 0,
            donate_never: false,
            donate_seen: 0,
            adaptive_offered: false,
            show_extensions: true,
            keybindings: Default::default(),
            window: None,
            date_format: DatePref::Application,
            startup: StartupPref::Continue,
            startup_pages: Vec::new(),
            focus_new_tab: false,
            dual_pane_new_tabs: false,
            dual_pane_vertical: true,
            dual_pane_split: 0.5,
            menu: MenuPrefs::default(),
            smooth_scroll: true,
            show_scrollbar: true,
            animations: AnimPref::System,
            backdrop: BackdropPref::Mica,
            aero7: None,
            aero_glass: None,
            aero_blur: None,
            aero_opacity: None,
            aero_color: None,
            aero_bar_top: AERO_BAR_TOP_DEFAULT,
            aero_bar_bottom: AERO_BAR_BOTTOM_DEFAULT,
            tint: None,
            background_image: None,
            background_opacity: 0.2,
            hg_frost: HG_DEFAULT[0],
            hg_tint: HG_DEFAULT[1],
            hg_refraction: HG_DEFAULT[2],
            hg_saturation: HG_DEFAULT[3],
            hg_surface: HG_DEFAULT[4],
            hg_freeze_behind: false,
            font: None,
            font_size: None,
            text_color: None,
            custom_font: None,
            terminal_font: None,
            terminal_font_size: None,
            terminal_height: None,
            show_toolbar: true,
            show_statusbar: true,
            sync_layout: false,
            default_sort: rf_core::SortKey::Name,
            default_sort_desc: false,
            default_group: "none".into(),
            folders_first: true,
            files_first: false,
            columns: ColumnPrefs::default(),
            show_system_files: false,
            show_dot_files: true,
            show_thumbnails: true,
            show_checkboxes: false,
            single_click: ClickPref::Never,
            open_folders_in_new_tab: false,
            confirm_delete: DeletePref::PermanentOnly,
            warn_extension_change: true,
            select_on_hover: false,
            double_click_up: true,
            select_previous_on_up: true,
            decimal_sizes: cfg!(target_os = "macos"),
            size_format_chosen: false,
            calculate_folder_sizes: false,
            folder_size_on_disk: false,
            fast_file_ops: true,
            auto_mount_ntfs: true,
            copy_verify: CopyVerify::Off,
            copy_speed_limit: 0,
            transfer_progress: TransferProgress::Dialog,
            thumb_cache_mb: None,
            show_libraries: false,
            sidebar_tree: false,
            sidebar_tree_follow: true,
            address_commands: true,
            browse_archives: true,
            open_after_extract: false,
            search_index: cfg!(windows),
            name_index: true,
            index_excluded: Vec::new(),
            ide_button: IdePref::GitRepos,
            ide_path: String::new(),
            show_flatten: false,
            directlook_enabled: true,
            quick_search: true,
            quick_search_keys: "alt-space".into(),
            web_search: WebSearch::Google,
            quick_search_bookmarks: true,
            quick_search_recent: true,
            dock_enabled: false,
            dock_reserve: true,
            dock_weather_city: String::new(),
            dock_weather_location: false,
            dock_own_start: true,
            dock_own_control_centre: true,
            dock_cc_hidden: Vec::new(),
            dock_own_calendar: true,
            dock_own_notifications: true,
            dock_status_order: Vec::new(),
            dock_status_hidden: Vec::new(),
            dock_side_tall: false,
            dock_search: DockSearch::Field,
            dock_tray_compact: false,
            dock_scroll_volume: true,
            dock_magnify: DockMagnify::Full,
            dock_magnify_snap: true,
            dock_hover_previews: true,
            dock_app_menu: true,
            dock_thin_when_maximized: true,
            dock_start_recommended: true,
            // on: the user asked for the Start panel to grow out of the island; the switch on the Dock page turns it off
            dock_start_grow: true,
            #[cfg(windows)]
            dock_size: Default::default(),
            dock_all_monitors: true,
            dock_apps_where: DockAppsWhere::All,
            // (the parts' own values: true, so the one switch `dock_enabled` brings them all; see `dock/parts.rs`)
            shell_desktop_cover: true,
            shell_win_key: true,
            shell_own_switcher: true,
            shell_tray_host: true,
            shell_hide_taskbar: true,
            snip_autosave: false,
            dock_one_switch: false,
            parts_unnamed_in_old_file: Vec::new(),
            desktop_icon_this_pc: Default::default(),
            desktop_icon_user_files: Default::default(),
            desktop_icon_network: Default::default(),
            desktop_icon_recycle_bin: Default::default(),
            desktop_icon_control_panel: Default::default(),
            desktop_show_icons: Default::default(),
            desktop_corner_radius: 0,
        }
    }
}

impl Global for Settings {}

/// The HyperGlass defaults in the order frost, tint, refraction, saturation, surface. The first four are the engine's own defaults
/// (`LookParams::DEFAULT`, a test keeps them equal); the surface default is the wash the app shipped with over glass.
pub const HG_DEFAULT: [u8; 5] = [52, 50, 67, 62, 50];

static THEME: AtomicU8 = AtomicU8::new(0);
/// The surface value (0..=100) the palette reads on every call, cheaper than the settings struct.
static HG_SURFACE: AtomicU8 = AtomicU8::new(HG_DEFAULT[4]);
static SOLID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Windows 7 Aero look: 0 = unset (macOS on, elsewhere off), 1 = on, 2 = off.
static AERO7: AtomicU8 = AtomicU8::new(0);
/// The Aero glass strength the slider starts at (0..=100): the shipped veil, not too clear.
pub const AERO_GLASS_DEFAULT: u8 = 30;
/// The Aero glass strength setting, read on every palette build: 0..=100.
static AERO_GLASS: AtomicU8 = AtomicU8::new(AERO_GLASS_DEFAULT);
/// Blur and opacity (see [`aero_blur`], [`aero_opacity`]): 50 is the system's blur, 100 the full glass.
pub const AERO_BLUR_DEFAULT: u8 = 50;
pub const AERO_OPACITY_DEFAULT: u8 = 100;
static AERO_BLUR: AtomicU8 = AtomicU8::new(AERO_BLUR_DEFAULT);
static AERO_OPACITY: AtomicU8 = AtomicU8::new(AERO_OPACITY_DEFAULT);

/// The Windows 7 Aero glass strength (0..=100) the palette reads: how clear the window veil and
/// the sidebar glass are.
pub fn aero_glass() -> u8 {
    AERO_GLASS.load(Ordering::Relaxed).min(100)
}

/// The Aero glass blur (0..=100): the backdrop's Gaussian radius as a share of the system's
/// own 30 (50 = the system look, 100 = twice of it, 0 = none).
pub fn aero_blur() -> u8 {
    AERO_BLUR.load(Ordering::Relaxed).min(100)
}

/// The Aero window's glass opacity (0..=100), a multiplier over the strength's alphas.
pub fn aero_opacity() -> u8 {
    AERO_OPACITY.load(Ordering::Relaxed).min(100)
}

/// The text colour the palette reads (0xRRGGBB); `u32::MAX` = the theme's own.
static TEXT_COLOR: AtomicU32 = AtomicU32::new(u32::MAX);

/// The user's text colour, `None` for the theme's own.
pub fn text_color() -> Option<u32> {
    match TEXT_COLOR.load(Ordering::Relaxed) {
        u32::MAX => None,
        c => Some(c & 0xFFFFFF),
    }
}

/// The default Aero command bar gradient (top and bottom).
pub const AERO_BAR_TOP_DEFAULT: u32 = 0x73A8B8;
pub const AERO_BAR_BOTTOM_DEFAULT: u32 = 0x125C77;

fn default_aero_bar_top() -> u32 {
    AERO_BAR_TOP_DEFAULT
}

fn default_aero_bar_bottom() -> u32 {
    AERO_BAR_BOTTOM_DEFAULT
}

// The user's Aero colors (0xRRGGBB); `u32::MAX` = unset (the palette/command bar uses its default).
static AERO_COLOR: AtomicU32 = AtomicU32::new(u32::MAX);
static AERO_BAR_TOP: AtomicU32 = AtomicU32::new(u32::MAX);
static AERO_BAR_BOTTOM: AtomicU32 = AtomicU32::new(u32::MAX);

/// The Aero window/sidebar tint the palette reads, `None` for the default Aero blue.
pub fn aero_color() -> Option<u32> {
    match AERO_COLOR.load(Ordering::Relaxed) {
        u32::MAX => None,
        c => Some(c & 0xFFFFFF),
    }
}

/// The Aero command bar gradient top color (`#73A8B8` by default).
pub fn aero_bar_top() -> u32 {
    match AERO_BAR_TOP.load(Ordering::Relaxed) {
        u32::MAX => AERO_BAR_TOP_DEFAULT,
        c => c & 0xFFFFFF,
    }
}

/// The Aero command bar gradient bottom color (`#125C77` by default).
pub fn aero_bar_bottom() -> u32 {
    match AERO_BAR_BOTTOM.load(Ordering::Relaxed) {
        u32::MAX => AERO_BAR_BOTTOM_DEFAULT,
        c => c & 0xFFFFFF,
    }
}

/// Whether the Windows 7 Aero glass look is on (macOS only: other platforms keep their chrome).
pub fn aero7_active() -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    // Aero theme selection forces the Aero glass look on.
    if theme_override() == ThemePref::Aero {
        return true;
    }
    match AERO7.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => true,
    }
}

/// Whether the Appearance page's Aero switch shows as on: macOS follows the setting when the user
/// made a choice there (the label matters even on a platform where the look is not drawn).
pub fn aero7_setting() -> bool {
    match AERO7.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => cfg!(target_os = "macos"),
    }
}

pub fn aero7_default() -> bool {
    cfg!(target_os = "macos")
}

static ANIM: AtomicU8 = AtomicU8::new(0);

/// Whether UI animations play (Settings → Appearance → Animations; "System" follows the system's Animation effects setting,
/// read each time: it's one cheap call and may change while we run). On macOS the platform query is always "on".
pub fn animations() -> bool {
    match ANIM.load(Ordering::Relaxed) {
        x if x == AnimPref::On as u8 => true,
        x if x == AnimPref::Off as u8 => false,
        _ => rf_win::sysparams::client_area_animation(),
    }
}

/// "Solid" background material: the palette paints an opaque window background. Also on a Windows without materials, whatever the
/// setting says and in every process (a side process that never loads these settings asks too).
pub fn solid_backdrop() -> bool {
    SOLID.load(Ordering::Relaxed) || !materials_available()
}

/// Whether Windows gives windows a material (Mica, Mica Alt, Acrylic): from Windows 11 22H2 on (`rf_win::osver`, issue 24). Where it
/// does not, every window is the "Solid" look and every popup paints itself: see `theme::window_material` and `theme::popup_fill`.
/// `RUSTYFILES_NO_BACKDROP=1` answers "no" on any Windows, to look at that state on a developer's PC. Read once.
pub fn materials_available() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none() && rf_win::osver::system_backdrops())
}

/// How strongly the app's own washes lie over the glass, 0..=100 (Settings > HyperGlass > Surface wash).
pub fn hg_surface() -> u8 {
    HG_SURFACE.load(Ordering::Relaxed)
}

/// Read by `Palette::for_window` without needing an `App`.
pub fn theme_override() -> ThemePref {
    match THEME.load(Ordering::Relaxed) {
        1 => ThemePref::Light,
        2 => ThemePref::Dark,
        3 => ThemePref::Black,
        4 => ThemePref::Aero,
        _ => ThemePref::System,
    }
}

pub fn path() -> Option<PathBuf> {
    app_dir().map(|d| d.join("settings.toml"))
}

/// What reading the settings file gave.
enum FileRead {
    /// There is no file (or no folder to keep one in): the defaults apply.
    Missing,
    /// The file could not be read or understood.
    Bad,
    Read(Box<Settings>),
}

impl Settings {
    /// Reads the file. With `set_aside_bad` an unreadable or broken file is moved aside (so the next save does not overwrite what
    /// the user may want to repair); a reader that is not the owner of the file leaves it where it is.
    fn read_file(set_aside_bad: bool) -> FileRead {
        let Some(p) = path() else { return FileRead::Missing };
        let text = match rf_core::read_config(&p) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileRead::Missing,
            Err(e) => {
                // unreadable (not UTF-8, locked): keep it aside rather than overwrite it
                log::warn!("settings: {e}");
                if set_aside_bad {
                    rf_core::backup_corrupt(&p);
                }
                return FileRead::Bad;
            }
        };
        match Self::parse_lenient(text.trim_start_matches('\u{feff}')) {
            Ok(s) => FileRead::Read(Box::new(s)),
            Err(e) => {
                // a typo while hand-editing must not cost the user every setting:
                // keep the file aside, start with defaults
                log::warn!("settings: {e}");
                if set_aside_bad {
                    rf_core::backup_corrupt(&p);
                }
                FileRead::Bad
            }
        }
    }

    pub fn load() -> Self {
        let mut s = match Self::read_file(true) {
            FileRead::Read(s) => *s,
            FileRead::Missing | FileRead::Bad => Settings::default(),
        };
        // what the file held, as a save would write it: the base of every later save's "what did THIS process change" (settings_merge.rs).
        // Taken before the migration, so a migrated value counts as this process's change and is written.
        *BASELINE.lock() = toml::Table::try_from(&s).ok();
        s.migrate();
        s.apply_side_effects();
        s
    }

    /// For a process that only follows the file (the dock): the settings as the file has them now, brought up to date but with no
    /// side effects yet (call [`Settings::apply_side_effects`] on the thread that wants them) and without touching the file. `None`
    /// when the file is there but cannot be read or understood right now (locked, mid-edit): the caller keeps what it has.
    /// Blocks briefly (the read retries a locked file): not for the UI thread.
    pub fn load_readonly() -> Option<Self> {
        Self::load_followed().map(|(s, _)| s)
    }

    /// [`Settings::load_readonly`] and the file as it was read (in the table form a save produces, before the migration): for a process
    /// that REPLACES its settings with the reload and so also has to move its baseline to this table ([`Settings::follow_file`]).
    pub fn load_followed() -> Option<(Self, toml::Table)> {
        let mut s = match Self::read_file(false) {
            FileRead::Read(s) => *s,
            FileRead::Missing => Settings::default(),
            FileRead::Bad => return None,
        };
        let file = toml::Table::try_from(&s).unwrap_or_default();
        s.migrate();
        Some((s, file))
    }

    /// The process has replaced its settings with a [`Settings::load_followed`]: what the file held then is what it now knows. Without
    /// this its next save would take every value the file got from another writer since start-up for its own change and write it back
    /// over whatever the file has become meanwhile (see `settings_merge::follow`).
    pub fn follow_file(file: toml::Table) {
        crate::settings_merge::follow(&BASELINE, file);
    }

    /// The material the windows really have: the chosen one, or "Solid" on a Windows without materials. The setting itself is left
    /// as it is (the same file may be read on a Windows 11 later).
    pub fn backdrop_in_use(&self) -> BackdropPref {
        if materials_available() { self.backdrop } else { BackdropPref::Solid }
    }

    /// Brings settings written by older versions up to date.
    fn migrate(&mut self) {
        // older files: "restore_session = false" means "start with a new tab"
        if !self.restore_session && self.startup == StartupPref::Continue {
            self.startup = StartupPref::NewTab;
            self.restore_session = true;
        }
        // macOS sizes are decimal like Finder's. A file from before the choice marker did
        // not record one, so it moves once; a later explicit choice is kept.
        #[cfg(target_os = "macos")]
        if !self.size_format_chosen {
            self.decimal_sizes = true;
        }
        // Finder keeps Applications at hand above Desktop. Files from before this marker get
        // it at the top of their own pins; after that, removing it is the user's choice.
        #[cfg(target_os = "macos")]
        if !self.apps_pinned {
            let apps = PathBuf::from("/Applications");
            if let Some(list) = &mut self.pinned
                && !list.contains(&apps)
            {
                list.insert(0, apps);
            }
            self.apps_pinned = true;
        }
        #[cfg(target_os = "macos")]
        if !self.home_pinned {
            if let Some(home) = dirs::home_dir() {
                if let Some(list) = &mut self.pinned {
                    list.retain(|path| *path != home);
                    let after_apps = list.iter().position(|path| path == std::path::Path::new("/Applications")).map_or(0, |i| i + 1);
                    list.insert(after_apps, home);
                }
                self.home_pinned = true;
            }
        }

        // Make transfer dialog the default for existing installs that still have the old default.
        if !self.transfer_dialog_defaulted {
            if self.transfer_progress == TransferProgress::StatusBar {
                self.transfer_progress = TransferProgress::Dialog;
            }
            self.transfer_dialog_defaulted = true;
        }
        // "details" was the default before 0.3.3, so it says nothing about a choice: move it
        // once to "adaptive" (plain folders still open as details). Grid and columns stay.
        if !self.adaptive_offered {
            if self.default_view == DefaultView::Details {
                self.default_view = DefaultView::Adaptive;
            }
            self.adaptive_offered = true;
        }
        // The one dock switch (`dock/parts.rs`): a file with the dock on that came from before it and does not name a part cannot be
        // told from "the user chose this" (a save writes only what changed, so the old `false` defaults were often never written), and
        // nobody is given a keyboard hook or a hidden taskbar by an update: the parts it does not name are held off, the Dock page
        // says so, and "Hepsini aç" clears it. The marker makes this happen once; the first save writes it and the held values.
        if !self.dock_one_switch {
            #[cfg(windows)]
            for field in std::mem::take(&mut self.parts_unnamed_in_old_file) {
                if let Some(part) = crate::dock::parts::Part::from_field(&field) {
                    part.set_own_value(self, false);
                }
            }
            self.dock_one_switch = true;
        }
        self.parts_unnamed_in_old_file.clear();
    }

    /// Field by field: a value this version doesn't understand (a newer build's theme, a
    /// mistyped enum) falls back to its default instead of resetting every setting. Only a
    /// TOML syntax error fails.
    fn parse_lenient(text: &str) -> Result<Settings, toml::de::Error> {
        let table: toml::Table = toml::from_str(text)?;
        // (before the loop takes the table apart) a file from before the one switch that has the dock on: which parts does it not name?
        #[cfg(windows)]
        let unnamed: Vec<String> = if matches!(table.get("dock_enabled"), Some(toml::Value::Boolean(true))) && !table.contains_key("dock_one_switch") {
            crate::dock::parts::Part::ALL.iter().map(|p| p.field()).filter(|f| !table.contains_key(*f)).map(str::to_string).collect()
        } else {
            Vec::new()
        };
        #[cfg(not(windows))]
        let unnamed: Vec<String> = Vec::new();
        let mut base = toml::Table::try_from(Settings::default()).unwrap_or_default();
        for (k, v) in table {
            let mut trial = base.clone();
            trial.insert(k.clone(), v);
            if Settings::deserialize(toml::Value::Table(trial.clone())).is_ok() {
                base = trial;
            } else {
                log::warn!("settings: ignoring invalid value for '{k}'");
                // A part's own value that cannot be read holds the part OFF, not on: the default of these is true, and a typo must not
                // install a keyboard hook or hide the taskbar. The Dock page lists it among the parts the file holds off.
                #[cfg(windows)]
                if crate::dock::parts::Part::from_field(&k).is_some() {
                    base.insert(k, toml::Value::Boolean(false));
                }
            }
        }
        let mut s = Settings::deserialize(toml::Value::Table(base)).unwrap_or_default();
        s.parts_unnamed_in_old_file = unnamed;
        Ok(s)
    }

    /// What `load` makes of a file's text (parsed, then brought up to date): for the tests of what an old file becomes.
    #[cfg(test)]
    pub(crate) fn parse_migrated(text: &str) -> Result<Settings, toml::de::Error> {
        let mut s = Self::parse_lenient(text)?;
        s.migrate();
        Ok(s)
    }

    /// The four values the engine takes, cut to 0..=100.
    pub fn hyperglass_look(&self) -> rf_win::glass::LookParams {
        rf_win::glass::LookParams {
            frost: f32::from(self.hg_frost.min(100)),
            tint: f32::from(self.hg_tint.min(100)),
            refraction: f32::from(self.hg_refraction.min(100)),
            saturation: f32::from(self.hg_saturation.min(100)),
        }
    }

    /// Back to the shipped look (the "Reset to defaults" button).
    pub fn reset_hyperglass(&mut self) {
        [self.hg_frost, self.hg_tint, self.hg_refraction, self.hg_saturation, self.hg_surface] = HG_DEFAULT;
    }

    /// For "Import settings".
    pub fn parse_lenient_pub(text: &str) -> Result<Settings, toml::de::Error> {
        Self::parse_lenient(text)
    }

    pub(crate) fn apply_side_effects(&self) {
        sync_name_index(self.name_index, &self.index_excluded);
        crate::i18n::set(self.language);
        crate::aliases::set(self.folder_aliases.clone());
        rf_win::openrules::set(self.open_rules.clone());
        rf_win::drives::set_hidden(rf_win::drives::mask_of_letters(&self.hidden_drives));
        // (a text that is no colour is no colour: Windows' accent)
        rf_win::accent::set_override(rf_win::accent::parse_hex(&self.accent_color));
        crate::background::sync_tray(if cfg!(target_os = "macos") { self.show_menu_bar_icon } else { self.run_in_background });
        #[cfg(target_os = "macos")]
        if !crate::background::side_process() {
            rf_win::finder_replace::set_enabled(self.finder_dock_redirect);
        }
        crate::quick_search::sync(self);
        // (the system's own short date and time for the "System" style and older dates, issue 59; set once)
        rf_core::format::set_system_format(rf_win::datefmt::short_date_time);
        rf_core::format::set_date_style(match self.date_format {
            DatePref::Application => rf_core::format::DateStyle::Relative,
            DatePref::System => rf_core::format::DateStyle::Local,
            DatePref::Universal => rf_core::format::DateStyle::Universal,
        });
        rf_core::format::set_decimal_sizes(self.decimal_sizes);
        SOLID.store(self.backdrop == BackdropPref::Solid, Ordering::Relaxed);
        AERO7.store(
            match self.aero7 {
                Some(true) => 1,
                Some(false) => 2,
                None => 0,
            },
            Ordering::Relaxed,
        );
        AERO_GLASS.store(self.aero_glass.unwrap_or(AERO_GLASS_DEFAULT).min(100), Ordering::Relaxed);
        AERO_BLUR.store(self.aero_blur.unwrap_or(AERO_BLUR_DEFAULT).min(100), Ordering::Relaxed);
        AERO_OPACITY.store(self.aero_opacity.unwrap_or(AERO_OPACITY_DEFAULT).min(100), Ordering::Relaxed);
        TEXT_COLOR.store(self.text_color.map(|c| c & 0xFFFFFF).unwrap_or(u32::MAX), Ordering::Relaxed);
        AERO_COLOR.store(self.aero_color.map(|c| c & 0xFFFFFF).unwrap_or(u32::MAX), Ordering::Relaxed);
        AERO_BAR_TOP.store(self.aero_bar_top & 0xFFFFFF, Ordering::Relaxed);
        AERO_BAR_BOTTOM.store(self.aero_bar_bottom & 0xFFFFFF, Ordering::Relaxed);
        ANIM.store(self.animations as u8, Ordering::Relaxed);
        // HyperGlass: the engine redraws every glass window once when the look changes, and does nothing for the same look again
        HG_SURFACE.store(self.hg_surface.min(100), Ordering::Relaxed);
        rf_win::glass::set_look(self.hyperglass_look());
        rf_win::glass::set_freeze_when_behind(self.hg_freeze_behind);
        gpui_windows::SMOOTH_SCROLL.store(self.smooth_scroll, Ordering::Relaxed);
        THEME.store(
            match self.theme {
                ThemePref::System => 0,
                ThemePref::Light => 1,
                ThemePref::Dark => 2,
                ThemePref::Black => 3,
                ThemePref::Aero => 4,
            },
            Ordering::Relaxed,
        );
        // An explicit RUSTYFILES_RENDERER env var wins (debugging).
        if std::env::var_os("RUSTYFILES_RENDERER").is_none() {
            gpui_windows::hybrid::set_mode(renderer_mode(self.renderer, crate::background::DOCK_PROCESS.load(Ordering::Relaxed)));
        }
    }

    /// Writes the settings file: only what THIS process changed since it read the file, on top of what the file holds now (a change
    /// another writer made meanwhile survives, a key this build does not know survives, a process that changed nothing writes nothing).
    /// The rule and its tests are in `settings_merge.rs`.
    pub fn save(&self) {
        // One writer at a time inside this process (saves come from several threads); other processes are kept apart by the file lock.
        static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        let _one = LOCK.lock();
        let Some(p) = path() else { return };
        let mine = match toml::Table::try_from(self) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("settings save: {e}");
                return;
            }
        };
        // (the baseline moves to what we hold once the save went through or needed no write; a save that did not happen keeps it, so the
        // next one carries the same changes again)
        crate::settings_merge::save_tracked(&BASELINE, &p, mine, || toml::Table::try_from(Settings::default()).unwrap_or_default());
    }
}

/// What this process last knew the settings file to hold (see [`Settings::save`]); `None` before the first `load`.
static BASELINE: crate::settings_merge::BaselineCell = parking_lot::Mutex::new(None);

/// The family of the font file the user added, as the text system knows it: set when it is
/// registered, and offered by the font list (so it can be picked again after another choice).
static CUSTOM_FAMILY: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// Bumped whenever a font is added to the text system: the font list the settings page shows is
/// cached against it (enumerating every installed family on macOS takes long enough to stall a
/// scroll when it is done on every drawn frame).
static FONTS_GEN: AtomicU64 = AtomicU64::new(0);

/// The generation of the installed font list (see [`FONTS_GEN`]).
pub fn fonts_generation() -> u64 {
    FONTS_GEN.load(Ordering::Relaxed)
}

fn fonts_changed() {
    FONTS_GEN.fetch_add(1, Ordering::Relaxed);
}

/// The added font's family, `None` when none was added (or it could not be read).
pub fn custom_font_family() -> Option<String> {
    CUSTOM_FAMILY.lock().clone()
}

/// A font file's family name (its name table), `None` for a file that is not a font.
fn font_family(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    face.names().into_iter().find(|n| n.name_id == ttf_parser::name_id::FAMILY).and_then(|n| n.to_string()).filter(|f| !f.is_empty())
}

/// The family the text system knows a font file by: its name-table family when that is a family
/// there, else the longest listed family the name starts with ("AradFD" for "AradFD Medium": the
/// style is part of the name table's family name, not of the system's).
fn resolved_family(cx: &App, family: &str) -> String {
    let all = cx.text_system().all_font_names();
    if all.iter().any(|f| f == family) {
        return family.to_string();
    }
    let tokens: Vec<&str> = family.split_whitespace().collect();
    for n in (1..tokens.len()).rev() {
        let candidate = tokens[..n].join(" ");
        if all.iter().any(|f| *f == candidate) {
            return candidate;
        }
    }
    family.to_string()
}

/// Loads the font file the user added, so the chosen family resolves after a restart.
pub fn load_custom_font(cx: &mut App) {
    let Some(path) = cx.global::<Settings>().custom_font.clone() else { return };
    match std::fs::read(&path) {
        Ok(bytes) => {
            if let Err(e) = cx.text_system().add_fonts(vec![std::borrow::Cow::Owned(bytes.clone())]) {
                log::warn!("custom font {}: {e}", path.display());
            }
            if let Some(raw) = font_family(&bytes) {
                let f = resolved_family(cx, &raw);
                // an older setting kept the name table's family ("AradFD Medium"), which the
                // text system does not know: move it to the family it lists ("AradFD"), silently
                // (the next save writes it)
                if cx.global::<Settings>().font.as_deref() == Some(raw.as_str()) && f != raw {
                    cx.update_global::<Settings, _>(|s, _| s.font = Some(f.clone()));
                }
                *CUSTOM_FAMILY.lock() = Some(f);
            }
            fonts_changed();
        }
        Err(e) => log::warn!("custom font {}: {e}", path.display()),
    }
}

/// Registers a font file the user picked, keeps a copy in the app's folder (so the choice
/// survives the original moving) and makes its family the UI font.
pub fn add_custom_font(cx: &mut App, path: &std::path::Path) {
    let Ok(bytes) = std::fs::read(path) else { return };
    let Some(family) = font_family(&bytes) else {
        log::warn!("custom font: {} is not a font", path.display());
        return;
    };
    if let Err(e) = cx.text_system().add_fonts(vec![std::borrow::Cow::Owned(bytes)]) {
        log::warn!("custom font: {e}");
        return;
    }
    // the family the system lists (a file's name table may carry the style in its family name)
    let family = resolved_family(cx, &family);
    *CUSTOM_FAMILY.lock() = Some(family.clone());
    fonts_changed();
    let saved = app_dir().and_then(|d| {
        let dir = d.join("fonts");
        std::fs::create_dir_all(&dir).ok()?;
        let clean: String = family.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let dest = dir.join(format!("{clean}{ext}"));
        std::fs::copy(path, &dest).ok()?;
        Some(dest)
    });
    update(cx, |s| {
        s.font = Some(family.clone());
        s.custom_font = saved;
    });
}

/// Keeps gpui-component widgets (inputs, menus) in the same light/dark mode as our palette.
pub fn apply_component_theme(cx: &mut App) {
    use gpui_kit::component::theme::{Theme, ThemeMode};
    match cx.global::<Settings>().theme {
        ThemePref::Light => Theme::change(ThemeMode::Light, None, cx),
        ThemePref::Dark | ThemePref::Black => Theme::change(ThemeMode::Dark, None, cx),
        ThemePref::System | ThemePref::Aero => Theme::sync_system_appearance(None, cx),
    }
    // The component root paints the theme background under every window; keep it clear so
    // the Mica backdrop shows through (our own surfaces bring their own fills).
    Theme::update(cx, |t| t.background = gpui_kit::transparent_black());
    // the chosen font, else Windows 11's own typeface (optical sizes) when present
    if let Some(f) = cx.global::<Settings>().font.clone() {
        Theme::update(cx, |t| t.font_family = f.into());
    } else if std::path::Path::new(r"C:\Windows\Fonts\SegUIVar.ttf").exists() {
        Theme::update(cx, |t| t.font_family = "Segoe UI Variable Text".into());
    }
    // the user's text size (the windows' rem size follows the theme, see `WindowState::prepare`)
    if let Some(n) = cx.global::<Settings>().font_size {
        Theme::update(cx, |t| t.font_size = gpui_kit::px(n.clamp(11, 24) as f32));
    }
    // DirectLook is a process of its own with its own copy of the settings: when the look
    // changes (font, size, text color, theme), tell it to read them again, or its windows keep
    // the old one until the whole app restarts.
    thread_local! {
        static LOOK_KEY: std::cell::RefCell<Option<(ThemePref, Option<String>, Option<u32>, Option<u32>)>> = const { std::cell::RefCell::new(None) };
    }
    let key = {
        let s = cx.global::<Settings>();
        (s.theme, s.font.clone(), s.font_size, s.text_color)
    };
    let changed = LOOK_KEY.with(|k| {
        let mut k = k.borrow_mut();
        let changed = k.as_ref().is_some_and(|old| *old != key);
        *k = Some(key);
        changed
    });
    if changed {
        crate::look::ipc::send(crate::look::ipc::Msg::Reload, false);
    }
}

/// Mutates the global settings, applies side effects, saves in the background and refreshes windows.
/// The extension key of "Open with" history: lower case, empty for no extension.
fn open_with_ext(path: &std::path::Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).filter(|e| !e.is_empty())
}

/// The apps used before for this file's type, newest first.
pub fn open_with_recent(cx: &App, path: &std::path::Path) -> Vec<String> {
    let Some(ext) = open_with_ext(path) else { return Vec::new() };
    cx.global::<Settings>().open_with_history.get(&ext).cloned().unwrap_or_default()
}

/// Remembers an app chosen for "Open with" for the file's extension (five at most).
pub fn remember_open_with(cx: &mut App, path: &std::path::Path, program: &str) {
    let Some(ext) = open_with_ext(path) else { return };
    update(cx, |s| {
        let list = s.open_with_history.entry(ext).or_default();
        list.retain(|a| a != program);
        list.insert(0, program.to_string());
        list.truncate(5);
    });
}

pub fn update(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    cx.update_global::<Settings, _>(|s, _| f(s));
    let s = cx.global::<Settings>().clone();
    s.apply_side_effects();
    apply_component_theme(cx);
    std::thread::spawn(move || {
        s.save();
        // after the save: the dock process reads the file when it is told to reload
        #[cfg(windows)]
        crate::dock::control::sync_process(&s);
    });
    cx.refresh_windows();
}

#[cfg(target_os = "macos")]
pub fn set_finder_dock_redirect(enabled: bool, cx: &mut App) {
    update(cx, |s| s.finder_dock_redirect = enabled);
    if enabled { rf_win::finder_replace::request_permission(); }
}

/// Like [`update`] for a control that changes on every step of a drag (a slider): the change is applied and drawn at once, the file is
/// written once the changes have settled (the pane resize does the same), so a drag is not hundreds of writes.
pub fn update_live(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    cx.update_global::<Settings, _>(|s, _| f(s));
    cx.global::<Settings>().apply_side_effects();
    cx.refresh_windows();
    let mine = SERIAL.fetch_add(1, Ordering::Relaxed) + 1;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
        // a later step has its own timer: only the last one writes
        if SERIAL.load(Ordering::Relaxed) == mine {
            cx.update(|cx| {
                let snapshot = cx.global::<Settings>().clone();
                std::thread::spawn(move || {
                    snapshot.save();
                    // the running dock takes the look from the file: tell it, or it hears of a slider only at its next look at the file
                    #[cfg(windows)]
                    crate::dock::control::sync_process(&snapshot);
                });
            });
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    #[cfg(all(target_os = "macos", debug_assertions))]
    #[test]
    fn debug_settings_do_not_migrate_release_preferences() {
        let base = std::env::temp_dir().join(format!("rf-debug-settings-{}", std::process::id()));
        std::fs::create_dir_all(base.join("rustyfiles")).unwrap();
        std::fs::write(base.join("rustyfiles/settings.toml"), "legacy").unwrap();
        assert_eq!(super::product_dir(base.clone(), "Chanta"), base.join("Chanta Debug"));
        assert_eq!(std::fs::read_to_string(base.join("rustyfiles/settings.toml")).unwrap(), "legacy");
        std::fs::create_dir_all(base.join("Chanta")).unwrap();
        std::fs::write(base.join("Chanta/settings.toml"), "release").unwrap();
        assert_eq!(super::product_dir(base.clone(), "Chanta"), base.join("Chanta Debug"));
        assert_eq!(std::fs::read_to_string(base.join("Chanta/settings.toml")).unwrap(), "release");
        assert_eq!(std::fs::read_to_string(base.join("rustyfiles/settings.toml")).unwrap(), "legacy");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn home_is_pinned_below_applications_once() {
        use std::path::PathBuf;
        let home = dirs::home_dir().unwrap();
        let apps = PathBuf::from("/Applications");
        let downloads = home.join("Downloads");
        for pins in [vec![downloads.clone()], vec![home.clone(), apps.clone(), downloads.clone(), home.clone()]] {
            let mut settings = super::Settings { pinned: Some(pins), ..Default::default() };
            settings.migrate();
            assert_eq!(settings.pinned, Some(vec![apps.clone(), home.clone(), downloads.clone()]));
            assert!(settings.home_pinned);

            // Removing it later survives saving and loading the settings again.
            settings.pinned.as_mut().unwrap().retain(|path| *path != home);
            let mut restored = super::Settings::parse_lenient(&toml::to_string(&settings).unwrap()).unwrap();
            restored.migrate();
            assert_eq!(restored.pinned, Some(vec![apps.clone(), downloads.clone()]));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn home_pin_keeps_default_pins_and_an_earlier_applications_removal() {
        let mut defaults = super::Settings::default();
        defaults.migrate();
        assert!(defaults.pinned.is_none());
        assert!(defaults.home_pinned);

        let home = dirs::home_dir().unwrap();
        let downloads = home.join("Downloads");
        let mut settings = super::Settings { pinned: Some(vec![downloads.clone()]), apps_pinned: true, ..Default::default() };
        settings.migrate();
        assert_eq!(settings.pinned, Some(vec![home.clone(), downloads.clone()]));
        settings.pinned = Some(vec![downloads.clone(), home.clone()]);
        settings.migrate();
        assert_eq!(settings.pinned, Some(vec![downloads, home]));
    }

    #[test]
    fn menu_bar_icon_is_opt_in_and_persists_independently_of_background_mode() {
        use super::Settings;
        assert!(!Settings::default().show_menu_bar_icon);
        let old = Settings::parse_lenient("run_in_background = true\n").unwrap();
        assert!(old.run_in_background && !old.show_menu_bar_icon);
        for background in [false, true] {
            for icon in [false, true] {
                let settings = Settings { run_in_background: background, show_menu_bar_icon: icon, ..Default::default() };
                let restored = Settings::parse_lenient(&toml::to_string_pretty(&settings).unwrap()).unwrap();
                assert_eq!(restored.run_in_background, background);
                assert_eq!(restored.show_menu_bar_icon, icon);
            }
        }
    }

    #[test]
    fn the_dock_stays_on_the_graphics_card_unless_the_user_chose_the_software_renderer() {
        use super::{RendererPref as P, renderer_mode};
        use gpui_windows::hybrid::RendererMode as M;
        assert_eq!(renderer_mode(P::Auto, false), M::Auto, "the file manager keeps the automatic switch");
        assert_eq!(renderer_mode(P::Auto, true), M::Gpu, "the dock never builds a software device on its own");
        assert_eq!(renderer_mode(P::Cpu, true), M::Cpu, "a choice made on purpose is kept");
        assert_eq!(renderer_mode(P::Gpu, true), M::Gpu);
        assert_eq!(renderer_mode(P::Gpu, false), M::Gpu);
        assert_eq!(renderer_mode(P::Cpu, false), M::Cpu);
    }

    #[test]
    fn details_moves_to_adaptive_once() {
        // a file from before the move: details becomes adaptive
        let mut s = super::Settings::parse_lenient("default_view = \"details\"\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Adaptive);
        assert!(s.adaptive_offered);
        // chosen afterwards: stays
        let mut s = super::Settings::parse_lenient("default_view = \"details\"\nadaptive_offered = true\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Details);
        // grid was a real choice
        let mut s = super::Settings::parse_lenient("default_view = \"grid\"\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Grid);
    }

    use super::{Settings, ThemePref};

    #[test]
    fn roundtrip_and_defaults() {
        let s = Settings { show_hidden: true, session_tabs: vec!["C:\\".into()], ..Default::default() };
        let t = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&t).unwrap();
        assert!(back.show_hidden);
        assert_eq!(back.session_tabs, vec!["C:\\".to_string()]);
        // unknown/missing keys fall back to defaults
        let partial: Settings = toml::from_str("theme = \"dark\"").unwrap();
        assert_eq!(partial.theme, ThemePref::Dark);
        assert!(partial.restore_session);
    }

    /// The second panes of the session survive the settings file, and a file from before them has none.
    #[test]
    fn the_sessions_second_panes_survive_the_file() {
        use super::SessionPane;
        let panes = vec![SessionPane { tab: 0, location: "D:\\Yedek".into(), active: true }, SessionPane { tab: 2, location: String::new(), active: false }];
        let s = Settings { session_tabs: vec!["C:\\".into(), "E:\\".into(), "F:\\".into()], session_panes: panes.clone(), ..Default::default() };
        let back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.session_panes, panes);
        assert_eq!(back.session_tabs.len(), 3);
        let old: Settings = toml::from_str("session_tabs = [\"C:\\\\\"]").unwrap();
        assert!(old.session_panes.is_empty());
        // an entry that names only its tab reads with the rest at their defaults
        let part: Settings = toml::from_str("[[session_panes]]\ntab = 1").unwrap();
        assert_eq!(part.session_panes, [SessionPane { tab: 1, location: String::new(), active: false }]);
    }

    #[test]
    fn the_preview_position_leaves_no_key_until_it_is_asked_for() {
        use rf_core::previewpane::{BOTTOM_DEFAULT_H, PreviewPos};
        let d = Settings::default();
        assert_eq!((d.preview_position, d.preview_height), (PreviewPos::Right, BOTTOM_DEFAULT_H));
        let text = toml::to_string_pretty(&d).unwrap();
        assert!(!text.contains("preview_position") && !text.contains("preview_height"), "default settings must not gain keys");
        let bottom = Settings { preview_position: PreviewPos::Bottom, preview_height: 260., ..Default::default() };
        let text = toml::to_string_pretty(&bottom).unwrap();
        assert!(text.contains("preview_position = \"bottom\"") && text.contains("preview_height = 260.0"), "{text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!((back.preview_position, back.preview_height), (PreviewPos::Bottom, 260.));
        // an unknown word does not break the file
        let odd: Settings = toml::from_str("preview_position = \"left\"
show_hidden = true").unwrap();
        assert_eq!(odd.preview_position, PreviewPos::Right);
        assert!(odd.show_hidden);
    }
}

/// Where data that can be rebuilt lives (remembered folder sizes): `~/Library/Application Support/Chanta` on macOS,
/// `%LOCALAPPDATA%\Chanta` on Windows, or `RUSTYFILES_CONFIG_DIR` when set, so test copies keep their data apart.
pub fn local_data_dir() -> Option<std::path::PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYFILES_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(std::path::PathBuf::from(d));
    }
    dirs::data_local_dir().map(|d| product_dir(d, "Chanta"))
}

/// `base/Chanta`, moving a `base/rustyfiles` from before the rename out of the way once.
fn product_dir(base: std::path::PathBuf, name: &str) -> std::path::PathBuf {
    if cfg!(all(target_os = "macos", debug_assertions)) {
        return base.join(format!("{name} Debug"));
    }

    let dir = base.join(name);
    #[cfg(target_os = "macos")]
    {
        let old = base.join("rustyfiles");
        if !dir.exists() && old.exists() {
            let _ = std::fs::rename(&old, &dir);
        }
    }
    let _ = &base;
    dir
}

/// `~/Library/Application Support/Chanta` on macOS, `%APPDATA%\Chanta` on Windows, or `RUSTYFILES_CONFIG_DIR` when set (portable use,
/// tests).
pub fn app_dir() -> Option<std::path::PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYFILES_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(std::path::PathBuf::from(d));
    }
    dirs::config_dir().map(|d| product_dir(d, "Chanta"))
}

#[cfg(test)]
mod lenient_tests {
    use super::Settings;

    #[test]
    fn unknown_values_fall_back_per_field() {
        let s = Settings::parse_lenient("theme = \"mor\"
show_hidden = true
sidebar_width = \"geniş\"
yeni_alan = 3").unwrap();
        assert!(s.show_hidden, "valid fields survive");
        assert_eq!(s.sidebar_width, Settings::default().sidebar_width);
        assert!(Settings::parse_lenient("[[[bozuk").is_err(), "syntax errors still fail");
    }

    #[test]
    fn glass_backdrop_round_trips() {
        use super::BackdropPref;
        let s = Settings { backdrop: BackdropPref::Glass, ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("backdrop = \"glass\""), "serialized as \"glass\": {text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.backdrop, BackdropPref::Glass);
        // through the loader the app uses
        assert_eq!(Settings::parse_lenient(&text).unwrap().backdrop, BackdropPref::Glass);
        // the default stays Mica
        assert_eq!(Settings::default().backdrop, BackdropPref::Mica);
    }

    #[test]
    fn hyperglass_defaults_match_the_engine_and_the_shipped_look() {
        let d = Settings::default();
        let engine = rf_win::glass::LookParams::DEFAULT;
        assert_eq!(d.hyperglass_look(), engine, "the settings default is the engine's default");
        assert_eq!(super::HG_DEFAULT.map(f32::from)[..4], [engine.frost, engine.tint, engine.refraction, engine.saturation]);
        assert_eq!(d.hg_surface, 50);
        assert_eq!(super::hg_surface(), 50, "the palette's atomic starts at the default as well");
    }

    #[test]
    fn hyperglass_values_round_trip() {
        let s = Settings { hg_frost: 0, hg_tint: 100, hg_refraction: 13, hg_saturation: 77, hg_surface: 5, ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        let back = Settings::parse_lenient(&text).unwrap();
        assert_eq!((back.hg_frost, back.hg_tint, back.hg_refraction, back.hg_saturation, back.hg_surface), (0, 100, 13, 77, 5));
        // an old file has none of them: every one is the default
        let old = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert_eq!(super::HG_DEFAULT, [old.hg_frost, old.hg_tint, old.hg_refraction, old.hg_saturation, old.hg_surface]);
    }

    #[test]
    fn a_bad_hyperglass_value_costs_only_that_field() {
        // a negative number, a word, a float and a number too big for the field: each falls back alone, the neighbours and the other
        // settings survive
        let s = Settings::parse_lenient(
            "hg_frost = -3
hg_tint = \"cok\"
hg_refraction = 12.5
hg_saturation = 9999
hg_surface = 80
show_hidden = true
",
        )
        .unwrap();
        assert_eq!(s.hg_frost, super::HG_DEFAULT[0]);
        assert_eq!(s.hg_tint, super::HG_DEFAULT[1]);
        assert_eq!(s.hg_refraction, super::HG_DEFAULT[2]);
        assert_eq!(s.hg_saturation, super::HG_DEFAULT[3]);
        assert_eq!(s.hg_surface, 80, "the good value next to the bad ones is kept");
        assert!(s.show_hidden);
    }

    #[test]
    fn a_hyperglass_value_above_100_is_cut_when_used() {
        let s = Settings::parse_lenient("hg_frost = 200
hg_tint = 101
").unwrap();
        assert_eq!((s.hg_frost, s.hg_tint), (200, 101), "the file's number is kept as it is");
        let look = s.hyperglass_look();
        assert_eq!((look.frost, look.tint), (100.0, 100.0));
    }

    #[test]
    fn resetting_hyperglass_leaves_the_rest_alone() {
        let mut s = Settings { hg_frost: 1, hg_tint: 2, hg_refraction: 3, hg_saturation: 4, hg_surface: 5, show_hidden: true, ..Default::default() };
        s.reset_hyperglass();
        assert_eq!(super::HG_DEFAULT, [s.hg_frost, s.hg_tint, s.hg_refraction, s.hg_saturation, s.hg_surface]);
        assert!(s.show_hidden);
    }

    #[test]
    fn unknown_backdrop_value_costs_only_that_field() {
        // what a version without Glass meets after the user picked it and went back: the value
        // is dropped (Mica), every other setting of the file survives
        use super::BackdropPref;
        let s = Settings::parse_lenient("backdrop = \"cam\"
show_hidden = true
theme = \"dark\"
").unwrap();
        assert_eq!(s.backdrop, BackdropPref::Mica);
        assert!(s.show_hidden);
        assert_eq!(s.theme, super::ThemePref::Dark);
    }
}

/// Starts or stops the name index when the setting changes. The first start waits a few seconds
/// so it never competes with opening the window.
fn sync_name_index(on: bool, excluded: &[String]) {
    use std::sync::atomic::{AtomicU8, Ordering};
    // DirectLook reads these settings too: the index is Çanta' (a second indexer would walk
    // every drive again and write the same index files)
    if crate::background::side_process() {
        return;
    }
    // 0 = not decided yet, 1 = off, 2 = on
    static STATE: AtomicU8 = AtomicU8::new(0);
    static EXCLUDED: parking_lot::Mutex<Option<Vec<String>>> = parking_lot::Mutex::new(None);
    let list_changed = {
        let mut e = EXCLUDED.lock();
        let changed = e.as_deref() != Some(excluded);
        if changed {
            *e = Some(excluded.to_vec());
            rf_win::nameindex::set_excluded(&excluded.iter().map(std::path::PathBuf::from).collect::<Vec<_>>());
        }
        changed
    };
    let want = if on { 2 } else { 1 };
    let was = STATE.swap(want, Ordering::Relaxed);
    // a changed exclusion list rebuilds a running index (the fresh walk leaves the folders out)
    if was == want && !(on && list_changed && was != 0) {
        return;
    }
    if !on {
        std::thread::spawn(rf_win::indexer::stop);
        return;
    }
    // macOS: the index is loaded from its cache in about a second, so it can start early.
    #[cfg(target_os = "macos")]
    let delay = if was == 0 { 2 } else { 0 };
    #[cfg(not(target_os = "macos"))]
    let delay = if was == 0 { 5 } else { 0 };
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(delay));
        // extra instances (tests, the speed test's) leave it to the main one
        // (RUSTYFILES_INDEX=1 indexes there too, for testing)
        let extra = (std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_some() || std::env::var_os("RUSTYFILES_INSTANCE").is_some()) && std::env::var_os("RUSTYFILES_INDEX").is_none();
        if STATE.load(Ordering::Relaxed) != 2 || std::env::var_os("RUSTYFILES_NO_INDEX").is_some() || extra {
            return;
        }
        // a copy with its own settings folder (tests, portable) keeps its index there too
        let dir = match std::env::var_os("RUSTYFILES_CONFIG_DIR") {
            Some(cfg) => std::path::PathBuf::from(cfg).join("index"),
            #[cfg(target_os = "macos")]
            None => crate::settings::app_dir().map(|d| d.join("index")).unwrap_or_else(|| std::env::temp_dir().join("Chanta").join("index")),
            #[cfg(not(target_os = "macos"))]
            None => std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from).join("Chanta").join("index"),
        };
        // RUSTYFILES_INDEX_ROOTS="E:\;F:\" picks the roots (testing)
        let roots = match std::env::var("RUSTYFILES_INDEX_ROOTS") {
            Ok(v) => v.split(';').filter(|s| !s.is_empty()).map(std::path::PathBuf::from).collect(),
            Err(_) => rf_win::indexer::local_roots(),
        };
        rf_win::indexer::start(roots, dir);
    });
}

#[cfg(test)]
mod dock_tests {
    use super::Settings;

    #[test]
    fn the_dock_is_off_keeps_windows_out_from_under_it_and_has_no_city() {
        let s = Settings::default();
        assert!(!s.dock_enabled, "experimental: off until asked for");
        assert!(s.dock_reserve);
        assert!(s.dock_weather_city.is_empty(), "no city, so no weather request");
        // a settings file from before the dock has none of the keys: the same defaults
        let old = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!old.dock_enabled && old.dock_reserve && old.dock_weather_city.is_empty());
    }

    #[test]
    fn the_dock_opens_our_own_control_centre_unless_told_not_to() {
        assert!(Settings::default().dock_own_control_centre);
        assert!(Settings::parse_lenient("theme = \"dark\"
").unwrap().dock_own_control_centre, "a file from before it: on");
        let off = Settings { dock_own_control_centre: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_control_centre);
        assert!(Settings::parse_lenient("dock_own_control_centre = 3
").unwrap().dock_own_control_centre, "a wrong value falls back to the default");
    }

    #[test]
    fn the_dock_opens_our_own_calendar_and_notification_panels_unless_told_not_to() {
        let d = Settings::default();
        assert!(d.dock_own_calendar && d.dock_own_notifications);
        // a settings file from before them has neither key: both on
        let old = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(old.dock_own_calendar && old.dock_own_notifications, "a file from before them: on");
        let off = Settings { dock_own_calendar: false, dock_own_notifications: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_calendar && !back.dock_own_notifications, "off survives a save and a load");
        let wrong = Settings::parse_lenient("dock_own_calendar = \"nein\"
dock_own_notifications = 3
").unwrap();
        assert!(wrong.dock_own_calendar && wrong.dock_own_notifications, "wrong values fall back to the default");
    }

    /// The weather from the PC's position is a mode nobody gets without asking: off by default, off for a file from before it, and a
    /// wrong value costs nothing.
    #[test]
    fn the_weather_from_the_position_is_off_unless_asked_for() {
        assert!(!Settings::default().dock_weather_location);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_weather_location, "a file from before it: off");
        let on = Settings { dock_weather_location: true, ..Default::default() };
        let text = toml::to_string_pretty(&on).unwrap();
        assert!(Settings::parse_lenient(&text).unwrap().dock_weather_location);
        assert!(!Settings::parse_lenient("dock_weather_location = \"yes\"\n").unwrap().dock_weather_location, "a wrong value falls back to off");
        // and no coordinates are ever part of the settings file
        assert!(!text.to_lowercase().contains("latitude") && !text.to_lowercase().contains("longitude"));
    }

    #[test]
    fn the_dock_opens_our_own_start_unless_told_not_to() {
        assert!(Settings::default().dock_own_start);
        assert!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_own_start, "a file from before it: on");
        let off = Settings { dock_own_start: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_start);
        assert!(Settings::parse_lenient("dock_own_start = \"nein\"\n").unwrap().dock_own_start, "a wrong value falls back to the default");
    }

    #[test]
    fn the_dock_settings_round_trip() {
        let s = Settings { dock_enabled: true, dock_reserve: false, dock_weather_city: "Erzincan".into(), ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        let back = Settings::parse_lenient(&text).unwrap();
        assert!(back.dock_enabled);
        assert!(!back.dock_reserve);
        assert_eq!(back.dock_weather_city, "Erzincan");
    }

    #[test]
    fn the_magnification_is_full_by_default_and_round_trips() {
        use super::DockMagnify;
        use rf_win::dock::magnify::Strength;
        assert_eq!(Settings::default().dock_magnify, DockMagnify::Full);
        // the user's own programs for a kind of file: none at first, and a list comes back from the file as it was written
        assert!(Settings::default().open_rules.is_empty());
        // the accent: Windows' own until the user writes a colour, and a text that is no colour is none
        assert!(Settings::default().accent_color.is_empty());
        assert_eq!(Settings::parse_lenient("accent_color = '#F7630C'\n").unwrap().accent_color, "#F7630C");
        assert_eq!(rf_win::accent::parse_hex(&Settings::parse_lenient("accent_color = 'turuncu'\n").unwrap().accent_color), None);
        let rule = rf_core::openrules::OpenRule { exts: vec!["dll".into(), "sys".into()], programs: vec![r"C:\Araçlar\dnSpy.exe".into()], double_click: false };
        let text = toml::to_string_pretty(&Settings { open_rules: vec![rule.clone()], ..Default::default() }).unwrap();
        assert!(text.contains("[[open_rules]]"), "{text}");
        assert_eq!(Settings::parse_lenient(&text).unwrap().open_rules, vec![rule]);
        let by_hand = Settings::parse_lenient("[[open_rules]]\nexts = [\"js\"]\nprograms = ['C:\\x.exe']\n").unwrap();
        assert!(by_hand.open_rules[0].double_click, "a list written by hand without the switch opens on a double click");
        // the wheel over an icon: on, also for a file from before, and it can be switched off
        assert!(Settings::default().dock_scroll_volume);
        assert!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_scroll_volume);
        assert!(!Settings::parse_lenient("dock_scroll_volume = false\n").unwrap().dock_scroll_volume);
        assert_eq!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_magnify, DockMagnify::Full, "a file from before has none: the default");
        for (m, s, name) in [(DockMagnify::Off, Strength::Off, "off"), (DockMagnify::Subtle, Strength::Subtle, "subtle"), (DockMagnify::Full, Strength::Full, "full")] {
            assert_eq!(m.strength(), s);
            let text = toml::to_string_pretty(&Settings { dock_magnify: m, ..Default::default() }).unwrap();
            assert!(text.contains(&format!("dock_magnify = \"{name}\"")), "{text}");
            assert_eq!(Settings::parse_lenient(&text).unwrap().dock_magnify, m);
        }
        // a value this version does not know falls back to the default, the rest of the file is kept
        let s = Settings::parse_lenient("dock_magnify = \"huge\"\nshow_hidden = true\n").unwrap();
        assert_eq!(s.dock_magnify, DockMagnify::Full);
        assert!(s.show_hidden);
    }

    #[test]
    fn a_wrong_dock_value_falls_back_without_costing_the_other_settings() {
        let s = Settings::parse_lenient("dock_enabled = \"evet\"\ndock_reserve = false\nshow_hidden = true\n").unwrap();
        assert!(!s.dock_enabled);
        assert!(!s.dock_reserve);
        assert!(s.show_hidden);
    }
}

//! Shared sidebar/home data: drives and pinned folders, loaded off the UI thread.

use std::path::PathBuf;

use gpui_kit::assets::IconName as L;
use gpui_kit::*;
use rf_win::{Drive, DriveKind, KnownFolder};

/// Drive display name with the generic fallback labels translated ("Yerel Disk (C:)").
pub fn drive_name(d: &Drive) -> String {
    // macOS volumes have names of their own; the mount path and a fake letter are Explorer's.
    #[cfg(target_os = "macos")]
    {
        if !d.label.is_empty() {
            return d.label.clone();
        }
        return match d.kind {
            DriveKind::Removable => crate::t!("USB Sürücü"),
            DriveKind::Network => crate::t!("Ağ Sürücüsü"),
            DriveKind::Optical => crate::t!("DVD Sürücü"),
            _ => crate::t!("Yerel Disk"),
        }
        .to_string();
    }
    #[cfg(not(target_os = "macos"))]
    {
        if d.label.is_empty() {
            let kind = match d.kind {
                DriveKind::Removable => crate::t!("USB Sürücü"),
                DriveKind::Network => crate::t!("Ağ Sürücüsü"),
                DriveKind::Optical => crate::t!("DVD Sürücü"),
                _ => crate::t!("Yerel Disk"),
            };
            format!("{kind} ({}:)", d.letter)
        } else {
            d.display_name()
        }
    }
}

#[derive(Clone)]
pub struct Pinned {
    /// The name in the UI language (a known folder's title is translated when the list is built).
    pub title: String,
    pub path: PathBuf,
    pub icon: L,
}

/// A known folder's name in the UI language. The platform layer returns the Turkish source key
/// of the string table (`KnownFolder::title`), because it cannot see the language setting, so
/// every label made from it goes through the translator here.
fn known_title(k: KnownFolder, _path: &std::path::Path) -> String {
    #[cfg(target_os = "macos")]
    if k == KnownFolder::Profile {
        return rf_core::history::display_name(_path);
    }
    crate::i18n::t(k.title()).to_string()
}

#[derive(Clone)]
pub struct Recent {
    pub name: String,
    pub target: PathBuf,
    pub used_ms: i64,
    pub is_dir: bool,
}

/// Windows' own "recent items" (%APPDATA%\Microsoft\Windows\Recent\*.lnk), newest first.
fn load_recent(limit: usize) -> Vec<Recent> {
    let Some(dir) = dirs::data_dir().map(|d| d.join("Microsoft").join("Windows").join("Recent")) else {
        return Vec::new();
    };
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut links: Vec<(std::time::SystemTime, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    links.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<Recent> = Vec::new();
    for (t, link) in links.into_iter().take(limit * 3) {
        let Ok(info) = rf_win::shortcut::resolve(&link) else { continue };
        if info.target.as_os_str().is_empty() || out.iter().any(|r| r.target == info.target) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&info.target) else { continue };
        out.push(Recent {
            name: info.target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            target: info.target,
            used_ms: t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0),
            is_dir: meta.is_dir(),
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Cloud folders (OneDrive, Dropbox, iCloud, Google Drive) and WSL distributions.
fn load_cloud_and_wsl() -> Vec<Pinned> {
    let mut out = Vec::new();
    let mut add = |title: String, path: PathBuf, icon: L| {
        if path.is_dir() && !out.iter().any(|p: &Pinned| p.path == path) {
            out.push(Pinned { title, path, icon });
        }
    };
    for (var, title) in [("OneDriveConsumer", "OneDrive"), ("OneDriveCommercial", "OneDrive (İş)"), ("OneDrive", "OneDrive")] {
        if let Some(v) = std::env::var_os(var) {
            add(title.into(), PathBuf::from(v), L::Cloud);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let icloud = if cfg!(target_os = "macos") { home.join("Library/Mobile Documents/com~apple~CloudDocs") } else { home.join("iCloudDrive") };
        add("iCloud Drive".into(), icloud, L::Cloud);
        add("Dropbox".into(), home.join("Dropbox"), L::Cloud);
    }
    if let Some(local) = dirs::data_local_dir() {
        // Dropbox records its real location in info.json
        if let Ok(t) = std::fs::read_to_string(local.join("Dropbox").join("info.json")) {
            if let Some(i) = t.find("\"path\": \"") {
                let rest = &t[i + 9..];
                if let Some(j) = rest.find('"') {
                    add("Dropbox".into(), PathBuf::from(rest[..j].replace("\\\\", "\\")), L::Cloud);
                }
            }
        }
    }
    for letter in ['G', 'H'] {
        add("Google Drive".into(), PathBuf::from(format!("{letter}:\\My Drive")), L::Cloud);
    }
    // WSL distributions registered for this user
    #[cfg(windows)]
    if let Ok(lxss) = windows_registry::CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Lxss") {
        if let Ok(keys) = lxss.keys() {
            for k in keys {
                if let Ok(d) = lxss.open(&k) {
                    if let Ok(name) = d.get_string("DistributionName") {
                        let path = PathBuf::from(format!(r"\\wsl.localhost\{name}"));
                        out.push(Pinned { title: format!("WSL: {name}"), path, icon: L::SquareTerminal });
                    }
                }
            }
        }
    }
    out
}

/// An NTFS volume being mounted read/write: what the sidebar and the Dashboard show while it takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Mounting {
    pub device: String,
    pub name: String,
    /// Where the volume is (or will be) mounted, when known.
    pub path: Option<PathBuf>,
}

/// A mount that failed (or whose approval was cancelled) is not asked for again for this long.
#[cfg(target_os = "macos")]
const NTFS_RETRY: std::time::Duration = std::time::Duration::from_secs(1800);

#[cfg(target_os = "macos")]
static NTFS_FAILED: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

#[cfg(target_os = "macos")]
fn ntfs_cooling(device: &str) -> bool {
    let list = NTFS_FAILED.lock().unwrap_or_else(|e| e.into_inner());
    list.iter().any(|(d, at)| d == device && at.elapsed() < NTFS_RETRY)
}

#[cfg(target_os = "macos")]
fn ntfs_failed(device: String) {
    let mut list = NTFS_FAILED.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|(d, _)| *d != device);
    list.push((device, std::time::Instant::now()));
}

/// Says in the Status Center that an NTFS mount failed, and offers the Full Disk Access pane:
/// macOS refuses raw disk access to an app it was not granted it to, and the mount then cannot
/// start at all (its own message is only "failed to mount").
#[cfg(target_os = "macos")]
fn ntfs_mount_failed(cx: &mut App, detail: &str) {
    let mut detail = detail.trim().to_string();
    if detail.chars().count() > 300 {
        detail = detail.chars().take(300).collect::<String>() + "…";
    }
    let hint = crate::t!("Tam Disk Erişimi gerekebilir: Ayarlar > Gizlilik ve Güvenlik bölümünde Chanta'ya izin verin.");
    let what = crate::t!("NTFS birimi yazma için bağlanamadı.");
    let msg = if detail.is_empty() { format!("{what} {hint}") } else { format!("{what} {hint}\n{detail}") };
    let title = crate::t!("NTFS: yazma için bağla").to_string();
    let id = crate::status_center::start_with_id(cx, title.clone(), move |_| Err(anyhow::anyhow!(msg)), None);
    let open: std::rc::Rc<dyn Fn(&mut App)> = std::rc::Rc::new(|_: &mut App| {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn();
    });
    crate::status_center::set_result(cx, id, Some(title), Some((crate::t!("Tam Disk Erişimi ayarlarını aç").to_string(), open)));
}

/// A string as an AppleScript literal (for `do shell script`).
#[cfg(target_os = "macos")]
fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', r"\\").replace('"', "\\\""))
}

pub struct Places {
    pub drives: Vec<Drive>,
    pub cloud: Vec<Pinned>,
    pub pinned: Vec<Pinned>,
    pub recent: Vec<Recent>,
    pub libraries: Vec<rf_win::libraries::Library>,
    /// Network locations ("Add a network location" shortcuts, the mounted shares): (name, target).
    pub network: Vec<(String, std::path::PathBuf)>,
    /// File servers found on the local network (Bonjour; macOS): (name, url like `smb://host`).
    pub network_servers: Vec<(String, String)>,
    /// NTFS volumes being mounted read/write right now, shown while it takes.
    pub mounting: Vec<Mounting>,
    /// Devices under This PC that are not drives (MTP phones, cameras): browsed as shell
    /// folders.
    pub devices: Vec<rf_win::shellfolder::ShellChild>,
    pub loaded: bool,
    /// The recent items and the cloud / WSL entries are in too (they come a little after `loaded`: see `refresh`).
    pub extras_loaded: bool,
    _task: Option<Task<()>>,
}

impl Places {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this =
            Self { drives: Vec::new(), cloud: Vec::new(), pinned: Vec::new(), recent: Vec::new(), libraries: Vec::new(), network: Vec::new(), network_servers: Vec::new(), mounting: Vec::new(), devices: Vec::new(), loaded: false, extras_loaded: false, _task: None };
        this.refresh(cx);
        // the drives the user hides (Settings > Files and folders, a drive's own menu) leave and come back at once
        let mut hidden = rf_win::drives::hidden();
        // and the pins, when they change anywhere (a pinned folder deleted or renamed: `pins_follow`)
        let mut pins = cx.global::<crate::settings::Settings>().pinned.clone();
        // the known folders' titles are translated when this list is built, so a language change
        // builds it again (the alternative is a sidebar in the old language until a restart)
        let mut language = cx.global::<crate::settings::Settings>().language;
        cx.observe_global::<crate::settings::Settings>(move |p, cx| {
            let (now, now_pins, now_language) = {
                let s = cx.global::<crate::settings::Settings>();
                (rf_win::drives::hidden(), s.pinned.clone(), s.language)
            };
            if now != hidden || now_pins != pins || now_language != language {
                hidden = now;
                pins = now_pins;
                language = now_language;
                p.refresh(cx);
            }
        })
        .detach();
        // The file servers of the network (the Network section): looked for a few times, since the first
        // look can come before the system's own permission question about the network or the Desktop is
        // answered, and a network's answer is a moment (see `rf_win::network`).
        #[cfg(target_os = "macos")]
        cx.spawn(async move |this, cx| {
            for _ in 0..6 {
                let servers: Vec<(String, String)> = cx
                    .background_spawn(async { rf_win::network::discover_servers(std::time::Duration::from_secs(3)) })
                    .await
                    .into_iter()
                    .map(|s| (s.name, s.url))
                    .collect();
                if !servers.is_empty() {
                    let _ = this.update(cx, |p, cx| {
                        p.network_servers = servers;
                        cx.notify();
                    });
                    return;
                }
                cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
            }
        })
        .detach();
        // NTFS volumes: macOS mounts them read-only, so they are mounted read/write through `ntfsmac` when
        // they are plugged in (the setting says so). A mount the user cancelled is not asked again for a while.
        #[cfg(target_os = "macos")]
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
                let auto = cx.update(|cx| cx.global::<crate::settings::Settings>().auto_mount_ntfs);
                if !auto || !rf_win::ntfs::available() {
                    continue;
                }
                let volumes = cx.background_spawn(async { rf_win::ntfs::volumes() }).await;
                for v in volumes {
                    // A writable driver (the user's own) is left alone. A read-only mount is
                    // macOS's own (or a read-only third-party driver): remount it read/write,
                    // otherwise a drive attached while the app was not running would never be
                    // mounted for writing.
                    if v.writable || ntfs_cooling(&v.device) {
                        continue;
                    }
                    let name = if v.name.is_empty() { v.device.clone() } else { v.name.clone() };
                    let device = v.device.clone();
                    let mount = v.mount.clone();
                    let alive = this.update(cx, |p, cx| {
                        if !p.mounting.iter().any(|m| m.device == device) {
                            p.mount_ntfs(device, name, mount, cx);
                        }
                    });
                    if alive.is_err() {
                        return;
                    }
                }
            }
        })
        .detach();
        // Notice drives appearing/disappearing (USB, network mappings) without any shell hooks.
        cx.spawn(async move |this, cx| {
            let mut mask = cx.background_spawn(async { rf_win::drives::drive_mask() }).await;
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                let now = cx.background_spawn(async { rf_win::drives::drive_mask() }).await;
                if now != mask {
                    mask = now;
                    if this.update(cx, |p, cx| p.refresh(cx)).is_err() {
                        break;
                    }
                }
            }
        })
        .detach();
        // Phones come and go without a drive letter: ask the shell now and then. Off the UI
        // thread, and the list is only replaced when it changed. Not while no window is in front
        // of the user (minimised, or another app active): enumerating This PC loads shell
        // extensions and can touch the drives; the look happens again when one comes back.
        cx.spawn(async move |this, cx| loop {
            if !rf_win::window::app_in_front() {
                cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
                if this.upgrade().is_none() {
                    break;
                }
                continue;
            }
            let found = cx.background_spawn(async move { rf_win::shellfolder::devices() }).await;
            let alive = this
                .update(cx, |p, cx| {
                    if p.devices != found {
                        p.devices = found;
                        cx.notify();
                    }
                })
                .is_ok();
            if !alive {
                break;
            }
            cx.background_executor().timer(std::time::Duration::from_secs(5)).await;
        })
        .detach();
        this
    }

    /// Mounts the NTFS volume at `path` read/write (a drive's menu): the device is asked from the system first.
    #[cfg(target_os = "macos")]
    pub fn remount_ntfs(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        cx.spawn(async move |this, cx| {
            let device = cx
                .background_spawn({
                    let path = path.clone();
                    async move { rf_win::ntfs::device_of(&path) }
                })
                .await;
            let Some(device) = device else { return };
            let path = path.clone();
            let _ = this.update(cx, |p, cx| p.mount_ntfs(device, name, Some(path), cx));
        })
        .detach();
    }

    /// Runs `ntfsmac mount` with the administrator's approval (only root may open the raw disk) and
    /// refreshes the drives when it is done. The sidebar shows the volume as mounting meanwhile.
    #[cfg(target_os = "macos")]
    pub fn mount_ntfs(&mut self, device: String, name: String, path: Option<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.mounting.iter().any(|m| m.device == device) {
            return;
        }
        let Some(command) = rf_win::ntfs::mount_command(&device) else { return };
        self.mounting.push(Mounting { device: device.clone(), name, path });
        cx.notify();
        let script = format!("do shell script {} with administrator privileges", applescript_string(&command));
        let work = cx.background_spawn(async move { std::process::Command::new("/usr/bin/osascript").arg("-e").arg(&script).output() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let (ok, detail) = match result {
                Ok(out) if out.status.success() => (true, String::new()),
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    (false, format!("osascript exited {}: {}{}", out.status, stdout, stderr))
                }
                Err(e) => (false, format!("osascript failed: {e}")),
            };
            let _ = this.update(cx, |p, cx| {
                p.mounting.retain(|m| m.device != device);
                if ok {
                    p.refresh(cx);
                } else {
                    // cancelled or failed: no new approval prompt for a while
                    log::warn!("ntfs mount {device}: {detail}");
                    ntfs_failed(device);
                    ntfs_mount_failed(cx, &detail);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether the volume at `path` is being mounted read/write now (the approval is up, or the mount runs).
    pub fn mounting_at(&self, path: &std::path::Path) -> bool {
        mounting_at(&self.mounting, path)
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let user_pins = cx.try_global::<crate::settings::Settings>().and_then(|s| s.pinned.clone());
        // Two pieces of work, so that the sidebar does not wait for the slow one. The recent items ask the disk about the place each
        // one names (a stat each), and so do the cloud entries (OneDrive, Dropbox, Google Drive...); a place that has to wake up first
        // (an offline share, a sleeping disk, a WSL folder opened lately) answers after seconds. The WSL distributions are read from
        // the registry and cost nothing. The pinned folders and the drives need none of that.
        // The lists are not complete until the second piece is in, so the jump list waits for it again after a refresh.
        self.extras_loaded = false;
        let work = cx.background_spawn(async move {
            let known = rf_win::known_folders();
            let pinned = match user_pins {
                None => known
                    .into_iter()
                    .map(|(k, path)| Pinned { title: known_title(k, &path), path, icon: known_icon(k) })
                    .collect::<Vec<_>>(),
                Some(paths) => paths
                    .into_iter()
                    .map(|path| match known.iter().find(|(_, p)| *p == path) {
                        Some((k, _)) => Pinned { title: known_title(*k, &path), path, icon: known_icon(*k) },
                        None => Pinned {
                            title: rf_core::history::display_name(&path),
                            path,
                            icon: L::Folder,
                        },
                    })
                    .collect(),
            };
            // (less the drives the user hides and the ones Explorer hides)
            let drives = rf_win::drives::visible_drives();
            let libraries = rf_win::libraries::list();
            let network = rf_win::network::network_shortcuts();
            (pinned, drives, libraries, network)
        });
        let extras = cx.background_spawn(async move {
            let recent = load_recent(14);
            // the localized names the jump list and the Home view show for these folders are read here, on this thread: the
            // drawing only looks in the cache (see rf_win::localized::label_if_known)
            rf_win::localized::warm(recent.iter().filter(|r| r.is_dir).flat_map(|r| crate::nav_touch::label_paths(&r.target)));
            (recent, load_cloud_and_wsl())
        });
        self._task = Some(cx.spawn(async move |this, cx| {
            let (pinned, drives, libraries, network) = work.await;
            // the names of the pinned folders and of the folders above them (the breadcrumb of a click on a pin), read off the UI
            // thread and not in the piece the sidebar waits for
            let pin_paths: Vec<PathBuf> = pinned.iter().flat_map(|p| crate::nav_touch::label_paths(&p.path)).collect();
            let pin_names = cx.background_spawn(async move { rf_win::localized::warm(pin_paths) });
            let _ = this.update(cx, |p, cx| {
                p.pinned = pinned;
                p.drives = drives;
                p.libraries = libraries;
                p.network = network;
                p.loaded = true;
                cx.notify();
            });
            let (recent, cloud) = extras.await;
            let _ = this.update(cx, |p, cx| {
                p.recent = recent;
                p.cloud = cloud;
                p.extras_loaded = true;
                cx.notify();
            });
            if pin_names.await > 0 {
                // a pinned folder has a localized name: the views that show it are drawn again
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        }));
    }
}

pub fn known_icon(k: KnownFolder) -> L {
    match k {
        #[cfg(target_os = "macos")]
        KnownFolder::Applications => L::AppWindow,
        KnownFolder::Desktop => L::Monitor,
        KnownFolder::Downloads => L::Download,
        KnownFolder::Documents => L::FileText,
        KnownFolder::Pictures => L::Image,
        KnownFolder::Music => L::Music,
        KnownFolder::Videos => L::Video,
        KnownFolder::Profile => L::House,
    }
}

/// Whether one of `list` is mounting the volume at `path` (a volume with no mount point yet is matched by name).
pub fn mounting_at(list: &[Mounting], path: &std::path::Path) -> bool {
    list.iter().any(|m| match &m.path {
        Some(p) => p == path,
        None => path.file_name().is_some_and(|n| n == m.name.as_str()),
    })
}

pub fn drive_icon(d: &Drive) -> L {
    match d.kind {
        DriveKind::Removable => L::Usb,
        DriveKind::Network => L::Network,
        DriveKind::Optical => L::Disc3,
        _ => L::HardDrive,
    }
}

/// The user's pins after `from` was deleted (`to` None) or moved or renamed to `to`: a pin on `from` or inside it goes, or follows it.
/// `None` when no pin is touched.
///
/// Pins are stored separately from filesystem entries, so folder operations must update them explicitly.
pub fn pins_after(pins: &[std::path::PathBuf], from: &std::path::Path, to: Option<&std::path::Path>) -> Option<Vec<std::path::PathBuf>> {
    let touched = |p: &std::path::PathBuf| p.starts_with(from);
    if !pins.iter().any(touched) {
        return None;
    }
    Some(
        pins.iter()
            .filter_map(|p| match (p.strip_prefix(from), to) {
                (Ok(_), None) => None,
                (Ok(rest), Some(to)) => Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) }),
                (Err(_), _) => Some(p.clone()),
            })
            .collect(),
    )
}

/// Applies [`pins_after`] to the user's own pin list (the default pins, when the user never changed them, are the known folders and
/// stay as they are).
pub fn pins_follow(cx: &mut App, from: &std::path::Path, to: Option<&std::path::Path>) {
    let Some(list) = cx.global::<crate::settings::Settings>().pinned.clone() else { return };
    if let Some(next) = pins_after(&list, from, to) {
        crate::settings::update(cx, move |s| s.pinned = Some(next));
    }
}

#[cfg(test)]
mod pins_follow_tests {
    use super::pins_after;
    use std::path::{Path, PathBuf};

    #[cfg(target_os = "macos")]
    #[test]
    fn home_pin_shows_the_username_and_a_house() {
        crate::i18n::set(crate::i18n::Lang::En);
        for username in ["alex", "Müzik", "Özer"] {
            let path = PathBuf::from("/Users").join(username);
            assert_eq!(super::known_title(rf_win::KnownFolder::Profile, &path), username);
        }
        assert_eq!(super::known_icon(rf_win::KnownFolder::Profile), gpui_kit::assets::IconName::House);
    }

    #[test]
    fn a_pin_goes_with_its_folder_or_follows_it() {
        let pins = vec![PathBuf::from(r"C:\a\Work"), PathBuf::from(r"C:\a\Work\inner"), PathBuf::from(r"D:\Photos")];
        assert_eq!(pins_after(&pins, Path::new(r"C:\a\Work"), None), Some(vec![PathBuf::from(r"D:\Photos")]), "deleted: it and what was inside go");
        assert_eq!(
            pins_after(&pins, Path::new(r"C:\a\Work"), Some(Path::new(r"C:\a\Job"))),
            Some(vec![PathBuf::from(r"C:\a\Job"), PathBuf::from(r"C:\a\Job\inner"), PathBuf::from(r"D:\Photos")])
        );
        assert_eq!(pins_after(&pins, Path::new(r"C:\a\Wor"), None), None, "a name that only starts the same is another folder");
        assert_eq!(pins_after(&pins, Path::new(r"E:\x"), None), None);
    }
}

//! NTFS volumes and mounting them for writing, through the `ntfsmac` tool (its own Linux
//! microVM exports the drive over NFS; macOS itself mounts NTFS read-only).
//!
//! The tool is a separate product (`https://github.com/khr898/ntfsmac`): this module only
//! finds the volumes and says what to run; the app asks the system for the administrator's
//! approval and runs it.

use std::path::PathBuf;

/// A volume whose filesystem is NTFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtfsVolume {
    /// The disk identifier the tool takes: `disk4s1` (a partition) or `disk4` (a whole disk).
    pub device: String,
    /// The volume's own name, empty when it has none.
    pub name: String,
    /// Where macOS has it mounted now (read-only it is, for NTFS); `None` when nothing is.
    pub mount: Option<PathBuf>,
    /// Whether macOS can read/write it already (a third-party driver): then there is nothing to do.
    pub writable: bool,
}

/// The partition type macOS gives an NTFS volume on MBR disks (`Windows_NTFS`). GPT disks
/// report the generic `Microsoft Basic Data` instead (exFAT/FAT32 too), so the filesystem is
/// confirmed with `diskutil info`.
const NTFS_CONTENT: &str = "Windows_NTFS";
const BASIC_DATA: &str = "Microsoft Basic Data";

/// The NTFS volumes attached now, from `diskutil list -plist` and `diskutil info -plist`.
pub fn volumes() -> Vec<NtfsVolume> {
    let Some(root) = diskutil_plist(&["list", "-plist"]) else { return Vec::new() };
    let mut v = Vec::new();
    for mut c in candidates(&root) {
        // Confirm the filesystem itself: on GPT disks every NTFS partition is only listed as
        // "Microsoft Basic Data". If `info` does not answer, trust what the list said.
        let info = disk_info(&c.device);
        let ntfs = info.as_ref().map_or(c.listed_ntfs, |i| i.ntfs);
        if !ntfs {
            continue;
        }
        if let Some(i) = info {
            if !i.name.is_empty() {
                c.name = i.name;
            }
            c.mount = i.mount;
        }
        v.push(NtfsVolume { device: c.device, name: c.name, mount: c.mount, writable: false });
    }
    // a mount that is writeable is one macOS can already write (a driver of the user's own).
    // Once mounted for writing, anylinuxfs serves the volume over NFS at a sanitized path
    // (/Volumes/Local_Disk for "Local Disk") while `diskutil` still reports the NTFS partition
    // itself as unmounted: without looking for that mount the app would ask to mount it again
    // every few seconds.
    for vol in &mut v {
        let direct = vol.mount.clone().filter(|m| writable_mount(m));
        if let Some(m) = direct.or_else(|| nfs_mount_of(&vol.device)) {
            vol.mount = Some(m);
            vol.writable = true;
        }
    }
    v
}

/// The writable NFS mount serving `device` (anylinuxfs mounts an NTFS volume that way), if any.
fn nfs_mount_of(device: &str) -> Option<PathBuf> {
    use std::ffi::CStr;
    for st in crate::drives::mount_snapshot() {
        let text = |s: &[libc::c_char]| unsafe { CStr::from_ptr(s.as_ptr()) }.to_string_lossy().into_owned();
        if text(&st.f_fstypename) != "nfs" {
            continue;
        }
        // `disk4s2.local:/mnt/Local_Disk`: the partition is the first word of the source
        let from = text(&st.f_mntfromname);
        let host = from.split(':').next().unwrap_or_default();
        if host.strip_suffix(".local").unwrap_or(host) != device {
            continue;
        }
        let root = PathBuf::from(text(&st.f_mntonname));
        if writable_mount(&root) {
            return Some(root);
        }
    }
    None
}

/// Whether `path` is a mount macOS can write to (not flagged read-only).
fn writable_mount(path: &std::path::Path) -> bool {
    if std::fs::metadata(path).is_err() {
        return false;
    }
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    let read = unsafe { libc::statfs(c.as_ptr(), &mut st) };
    read == 0 && (st.f_flags & libc::MNT_RDONLY as u32) == 0
}

/// A `diskutil` plist answer, or `None` when the command fails or prints something else.
fn diskutil_plist(args: &[&str]) -> Option<plist::Dictionary> {
    let out = std::process::Command::new("/usr/sbin/diskutil").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    match plist::from_bytes::<plist::Value>(&out.stdout).ok()? {
        plist::Value::Dictionary(d) => Some(d),
        _ => None,
    }
}

/// A volume that may be NTFS, from `diskutil list -plist`.
struct Candidate {
    device: String,
    name: String,
    mount: Option<PathBuf>,
    listed_ntfs: bool,
}

/// What `diskutil info -plist` says about a volume.
struct VolumeInfo {
    ntfs: bool,
    name: String,
    mount: Option<PathBuf>,
}

/// Reads the filesystem of `device`; `FilesystemType`/`FilesystemName` are `ntfs` for NTFS
/// regardless of the generic `Microsoft Basic Data` partition type.
fn disk_info(device: &str) -> Option<VolumeInfo> {
    let d = diskutil_plist(&["info", "-plist", device])?;
    Some(volume_info(&d))
}

/// Classifies one `diskutil info -plist` answer.
fn volume_info(d: &plist::Dictionary) -> VolumeInfo {
    let s = |k: &str| d.get(k).and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let ntfs = ["FilesystemType", "FilesystemName"].iter().any(|k| s(k).eq_ignore_ascii_case("ntfs")) || s("Content") == NTFS_CONTENT;
    let name = s("VolumeName");
    let mount = s("MountPoint");
    VolumeInfo { ntfs, name, mount: (!mount.is_empty()).then(|| PathBuf::from(mount)) }
}

/// Every partition (or whole disk) that could hold an NTFS filesystem, from `diskutil list -plist`.
fn candidates(root: &plist::Dictionary) -> Vec<Candidate> {
    let Some(plist::Value::Array(disks)) = root.get("AllDisksAndPartitions") else { return Vec::new() };
    let mut out = Vec::new();
    for disk in disks {
        let Some(dict) = disk.as_dictionary() else { continue };
        push_candidate(dict, &mut out);
        if let Some(plist::Value::Array(parts)) = dict.get("Partitions") {
            for part in parts {
                if let Some(d) = part.as_dictionary() {
                    push_candidate(d, &mut out);
                }
            }
        }
    }
    out
}

fn push_candidate(d: &plist::Dictionary, out: &mut Vec<Candidate>) {
    let Some(content) = d.get("Content").and_then(|v| v.as_string()) else { return };
    let listed_ntfs = content == NTFS_CONTENT;
    if !listed_ntfs && content != BASIC_DATA {
        return;
    }
    let Some(device) = d.get("DeviceIdentifier").and_then(|v| v.as_string()) else { return };
    // a synthesized APFS container has no device; a real one always starts with "disk"
    if !valid_device(device) {
        return;
    }
    let name = d.get("VolumeName").and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let mount = d.get("MountPoint").and_then(|v| v.as_string()).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
    out.push(Candidate { device: device.to_string(), name, mount, listed_ntfs });
}

/// The disk identifier of the volume `path` is on (`disk4s2`), from `diskutil info -plist`.
pub fn device_of(path: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("/usr/sbin/diskutil").args(["info", "-plist"]).arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let plist::Value::Dictionary(d) = plist::from_bytes::<plist::Value>(&out.stdout).ok()? else { return None };
    let device = d.get("DeviceIdentifier").and_then(|v| v.as_string())?;
    valid_device(device).then(|| device.to_string())
}

/// `disk4`, `disk4s1`, `disk4s1s2`: the form the tool accepts (and nothing else reaches a shell).
pub fn valid_device(device: &str) -> bool {
    let Some(rest) = device.strip_prefix("disk") else { return false };
    !rest.is_empty()
        && rest.split('s').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        && rest.starts_with(|c: char| c.is_ascii_digit())
}

/// The `ntfsmac` tool, when it is installed (Homebrew puts it in one of these).
pub fn tool() -> Option<PathBuf> {
    ["/opt/homebrew/bin/ntfsmac", "/usr/local/bin/ntfsmac"].into_iter().map(PathBuf::from).find(|p| p.is_file())
}

/// The runtime embedded in this app (`Contents/Resources/ntfs`, put there by the build from
/// `vendor/ntfsmac`): its mount command. The dispatcher of an install hardcodes its own prefix,
/// so the embedded copy is entered at the command itself; the scripts find their tree by their
/// own place (`<prefix>/libexec/ntfsmac/lib`).
fn embedded_mount() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    let script = contents.join("Resources/ntfs/libexec/ntfsmac/commands/mount.sh");
    script.is_file().then_some(script)
}

/// Whether NTFS can be mounted for writing: the runtime embedded in the app, or an installed
/// `ntfsmac`.
pub fn available() -> bool {
    embedded_mount().is_some() || tool().is_some()
}

/// The shell line that mounts `device` read/write (run as the administrator: the mount needs
/// root for the raw disk, and the tool does the rest itself).
///
/// The app runs this through `osascript … with administrator privileges`, which gives root a
/// minimal environment without `sudo`'s `SUDO_USER`/`SUDO_UID`/`SUDO_GID`. `ntfsmac` needs
/// them to accept an app-bundle tree owned by the logged-in user, keep its guest cache in that
/// user's home, and have `anylinuxfs` drop back to that user. Pass them explicitly.
pub fn mount_command(device: &str) -> Option<String> {
    if !valid_device(device) {
        return None;
    }
    let env = sudo_env_prefix();
    if let Some(script) = embedded_mount() {
        return Some(format!("{env}{} {device}", shell_quote(&script.to_string_lossy())));
    }
    Some(format!("{env}{} mount {device}", shell_quote(&tool()?.to_string_lossy())))
}

/// `SUDO_UID=… SUDO_GID=… SUDO_USER='…' ` for the user running the app.
fn sudo_env_prefix() -> String {
    let uid = unsafe { libc::getuid() };
    let gid = unsafe { libc::getgid() };
    let name = unsafe {
        let pw = libc::getpwuid(uid);
        if pw.is_null() {
            String::new()
        } else {
            std::ffi::CStr::from_ptr((*pw).pw_name)
                .to_string_lossy()
                .into_owned()
        }
    };
    format!("SUDO_UID={uid} SUDO_GID={gid} SUDO_USER={} ", shell_quote(&name))
}

/// A path as one shell word (single quotes, an inner quote closed and reopened).
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>AllDisksAndPartitions</key><array>
  <dict>
    <key>Content</key><string>GUID_partition_scheme</string>
    <key>DeviceIdentifier</key><string>disk4</string>
    <key>Partitions</key><array>
      <dict><key>Content</key><string>EFI</string><key>DeviceIdentifier</key><string>disk4s1</string></dict>
      <dict><key>Content</key><string>Windows_NTFS</string><key>DeviceIdentifier</key><string>disk4s2</string>
        <key>VolumeName</key><string>WIN11</string><key>MountPoint</key><string>/Volumes/WIN11</string></dict>
      <dict><key>Content</key><string>Windows_NTFS</string><key>DeviceIdentifier</key><string>disk4s3</string><key>VolumeName</key><string>Data</string></dict>
      <dict><key>Content</key><string>Microsoft Basic Data</string><key>DeviceIdentifier</key><string>disk4s4</string>
        <key>VolumeName</key><string>Local Disk</string><key>MountPoint</key><string>/Volumes/Local Disk</string></dict>
      <dict><key>Content</key><string>Microsoft Reserved</string><key>DeviceIdentifier</key><string>disk4s5</string></dict>
    </array>
  </dict>
  <dict>
    <key>Content</key><string>Windows_NTFS</string>
    <key>DeviceIdentifier</key><string>disk7</string>
    <key>VolumeName</key><string>BitLocker</string>
  </dict>
  <dict>
    <key>Content</key><string>Apple_APFS</string><key>DeviceIdentifier</key><string>disk3</string>
  </dict>
</array>
</dict>
</plist>"#;

    const INFO_NTFS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
    <key>Content</key><string>Microsoft Basic Data</string>
    <key>DeviceIdentifier</key><string>disk4s2</string>
    <key>FilesystemName</key><string>NTFS</string>
    <key>FilesystemType</key><string>ntfs</string>
    <key>VolumeName</key><string>Local Disk</string>
    <key>MountPoint</key><string>/Volumes/Local Disk</string>
</dict></plist>"#;

    const INFO_EXFAT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
    <key>Content</key><string>Microsoft Basic Data</string>
    <key>DeviceIdentifier</key><string>disk4s3</string>
    <key>FilesystemName</key><string>ExFAT</string>
    <key>FilesystemType</key><string>exfat</string>
    <key>MountPoint</key><string></string>
</dict></plist>"#;

    #[test]
    fn every_ntfs_partition_and_whole_disk_is_found() {
        let plist::Value::Dictionary(root) = plist::from_bytes::<plist::Value>(SAMPLE.as_bytes()).unwrap() else { panic!() };
        let c = candidates(&root);
        assert_eq!(c.iter().map(|c| c.device.as_str()).collect::<Vec<_>>(), ["disk4s2", "disk4s3", "disk4s4", "disk7"]);
        assert_eq!(c[0].name, "WIN11");
        assert_eq!(c[0].mount.as_deref(), Some(std::path::Path::new("/Volumes/WIN11")));
        assert_eq!(c[1].mount, None, "an unmounted NTFS volume is the one to mount");
        assert!(c[2].listed_ntfs == false && c[2].name == "Local Disk");
    }

    #[test]
    fn a_gpt_basic_data_partition_is_ntfs_only_when_diskutil_info_says_so() {
        let plist::Value::Dictionary(d) = plist::from_bytes::<plist::Value>(INFO_NTFS.as_bytes()).unwrap() else { panic!() };
        let i = volume_info(&d);
        assert!(i.ntfs);
        assert_eq!(i.name, "Local Disk");
        assert_eq!(i.mount.as_deref(), Some(std::path::Path::new("/Volumes/Local Disk")));

        let plist::Value::Dictionary(d) = plist::from_bytes::<plist::Value>(INFO_EXFAT.as_bytes()).unwrap() else { panic!() };
        let i = volume_info(&d);
        assert!(!i.ntfs);
        assert_eq!(i.mount, None);
    }

    #[test]
    fn a_device_name_is_the_only_form_that_reaches_the_shell() {
        for ok in ["disk4", "disk4s1", "disk12s3s1"] {
            assert!(valid_device(ok), "{ok}");
        }
        for bad in ["", "disk", "disk4s", "s1", "disk4x", "disk4; rm -rf /", "disk 4", "/dev/disk4"] {
            assert!(!valid_device(bad), "{bad}");
        }
        // the command quotes the path and carries the device as it was validated
        if tool().is_some() {
            let cmd = mount_command("disk4s1").unwrap();
            assert!(cmd.ends_with(" mount disk4s1"), "{cmd}");
            assert_eq!(mount_command("disk4; rm -rf /"), None);
        }
        assert_eq!(shell_quote("/a b/it's"), r"'/a b/it'\''s'");
    }

    #[test]
    fn only_a_writable_mount_counts_as_mounted_for_writing() {
        assert!(writable_mount(&std::env::temp_dir()));
        assert!(!writable_mount(std::path::Path::new("/no/such/place")));
        assert_eq!(nfs_mount_of("disk404"), None, "no NFS mount serves a disk that is not there");
    }

    #[test]
    fn the_device_of_a_mounted_volume_is_a_plain_disk_name() {
        // the startup volume is always there: its identifier is one the tool would accept
        if let Some(device) = device_of(std::path::Path::new("/")) {
            assert!(valid_device(&device), "{device}");
        }
        assert_eq!(device_of(std::path::Path::new("/no/such/folder")), None);
    }
}

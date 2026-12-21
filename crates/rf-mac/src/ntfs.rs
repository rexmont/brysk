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

/// The partition type macOS gives an NTFS volume.
const NTFS_CONTENT: &str = "Windows_NTFS";

/// The NTFS volumes attached now, from `diskutil list -plist`.
pub fn volumes() -> Vec<NtfsVolume> {
    let Ok(out) = std::process::Command::new("/usr/sbin/diskutil").args(["list", "-plist"]).output() else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    let mut v = parse(&out.stdout);
    // a mount that is writeable is one macOS can already write (a driver of the user's own)
    for vol in &mut v {
        if let Some(m) = &vol.mount {
            vol.writable = std::fs::metadata(m).map(|_| {
                // the mount's read-only flag
                use std::os::unix::ffi::OsStrExt;
                let Ok(c) = std::ffi::CString::new(m.as_os_str().as_bytes()) else { return false };
                let mut st: libc::statfs = unsafe { std::mem::zeroed() };
                let read = unsafe { libc::statfs(c.as_ptr(), &mut st) } == 0;
                read && (st.f_flags & libc::MNT_RDONLY as u32) == 0
            }).unwrap_or(false);
        }
    }
    v
}

/// Reads diskutil's plist: every partition (or whole disk) whose content type is NTFS.
fn parse(bytes: &[u8]) -> Vec<NtfsVolume> {
    let Ok(plist::Value::Dictionary(root)) = plist::from_bytes::<plist::Value>(bytes) else { return Vec::new() };
    let Some(plist::Value::Array(disks)) = root.get("AllDisksAndPartitions") else { return Vec::new() };
    let mut out = Vec::new();
    for disk in disks {
        let Some(dict) = disk.as_dictionary() else { continue };
        push_if_ntfs(dict, &mut out);
        if let Some(plist::Value::Array(parts)) = dict.get("Partitions") {
            for part in parts {
                if let Some(d) = part.as_dictionary() {
                    push_if_ntfs(d, &mut out);
                }
            }
        }
    }
    out
}

fn push_if_ntfs(d: &plist::Dictionary, out: &mut Vec<NtfsVolume>) {
    if d.get("Content").and_then(|v| v.as_string()) != Some(NTFS_CONTENT) {
        return;
    }
    let Some(device) = d.get("DeviceIdentifier").and_then(|v| v.as_string()) else { return };
    // a synthesized APFS container has no device; a real one always starts with "disk"
    if !valid_device(device) {
        return;
    }
    let name = d.get("VolumeName").and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let mount = d.get("MountPoint").and_then(|v| v.as_string()).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
    out.push(NtfsVolume { device: device.to_string(), name, mount, writable: false });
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
pub fn mount_command(device: &str) -> Option<String> {
    if !valid_device(device) {
        return None;
    }
    if let Some(script) = embedded_mount() {
        return Some(format!("{} {device}", shell_quote(&script.to_string_lossy())));
    }
    Some(format!("{} mount {device}", shell_quote(&tool()?.to_string_lossy())))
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
</dict></plist>"#;

    #[test]
    fn every_ntfs_partition_and_whole_disk_is_found() {
        let v = parse(SAMPLE.as_bytes());
        assert_eq!(v.iter().map(|v| v.device.as_str()).collect::<Vec<_>>(), ["disk4s2", "disk4s3", "disk7"]);
        assert_eq!(v[0].name, "WIN11");
        assert_eq!(v[0].mount.as_deref(), Some(std::path::Path::new("/Volumes/WIN11")));
        assert_eq!(v[1].mount, None, "an unmounted NTFS volume is the one to mount");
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
    fn the_device_of_a_mounted_volume_is_a_plain_disk_name() {
        // the startup volume is always there: its identifier is one the tool would accept
        if let Some(device) = device_of(std::path::Path::new("/")) {
            assert!(valid_device(&device), "{device}");
        }
        assert_eq!(device_of(std::path::Path::new("/no/such/folder")), None);
    }
}

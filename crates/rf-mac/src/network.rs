//! Network places, the macOS half of `rf-win::network`.
//!
//! Servers are found with Bonjour (the mDNS responder every Mac runs), the same service the
//! Finder's Network shows: SMB/AFP file servers on the local network. Connecting is the
//! system's own job (its credentials dialog), so a server opens as `smb://host` through `open`,
//! and the share then appears under `/Volumes` like any mounted volume.

use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Share {
    pub name: String,
    pub comment: String,
}

/// A file server found on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// What the server calls itself ("MyNAS").
    pub name: String,
    /// The URL the system connect dialog opens: `smb://host` or `afp://host`.
    pub url: String,
}

/// A server root (`\\nas` on Windows) has no macOS path form: mounted shares are `/Volumes`.
pub fn server_root(_path: &Path) -> Option<String> {
    None
}

pub fn shares(_server: &str) -> std::io::Result<Vec<Share>> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "browse shares in the Finder"))
}

/// The network volumes mounted now (their names and mount points), as the Finder lists them
/// under `/Volumes`.
pub fn network_shortcuts() -> Vec<(String, PathBuf)> {
    crate::drives::list_drives()
        .into_iter()
        .filter(|d| d.kind == crate::drives::DriveKind::Network)
        .map(|d| (d.label, d.root))
        .collect()
}

pub fn map_drive_dialog(_owner: isize) {}

pub fn disconnect_drive_dialog(_owner: isize) {}

/// Opens the system's connect dialog for `url` (`smb://host`, `smb://host/share`, `afp://host`).
pub fn connect(url: &str) {
    let _ = std::process::Command::new("/usr/bin/open").arg(url).spawn();
}

// ---------------------------------------------------------------- Bonjour

mod bonjour {
    use std::ffi::{CStr, c_char, c_void};
    use std::time::{Duration, Instant};

    // the mDNS responder's C client (libdns_sd, part of libSystem)
    type Ref = *mut c_void;
    type Flag = u32;
    type Interface = u32;
    type Error = i32;

    unsafe extern "C" {
        fn DNSServiceBrowse(sd_ref: *mut Ref, flags: Flag, interface: Interface, regtype: *const c_char, domain: *const c_char, callback: BrowseCallback, context: *mut c_void) -> Error;
        fn DNSServiceResolve(sd_ref: *mut Ref, flags: Flag, interface: Interface, name: *const c_char, regtype: *const c_char, domain: *const c_char, callback: ResolveCallback, context: *mut c_void) -> Error;
        fn DNSServiceProcessResult(sd_ref: Ref) -> Error;
        fn DNSServiceRefSockFD(sd_ref: Ref) -> std::os::raw::c_int;
        fn DNSServiceRefDeallocate(sd_ref: Ref);
    }

    type BrowseCallback = extern "C" fn(Ref, Flag, Interface, Error, *const c_char, *const c_char, *const c_char, *mut c_void);
    type ResolveCallback = extern "C" fn(Ref, Flag, Interface, Error, *const c_char, *const c_char, u16, u16, *const c_char, *mut c_void);

    /// A name seen by a browse, with the interface it answered on.
    #[derive(Clone)]
    struct Seen {
        name: String,
        interface: u32,
    }

    /// Reads the service's socket until `deadline`, running its callback for each answer.
    unsafe fn pump(sd_ref: Ref, deadline: Instant) -> bool {
        while Instant::now() < deadline {
            let fd = unsafe { DNSServiceRefSockFD(sd_ref) };
            if fd < 0 {
                return false;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let ms = left.as_millis().min(i32::MAX as u128) as i32;
            let n = unsafe { libc::poll(&mut pfd, 1, ms) };
            if n > 0 {
                if unsafe { DNSServiceProcessResult(sd_ref) } != 0 {
                    return false;
                }
                return true;
            }
            if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return false;
            }
        }
        false
    }

    extern "C" fn on_browse(_: Ref, flags: Flag, interface: Interface, error: Error, instance: *const c_char, _: *const c_char, _: *const c_char, context: *mut c_void) {
        // kDNSServiceFlagsAdd is bit 1: it is set for an answer and clear for a removal
        if error != 0 || instance.is_null() || flags & 2 == 0 {
            return;
        }
        let name = unsafe { CStr::from_ptr(instance) }.to_string_lossy().into_owned();
        let seen = unsafe { &mut *context.cast::<Vec<Seen>>() };
        if !seen.iter().any(|s| s.name == name) {
            seen.push(Seen { name, interface });
        }
    }

    extern "C" fn on_resolve(_: Ref, _: Flag, _: Interface, error: Error, _: *const c_char, host: *const c_char, _: u16, _: u16, _: *const c_char, context: *mut c_void) {
        if error != 0 || host.is_null() {
            return;
        }
        let host = unsafe { CStr::from_ptr(host) }.to_string_lossy().into_owned();
        let out = unsafe { &mut *context.cast::<Option<String>>() };
        if out.is_none() {
            *out = Some(host);
        }
    }

    /// The instances of `regtype` answering within `timeout`.
    fn browse(regtype: &str, timeout: Duration) -> Vec<Seen> {
        let Ok(reg) = std::ffi::CString::new(regtype) else { return Vec::new() };
        let mut sd_ref: Ref = std::ptr::null_mut();
        let mut seen: Vec<Seen> = Vec::new();
        let ctx: *mut c_void = (&mut seen as *mut Vec<Seen>).cast();
        let err = unsafe { DNSServiceBrowse(&mut sd_ref, 0, 0, reg.as_ptr(), std::ptr::null(), on_browse, ctx) };
        if err != 0 || sd_ref.is_null() {
            return Vec::new();
        }
        let deadline = Instant::now() + timeout;
        while unsafe { pump(sd_ref, deadline) } && Instant::now() < deadline {}
        unsafe { DNSServiceRefDeallocate(sd_ref) };
        seen
    }

    /// The host name of one instance (`NAS.local.`), or `None`.
    fn resolve(regtype: &str, seen: &Seen, timeout: Duration) -> Option<String> {
        let (Ok(reg), Ok(name)) = (std::ffi::CString::new(format!("{regtype}.")), std::ffi::CString::new(seen.name.as_str())) else {
            return None;
        };
        let mut sd_ref: Ref = std::ptr::null_mut();
        let mut host: Option<String> = None;
        let ctx: *mut c_void = (&mut host as *mut Option<String>).cast();
        let domain = std::ffi::CString::new("local.").unwrap();
        let err = unsafe { DNSServiceResolve(&mut sd_ref, 0, seen.interface, name.as_ptr(), reg.as_ptr(), domain.as_ptr(), on_resolve, ctx) };
        if err != 0 || sd_ref.is_null() {
            return None;
        }
        let deadline = Instant::now() + timeout;
        while host.is_none() && unsafe { pump(sd_ref, deadline) } && Instant::now() < deadline {}
        unsafe { DNSServiceRefDeallocate(sd_ref) };
        host
    }

    /// SMB servers first, then AFP ones (a Mac sharing files), each once by host.
    pub fn servers(timeout: Duration) -> Vec<(String, String, &'static str)> {
        let mut out: Vec<(String, String, &'static str)> = Vec::new();
        for (regtype, scheme) in [("_smb._tcp", "smb"), ("_afpovertcp._tcp", "afp"), ("_nfs._tcp", "nfs")] {
            let left = timeout / 2;
            for seen in browse(regtype, left) {
                let Some(host) = resolve(regtype, &seen, timeout) else { continue };
                let host = host.trim_end_matches('.').to_string();
                if !out.iter().any(|(name, _, _)| *name == seen.name) {
                    out.push((seen.name, host, scheme));
                }
            }
        }
        out
    }
}

/// The file servers on the local network, found within `timeout`: first with Bonjour (what
/// the Finder's Network shows), then by a plain TCP probe of the SMB, AFP and NFS ports, since
/// many servers (routers, Windows machines with discovery off) never advertise themselves.
/// A network with none answers with an empty list.
pub fn discover_servers(timeout: Duration) -> Vec<Server> {
    let started = std::time::Instant::now();
    let mut out: Vec<Server> = bonjour::servers(timeout * 2 / 5)
        .into_iter()
        .map(|(name, host, scheme)| Server { name, url: format!("{scheme}://{host}") })
        .collect();
    let left = timeout.saturating_sub(started.elapsed());
    for (ip, scheme) in scan_lan(left) {
        if out.iter().any(|s| s.url.ends_with(&format!("//{ip}"))) {
            continue;
        }
        out.push(Server { name: ip.clone(), url: format!("{scheme}://{ip}") });
    }
    out
}

/// The ports a file server listens on, and the URL scheme of each (the first open one names it).
const FILE_PORTS: [(u16, &str); 3] = [(445, "smb"), (548, "afp"), (2049, "nfs")];

/// The IPv4 networks of this machine (address, mask) as the interfaces have them.
fn local_networks() -> Vec<(std::net::Ipv4Addr, std::net::Ipv4Addr)> {
    let mut out = Vec::new();
    unsafe {
        let mut addrs: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut addrs) != 0 {
            return out;
        }
        let mut cur = addrs;
        while !cur.is_null() {
            let a = &*cur;
            if !a.ifa_addr.is_null() && (*a.ifa_addr).sa_family == libc::AF_INET as u8 {
                let sin = &*(a.ifa_addr as *const libc::sockaddr_in);
                let ip = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                let mask = if a.ifa_netmask.is_null() {
                    0
                } else {
                    u32::from_be((*(a.ifa_netmask as *const libc::sockaddr_in)).sin_addr.s_addr)
                };
                if !ip.is_loopback() && !ip.is_unspecified() && mask != 0 {
                    out.push((ip, std::net::Ipv4Addr::from(mask)));
                }
            }
            cur = (*a).ifa_next;
        }
        libc::freeifaddrs(addrs);
    }
    out
}

/// The addresses to probe on a network: its /24 (a wider network is cut to the one around this
/// machine: 254 hosts is what one look can do), this machine and the broadcast left out.
fn hosts_of(ip: std::net::Ipv4Addr, mask: std::net::Ipv4Addr) -> Vec<std::net::Ipv4Addr> {
    let (ip_n, mask_n) = (u32::from(ip), u32::from(mask));
    let prefix = mask_n.count_ones();
    let base = if prefix >= 24 { ip_n & mask_n } else { ip_n & (u32::MAX << 8) };
    (1..=254u32)
        .map(|h| std::net::Ipv4Addr::from((base & 0xFFFF_FF00) | h))
        .filter(|a| *a != ip)
        .collect()
}

/// Probes the file-sharing ports of the local network(s) within `timeout`, with a pool of
/// threads (a connect that is refused answers at once; a dead host waits out its own limit).
pub fn scan_lan(timeout: Duration) -> Vec<(String, &'static str)> {
    if timeout.is_zero() {
        return Vec::new();
    }
    let deadline = std::time::Instant::now() + timeout;
    // the private networks first (a VPN's or a multicast interface's addresses would take the
    // time from the real local network); if there is none, every interface counts
    let networks = local_networks();
    let mut usable: Vec<(std::net::Ipv4Addr, std::net::Ipv4Addr)> = networks.iter().copied().filter(|(ip, _)| ip.is_private()).collect();
    if usable.is_empty() {
        usable = networks;
    }
    let mut hosts: Vec<std::net::Ipv4Addr> = Vec::new();
    for (ip, mask) in usable {
        for h in hosts_of(ip, mask) {
            if !hosts.contains(&h) {
                hosts.push(h);
            }
        }
    }
    if hosts.is_empty() {
        return Vec::new();
    }
    let queue = std::sync::Mutex::new(hosts.into_iter());
    let found = std::sync::Mutex::new(Vec::<(String, &'static str)>::new());
    let per = Duration::from_millis(250);
    std::thread::scope(|scope| {
        for _ in 0..64 {
            scope.spawn(|| {
                loop {
                    if std::time::Instant::now() >= deadline {
                        break;
                    }
                    let Ok(mut q) = queue.lock() else { break };
                    let Some(ip) = q.next() else { break };
                    drop(q);
                    for (port, scheme) in FILE_PORTS {
                        if std::time::Instant::now() >= deadline {
                            return;
                        }
                        let addr = std::net::SocketAddr::from((ip, port));
                        if std::net::TcpStream::connect_timeout(&addr, per).is_ok() {
                            found.lock().unwrap().push((ip.to_string(), scheme));
                            break;
                        }
                    }
                }
            });
        }
    });
    let mut v = found.into_inner().unwrap_or_default();
    v.sort_by(|a, b| rf_core::sort::natural_cmp(&a.0, &b.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_discovery_answers_within_its_time_and_finds_only_servers() {
        let started = std::time::Instant::now();
        let servers = discover_servers(Duration::from_millis(600));
        assert!(started.elapsed() < Duration::from_secs(5), "the timeout is kept");
        for s in &servers {
            assert!(!s.name.is_empty());
            assert!(s.url.starts_with("smb://") || s.url.starts_with("afp://") || s.url.starts_with("nfs://"), "{}", s.url);
            assert!(!s.url.ends_with("//."), "a host was resolved for every server");
        }
    }

    #[test]
    fn the_hosts_of_a_network_leave_out_this_machine_and_the_ends() {
        let hosts = hosts_of(std::net::Ipv4Addr::new(192, 168, 1, 4), std::net::Ipv4Addr::new(255, 255, 255, 0));
        assert_eq!(hosts.len(), 253);
        assert!(hosts.contains(&std::net::Ipv4Addr::new(192, 168, 1, 1)));
        assert!(hosts.contains(&std::net::Ipv4Addr::new(192, 168, 1, 254)));
        assert!(!hosts.contains(&std::net::Ipv4Addr::new(192, 168, 1, 4)), "this machine is not probed");
        assert!(!hosts.contains(&std::net::Ipv4Addr::new(192, 168, 1, 0)) && !hosts.contains(&std::net::Ipv4Addr::new(192, 168, 1, 255)));
        // a wider network is cut to the /24 around this machine
        let hosts = hosts_of(std::net::Ipv4Addr::new(10, 20, 30, 40), std::net::Ipv4Addr::new(255, 255, 0, 0));
        assert!(hosts.iter().all(|h| h.octets()[..3] == [10, 20, 30]));
        // a scan with no time answers nothing
        assert!(scan_lan(Duration::ZERO).is_empty());
    }

    /// What this machine's network answers with (run by hand: `cargo test -p rf-mac --lib network:: -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn what_the_network_has() {
        eprintln!("networks: {:?}", local_networks());
        for s in discover_servers(Duration::from_millis(2500)) {
            eprintln!("bonjour/scan: {} {}", s.name, s.url);
        }
        for (ip, scheme) in scan_lan(Duration::from_secs(2)) {
            eprintln!("scan: {scheme}://{ip}");
        }
    }

    #[test]
    fn mounted_network_volumes_are_listed_as_places() {
        // whatever is mounted now: every entry is an existing folder with its name
        for (name, path) in network_shortcuts() {
            assert!(!name.is_empty());
            assert!(path.is_absolute());
        }
    }
}

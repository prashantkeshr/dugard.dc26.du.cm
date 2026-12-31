//! Points Windows' address lookups at our filter, and always puts them back.
use crate::dns::{Refuse, Server};
use crate::store::Result;
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::net::{IpAddr, SocketAddr};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, CREATE_NO_WINDOW, DETACHED_PROCESS, INFINITE};

const TASK: &str = "Dhurta Guard restore DNS";
const SYNCHRONIZE: u32 = 0x0010_0000;

/// One network adapter's own choice of servers; empty means automatic.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Saved { pub guid: String, pub static4: Vec<String>, pub static6: Vec<String> }

/// Only well-formed ids and addresses may appear in a script that runs as administrator.
fn each(saved: &[Saved], body: impl Fn(&Saved) -> String) -> String {
    let mut script = String::new();
    for adapter in saved {
        if adapter.guid.is_empty() || !adapter.guid.chars().all(|c| c.is_ascii_hexdigit() || "{}-".contains(c)) { continue; }
        script += &format!("$a = Get-NetAdapter -IncludeHidden | Where-Object InterfaceGuid -eq '{}'; if ($a) {{ {} }}; ", adapter.guid, body(adapter));
    }
    script + "Clear-DnsClientCache"
}

fn quoted(addresses: &[&String]) -> String {
    addresses.iter().filter_map(|a| a.parse::<IpAddr>().ok()).map(|a| format!("'{a}'")).collect::<Vec<_>>().join(",")
}

pub fn set_script(saved: &[Saved]) -> String {
    each(saved, |_| "Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses '127.0.0.1','::1'".into())
}

pub fn restore_script(saved: &[Saved]) -> String {
    each(saved, |adapter| {
        let own = quoted(&adapter.static4.iter().chain(&adapter.static6).collect::<Vec<_>>());
        let reset = "Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ResetServerAddresses".to_string();
        if own.is_empty() { reset } else { format!("{reset}; Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses {own}") }
    })
}

fn system_folder() -> PathBuf {
    let mut buffer = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buffer[..length]))
}

fn powershell() -> PathBuf { system_folder().join(r"WindowsPowerShell\v1.0\powershell.exe") }

fn run(script: &str) -> Result<()> {
    // the environment comes from the user, so name the program and its modules in full
    let out = Command::new(powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("$ErrorActionPreference='Stop'; {script}")])
        .env("PSModulePath", system_folder().join(r"WindowsPowerShell\v1.0\Modules"))
        .creation_flags(CREATE_NO_WINDOW)
        .output().map_err(|e| format!("Cannot run PowerShell: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("Windows refused to change the DNS servers: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

/// PowerShell's -EncodedCommand form: base64 of UTF-16.
fn encoded(script: &str) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// A start-up task that restores DNS if the PC loses power while filtering.
/// It holds the whole script, so no file a user could change is run as SYSTEM.
fn arm_startup(saved: &[Saved]) -> Result<()> {
    let script = format!("{}; Unregister-ScheduledTask -TaskName '{TASK}' -Confirm:$false", restore_script(saved));
    run(&format!(
        "Register-ScheduledTask -Force -TaskName '{TASK}' -User 'SYSTEM' -RunLevel Highest -Trigger (New-ScheduledTaskTrigger -AtStartup) -Action (New-ScheduledTaskAction -Execute '{}' -Argument '-NoProfile -EncodedCommand {}') | Out-Null",
        powershell().display(), encoded(&script),
    ))
}

fn backup(folder: &Path) -> PathBuf { folder.join("dns-backup.json") }

fn read_backup(folder: &Path) -> Vec<Saved> {
    std::fs::read(backup(folder)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_backup(folder: &Path, saved: &[Saved]) -> Result<()> {
    std::fs::write(backup(folder), serde_json::to_vec(saved).map_err(|e| e.to_string())?).map_err(|e| format!("Cannot save the old DNS servers: {e}"))
}

/// Puts back whatever a previous or current run changed. Safe to call when nothing was.
pub fn restore(folder: &Path) -> Result<()> {
    let saved = read_backup(folder);
    if saved.is_empty() { return Ok(()); }
    run(&restore_script(&saved))?;
    // an unplugged adapter keeps its entry until it is seen again
    let present: Vec<String> = adapters().into_iter().map(|a| a.guid).collect();
    let missing: Vec<Saved> = saved.into_iter().filter(|s| !present.contains(&s.guid)).collect();
    if missing.is_empty() {
        let _ = std::fs::remove_file(backup(folder));
        let _ = run(&format!("Unregister-ScheduledTask -TaskName '{TASK}' -Confirm:$false"));
    } else {
        write_backup(folder, &missing)?;
    }
    Ok(())
}

/// For the helper process: wait for the engine to go, however it goes, then restore.
pub fn watch(pid: u32, folder: &Path) -> Result<()> {
    unsafe {
        let process = OpenProcess(SYNCHRONIZE, 0, pid);
        if !process.is_null() { WaitForSingleObject(process, INFINITE); }
    }
    restore(folder)
}

pub struct Adapter { pub guid: String, pub physical: bool, pub up: bool, pub gateway: bool, pub dns: Vec<IpAddr> }

pub fn adapters() -> Vec<Adapter> {
    let mut found = Vec::new();
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut size = 64 * 1024u32;
    for _ in 0..3 {
        // u64 storage keeps the records aligned
        let mut buffer = vec![0u64; size as usize / 8 + 1];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let status = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), first, &mut size) };
        if status == 111 { continue; }
        if status != 0 { break; }
        let mut at = first;
        while !at.is_null() {
            unsafe {
                let adapter = &*at;
                let name = adapter.AdapterName.cast::<u8>();
                let length = (0..).take_while(|&i| *name.add(i) != 0).count();
                let mut dns = Vec::new();
                let mut server = adapter.FirstDnsServerAddress;
                while !server.is_null() {
                    let address = (*server).Address.lpSockaddr;
                    if (*address).sa_family == AF_INET {
                        dns.push(IpAddr::from((*address.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr.to_ne_bytes()));
                    } else if (*address).sa_family == AF_INET6 {
                        let ip = IpAddr::from((*address.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte);
                        // Windows lists these placeholders when no IPv6 server is set
                        if !matches!(ip, IpAddr::V6(v6) if v6.segments()[0] == 0xfec0) { dns.push(ip); }
                    }
                    server = (*server).Next;
                }
                found.push(Adapter {
                    guid: String::from_utf8_lossy(std::slice::from_raw_parts(name, length)).into_owned(),
                    physical: matches!(adapter.IfType, 6 | 71),
                    up: adapter.OperStatus == 1,
                    gateway: !adapter.FirstGatewayAddress.is_null(),
                    dns,
                });
                at = adapter.Next;
            }
        }
        break;
    }
    found
}

fn registry(path: &str, value: &str) -> Vec<String> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(path).as_ptr(), wide(value).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast::<c_void>(), &mut size)
    };
    if status != 0 { return Vec::new(); }
    String::from_utf16_lossy(&buffer[..size as usize / 2]).trim_end_matches('\0')
        .split([',', ' ']).filter(|s| s.parse::<IpAddr>().is_ok_and(|a| !a.is_loopback())).map(String::from).collect()
}

fn interfaces(stack: &str, guid: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Services\{stack}\Parameters\Interfaces\{guid}")
}

/// The servers to forward to for one adapter: the user's own, else those the network gave.
fn upstreams_of(saved: &Saved) -> Vec<SocketAddr> {
    let v4 = if saved.static4.is_empty() { registry(&interfaces("Tcpip", &saved.guid), "DhcpNameServer") } else { saved.static4.clone() };
    v4.iter().chain(&saved.static6).filter_map(|a| a.parse::<IpAddr>().ok()).map(|a| SocketAddr::new(a, 53)).collect()
}

fn current(guid: &str) -> Saved {
    Saved {
        guid: guid.to_string(),
        static4: registry(&interfaces("Tcpip", guid), "NameServer"),
        static6: registry(&interfaces("Tcpip6", guid), "NameServer"),
    }
}

fn answers(upstream: SocketAddr) -> bool {
    let mut query = vec![0x47, 0x44, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    // the name Windows itself looks up to test a connection
    for label in ["dns", "msftncsi", "com"] { query.push(label.len() as u8); query.extend(label.bytes()); }
    query.extend([0, 0, 1, 0, 1]);
    let Ok(socket) = std::net::UdpSocket::bind(if upstream.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }) else { return false };
    let _ = socket.set_read_timeout(Some(std::time::Duration::from_secs(2)));
    socket.connect(upstream).and_then(|_| socket.send(&query)).and_then(|_| socket.recv(&mut [0u8; 512])).is_ok()
}

pub struct Redirector {
    folder: PathBuf,
    refuse: Refuse,
    servers: Mutex<Vec<Server>>,
    vpn: AtomicBool,
    watched: AtomicBool,
}

impl Redirector {
    pub fn new(folder: PathBuf, refuse: Refuse) -> Redirector {
        Redirector { folder, refuse, servers: Mutex::default(), vpn: AtomicBool::new(false), watched: AtomicBool::new(false) }
    }

    pub fn vpn_overrides(&self) -> bool { self.vpn.load(Ordering::SeqCst) }

    pub fn set(&self, on: bool) -> Result<()> {
        let mut servers = self.servers.lock().unwrap();
        if on && servers.is_empty() { self.enable(&mut servers) }
        else if !on { self.disable(&mut servers) }
        else { Ok(()) }
    }

    /// Nothing is changed until the filter listens and a real server has answered.
    fn enable(&self, servers: &mut Vec<Server>) -> Result<()> {
        restore(&self.folder)?;
        let saved: Vec<Saved> = adapters().iter().filter(|a| a.physical && a.up && a.gateway).map(|a| current(&a.guid)).collect();
        let upstreams: Vec<SocketAddr> = saved.iter().flat_map(upstreams_of).collect();
        if !upstreams.iter().any(|&u| answers(u)) {
            return Err("No DNS server on your network answered, so website blocking was not switched on".into());
        }
        let started = ["127.0.0.1:53", "[::1]:53"].iter()
            .map(|a| Server::start(a.parse().expect("fixed address"), self.refuse.clone(), upstreams.clone()))
            .collect::<Result<Vec<_>>>()?;
        self.watch_self()?;
        write_backup(&self.folder, &saved)?;
        *servers = started;
        if let Err(problem) = arm_startup(&saved).and_then(|_| run(&set_script(&saved))) {
            let _ = self.disable(servers);
            return Err(problem);
        }
        Ok(())
    }

    fn disable(&self, servers: &mut Vec<Server>) -> Result<()> {
        // servers go back first: until then the filter must keep answering
        restore(&self.folder)?;
        servers.clear();
        self.vpn.store(false, Ordering::SeqCst);
        Ok(())
    }

    /// Called every few seconds while running: follows network changes.
    pub fn maintain(&self) {
        let servers = self.servers.lock().unwrap();
        if servers.is_empty() { return; }
        let mut saved = read_backup(&self.folder);
        let now = adapters();
        let ours = |a: &Adapter| !a.dns.is_empty() && a.dns.iter().all(IpAddr::is_loopback);
        // a newly connected adapter still uses its own servers
        let added: Vec<Saved> = now.iter()
            .filter(|a| a.physical && a.up && a.gateway && !ours(a))
            .map(|a| saved.iter().find(|s| s.guid == a.guid).cloned().unwrap_or_else(|| current(&a.guid)))
            .collect();
        if !added.is_empty() {
            for adapter in &added {
                if !saved.iter().any(|s| s.guid == adapter.guid) { saved.push(adapter.clone()); }
            }
            if write_backup(&self.folder, &saved).is_ok() {
                if let Err(e) = arm_startup(&saved).and_then(|_| run(&set_script(&added))) { eprintln!("{e}"); }
            }
        }
        let upstreams: Vec<SocketAddr> = saved.iter().filter(|s| now.iter().any(|a| a.guid == s.guid && a.up)).flat_map(upstreams_of).collect();
        if !upstreams.is_empty() {
            for server in servers.iter() { server.set_upstreams(upstreams.clone()); }
        }
        self.vpn.store(now.iter().any(|a| !a.physical && a.up && a.gateway && !a.dns.is_empty() && !ours(a)), Ordering::SeqCst);
    }

    /// A separate process, so DNS comes back even if this one is killed.
    fn watch_self(&self) -> Result<()> {
        if self.watched.swap(true, Ordering::SeqCst) { return Ok(()); }
        std::env::current_exe()
            .and_then(|exe| Command::new(exe).args(["--watch", &std::process::id().to_string()]).creation_flags(DETACHED_PROCESS).spawn())
            .map(|_| ())
            .map_err(|e| { self.watched.store(false, Ordering::SeqCst); format!("Cannot start the safety helper: {e}") })
    }
}

//! Points Windows' address lookups at our filter, and always puts them back.
//! An adapter is only ever restored while it still points here, so a choice the
//! user made in the meantime is never overwritten.
use crate::dns::{Refuse, Server};
use crate::store::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::c_void;
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GetIfEntry2, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    MIB_IF_ROW2,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, CREATE_NO_WINDOW, DETACHED_PROCESS, INFINITE};

const TASK: &str = "Dhurta Guard restore DNS";
const SCRIPT_LIMIT: Duration = Duration::from_secs(60);
const PAUSED: &str = "Website blocking is off until a DNS server answers";
const SYNCHRONIZE: u32 = 0x0010_0000;

/// One network adapter's own choice of servers; empty means automatic.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Saved { pub guid: String, pub static4: Vec<String>, pub static6: Vec<String> }

/// What the screens show about website blocking, readable without waiting for Windows.
#[derive(Default)]
pub struct Health { vpn: AtomicBool, problem: Mutex<Option<String>> }

impl Health {
    pub fn vpn(&self) -> bool { self.vpn.load(Ordering::SeqCst) }
    pub fn problem(&self) -> Option<String> { self.problem.lock().unwrap().clone() }
    pub fn report(&self, problem: Option<String>) { *self.problem.lock().unwrap() = problem; }
}

pub trait Listener: Send { fn set_upstreams(&self, upstreams: Vec<SocketAddr>); }

/// Everything here that touches Windows, so the safety rules can be tested without it.
pub trait Host: Send + Sync {
    fn adapters(&self) -> Vec<Adapter>;
    /// The adapter's own settings, or None if they could not be put back exactly.
    fn settings(&self, guid: &str) -> Option<Saved>;
    fn dhcp(&self, guid: &str) -> Vec<IpAddr>;
    fn run(&self, script: &str) -> Result<()>;
    /// Whether a lookup sent there gets a real answer.
    fn healthy(&self, server: SocketAddr) -> bool;
    fn listen(&self, upstreams: Vec<SocketAddr>) -> Result<Box<dyn Listener>>;
    fn watch_self(&self) -> Result<()>;
}

/// Only well-formed ids may appear in a script that runs as administrator.
fn known(saved: &[Saved]) -> impl Iterator<Item = &Saved> {
    saved.iter().filter(|a| !a.guid.is_empty() && a.guid.chars().all(|c| c.is_ascii_hexdigit() || "{}-".contains(c)))
}

fn find(guid: &str) -> String { format!("$a = Get-NetAdapter -IncludeHidden | Where-Object InterfaceGuid -eq '{guid}'") }

const POINTS_HERE: &str = "$s = (Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex).ServerAddresses; ($s -contains '127.0.0.1' -or $s -contains '::1')";

fn quoted(addresses: &[&String]) -> String {
    addresses.iter().filter_map(|a| a.parse::<IpAddr>().ok()).map(|a| format!("'{a}'")).collect::<Vec<_>>().join(",")
}

pub fn set_script(saved: &[Saved]) -> String {
    let each: String = known(saved)
        .map(|s| format!("{}; if ($a) {{ Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses '127.0.0.1','::1' }}; ", find(&s.guid)))
        .collect();
    each + "Clear-DnsClientCache"
}

/// Each adapter on its own, so one that has gone or refuses does not stop the rest.
pub fn restore_script(saved: &[Saved]) -> String {
    let each: String = known(saved).map(|s| {
        let own = quoted(&s.static4.iter().chain(&s.static6).collect::<Vec<_>>());
        let again = if own.is_empty() { String::new() } else { format!("; Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses {own}") };
        format!("try {{ {}; if ($a) {{ if (& {{ {POINTS_HERE} }}) {{ Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ResetServerAddresses{again} }} }} }} catch {{}}; ", find(&s.guid))
    }).collect();
    each + "Clear-DnsClientCache"
}

/// What the start-up task runs: retries, and removes itself only once nothing points here.
pub fn startup_script(saved: &[Saved]) -> String {
    let check: String = known(saved)
        .map(|s| format!("try {{ {}; if (-not $a) {{ $left++ }} elseif (& {{ {POINTS_HERE} }}) {{ $left++ }} }} catch {{ $left++ }}; ", find(&s.guid)))
        .collect();
    format!(
        "if (Get-Process -Name guard-engine -ErrorAction SilentlyContinue) {{ exit }}; for ($i = 0; $i -lt 24; $i++) {{ if (Get-Process -Name guard-engine -ErrorAction SilentlyContinue) {{ exit }}; {}; $left = 0; {check}if ($left -eq 0) {{ Unregister-ScheduledTask -TaskName '{TASK}' -Confirm:$false; exit }}; Start-Sleep -Seconds 5 }}",
        restore_script(saved),
    )
}

pub fn system_folder() -> PathBuf {
    let mut buffer = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buffer[..length]))
}

fn powershell() -> PathBuf { system_folder().join(r"WindowsPowerShell\v1.0\powershell.exe") }

/// The start-up task holds the whole script, so no file a user could change is run as SYSTEM.
pub fn task_script(saved: &[Saved]) -> String {
    format!(
        "Register-ScheduledTask -Force -TaskName '{TASK}' -User 'SYSTEM' -RunLevel Highest \
         -Trigger @((New-ScheduledTaskTrigger -AtStartup), (New-ScheduledTaskTrigger -AtLogOn)) \
         -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable) \
         -Action (New-ScheduledTaskAction -Execute '{}' -Argument '-NoProfile -EncodedCommand {}') | Out-Null",
        powershell().display(), encoded(&startup_script(saved)),
    )
}

/// Runs a script with an environment built from Windows itself: an elevated process
/// inherits the user's variables, and several of them make PowerShell load their code.
pub fn powershell_run(script: &str) -> Result<()> {
    let system = system_folder();
    let windows = system.parent().unwrap_or(&system).to_path_buf();
    let drive: String = windows.to_string_lossy().chars().take(2).collect();
    let temp = windows.join("Temp");
    let mut child = Command::new(powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("$ErrorActionPreference='Stop'; {script}")])
        .env_clear()
        .env("SystemRoot", &windows).env("windir", &windows).env("SystemDrive", &drive)
        .env("TEMP", &temp).env("TMP", &temp)
        .env("ComSpec", system.join("cmd.exe"))
        .env("PATH", format!("{};{}", system.display(), windows.display()))
        .env("PSModulePath", system.join(r"WindowsPowerShell\v1.0\Modules"))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("Cannot run PowerShell: {e}"))?;
    let mut errors = child.stderr.take();
    let reading = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(pipe) = errors.as_mut() { let _ = pipe.read_to_string(&mut text); }
        text
    });
    let started = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(_) => {
                let text = reading.join().unwrap_or_default();
                return Err(format!("Windows refused to change the DNS servers: {}", text.lines().next().unwrap_or("").trim()));
            }
            None if started.elapsed() > SCRIPT_LIMIT => {
                let _ = child.kill();
                return Err("Windows took too long to change the DNS servers".into());
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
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

#[derive(Clone)]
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
                    // a VPN can call itself Ethernet, so ask whether there is hardware behind it
                    physical: matches!(adapter.IfType, 6 | 71) && {
                        let mut row: MIB_IF_ROW2 = std::mem::zeroed();
                        row.InterfaceLuid = adapter.Luid;
                        GetIfEntry2(&mut row) == 0 && row.InterfaceAndOperStatusFlags._bitfield & 1 != 0
                    },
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
        .split([',', ' ']).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn interfaces(stack: &str, guid: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Services\{stack}\Parameters\Interfaces\{guid}")
}

fn backup(folder: &Path) -> PathBuf { folder.join("dns-backup.json") }

/// None when a backup exists but cannot be read.
fn read_backup(folder: &Path) -> Option<Vec<Saved>> {
    match std::fs::read(backup(folder)) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// Written beside the old one and then swapped in, so a power cut leaves one of the two.
fn write_backup(folder: &Path, saved: &[Saved]) -> Result<()> {
    let failed = |e: std::io::Error| format!("Cannot save the old DNS servers: {e}");
    let fresh = folder.join("dns-backup.new");
    let mut file = std::fs::File::create(&fresh).map_err(failed)?;
    std::io::Write::write_all(&mut file, &serde_json::to_vec(saved).map_err(|e| e.to_string())?).map_err(failed)?;
    file.sync_all().map_err(failed)?;
    drop(file);
    std::fs::rename(&fresh, backup(folder)).map_err(failed)
}

fn points_here(adapter: &Adapter) -> bool { adapter.dns.iter().any(IpAddr::is_loopback) }

/// Puts back whatever a previous or current run changed. Safe to call when nothing was.
pub fn restore(folder: &Path, host: &dyn Host) -> Result<()> {
    // a damaged file: give every adapter that is exactly as we left it back to automatic
    let saved = read_backup(folder).unwrap_or_else(|| {
        host.adapters().into_iter()
            .filter(|a| ["127.0.0.1", "::1"].iter().all(|own| a.dns.iter().any(|d| d.to_string() == *own)))
            .map(|a| Saved { guid: a.guid, static4: vec![], static6: vec![] })
            .collect()
    });
    if saved.is_empty() {
        let _ = std::fs::remove_file(backup(folder));
        return Ok(());
    }
    let ran = host.run(&restore_script(&saved));
    // believe what Windows now says, not that the script worked
    let now = host.adapters();
    let (mut left, mut stuck) = (Vec::new(), false);
    for entry in saved {
        match now.iter().find(|a| a.guid == entry.guid) {
            // an unplugged adapter keeps its entry until it is seen again
            None => left.push(entry),
            Some(a) if points_here(a) => { stuck = true; left.push(entry) }
            Some(_) => {}
        }
    }
    if left.is_empty() {
        let _ = std::fs::remove_file(backup(folder));
        let _ = host.run(&format!("Unregister-ScheduledTask -TaskName '{TASK}' -Confirm:$false"));
    } else {
        write_backup(folder, &left)?;
    }
    if stuck { return Err(ran.err().unwrap_or_else(|| "Windows did not put the DNS servers back".into())); }
    Ok(())
}

/// For the helper process: wait for the engine to go, however it goes, then restore.
pub fn watch(pid: u32, folder: &Path) -> Result<()> {
    unsafe {
        let process = OpenProcess(SYNCHRONIZE, 0, pid);
        if !process.is_null() { WaitForSingleObject(process, INFINITE); }
    }
    let mut outcome = Ok(());
    for _ in 0..10 {
        outcome = restore(folder, &Windows::default());
        if outcome.is_ok() { break; }
        std::thread::sleep(Duration::from_secs(3));
    }
    outcome
}

fn lookup_works(server: SocketAddr) -> bool {
    let mut query = vec![0x47, 0x44, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    // the name Windows itself looks up to test a connection
    for label in ["dns", "msftncsi", "com"] { query.push(label.len() as u8); query.extend(label.bytes()); }
    query.extend([0, 0, 1, 0, 1]);
    let Ok(socket) = std::net::UdpSocket::bind(if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }) else { return false };
    let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reply = [0u8; 512];
    socket.connect(server).and_then(|_| socket.send(&query)).and_then(|_| socket.recv(&mut reply))
        // result code 0: a failure passed on by our own filter is not an answer
        .is_ok_and(|n| n >= 12 && reply[3] & 0x0f == 0)
}

/// Windows itself.
pub struct Windows { refuse: Refuse, watched: AtomicBool }

impl Windows {
    pub fn new(refuse: Refuse) -> Windows { Windows { refuse, watched: AtomicBool::new(false) } }
}

impl Default for Windows {
    fn default() -> Windows { Windows::new(Arc::new(|_: &str| false)) }
}

struct Servers(Vec<Server>);
impl Listener for Servers {
    fn set_upstreams(&self, upstreams: Vec<SocketAddr>) {
        for server in &self.0 { server.set_upstreams(upstreams.clone()); }
    }
}

impl Host for Windows {
    fn adapters(&self) -> Vec<Adapter> { adapters() }
    fn settings(&self, guid: &str) -> Option<Saved> {
        let own = |stack| registry(&interfaces(stack, guid), "NameServer");
        let (static4, static6) = (own("Tcpip"), own("Tcpip6"));
        // a server we could not write back exactly, such as a local or scoped one
        static4.iter().chain(&static6).all(|a| a.parse::<IpAddr>().is_ok_and(|ip| !ip.is_loopback()))
            .then(|| Saved { guid: guid.to_string(), static4, static6 })
    }
    fn dhcp(&self, guid: &str) -> Vec<IpAddr> {
        registry(&interfaces("Tcpip", guid), "DhcpNameServer").iter().filter_map(|a| a.parse().ok()).collect()
    }
    fn run(&self, script: &str) -> Result<()> { powershell_run(script) }
    fn healthy(&self, server: SocketAddr) -> bool { lookup_works(server) }
    fn listen(&self, upstreams: Vec<SocketAddr>) -> Result<Box<dyn Listener>> {
        let v4 = Server::start("127.0.0.1:53".parse().expect("fixed address"), self.refuse.clone(), upstreams.clone())?;
        let v6 = Server::start("[::1]:53".parse().expect("fixed address"), self.refuse.clone(), upstreams)?;
        Ok(Box::new(Servers(vec![v4, v6])))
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

#[derive(Default)]
struct State {
    wanted: bool,
    servers: Option<Box<dyn Listener>>,
    misses: u32,
    /// adapters where the user chose other servers while we were filtering
    left_alone: HashSet<String>,
}

pub struct Redirector { folder: PathBuf, host: Box<dyn Host>, state: Mutex<State>, health: Arc<Health> }

impl Redirector {
    pub fn new(folder: PathBuf, host: Box<dyn Host>, health: Arc<Health>) -> Redirector {
        Redirector { folder, host, state: Mutex::default(), health }
    }

    pub fn health(&self) -> Arc<Health> { self.health.clone() }

    /// If switching on fails, it stays wanted and `maintain` keeps trying.
    pub fn set(&self, on: bool) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        state.wanted = on;
        if on {
            if state.servers.is_some() { return Ok(()); }
            state.left_alone.clear();
            let outcome = self.enable(&mut state);
            self.health.report(outcome.clone().err());
            outcome
        } else {
            let outcome = self.disable(&mut state);
            self.health.report(outcome.clone().err());
            outcome
        }
    }

    fn forwards(&self, saved: &[Saved]) -> Vec<SocketAddr> {
        saved.iter().flat_map(|s| {
            let v4: Vec<IpAddr> = if s.static4.is_empty() { self.host.dhcp(&s.guid) } else { s.static4.iter().filter_map(|a| a.parse().ok()).collect() };
            v4.into_iter().chain(s.static6.iter().filter_map(|a| a.parse().ok()))
        }).map(|a| SocketAddr::new(a, 53)).collect()
    }

    /// Nothing is changed until the filter listens and a real server has answered.
    fn enable(&self, state: &mut State) -> Result<()> {
        restore(&self.folder, self.host.as_ref())?;
        let mut upstreams = Vec::new();
        let mut saved = Vec::new();
        for adapter in self.host.adapters().iter().filter(|a| a.physical && a.up && a.gateway && !points_here(a)) {
            let Some(own) = self.host.settings(&adapter.guid) else {
                return Err("Website blocking cannot keep your DNS settings safe, so it was not switched on".into());
            };
            // the servers in use now, however the adapter learned them
            upstreams.extend(adapter.dns.iter().map(|&a| SocketAddr::new(a, 53)));
            saved.push(own);
        }
        if !upstreams.iter().any(|&u| self.host.healthy(u)) {
            return Err("No DNS server on your network answered, so website blocking was not switched on".into());
        }
        let servers = self.host.listen(upstreams)?;
        self.host.watch_self()?;
        let mut all = read_backup(&self.folder).unwrap_or_default();
        all.retain(|old| !saved.iter().any(|s| s.guid == old.guid));
        all.extend(saved.iter().cloned());
        write_backup(&self.folder, &all)?;
        state.servers = Some(servers);
        state.misses = 0;
        let switched = self.host.run(&task_script(&all)).and_then(|_| self.host.run(&set_script(&saved)));
        let switched = switched.and_then(|_| {
            if self.host.healthy("127.0.0.1:53".parse().expect("fixed address")) { Ok(()) }
            else { Err("The website filter did not answer, so your DNS servers were put back".into()) }
        });
        if let Err(problem) = switched {
            let _ = self.disable(state);
            return Err(problem);
        }
        Ok(())
    }

    fn disable(&self, state: &mut State) -> Result<()> {
        // servers go back first: until then the filter must keep answering
        restore(&self.folder, self.host.as_ref())?;
        state.servers = None;
        self.health.vpn.store(false, Ordering::SeqCst);
        Ok(())
    }

    /// Called every few seconds: follows network changes and never leaves lookups broken.
    pub fn maintain(&self) {
        let mut state = self.state.lock().unwrap();
        if !state.wanted { return; }
        if state.servers.is_none() {
            let outcome = self.enable(&mut state);
            self.health.report(outcome.err());
            return;
        }
        // one lookup through our own filter tests the listener and the servers behind it
        if self.host.healthy("127.0.0.1:53".parse().expect("fixed address")) {
            state.misses = 0;
        } else {
            state.misses += 1;
            if state.misses >= 2 {
                // hand DNS back; the next round reads the current servers and tries again
                if let Err(e) = self.disable(&mut state) { eprintln!("{e}"); }
                self.health.report(Some(PAUSED.into()));
                return;
            }
        }
        self.follow(&mut state);
    }

    fn follow(&self, state: &mut State) {
        let Some(mut saved) = read_backup(&self.folder) else { return };
        let now = self.host.adapters();
        let before = saved.len();
        // an adapter we had redirected that now points elsewhere was changed by the user
        saved.retain(|s| {
            let changed = now.iter().any(|a| a.guid == s.guid && a.up && !a.dns.is_empty() && !points_here(a));
            if changed { state.left_alone.insert(s.guid.clone()); }
            !changed
        });
        let added: Vec<Saved> = now.iter()
            .filter(|a| a.physical && a.up && a.gateway && !points_here(a) && !state.left_alone.contains(&a.guid) && !saved.iter().any(|s| s.guid == a.guid))
            .filter_map(|a| self.host.settings(&a.guid))
            .collect();
        saved.extend(added.iter().cloned());
        if saved.len() != before || !added.is_empty() {
            if write_backup(&self.folder, &saved).is_ok() && !added.is_empty() {
                if let Err(e) = self.host.run(&task_script(&saved)).and_then(|_| self.host.run(&set_script(&added))) { eprintln!("{e}"); }
            }
        }
        let connected: Vec<Saved> = saved.into_iter().filter(|s| now.iter().any(|a| a.guid == s.guid && a.up)).collect();
        let upstreams = self.forwards(&connected);
        if upstreams.iter().any(|&u| self.host.healthy(u)) {
            if let Some(servers) = &state.servers { servers.set_upstreams(upstreams); }
        }
        let vpn = now.iter().any(|a| !a.physical && a.up && !a.dns.is_empty() && !points_here(a));
        self.health.vpn.store(vpn, Ordering::SeqCst);
        // never claim filtering on an adapter whose servers someone else set
        self.health.report((!state.left_alone.is_empty()).then(|| "Website blocking is off on a connection whose DNS servers were changed. Switch a list off and on to take it back".to_string()));
    }
}

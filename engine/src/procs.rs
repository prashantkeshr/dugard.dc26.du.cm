//! Which program a process id belongs to.
use crate::model::AppInfo;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW, SC_ENUM_PROCESS_INFO,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_WIN32,
};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

unsafe fn read_wide(mut at: *const u16) -> String {
    let mut units = Vec::new();
    while !at.is_null() && *at != 0 { units.push(*at); at = at.add(1); }
    String::from_utf16_lossy(&units)
}

fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() { return None; }
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        (ok != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// A named string from the file's version information.
fn version_text(data: &[u8], key: &str) -> Option<String> {
    unsafe {
        let mut at: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        let block = data.as_ptr().cast::<c_void>();
        let mut languages = vec!["040904b0".to_string(), "040904e4".to_string(), "000004b0".to_string()];
        if VerQueryValueW(block, wide("\\VarFileInfo\\Translation").as_ptr(), &mut at, &mut length) != 0 && length >= 4 {
            let pair = std::slice::from_raw_parts(at as *const u16, 2);
            languages.insert(0, format!("{:04x}{:04x}", pair[0], pair[1]));
        }
        languages.iter().find_map(|language| {
            let path = wide(&format!("\\StringFileInfo\\{language}\\{key}"));
            (VerQueryValueW(block, path.as_ptr(), &mut at, &mut length) != 0 && length > 0)
                .then(|| {
                    // never read past the length Windows gave
                    let units = std::slice::from_raw_parts(at as *const u16, length as usize);
                    String::from_utf16_lossy(units).trim_end_matches('\0').trim().to_string()
                })
                .filter(|text| !text.is_empty())
        })
    }
}

fn version_info(path: &str) -> Option<Vec<u8>> {
    let path = wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 { return None; }
        let mut data = vec![0u8; size as usize];
        (GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) != 0).then_some(data)
    }
}

/// Description and company from a file, remembered so a busy program is read once.
fn file_names(path: &str) -> (Option<String>, Option<String>) {
    static CACHE: Mutex<Option<HashMap<String, (Option<String>, Option<String>)>>> = Mutex::new(None);
    if let Some(found) = CACHE.lock().unwrap().get_or_insert_default().get(path) { return found.clone(); }
    let data = version_info(path);
    let text = |key| data.as_deref().and_then(|d| version_text(d, key));
    let found = (text("FileDescription"), text("CompanyName"));
    let mut cache = CACHE.lock().unwrap();
    let cache = cache.get_or_insert_default();
    if cache.len() > 2000 { cache.clear(); }
    cache.insert(path.to_string(), found.clone());
    found
}

/// Programs that must not, or cannot yet, be blocked.
fn reason(path: &str, file: &str, services: &[String], shared: bool) -> Option<&'static str> {
    const NEEDED: &str = "Windows needs this to connect";
    let file = file.to_ascii_lowercase();
    let own = std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().eq_ignore_ascii_case(path));
    if own { return Some("Dhurta Guard needs this to look up addresses"); }
    if services.iter().any(|s| s.eq_ignore_ascii_case("Dnscache") || s.eq_ignore_ascii_case("Dhcp")) { return Some(NEEDED); }
    if shared { return Some("Blocking a single Windows service is not supported yet"); }
    if file == "svchost.exe" || file == "lsass.exe" { return Some(NEEDED); }
    let security = ["msmpeng.exe", "nissrv.exe", "mpdefendercoreservice.exe", "mssense.exe", "securityhealthservice.exe"];
    (security.contains(&file.as_str()) || path.to_ascii_lowercase().contains(r"\windows defender")).then_some("Guard does not block your security software")
}

/// `publisher` is what the file says about itself, not a checked signature.
pub fn describe(path: &str, services: Vec<String>) -> AppInfo {
    let file = path.rsplit('\\').next().unwrap_or(path);
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase() + "\\";
    let (description, company) = file_names(path);
    let shared = file.eq_ignore_ascii_case("svchost.exe") && !services.is_empty();
    AppInfo {
        id: if shared { format!("svc:{}", services.join("+").to_lowercase()) } else { path.to_lowercase() },
        name: if shared { format!("Windows service: {}", services.join(", ")) } else { description.unwrap_or_else(|| file.to_string()) },
        path: path.to_string(),
        publisher: company,
        system: path.to_lowercase().starts_with(&windows),
        protected: reason(path, file, &services, shared).is_some(),
        protected_reason: reason(path, file, &services, shared).map(String::from),
        services,
        blocked: false,
    }
}

fn running_services() -> HashMap<u32, Vec<String>> {
    let mut found: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ENUMERATE_SERVICE);
        if manager.is_null() { return found; }
        // u64 storage keeps the records aligned
        let mut buffer = vec![0u64; 32 * 1024];
        let mut resume = 0;
        loop {
            let (mut needed, mut count) = (0, 0);
            let done = EnumServicesStatusExW(manager, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE,
                buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut needed, &mut count, &mut resume, std::ptr::null());
            let records = std::slice::from_raw_parts(buffer.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize);
            for record in records {
                found.entry(record.ServiceStatusProcess.dwProcessId).or_default().push(read_wide(record.lpServiceName));
            }
            // a partial answer has records and a resume point; anything else ends the walk
            if done != 0 || count == 0 { break; }
        }
        CloseServiceHandle(manager);
    }
    for names in found.values_mut() { names.sort(); }
    found
}

fn services_of(pid: u32, want_fresh: bool) -> Vec<String> {
    static CACHE: Mutex<Option<(Instant, HashMap<u32, Vec<String>>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    let too_old = if want_fresh { Duration::from_secs(1) } else { Duration::from_secs(10) };
    if cache.as_ref().is_none_or(|(at, map)| at.elapsed() > too_old || (want_fresh && !map.contains_key(&pid) && at.elapsed() > too_old)) {
        *cache = Some((Instant::now(), running_services()));
    }
    cache.as_ref().and_then(|(_, map)| map.get(&pid).cloned()).unwrap_or_default()
}

pub fn resolve(pid: u32) -> AppInfo {
    let unnamed = |id: &str, name: &str, system: bool| AppInfo {
        id: id.into(), name: name.into(), system, protected: true, protected_reason: Some("This is not a single program".into()), ..Default::default()
    };
    if pid == 0 || pid == 4 { return unnamed("kernel", "Windows kernel", true); }
    let mut services = services_of(pid, false);
    match image_path(pid) {
        Some(path) => {
            // a service host that just started is missing from the older list
            if services.is_empty() && path.to_lowercase().ends_with("\\svchost.exe") { services = services_of(pid, true); }
            describe(&path, services)
        }
        // protected processes hide their path, but their services still name them
        None if !services.is_empty() => describe(r"C:\Windows\System32\svchost.exe", services),
        None => unnamed("unknown", "Unknown program", false),
    }
}

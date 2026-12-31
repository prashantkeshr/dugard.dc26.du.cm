//! Running as a Windows service, and putting that service in and taking it out.
use crate::redirect::{self, Windows};
use crate::store::Result;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path};
use std::process::Command;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_APPEND_DATA, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_ALWAYS};
use windows_sys::Win32::System::Console::{SetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW, SERVICE_ACCEPT_PRESHUTDOWN, SERVICE_ACCEPT_STOP,
    SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_PRESHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
    SERVICE_STATUS, SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub const NAME: &str = "DhurtaGuard";

/// What the service does while it runs: serve `user` until told to stop.
pub type Body = fn(String, oneshot::Receiver<()>) -> Result<()>;

static HOSTED: Mutex<Option<(String, Body)>> = Mutex::new(None);
static STOP: Mutex<Option<oneshot::Sender<()>>> = Mutex::new(None);
static HANDLE: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

/// The id goes into access rules and a folder name, so only its true form is accepted.
pub fn valid_sid(sid: &str) -> bool {
    sid.strip_prefix("S-1-").is_some_and(|rest| rest.split('-').count() >= 2 && rest.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// The sc.exe calls that install the service, in order.
pub fn install_commands(exe: &str, user: &str) -> Vec<Vec<String>> {
    let command = format!("\"{exe}\" service --user {user}");
    let line = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    vec![
        line(&["create", NAME, "binPath=", &command, "start=", "auto", "depend=", "BFE", "DisplayName=", "Dhurta Guard"]),
        line(&["description", NAME, "Measures each program's network use and blocks what you choose."]),
        line(&["failure", NAME, "reset=", "86400", "actions=", "restart/5000/restart/10000/restart/60000"]),
        line(&["failureflag", NAME, "1"]),
        line(&["start", NAME]),
    ]
}

fn sc(args: &[String]) -> (bool, String) {
    let program = redirect::system_folder().join("sc.exe");
    match Command::new(program).args(args).creation_flags(CREATE_NO_WINDOW).output() {
        Ok(out) => (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned()),
        Err(e) => (false, e.to_string()),
    }
}

/// Whether `exe` sits inside `programs`, where only administrators can write.
pub fn installed_in(exe: &Path, programs: &Path) -> bool {
    let lower = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    !exe.components().any(|c| c == Component::ParentDir) && lower(exe).starts_with(&lower(programs))
}

/// Stops the service and waits until Windows has forgotten it. Safe when there is none.
pub fn remove_service(run: &mut dyn FnMut(&[String]) -> (bool, String)) {
    let args = |verb: &str| [verb.to_string(), NAME.to_string()];
    let pause = |tries: u32| if tries > 2 { std::thread::sleep(Duration::from_millis(500)) };
    run(&args("stop"));
    for tries in 0..180 {
        let (exists, state) = run(&args("query"));
        if !exists || state.contains("STOPPED") { break; }
        pause(tries);
    }
    run(&args("delete"));
    for tries in 0..60 {
        if !run(&args("query")).0 { break; }
        pause(tries);
    }
}

/// Removes every account's history and log. A saved DNS backup at the top stays, and so then does the folder.
pub fn delete_history(folder: &Path) {
    if std::fs::symlink_metadata(folder).is_ok_and(|m| m.is_symlink()) { return; }
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        // a link is left alone rather than followed
        if entry.file_type().is_ok_and(|t| t.is_dir()) { let _ = std::fs::remove_dir_all(entry.path()); }
    }
    let _ = std::fs::remove_dir(folder);
}

pub fn install(user: &str) -> Result<()> {
    if !valid_sid(user) { return Err("That is not a Windows user id".into()); }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if !installed_in(&exe, &crate::secure::program_files()?) {
        return Err("The engine can only run as a service from Program Files".into());
    }
    // one from an earlier install may still be there, pointing somewhere else
    remove_service(&mut |args| sc(args));
    for command in install_commands(&exe.to_string_lossy(), user) {
        let (done, said) = sc(&command);
        if !done { return Err(format!("Could not set up the service ({}): {}", command[0], said.trim())); }
    }
    Ok(())
}

/// Stops and removes the service, then makes sure DNS is back. Safe if nothing is installed.
pub fn uninstall(forget_history: bool) -> Result<()> {
    remove_service(&mut |args| sc(args));
    let folder = crate::secure::machine_folder()?;
    let restored = redirect::restore(&folder, &Windows::default());
    if forget_history { delete_history(&folder); }
    restored
}

/// Sends what the engine prints to a file, since a service has no console.
pub fn log_to(path: &std::path::Path) {
    let name = wide(&path.to_string_lossy());
    unsafe {
        let file = CreateFileW(name.as_ptr(), FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_ALWAYS, 0, std::ptr::null_mut());
        if !file.is_null() && file as isize != -1 {
            SetStdHandle(STD_OUTPUT_HANDLE, file);
            SetStdHandle(STD_ERROR_HANDLE, file);
        }
    }
}

fn report(state: u32, exit: u32) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_PRESHUTDOWN } else { 0 },
        dwWin32ExitCode: exit,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        // putting DNS back takes a few seconds
        dwWaitHint: 60_000,
    };
    unsafe { SetServiceStatus(HANDLE.load(Ordering::SeqCst), &status); }
}

unsafe extern "system" fn control(code: u32, _: u32, _: *mut std::ffi::c_void, _: *mut std::ffi::c_void) -> u32 {
    match code {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_PRESHUTDOWN => {
            report(SERVICE_STOP_PENDING, 0);
            if let Some(stop) = STOP.lock().unwrap().take() { let _ = stop.send(()); }
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => 120, // not implemented
    }
}

unsafe extern "system" fn service_main(_: u32, _: *mut *mut u16) {
    let handle = RegisterServiceCtrlHandlerExW(wide(NAME).as_ptr(), Some(control), std::ptr::null());
    if handle.is_null() { return; }
    HANDLE.store(handle, Ordering::SeqCst);
    report(SERVICE_START_PENDING, 0);
    let Some((user, body)) = HOSTED.lock().unwrap().take() else { return report(SERVICE_STOPPED, 1) };
    let (stop, stopped) = oneshot::channel();
    *STOP.lock().unwrap() = Some(stop);
    report(SERVICE_RUNNING, 0);
    let exit = match body(user, stopped) {
        Ok(()) => 0,
        Err(problem) => { eprintln!("{problem}"); 1 }
    };
    report(SERVICE_STOPPED, exit);
}

/// Hands this process to Windows as the service. Returns once the service has stopped.
pub fn host(user: String, body: Body) -> Result<()> {
    if !valid_sid(&user) { return Err("That is not a Windows user id".into()); }
    *HOSTED.lock().unwrap() = Some((user, body));
    let mut name = wide(NAME);
    let table = [
        SERVICE_TABLE_ENTRYW { lpServiceName: name.as_mut_ptr(), lpServiceProc: Some(service_main) },
        SERVICE_TABLE_ENTRYW { lpServiceName: std::ptr::null_mut(), lpServiceProc: None },
    ];
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 { return Err("Windows did not start this as a service".into()); }
    Ok(())
}

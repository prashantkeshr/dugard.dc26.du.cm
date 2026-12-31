//! One window per signed-in user: a second start just brings the first one forward.
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};

/// `None` when another copy is already running; it has been asked to show itself.
pub fn claim() -> Option<HANDLE> {
    let name: Vec<u16> = r"Local\DhurtaGuardShow".encode_utf16().chain([0]).collect();
    unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if !event.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(event);
            return None;
        }
        Some(event)
    }
}

pub fn on_asked(event: HANDLE, show: impl Fn() + Send + 'static) {
    if event.is_null() { return; }
    let event = event as usize;
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == 0 { show(); }
    });
}

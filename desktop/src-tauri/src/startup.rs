//! "Start with Windows": the tray icon's entry in this user's Run key.
use std::ffi::c_void;
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
// the uninstaller removes this entry by the same name (installer-hooks.nsh)
const NAME: &str = "Dhurta Guard";

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

fn command(exe: &str) -> String { format!("\"{exe}\" --tray") }

pub fn enabled() -> bool {
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) == 0 }
}

pub fn set(on: bool) -> Result<(), String> {
    let (key, name) = (wide(KEY), wide(NAME));
    let outcome = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let value = wide(&command(&exe.to_string_lossy()));
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr() as *const c_void, (value.len() * 2) as u32) }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => 0,
            other => other,
        }
    };
    if outcome == 0 { Ok(()) } else { Err(format!("Windows did not save the start-up setting (error {outcome})")) }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_hidden_in_the_tray_and_survives_spaces() {
        assert_eq!(command(r"C:\Program Files\Dhurta Guard\dhurta-guard.exe"), r#""C:\Program Files\Dhurta Guard\dhurta-guard.exe" --tray"#);
    }
}

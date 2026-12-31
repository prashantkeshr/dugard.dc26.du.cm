//! Who we are, and folders that no ordinary program could have prepared for us.
use windows_sys::core::GUID;
use crate::store::Result;
use std::ffi::c_void;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, SetFileSecurityW, TokenUser, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, SHGetKnownFolderPath};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const REPARSE_POINT: u32 = 0x400;

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }

unsafe fn sid_text(sid: *mut c_void) -> Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    if ConvertSidToStringSidW(sid, &mut text) == 0 { return Err("Cannot read a user id".into()); }
    let length = (0..).take_while(|&i| *text.add(i) != 0).count();
    let out = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
    LocalFree(text.cast());
    Ok(out)
}

pub fn current_user_sid() -> Result<String> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return Err("Cannot read the user".into()); }
        let mut buffer = [0u64; 64];
        let mut used = 0;
        let read = GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut used);
        CloseHandle(token);
        if read == 0 { return Err("Cannot read the user".into()); }
        sid_text((*(buffer.as_ptr() as *const TOKEN_USER)).User.Sid)
    }
}

/// A security descriptor made from its text form, freed when dropped.
pub struct Descriptor(*mut c_void);

impl Descriptor {
    pub fn new(sddl: &str) -> Result<Descriptor> {
        let mut descriptor: *mut c_void = std::ptr::null_mut();
        let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) };
        if ok == 0 { return Err("Cannot build the access rules".into()); }
        Ok(Descriptor(descriptor))
    }
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0, bInheritHandle: 0 }
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) { unsafe { LocalFree(self.0); } }
}

fn owner(path: &[u16]) -> Result<String> {
    unsafe {
        let mut sid: *mut c_void = std::ptr::null_mut();
        let mut descriptor: *mut c_void = std::ptr::null_mut();
        let status = GetNamedSecurityInfoW(path.as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut sid,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut descriptor);
        if status != 0 { return Err("Cannot read who owns the data folder".into()); }
        let text = sid_text(sid);
        LocalFree(descriptor);
        text
    }
}

/// Creates `path` with these access rules, or checks that an existing one belongs to a
/// trusted owner and is a real folder, then puts the rules back.
pub fn folder(path: &Path, sddl: &str, owners: &[&str]) -> Result<()> {
    let rules = Descriptor::new(sddl)?;
    let name = wide(&path.to_string_lossy());
    let attributes = rules.attributes();
    let created = unsafe { CreateDirectoryW(name.as_ptr(), &attributes) } != 0;
    if !created && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return Err(format!("Cannot create {}", path.display()));
    }
    let unsafe_folder = || format!("{} is not safe to use: someone else may have prepared it. Delete it and start again.", path.display());
    let meta = std::fs::symlink_metadata(path).map_err(|_| unsafe_folder())?;
    if !meta.is_dir() || meta.file_attributes() & REPARSE_POINT != 0 { return Err(unsafe_folder()); }
    if !owners.contains(&owner(&name)?.as_str()) { return Err(unsafe_folder()); }
    let applied = unsafe { SetFileSecurityW(name.as_ptr(), DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, rules.0) };
    if applied == 0 { return Err(unsafe_folder()); }
    Ok(())
}


fn program_data() -> Result<PathBuf> { known_folder(&FOLDERID_ProgramData) }

pub fn program_files() -> Result<PathBuf> { known_folder(&FOLDERID_ProgramFiles) }

fn known_folder(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let mut path: *mut u16 = std::ptr::null_mut();
        let status = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut path);
        let found = (status == 0 && !path.is_null()).then(|| {
            let length = (0..).take_while(|&i| *path.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(path, length)))
        });
        CoTaskMemFree(path.cast());
        found.ok_or_else(|| "Windows did not say where a system folder is".into())
    }
}

const ADMINISTRATORS: &str = "S-1-5-32-544";
const SYSTEM: &str = "S-1-5-18";

/// The folder for things that belong to the whole PC.
pub fn machine_folder() -> Result<PathBuf> { Ok(program_data()?.join("Dhurta Guard")) }

/// Where the history lives. An elevated engine uses a folder only administrators can write.
pub fn data_folder(elevated: bool, chosen: Option<String>) -> Result<PathBuf> { data_folder_for(elevated, chosen, &current_user_sid()?) }

/// The same, for the account a service serves.
pub fn data_folder_for(elevated: bool, chosen: Option<String>, user: &str) -> Result<PathBuf> {
    if !elevated {
        let folder = chosen.map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("Dhurta Guard")
        });
        std::fs::create_dir_all(&folder).map_err(|e| format!("Cannot create {}: {e}", folder.display()))?;
        return Ok(folder);
    }
    if chosen.is_some() { return Err("--data is not allowed when running as administrator".into()); }
    // asked of Windows, not of the environment, which the user can set
    let base = program_data()?.join("Dhurta Guard");
    let trusted = [ADMINISTRATORS, SYSTEM];
    // anyone may look into the outer folder; only this user may read their own history
    folder(&base, "O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;FRFX;;;BU)", &trusted)?;
    let mine = base.join(&user);
    folder(&mine, &format!("O:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;{user})"), &trusted)?;
    Ok(mine)
}

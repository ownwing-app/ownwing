//! The little of the registry this app uses: strings and a DWORD, under HKCU (and one read under HKLM).
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_DWORD, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Sets a string value under HKCU (`name`: `None` is the key's default value), making the key.
pub fn set_string(path: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None).ok().map_err(|e| e.message())?;
        let name = name.map(HSTRING::from);
        let r = RegSetValueExW(key, name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())), None, REG_SZ, Some(&wide(value)));
        let _ = RegCloseKey(key);
        r.ok().map_err(|e| e.message())
    }
}

/// Deletes a key and everything under it, under HKCU (a missing key is fine).
pub fn delete_tree(path: &str) {
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) };
}

/// Deletes one value under HKCU (a missing one is fine).
pub fn delete_value(path: &str, name: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name)) };
}

/// Whether a value exists under HKCU.
pub fn has_value(path: &str, name: &str) -> bool {
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), windows::Win32::System::Registry::RRF_RT_REG_SZ, None, None, Some(&mut size)) }.is_ok()
}

/// A DWORD under HKLM.
pub fn local_machine_dword(path: &str, name: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) }.ok().ok()?;
    Some(v)
}

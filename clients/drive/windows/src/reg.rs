//! The little of the registry this app uses, under HKCU: strings, expandable strings and DWORDs.
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::logic::RegValue;

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Sets a value under HKCU (`name`: `None` is the key's default value), making the key.
pub fn set(path: &str, name: Option<&str>, value: &RegValue) -> Result<(), String> {
    let (kind, data) = match value {
        RegValue::Str(s) => (REG_SZ, wide(s)),
        RegValue::Expand(s) => (REG_EXPAND_SZ, wide(s)),
        RegValue::Dword(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
    };
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None).ok().map_err(|e| e.message())?;
        let name = name.map(HSTRING::from);
        let r = RegSetValueExW(key, name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())), None, kind, Some(&data));
        let _ = RegCloseKey(key);
        r.ok().map_err(|e| e.message())
    }
}

/// Sets a string value under HKCU.
pub fn set_string(path: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    set(path, name, &RegValue::Str(value.to_string()))
}

/// Deletes a key and everything under it, under HKCU (a missing key is fine).
pub fn delete_tree(path: &str) {
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) };
}

/// Deletes one value under HKCU (a missing one is fine).
pub fn delete_value(path: &str, name: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name)) };
}

/// Whether a string value exists under HKCU.
pub fn has_value(path: &str, name: &str) -> bool {
    let mut size = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ, None, None, Some(&mut size)) }.is_ok()
}

//! The refresh token and the app password in Windows' Credential Manager: generic credentials
//! "OwnWing Drive/refresh" and "OwnWing Drive/app-password", for this Windows user only.
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};
use windows::core::{HSTRING, PWSTR};

use crate::account::{Error, Secrets};

pub struct CredStore;

fn target(name: &str) -> String {
    format!("OwnWing Drive/{name}")
}

impl Secrets for CredStore {
    fn get(&self, name: &str) -> Option<String> {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            CredReadW(&HSTRING::from(target(name)), CRED_TYPE_GENERIC, None, &mut p).ok()?;
            let c = &*p;
            let bytes = if c.CredentialBlob.is_null() { vec![] } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec() };
            CredFree(p as _);
            String::from_utf8(bytes).ok()
        }
    }

    fn set(&self, name: &str, value: &str) -> Result<(), Error> {
        let mut target: Vec<u16> = target(name).encode_utf16().chain([0]).collect();
        let mut user: Vec<u16> = "OwnWing Drive".encode_utf16().chain([0]).collect();
        let mut blob = value.as_bytes().to_vec();
        let c = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            LastWritten: FILETIME::default(),
            ..Default::default()
        };
        unsafe { CredWriteW(&c, 0) }.map_err(|e| Error::Store(e.message()))
    }

    fn delete(&self, name: &str) {
        let _ = unsafe { CredDeleteW(&HSTRING::from(target(name)), CRED_TYPE_GENERIC, None) };
    }
}

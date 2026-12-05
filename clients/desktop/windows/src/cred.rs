//! The refresh token in Windows' Credential Manager (a generic credential per OwnWing address,
//! this Windows user only).
use ownwing_sync::Result;
use ownwing_sync::auth::SecretStore;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};
use windows::core::{HSTRING, PWSTR};

pub struct CredStore {
    /// "OwnWing:<OwnWing ID address>"
    prefix: String,
}

impl CredStore {
    pub fn new(id_url: &str) -> Self {
        CredStore { prefix: format!("OwnWing:{id_url}") }
    }

    fn target(&self, key: &str) -> HSTRING {
        HSTRING::from(format!("{}:{key}", self.prefix))
    }
}

impl SecretStore for CredStore {
    fn get(&self, key: &str) -> Option<String> {
        let target = self.target(key);
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            CredReadW(&target, CRED_TYPE_GENERIC, None, &mut p).ok()?;
            let c = &*p;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
            CredFree(p as _);
            String::from_utf8(bytes).ok()
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        let mut target: Vec<u16> = format!("{}:{key}", self.prefix).encode_utf16().chain([0]).collect();
        let mut user: Vec<u16> = "OwnWing".encode_utf16().chain([0]).collect();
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
        unsafe { CredWriteW(&c, 0) }.map_err(|e| ownwing_sync::Error::Io(std::io::Error::other(e.to_string())))
    }

    fn delete(&self, key: &str) -> Result<()> {
        let _ = unsafe { CredDeleteW(&self.target(key), CRED_TYPE_GENERIC, None) };
        Ok(())
    }
}

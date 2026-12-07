//! The OwnWing app signed in on each iPhone, iPad or Mac: a device session (`d_<id>`) that its
//! rotating refresh tokens (`grants.rs`) and access tokens name. Listed and revocable at
//! ownwing.example.com; signing one out ends its tokens.
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::env::now_ms;
use crate::token::random_b64;
use crate::lang::t;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub expires_at: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub last_used_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub revoked_at: Option<u64>,
    /// what opens the app on this phone, as the phone reports it: "faceid", "touchid", "opticid"
    /// or "passcode" (the iPhone's own); shown on the account page
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub unlock: Option<String>,
    /// the phone keeps the OwnWing passcode behind its Face ID, so it signs in again with Face ID
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub face_sign_in: bool,
    /// "iphone", "ipad", "mac" (the app on a Mac, or the Mac sync app), "windows" (the Windows sync app)
    /// or "android"; older records only have a name
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub kind: Option<String>,
    /// whose phone it is (`users.rs`)
    #[serde(default = "owner")]
    pub sub: String,
    /// its Secure Enclave public key for step-up (P-256, X9.63, base64url), registered with the passcode
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub step_up_key: Option<String>,
    /// the App Attest key that proved the step-up key came from the genuine app (`attest.rs`)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub app_attest: Option<crate::attest::AttestedKey>,
}

fn owner() -> String {
    crate::users::OWNER.to_string()
}

/// The kinds a native app may report.
pub const KINDS: [&str; 5] = ["iphone", "ipad", "mac", "windows", "android"];

impl Device {
    pub fn kind(&self) -> &str {
        match &self.kind {
            Some(k) => k,
            None if self.name.contains("iPad") => "ipad",
            None => "iphone",
        }
    }
}

/// The unlock methods a phone may report.
pub const UNLOCKS: [&str; 4] = ["faceid", "touchid", "opticid", "passcode"];

pub struct Devices {
    file: PathBuf,
    lock: Mutex<()>,
}


impl Devices {
    pub fn new(dir: &str) -> Self {
        Devices { file: PathBuf::from(dir).join("devices.json"), lock: Mutex::new(()) }
    }

    /// Opens devices.json at start. A record that carries a `tokenHash` belongs to a phone that
    /// signed in with a long-lived token of its own, which nothing accepts any more: it is signed
    /// out here (its phone shows the sign-in screen and signs in with the native flow), and the
    /// hash leaves the file. Returns how many were signed out.
    pub fn open(dir: &str) -> anyhow::Result<(Self, usize)> {
        let d = Devices::new(dir);
        let n = d.retire_token_records()?;
        Ok((d, n))
    }

    fn retire_token_records(&self) -> anyhow::Result<usize> {
        let _g = self.lock.lock().unwrap();
        let Ok(text) = std::fs::read_to_string(&self.file) else { return Ok(0) };
        let Ok(Value::Array(raw)) = serde_json::from_str::<Value>(&text) else { return Ok(0) };
        if !raw.iter().any(|r| r.get("tokenHash").is_some()) {
            return Ok(0);
        }
        let held: Vec<&str> = raw
            .iter()
            .filter(|r| r.get("tokenHash").and_then(Value::as_str).is_some_and(|h| !h.is_empty()))
            .filter_map(|r| r.get("id").and_then(Value::as_str))
            .collect();
        let now = now_ms();
        let mut all = self.load();
        let mut n = 0;
        for d in all.iter_mut().filter(|d| held.contains(&d.id.as_str()) && d.revoked_at.is_none()) {
            d.revoked_at = Some(now);
            n += 1;
        }
        self.save(&all)?;
        Ok(n)
    }

    fn load(&self) -> Vec<Device> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, all: &[Device]) -> anyhow::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = self.file.with_extension("json.tmp");
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.write_all(serde_json::to_string_pretty(all)?.as_bytes())?;
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }

    /// A device session for the native flow: its refresh-token family names it
    /// (`d_<id>`). Listed and revocable like any other; returns its id.
    pub fn create_session(&self, sub: &str, name: &str, kind: Option<&str>, expires_at: u64) -> anyhow::Result<String> {
        let _g = self.lock.lock().unwrap();
        let id = random_b64(6).replace(['-', '_'], "x");
        let now = now_ms();
        let mut all = self.load();
        all.retain(|x| x.revoked_at.is_none() || now - x.revoked_at.unwrap_or(0) < 30 * 86_400_000);
        all.push(Device {
            id: id.clone(),
            name: name.chars().take(60).collect::<String>().trim().to_string(),
            created_at: now,
            expires_at,
            last_used_at: Some(now),
            revoked_at: None,
            unlock: None,
            face_sign_in: false,
            kind: kind.filter(|k| KINDS.contains(k)).map(str::to_string),
            sub: sub.to_string(),
            step_up_key: None,
            app_attest: None,
        });
        self.save(&all)?;
        Ok(id)
    }

    /// A live device session (signed in, not expired), with its last use recorded.
    pub fn alive(&self, id: &str) -> Option<Device> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let now = now_ms();
        let i = all.iter().position(|d| d.id == id && d.revoked_at.is_none() && d.expires_at > now)?;
        if all[i].last_used_at.is_none_or(|t| now - t > 60_000) {
            all[i].last_used_at = Some(now);
            let _ = self.save(&all);
        }
        Some(all[i].clone())
    }

    /// Registers (or forgets) a device's step-up key; a new key has no attestation yet.
    pub fn set_step_up_key(&self, id: &str, key: Option<&str>) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let Some(d) = all.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) else { anyhow::bail!(t("err.no_such_device", "No such device.", &[])) };
        if d.step_up_key.as_deref() != key {
            d.app_attest = None;
        }
        d.step_up_key = key.map(str::to_string);
        self.save(&all)
    }

    /// Registers a device's step-up key with the App Attest key that vouched for it, if any (`attest.rs`).
    pub fn set_step_up_key_attested(&self, id: &str, key: &str, attest: Option<crate::attest::AttestedKey>) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let Some(d) = all.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) else { anyhow::bail!(t("err.no_such_device", "No such device.", &[])) };
        d.step_up_key = Some(key.to_string());
        d.app_attest = attest;
        self.save(&all)
    }

    #[cfg(test)]
    pub fn all_for_test(&self) -> Vec<Device> {
        self.load()
    }

    /// Whose device this is (signed out or not).
    pub fn owner_of(&self, id: &str) -> Option<String> {
        self.load().into_iter().find(|d| d.id == id).map(|d| d.sub)
    }

    /// This person's signed-in apps.
    pub fn list(&self, sub: &str) -> Value {
        Value::Array(
            self.load()
                .into_iter()
                .filter(|d| d.revoked_at.is_none() && d.sub == sub)
                .map(|d| json!({ "id": d.id, "name": d.name, "kind": d.kind(), "createdAt": d.created_at, "expiresAt": d.expires_at, "lastUsedAt": d.last_used_at, "unlock": d.unlock, "faceSignIn": d.face_sign_in, "stepUp": d.step_up_key.is_some() }))
                .collect(),
        )
    }

    /// Records how a phone opens and signs in (it reports this itself). Unknown methods are ignored.
    pub fn set_security(&self, id: &str, unlock: Option<&str>, face_sign_in: Option<bool>) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let Some(d) = all.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) else { return Ok(()) };
        let mut changed = false;
        if let Some(u) = unlock.filter(|u| UNLOCKS.contains(u)) {
            changed |= d.unlock.as_deref() != Some(u);
            d.unlock = Some(u.to_string());
        }
        if let Some(f) = face_sign_in {
            changed |= d.face_sign_in != f;
            d.face_sign_in = f;
        }
        if changed {
            self.save(&all)?;
        }
        Ok(())
    }

    pub fn revoke(&self, id: &str) -> anyhow::Result<bool> {
        self.revoke_where(|d| d.id == id)
    }

    /// Signs out one of this person's apps.
    pub fn revoke_for(&self, id: &str, sub: &str) -> anyhow::Result<bool> {
        self.revoke_where(|d| d.id == id && d.sub == sub)
    }

    /// Signs out every app of this person; returns how many.
    pub fn revoke_all(&self, sub: &str) -> anyhow::Result<usize> {
        let n = self.load().iter().filter(|d| d.sub == sub && d.revoked_at.is_none()).count();
        self.revoke_where(|d| d.sub == sub)?;
        Ok(n)
    }

    fn revoke_where(&self, pick: impl Fn(&Device) -> bool) -> anyhow::Result<bool> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let mut hit = false;
        for d in all.iter_mut().filter(|d| pick(d) && d.revoked_at.is_none()) {
            d.revoked_at = Some(now_ms());
            hit = true;
        }
        if hit {
            self.save(&all)?;
        }
        Ok(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (Devices, PathBuf) {
        let dir = std::env::temp_dir().join(format!("hid-devices-{}", random_b64(6).replace(['-', '_'], "x")));
        (Devices::new(dir.to_str().unwrap()), dir)
    }

    #[test]
    fn records_holding_a_token_are_signed_out_on_open() {
        let (_, dir) = store();
        std::fs::create_dir_all(&dir).unwrap();
        let far = now_ms() + 86_400_000;
        let rec = |id: &str, hash: &str| json!({ "id": id, "tokenHash": hash, "name": "iPhone", "createdAt": 1, "expiresAt": far, "sub": "owner" });
        let old = json!([rec("tokenPhone", "c2hhMjU2"), rec("refreshPhone", "")]);
        std::fs::write(dir.join("devices.json"), old.to_string()).unwrap();
        let (d, n) = Devices::open(dir.to_str().unwrap()).unwrap();
        assert_eq!(n, 1);
        assert!(d.alive("tokenPhone").is_none(), "a phone holding a token is signed out");
        assert!(d.alive("refreshPhone").is_some(), "a refresh-token session stays");
        assert_eq!(d.list("owner").as_array().unwrap().len(), 1);
        let text = std::fs::read_to_string(dir.join("devices.json")).unwrap();
        assert!(!text.contains("tokenHash") && !text.contains("c2hhMjU2"), "the hash leaves the file");
        // a second start finds nothing to do
        assert_eq!(Devices::open(dir.to_str().unwrap()).unwrap().1, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sessions_are_recorded_listed_and_revoked() {
        let (d, dir) = store();
        let far = now_ms() + 86_400_000;
        let id = d.create_session("owner", "iPhone", Some("iphone"), far).unwrap();
        let ipad = d.create_session("owner", "Alex's iPad", Some("ipad"), far).unwrap();
        let toaster = d.create_session("owner", "Toaster", Some("toaster"), far).unwrap();
        let sam = d.create_session("u_abcdefgh23", "iPhone", Some("iphone"), far).unwrap();
        assert_eq!(d.alive(&sam).unwrap().sub, "u_abcdefgh23");
        assert_eq!(d.list("u_abcdefgh23").as_array().unwrap().len(), 1);
        assert!(!d.revoke_for(&sam, "owner").unwrap(), "nobody signs out another person's phone");
        assert_eq!(d.revoke_all("u_abcdefgh23").unwrap(), 1);
        assert!(d.alive(&sam).is_none());
        assert!(d.alive(&id).is_some());
        d.set_security(&id, Some("faceid"), Some(true)).unwrap();
        let l = d.list("owner");
        assert_eq!(l[0]["unlock"], "faceid");
        assert_eq!(l[0]["faceSignIn"], true);
        // the kind is kept; an unknown kind is dropped, and the name tells
        assert_eq!(l[1]["kind"], "ipad");
        assert_eq!(l[2]["kind"], "iphone");
        assert_eq!(d.alive(&toaster).unwrap().kind(), "iphone");
        d.revoke(&ipad).unwrap();
        // an unknown method is ignored, the rest still applies
        d.set_security(&id, Some("retina"), Some(false)).unwrap();
        let l = d.list("owner");
        assert_eq!(l[0]["unlock"], "faceid");
        assert_eq!(l[0]["faceSignIn"], false);
        assert_eq!(l[0]["stepUp"], false);
        d.set_step_up_key(&id, Some("key")).unwrap();
        assert_eq!(d.list("owner")[0]["stepUp"], true);
        assert!(d.revoke(&id).unwrap());
        assert!(d.alive(&id).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

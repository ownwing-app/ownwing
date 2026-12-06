//! The browsers signed in to OwnWing ID. Each OwnWing ID cookie names one of these records, so the
//! account page (and the phone) can list every browser with its device and sign one out; a cookie
//! whose record is gone or signed out stops working at once.
use std::path::PathBuf;
use std::sync::Mutex;

use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::env::now_ms;
use crate::token::random_b64;

/// The kinds of device a browser (or a phone app, or a passkey) can be on.
pub const KINDS: [&str; 8] = ["iphone", "ipad", "mac", "windows", "android", "linux", "chromeos", "other"];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Browser {
    pub id: String,
    /// one of `KINDS`
    pub device: String,
    /// "Safari", "Chrome", "Firefox", "Edge", or "Browser"
    pub browser: String,
    /// how it signed in: "passkey" or "passcode"
    pub amr: String,
    pub created_at: u64,
    pub expires_at: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub last_used_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub revoked_at: Option<u64>,
    /// who signed in here (`users.rs`)
    #[serde(default = "owner")]
    pub sub: String,
}

fn owner() -> String {
    crate::users::OWNER.to_string()
}

pub struct Browsers {
    file: PathBuf,
    lock: Mutex<()>,
}

/// The device a request comes from: the page's own hint when it gives a known one (Safari on an iPad
/// says "Macintosh", only the page can tell), otherwise the User-Agent.
pub fn device_of(headers: &HeaderMap, hint: Option<&str>) -> String {
    if let Some(h) = hint.filter(|h| KINDS.contains(h)) {
        return h.to_string();
    }
    let ua = user_agent(headers);
    let kind = if ua.contains("iPhone") || ua.contains("iPod") {
        "iphone"
    } else if ua.contains("iPad") {
        "ipad"
    } else if ua.contains("Android") {
        "android"
    } else if ua.contains("Macintosh") || ua.contains("Mac OS X") {
        "mac"
    } else if ua.contains("Windows") {
        "windows"
    } else if ua.contains("CrOS") {
        "chromeos"
    } else if ua.contains("Linux") || ua.contains("X11") {
        "linux"
    } else {
        "other"
    };
    kind.to_string()
}

pub fn browser_of(headers: &HeaderMap) -> String {
    let ua = user_agent(headers);
    let name = if ua.contains("Edg/") || ua.contains("EdgiOS") || ua.contains("EdgA") {
        "Edge"
    } else if ua.contains("Firefox/") || ua.contains("FxiOS") {
        "Firefox"
    } else if ua.contains("OPR/") {
        "Opera"
    } else if ua.contains("Chrome/") || ua.contains("CriOS") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Browser"
    };
    name.to_string()
}

fn user_agent(headers: &HeaderMap) -> &str {
    headers.get("user-agent").and_then(|v| v.to_str().ok()).unwrap_or("")
}

impl Browsers {
    pub fn new(dir: &str) -> Self {
        Browsers { file: PathBuf::from(dir).join("browsers.json"), lock: Mutex::new(()) }
    }

    fn load(&self) -> Vec<Browser> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, all: &[Browser]) -> anyhow::Result<()> {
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

    /// A browser just signed in; returns its id (kept in its cookie).
    pub fn create(&self, sub: &str, device: &str, browser: &str, amr: &str, expires_at: u64) -> anyhow::Result<String> {
        let _g = self.lock.lock().unwrap();
        let id = random_b64(9).replace(['-', '_'], "x");
        let now = now_ms();
        let mut all = self.load();
        // forget the long gone: expired, or signed out a month ago
        all.retain(|b| b.expires_at > now && b.revoked_at.is_none_or(|r| now - r < 30 * 86_400_000));
        all.push(Browser {
            id: id.clone(),
            device: device.to_string(),
            browser: browser.to_string(),
            amr: amr.to_string(),
            created_at: now,
            expires_at,
            last_used_at: Some(now),
            revoked_at: None,
            sub: sub.to_string(),
        });
        self.save(&all)?;
        Ok(id)
    }

    /// Who is signed in on a live browser record, with its last use recorded (at most once a minute).
    pub fn check(&self, id: &str) -> Option<String> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let now = now_ms();
        let i = all.iter().position(|b| b.id == id && b.revoked_at.is_none() && b.expires_at > now)?;
        if all[i].last_used_at.is_none_or(|t| now - t > 60_000) {
            all[i].last_used_at = Some(now);
            let _ = self.save(&all);
        }
        Some(all[i].sub.clone())
    }

    /// Whose browser record this is (signed out or not).
    pub fn owner_of(&self, id: &str) -> Option<String> {
        self.load().into_iter().find(|b| b.id == id).map(|b| b.sub)
    }

    /// This person's signed-in browsers.
    pub fn list(&self, sub: &str) -> Value {
        let now = now_ms();
        Value::Array(
            self.load()
                .into_iter()
                .filter(|b| b.revoked_at.is_none() && b.expires_at > now && b.sub == sub)
                .map(|b| json!({ "id": b.id, "device": b.device, "browser": b.browser, "amr": b.amr, "createdAt": b.created_at, "expiresAt": b.expires_at, "lastUsedAt": b.last_used_at }))
                .collect(),
        )
    }

    pub fn revoke(&self, id: &str) -> anyhow::Result<bool> {
        self.revoke_where(|b| b.id == id)
    }

    /// Signs out one of this person's browsers.
    pub fn revoke_for(&self, id: &str, sub: &str) -> anyhow::Result<bool> {
        self.revoke_where(|b| b.id == id && b.sub == sub)
    }

    /// Signs out every browser of this person; returns how many.
    pub fn revoke_all(&self, sub: &str) -> anyhow::Result<usize> {
        let n = self.load().iter().filter(|b| b.sub == sub && b.revoked_at.is_none()).count();
        self.revoke_where(|b| b.sub == sub)?;
        Ok(n)
    }

    fn revoke_where(&self, pick: impl Fn(&Browser) -> bool) -> anyhow::Result<bool> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let mut hit = false;
        for b in all.iter_mut().filter(|b| pick(b) && b.revoked_at.is_none()) {
            b.revoked_at = Some(now_ms());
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
    use axum::http::HeaderValue;

    fn ua(s: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert("user-agent", HeaderValue::from_str(s).unwrap());
        h
    }

    #[test]
    fn devices_and_browsers_from_the_user_agent() {
        let iphone = ua("Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1");
        assert_eq!((device_of(&iphone, None).as_str(), browser_of(&iphone).as_str()), ("iphone", "Safari"));
        let mac = ua("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36");
        assert_eq!((device_of(&mac, None).as_str(), browser_of(&mac).as_str()), ("mac", "Chrome"));
        // Safari on an iPad looks like a Mac; the page's hint wins, an unknown hint doesn't
        assert_eq!(device_of(&mac, Some("ipad")), "ipad");
        assert_eq!(device_of(&mac, Some("toaster")), "mac");
        let win = ua("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36 Edg/142.0.0.0");
        assert_eq!((device_of(&win, None).as_str(), browser_of(&win).as_str()), ("windows", "Edge"));
        let fx = ua("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0");
        assert_eq!((device_of(&fx, None).as_str(), browser_of(&fx).as_str()), ("linux", "Firefox"));
        assert_eq!(device_of(&HeaderMap::new(), None), "other");
    }

    #[test]
    fn create_check_list_revoke() {
        let dir = std::env::temp_dir().join(format!("hid-browsers-{}", random_b64(6).replace(['-', '_'], "x")));
        let b = Browsers::new(dir.to_str().unwrap());
        let exp = now_ms() + 86_400_000;
        let id = b.create("owner", "mac", "Safari", "passkey", exp).unwrap();
        let other = b.create("owner", "ipad", "Safari", "passcode", exp).unwrap();
        let sam = b.create("u_abcdefgh23", "iphone", "Safari", "passcode", exp).unwrap();
        assert_eq!(b.check(&id).as_deref(), Some("owner"));
        assert_eq!(b.check(&sam).as_deref(), Some("u_abcdefgh23"));
        assert_eq!(b.list("owner").as_array().unwrap().len(), 2);
        assert_eq!(b.list("u_abcdefgh23").as_array().unwrap().len(), 1);
        assert_eq!(b.list("owner")[0]["device"], "mac");
        assert!(!b.revoke_for(&sam, "owner").unwrap(), "nobody signs out another person's browser");
        assert!(b.revoke(&other).unwrap());
        assert!(b.check(&other).is_none(), "a signed-out browser stops working");
        assert!(!b.revoke(&other).unwrap());
        assert!(b.check("nope").is_none());
        assert_eq!(b.list("owner").as_array().unwrap().len(), 1);
        assert_eq!(b.revoke_all("u_abcdefgh23").unwrap(), 1);
        assert!(b.check(&sam).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

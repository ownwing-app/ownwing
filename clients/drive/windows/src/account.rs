//! OwnWing's side of the sign-in, with no Windows in it (packages/contracts/auth/README.md):
//!
//! 1. `begin`: a PKCE verifier and a state; the app opens `SignIn::url` in the browser.
//! 2. `Api::complete`: the callback's code traded at `/oauth/token` (this PC becomes a device in the
//!    person's devices), then Files' address from `/api/apps`, then an app password for Files
//!    (`/api/account/app-passwords`, which needs the fresh sign-in).
//! 3. `Api::refresh`: at every start, the rotating refresh token for a new one (keeps the device
//!    session alive; OwnWing ends it after 60 days unused).
//! 4. `Api::sign_out`: the app password revoked, the refresh token revoked, the secrets forgotten.
use std::collections::HashMap;
use std::sync::Arc;

use crate::http::{Request, Response, Transport};
use crate::logic::{self, CLIENT_ID};
use crate::words::{t, tf};

pub const REFRESH: &str = "refresh";
pub const APP_PASSWORD: &str = "app-password";

#[derive(Debug)]
pub enum Error {
    /// The network, or TLS (the reason, in English: for the tooltip).
    Network(String),
    /// OwnWing refused (its sentence).
    Http(String),
    /// The refresh token is no longer good: signed out elsewhere.
    SignedOut,
    /// The browser sign-in went wrong (or was refused).
    SignIn(String),
    /// This account has no Files.
    NoFiles,
    /// The address isn't an OwnWing.
    NotOwnWing,
    /// The secret store said no.
    Store(String),
}

impl Error {
    /// A sentence for the person.
    pub fn describe(&self) -> String {
        match self {
            Error::Network(e) => tf("drive.error.network", "Can't reach OwnWing: {error}", &[("error", e)]),
            Error::Http(m) => m.clone(),
            Error::SignedOut => t("drive.status.signedout", "Not signed in"),
            Error::SignIn(m) => m.clone(),
            Error::NoFiles => t("drive.error.nofiles", "Files isn't on for your account."),
            Error::NotOwnWing => t("drive.error.notownwing", "That address isn't an OwnWing."),
            Error::Store(e) => tf("drive.error.store", "Can't keep your sign-in on this PC: {error}", &[("error", e)]),
        }
    }
}

/// Where the secrets are kept: Windows' Credential Manager (`cred.rs`); a map in the tests.
pub trait Secrets: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> Result<(), Error>;
    fn delete(&self, name: &str);
}

#[cfg(test)]
#[derive(Default)]
pub struct MemorySecrets(std::sync::Mutex<HashMap<String, String>>);

#[cfg(test)]
impl Secrets for MemorySecrets {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().unwrap().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), Error> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
    fn delete(&self, name: &str) {
        self.0.lock().unwrap().remove(name);
    }
}

/// A sign-in under way: the address to open, and what the callback must match.
#[derive(Clone, Debug)]
pub struct SignIn {
    pub url: String,
    pub redirect_uri: String,
    state: String,
    verifier: String,
    issuer: String,
}

/// Starts a sign-in at OwnWing (`address`: `https://ownwing.example.com`).
pub fn begin(address: &str, redirect_uri: &str) -> SignIn {
    let issuer = address.trim_end_matches('/').to_string();
    let verifier = logic::random(32);
    let state = logic::random(16);
    SignIn { url: logic::authorize_url(&issuer, redirect_uri, &state, &verifier), redirect_uri: redirect_uri.into(), state, verifier, issuer }
}

impl SignIn {
    /// The code in the callback address, once its state (and issuer, when sent) are this sign-in's.
    pub fn code(&self, callback: &str) -> Result<String, Error> {
        let u = url::Url::parse(callback).map_err(|e| Error::SignIn(e.to_string()))?;
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        if q.get("state") != Some(&self.state) {
            return Err(Error::SignIn(t("drive.error.state", "The sign-in didn't match; try again.")));
        }
        if let Some(iss) = q.get("iss")
            && iss.trim_end_matches('/') != self.issuer
        {
            return Err(Error::SignIn(t("drive.error.state", "The sign-in didn't match; try again.")));
        }
        if let Some(e) = q.get("error") {
            return Err(Error::SignIn(q.get("error_description").cloned().unwrap_or_else(|| e.clone())));
        }
        q.get("code").cloned().ok_or_else(|| Error::SignIn(t("drive.error.nocode", "OwnWing didn't send a code.")))
    }
}

/// What a finished sign-in gives: to save in the settings.
#[derive(Debug, PartialEq, Eq)]
pub struct Linked {
    pub username: String,
    pub files_url: String,
    pub app_password_id: String,
}

pub struct Api {
    http: Arc<dyn Transport>,
    secrets: Arc<dyn Secrets>,
}

impl Api {
    pub fn new(http: Arc<dyn Transport>, secrets: Arc<dyn Secrets>) -> Self {
        Api { http, secrets }
    }

    pub fn secrets(&self) -> &dyn Secrets {
        self.secrets.as_ref()
    }

    /// Whether a refresh token is kept.
    pub fn has_session(&self) -> bool {
        self.secrets.get(REFRESH).is_some()
    }

    /// Whether `address` answers like an OwnWing (`/.well-known/openid-configuration`, 200 and JSON).
    pub fn check_address(&self, address: &str) -> Result<(), Error> {
        let r = self.http.send(Request::new("GET", format!("{address}/.well-known/openid-configuration")))?;
        if r.ok() && r.json().is_object() && r.json().get("authorization_endpoint").is_some() { Ok(()) } else { Err(Error::NotOwnWing) }
    }

    fn token(&self, address: &str, pairs: &[(&str, &str)]) -> Result<Response, Error> {
        let r = self.http.send(Request::new("POST", format!("{address}/oauth/token")).form(pairs))?;
        if r.ok() {
            return Ok(r);
        }
        if (r.status == 400 || r.status == 401) && r.json()["error"] == "invalid_grant" {
            return Err(Error::SignedOut);
        }
        Err(Error::Http(r.message()))
    }

    /// The access token for the refresh token kept (and the new refresh token kept, before anything
    /// else: it rotates). `SignedOut` when there is none or OwnWing refuses it (the secrets go).
    pub fn refresh(&self, address: &str) -> Result<String, Error> {
        let rt = self.secrets.get(REFRESH).ok_or(Error::SignedOut)?;
        match self.token(address, &[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", &rt)]) {
            Ok(r) => {
                let v = r.json();
                if let Some(next) = v["refresh_token"].as_str() {
                    self.secrets.set(REFRESH, next)?;
                }
                v["access_token"].as_str().map(str::to_string).ok_or_else(|| Error::Http("no access token".into()))
            }
            Err(Error::SignedOut) => {
                self.secrets.delete(REFRESH);
                self.secrets.delete(APP_PASSWORD);
                Err(Error::SignedOut)
            }
            Err(e) => Err(e),
        }
    }

    /// Trades the callback's code for this device's tokens, finds Files, makes the app password.
    /// Everything is kept in `secrets`; on a failure after the tokens, the device is signed out again.
    pub fn complete(&self, address: &str, s: &SignIn, callback: &str, device: &str) -> Result<Linked, Error> {
        let code = s.code(callback)?;
        let r = self
            .token(
                address,
                &[
                    ("grant_type", "authorization_code"),
                    ("client_id", CLIENT_ID),
                    ("code", &code),
                    ("redirect_uri", &s.redirect_uri),
                    ("code_verifier", &s.verifier),
                    ("device_name", device),
                    ("device_kind", "windows"),
                ],
            )
            .map_err(|e| match e {
                Error::SignedOut => Error::SignIn(t("drive.error.coderefused", "OwnWing didn't accept the sign-in; try again.")),
                e => e,
            })?;
        let v = r.json();
        let (Some(access), Some(refresh)) = (v["access_token"].as_str(), v["refresh_token"].as_str()) else {
            return Err(Error::Http("no tokens".into()));
        };
        self.secrets.set(REFRESH, refresh)?;
        match self.link(address, access, device) {
            Ok(l) => Ok(l),
            Err(e) => {
                let _ = self.http.send(Request::new("POST", format!("{address}/oauth/revoke")).form(&[("client_id", CLIENT_ID), ("token", refresh)]));
                self.secrets.delete(REFRESH);
                self.secrets.delete(APP_PASSWORD);
                Err(e)
            }
        }
    }

    fn link(&self, address: &str, access: &str, device: &str) -> Result<Linked, Error> {
        let apps = self.http.send(Request::new("GET", format!("{address}/api/apps")).bearer(access))?;
        if !apps.ok() {
            return Err(Error::Http(apps.message()));
        }
        let files_url = apps.json()["data"]["apps"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == "files"))
            .and_then(|x| x["url"].as_str())
            .map(|u| u.trim_end_matches('/').to_string())
            .ok_or(Error::NoFiles)?;
        let body = serde_json::json!({ "name": logic::app_password_name(device), "apps": { "files": "write" } });
        let r = self.http.send(Request::new("POST", format!("{address}/api/account/app-passwords")).bearer(access).json(&body))?;
        if !r.ok() {
            return Err(Error::Http(r.message()));
        }
        let d = &r.json()["data"];
        let (Some(password), Some(username), Some(id)) = (d["password"].as_str(), d["username"].as_str(), d["appPassword"]["id"].as_str()) else {
            return Err(Error::Http("no app password".into()));
        };
        self.secrets.set(APP_PASSWORD, password)?;
        Ok(Linked { username: username.into(), files_url, app_password_id: id.into() })
    }

    /// Signs this PC out: the app password and the refresh token go back to OwnWing, the secrets
    /// are forgotten whatever happens. `true` when OwnWing was told everything.
    pub fn sign_out(&self, address: &str, app_password_id: &str) -> bool {
        let mut told = true;
        match self.refresh(address) {
            Ok(access) => {
                if !app_password_id.is_empty() {
                    let r = self.http.send(Request::new("DELETE", format!("{address}/api/account/app-passwords")).bearer(&access).json(&serde_json::json!({ "id": app_password_id })));
                    told &= r.is_ok_and(|r| r.ok() || r.status == 404);
                }
                if let Some(rt) = self.secrets.get(REFRESH) {
                    let r = self.http.send(Request::new("POST", format!("{address}/oauth/revoke")).form(&[("client_id", CLIENT_ID), ("token", &rt)]));
                    told &= r.is_ok_and(|r| r.ok());
                }
            }
            // already signed out at OwnWing: the app password went with it
            Err(Error::SignedOut) => {}
            Err(_) => told = false,
        }
        self.secrets.delete(REFRESH);
        self.secrets.delete(APP_PASSWORD);
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type Handler = Box<dyn Fn(&Request) -> Option<(u16, serde_json::Value)> + Send + Sync>;

    struct Fake {
        log: Mutex<Vec<String>>,
        handler: Handler,
    }

    impl Transport for Fake {
        fn send(&self, req: Request) -> Result<Response, Error> {
            self.log.lock().unwrap().push(format!("{} {} {}", req.method, req.url, String::from_utf8_lossy(&req.body)));
            match (self.handler)(&req) {
                Some((status, v)) => Ok(Response { status, body: v.to_string().into_bytes() }),
                None => Err(Error::Network("down".into())),
            }
        }
    }

    const ID: &str = "https://ownwing.example.com";

    fn api(handler: Handler) -> (Api, Arc<Fake>, Arc<MemorySecrets>) {
        let fake = Arc::new(Fake { log: Mutex::new(vec![]), handler });
        let secrets = Arc::new(MemorySecrets::default());
        (Api::new(fake.clone(), secrets.clone()), fake, secrets)
    }

    fn body(req: &Request) -> String {
        String::from_utf8_lossy(&req.body).into_owned()
    }

    fn server() -> Handler {
        Box::new(|r| match (r.method, r.url.strip_prefix(ID).unwrap_or("")) {
            ("GET", "/.well-known/openid-configuration") => Some((200, serde_json::json!({ "authorization_endpoint": "x" }))),
            ("POST", "/oauth/token") if body(r).contains("authorization_code") => {
                assert!(body(r).contains("device_kind=windows") && body(r).contains("client_id=ownwing-drive") && body(r).contains("device_name=ALICE-PC"));
                Some((200, serde_json::json!({ "access_token": "acc1", "refresh_token": "ref1", "expires_in": 600 })))
            }
            ("POST", "/oauth/token") if body(r).contains("refresh_token=ref1") => Some((200, serde_json::json!({ "access_token": "acc2", "refresh_token": "ref2" }))),
            ("POST", "/oauth/token") => Some((400, serde_json::json!({ "error": "invalid_grant" }))),
            ("GET", "/api/apps") => Some((200, serde_json::json!({ "ok": true, "data": { "apps": [{ "id": "photos", "name": "Photos", "url": "https://photos.example.com" }, { "id": "files", "name": "Files", "url": "https://files.example.com/" }] } }))),
            ("POST", "/api/account/app-passwords") => Some((200, serde_json::json!({ "ok": true, "data": { "password": "abcd-efgh", "username": "alice", "appPassword": { "id": "ap_1" } } }))),
            ("DELETE", "/api/account/app-passwords") => Some((200, serde_json::json!({ "ok": true }))),
            ("POST", "/oauth/revoke") => Some((200, serde_json::json!({}))),
            _ => Some((404, serde_json::json!({ "ok": false, "error": "no" }))),
        })
    }

    fn signed_in() -> (Api, Arc<Fake>, Arc<MemorySecrets>) {
        let (api, fake, secrets) = api(server());
        let s = begin(ID, "http://127.0.0.1:5000/auth/callback");
        let cb = format!("http://127.0.0.1:5000/auth/callback?code=c1&state={}&iss={ID}", s.state);
        let l = api.complete(ID, &s, &cb, "ALICE-PC").unwrap();
        assert_eq!(l, Linked { username: "alice".into(), files_url: "https://files.example.com".into(), app_password_id: "ap_1".into() });
        (api, fake, secrets)
    }

    #[test]
    fn the_callback_is_checked() {
        let s = begin(ID, "http://127.0.0.1:5000/auth/callback");
        assert!(matches!(s.code("http://127.0.0.1:5000/auth/callback?code=c&state=nope"), Err(Error::SignIn(_))));
        assert!(matches!(s.code(&format!("http://x/?code=c&state={}&iss=https%3A%2F%2Fevil.example.com", s.state)), Err(Error::SignIn(_))));
        assert!(matches!(s.code(&format!("http://x/?error=access_denied&error_description=No&state={}", s.state)), Err(Error::SignIn(m)) if m == "No"));
        assert!(matches!(s.code(&format!("http://x/?state={}", s.state)), Err(Error::SignIn(_))));
        assert_eq!(s.code(&format!("http://x/?code=c1&state={}&iss={ID}%2F", s.state)).unwrap(), "c1");
    }

    #[test]
    fn address_check() {
        let (api, ..) = api(server());
        assert!(api.check_address(ID).is_ok());
        assert!(matches!(api.check_address("https://example.org"), Err(Error::NotOwnWing)));
        let (down, ..) = self::api(Box::new(|_| None));
        assert!(matches!(down.check_address(ID), Err(Error::Network(_))));
    }

    #[test]
    fn signing_in_keeps_the_secrets_and_finds_files() {
        let (_, fake, secrets) = signed_in();
        assert_eq!(secrets.get(REFRESH).as_deref(), Some("ref1"));
        assert_eq!(secrets.get(APP_PASSWORD).as_deref(), Some("abcd-efgh"));
        let log = fake.log.lock().unwrap();
        assert!(log.iter().any(|l| l.contains("POST https://ownwing.example.com/api/account/app-passwords") && l.contains("\"files\":\"write\"") && l.contains("ALICE-PC · OwnWing Drive")));
    }

    #[test]
    fn no_files_signs_the_device_out_again() {
        let (api, fake, secrets) = api(Box::new(|r| match r.url.as_str() {
            u if u.ends_with("/oauth/token") => Some((200, serde_json::json!({ "access_token": "a", "refresh_token": "r" }))),
            u if u.ends_with("/api/apps") => Some((200, serde_json::json!({ "data": { "apps": [{ "id": "photos", "url": "https://photos.example.com" }] } }))),
            _ => Some((200, serde_json::json!({}))),
        }));
        let s = begin(ID, "http://127.0.0.1:5000/auth/callback");
        let cb = format!("http://x/?code=c1&state={}", s.state);
        assert!(matches!(api.complete(ID, &s, &cb, "PC"), Err(Error::NoFiles)));
        assert!(secrets.get(REFRESH).is_none());
        assert!(fake.log.lock().unwrap().iter().any(|l| l.contains("/oauth/revoke")));
    }

    #[test]
    fn refresh_rotates_and_a_refused_one_signs_out() {
        let (api, _, secrets) = signed_in();
        assert_eq!(api.refresh(ID).unwrap(), "acc2");
        assert_eq!(secrets.get(REFRESH).as_deref(), Some("ref2"));
        // ref2 isn't known to the fake: invalid_grant
        assert!(matches!(api.refresh(ID), Err(Error::SignedOut)));
        assert!(secrets.get(REFRESH).is_none() && secrets.get(APP_PASSWORD).is_none());
        assert!(!api.has_session());
    }

    #[test]
    fn sign_out_revokes_both_then_forgets() {
        let (api, fake, secrets) = signed_in();
        assert!(api.sign_out(ID, "ap_1"));
        let log = fake.log.lock().unwrap();
        let tail: Vec<&str> = log.iter().skip(3).map(String::as_str).collect();
        assert!(tail[0].starts_with("POST https://ownwing.example.com/oauth/token"), "{tail:?}");
        assert!(tail[1].starts_with("DELETE https://ownwing.example.com/api/account/app-passwords") && tail[1].contains("{\"id\":\"ap_1\"}"));
        assert!(tail[2].starts_with("POST https://ownwing.example.com/oauth/revoke") && tail[2].contains("token=ref2"));
        assert!(secrets.get(REFRESH).is_none() && secrets.get(APP_PASSWORD).is_none());
    }

    #[test]
    fn sign_out_forgets_even_when_unreachable() {
        let (api, _, secrets) = api(Box::new(|_| None));
        secrets.set(REFRESH, "r").unwrap();
        secrets.set(APP_PASSWORD, "p").unwrap();
        assert!(!api.sign_out(ID, "ap_1"));
        assert!(secrets.get(REFRESH).is_none() && secrets.get(APP_PASSWORD).is_none());
    }
}

//! OwnWing ID's sign-in for the desktop apps (packages/contracts/auth/README.md § The desktop apps).
//!
//! 1. `begin`: a PKCE verifier and a state; the app opens `SignIn::url` in the system browser
//!    (the Mac through ASWebAuthenticationSession and `ownwing-desktop://auth/callback`; Windows
//!    through a loopback listener on `http://127.0.0.1:<any port>/auth/callback`, RFC 8252).
//! 2. `Account::finish`: the callback's code, checked against the state, traded at `/oauth/token`
//!    with the verifier and the device's name; OwnWing ID makes a device session for it (listed in
//!    the person's devices, revocable like the phone) and answers a rotating refresh token, which goes
//!    straight to the OS's keychain (`SecretStore`). The access token lives in memory.
//! 3. `Account::module_token("files")`: Files' OwnWing token by token exchange, traded at Files'
//!    `/api/auth/phone` (`files.rs`), as the iPhone does.
//!
//! One refresh at a time: two with the same token would look like a stolen copy and end the session.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::http::{Request, Transport};
use crate::{Error, Result, now_ms};

/// The desktop apps' client id at OwnWing ID (a native, public client, like `ownwing-ios`).
pub const CLIENT_ID: &str = "ownwing-desktop";
/// The Mac's redirect (its URL scheme, caught by ASWebAuthenticationSession).
pub const MAC_REDIRECT: &str = "ownwing-desktop://auth/callback";
/// The loopback redirect as registered; the app adds the port it listens on (any port matches).
pub const LOOPBACK_REDIRECT: &str = "http://127.0.0.1/auth/callback";

const TOKEN_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
const TYPE_ACCESS: &str = "urn:ietf:params:oauth:token-type:access_token";
/// The keychain item that holds the refresh token.
pub const REFRESH_KEY: &str = "refresh_token";

/// Random bytes, base64url (PKCE verifiers, states).
pub fn random(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system's random source");
    URL_SAFE_NO_PAD.encode(b)
}

/// base64url(SHA-256(verifier)): the S256 challenge.
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The loopback redirect with the port the app listens on.
pub fn loopback_redirect(port: u16) -> String {
    format!("http://127.0.0.1:{port}/auth/callback")
}

/// A sign-in under way: the address to open, and what the callback must match.
#[derive(Clone, Debug)]
pub struct SignIn {
    pub url: String,
    pub redirect_uri: String,
    pub state: String,
    pub verifier: String,
    issuer: String,
}

/// Starts a sign-in at OwnWing ID (`id_url`: `https://id.<domain>`).
pub fn begin(id_url: &str, redirect_uri: &str) -> SignIn {
    let issuer = id_url.trim_end_matches('/').to_string();
    let verifier = random(32);
    let state = random(16);
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", "openid offline_access")
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge(&verifier))
        .append_pair("code_challenge_method", "S256")
        .finish();
    SignIn { url: format!("{issuer}/oauth/authorize?{q}"), redirect_uri: redirect_uri.into(), state, verifier, issuer }
}

impl SignIn {
    /// The code in the callback address, once its state (and issuer, when sent) are this sign-in's.
    pub fn code(&self, callback: &str) -> Result<String> {
        let u = url::Url::parse(callback).map_err(|e| Error::SignIn(e.to_string()))?;
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        if q.get("state") != Some(&self.state) {
            return Err(Error::SignIn("state mismatch".into()));
        }
        if let Some(iss) = q.get("iss")
            && iss.trim_end_matches('/') != self.issuer
        {
            return Err(Error::SignIn("issuer mismatch".into()));
        }
        if let Some(e) = q.get("error") {
            return Err(Error::SignIn(q.get("error_description").cloned().unwrap_or_else(|| e.clone())));
        }
        q.get("code").cloned().ok_or_else(|| Error::SignIn("no code".into()))
    }
}

/// Where the refresh token is kept: the Mac's keychain, Windows' Credential Manager (each app
/// implements it); `MemoryStore` in the tests.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
}

#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<()> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    expires_in: i64,
    refresh_token: Option<String>,
}

/// An app in OwnWing ID's launcher (`GET /api/apps`, packages/contracts/auth/apps.json).
#[derive(Deserialize, Clone, Debug)]
pub struct AppTile {
    pub id: String,
    pub name: String,
    pub url: String,
}

/// The signed-in person on this computer.
pub struct Account {
    pub id_url: String,
    http: Arc<dyn Transport>,
    store: Arc<dyn SecretStore>,
    /// (token, expires at ms); its lock is held through a refresh, so there is one at a time
    access: Mutex<Option<(String, i64)>>,
    /// a file locked through a refresh, for apps with two processes on one token (the Mac app
    /// and its File Provider): the second waits, then reads the token the first one stored
    lock: Option<std::path::PathBuf>,
}

impl Account {
    pub fn new(id_url: &str, http: Arc<dyn Transport>, store: Arc<dyn SecretStore>) -> Self {
        Account { id_url: id_url.trim_end_matches('/').into(), http, store, access: Mutex::new(None), lock: None }
    }

    /// Refreshes under a file lock as well (`lock`: a file both processes can open).
    pub fn with_lock(mut self, lock: std::path::PathBuf) -> Self {
        self.lock = Some(lock);
        self
    }

    pub fn signed_in(&self) -> bool {
        self.store.get(REFRESH_KEY).is_some()
    }

    fn token_request(&self, pairs: &[(&str, &str)]) -> Result<TokenAnswer> {
        let r = self.http.send(Request::new("POST", format!("{}/oauth/token", self.id_url)).form(pairs))?;
        if r.status == 400 || r.status == 401 {
            let v: serde_json::Value = r.json().unwrap_or_default();
            return Err(match v["error"].as_str() {
                Some("invalid_grant") => Error::SignedOut,
                _ => Error::Http { status: 400, message: v["error_description"].as_str().unwrap_or("refused").into() },
            });
        }
        r.ok_json()
    }

    /// Trades the callback's code for this device's tokens; the refresh token goes to the store.
    /// `device_kind`: `mac` or `windows` (how OwnWing ID lists the device).
    pub fn finish(&self, s: &SignIn, callback: &str, device_name: &str, device_kind: &str) -> Result<()> {
        let code = s.code(callback)?;
        let a = self
            .token_request(&[
                ("grant_type", "authorization_code"),
                ("client_id", CLIENT_ID),
                ("code", &code),
                ("redirect_uri", &s.redirect_uri),
                ("code_verifier", &s.verifier),
                ("device_name", device_name),
                ("device_kind", device_kind),
            ])
            .map_err(|e| match e {
                Error::SignedOut => Error::SignIn("code refused".into()),
                e => e,
            })?;
        let rt = a.refresh_token.ok_or_else(|| Error::Protocol("no refresh token".into()))?;
        self.store.set(REFRESH_KEY, &rt)?;
        *self.access.lock().unwrap() = Some((a.access_token, now_ms() + a.expires_in * 1000));
        Ok(())
    }

    /// A live access token: the one in memory, or a refresh (the new refresh token is stored
    /// before anything else). `SignedOut` when there is none, or OwnWing ID refuses it.
    pub fn access_token(&self) -> Result<String> {
        let mut g = self.access.lock().unwrap();
        if let Some((t, exp)) = g.as_ref()
            && *exp - 30_000 > now_ms()
        {
            return Ok(t.clone());
        }
        // another process may be refreshing the same token: wait for it, then read the new one
        let _file = match &self.lock {
            Some(p) => {
                let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(p)?;
                f.lock()?;
                Some(f)
            }
            None => None,
        };
        let rt = self.store.get(REFRESH_KEY).ok_or(Error::SignedOut)?;
        match self.token_request(&[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", &rt)]) {
            Ok(a) => {
                if let Some(next) = &a.refresh_token {
                    self.store.set(REFRESH_KEY, next)?;
                }
                *g = Some((a.access_token.clone(), now_ms() + a.expires_in * 1000));
                Ok(a.access_token)
            }
            Err(Error::SignedOut) => {
                *g = None;
                self.store.delete(REFRESH_KEY)?;
                Err(Error::SignedOut)
            }
            Err(e) => Err(e),
        }
    }

    /// Forgets the access token in memory (OwnWing ID restarted, say): the next call refreshes.
    pub fn invalidate(&self) {
        *self.access.lock().unwrap() = None;
    }

    /// A five-minute OwnWing token for an app (`audience` = its client id), by token exchange.
    pub fn module_token(&self, audience: &str) -> Result<String> {
        for attempt in 0..2 {
            let access = self.access_token()?;
            let pairs = [("grant_type", TOKEN_EXCHANGE), ("client_id", CLIENT_ID), ("subject_token", access.as_str()), ("subject_token_type", TYPE_ACCESS), ("audience", audience)];
            let r = self.http.send(Request::new("POST", format!("{}/oauth/token", self.id_url)).form(&pairs))?;
            if r.status == 400 && attempt == 0 {
                let v: serde_json::Value = r.json().unwrap_or_default();
                if v["error"] == "invalid_grant" {
                    // the access token is gone at OwnWing ID (a restart): refresh, once
                    self.invalidate();
                    continue;
                }
                return Err(Error::Http { status: 400, message: v["error_description"].as_str().unwrap_or("refused").into() });
            }
            let v: serde_json::Value = r.ok_json()?;
            return v["access_token"].as_str().map(str::to_string).ok_or_else(|| Error::Protocol("no access_token".into()));
        }
        Err(Error::SignedOut)
    }

    /// Every app this person may open, with its public address.
    pub fn apps(&self) -> Result<Vec<AppTile>> {
        let t = self.access_token()?;
        let v: serde_json::Value = self.http.send(Request::new("GET", format!("{}/api/apps", self.id_url)).header("authorization", format!("Bearer {t}")))?.ok_json()?;
        Ok(serde_json::from_value(v["data"]["apps"].clone())?)
    }

    /// Signs this computer out: the refresh token goes back to OwnWing ID (which ends the device
    /// session) and leaves the store, even when OwnWing ID can't be reached.
    pub fn sign_out(&self) -> Result<()> {
        if let Some(rt) = self.store.get(REFRESH_KEY) {
            let _ = self.http.send(Request::new("POST", format!("{}/oauth/revoke", self.id_url)).form(&[("client_id", CLIENT_ID), ("token", &rt)]));
        }
        *self.access.lock().unwrap() = None;
        self.store.delete(REFRESH_KEY)
    }
}

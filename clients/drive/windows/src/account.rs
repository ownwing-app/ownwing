//! OwnWing's side of the sign-in, with no Windows in it (packages/contracts/auth/README.md):
//!
//! 1. `begin`: a PKCE verifier and a state; the app opens `SignIn::url` in the browser.
//! 2. `Account::complete`: the callback's code traded at `/oauth/token` (this PC becomes a device in
//!    the person's devices; the rotating refresh token goes to the secret store, the access token
//!    stays in memory), then Files' address from `/api/apps`, then Files' session by token exchange
//!    (`sync/files.rs`), which says who the person is there.
//! 3. `Account::access_token`: the access token in memory, or a refresh (the new refresh token is
//!    kept before anything else: it rotates; OwnWing ends a device session unused for 60 days, and
//!    every sync pass keeps it alive). One refresh at a time: two with the same token would look
//!    like a stolen copy and end the session.
//! 4. `Account::module_token`: an app's OwnWing token by token exchange.
//! 5. `Account::sign_out`: the refresh token revoked (which ends this device's session), forgotten.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use crate::http::{Request, Transport};
use crate::logic::{self, CLIENT_ID, FILES_CLIENT_ID};
use crate::sync::files::Files;
use crate::words::t;
use crate::{Error, Result, now_ms};

pub const REFRESH: &str = "refresh";

const TOKEN_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
const TYPE_ACCESS: &str = "urn:ietf:params:oauth:token-type:access_token";

/// Where the secrets are kept: Windows' Credential Manager (`cred.rs`); a map in the tests.
pub trait Secrets: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> Result<()>;
    fn delete(&self, name: &str);
}

#[cfg(test)]
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<String, String>>);

#[cfg(test)]
impl Secrets for MemorySecrets {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().unwrap().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> Result<()> {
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
    pub state: String,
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
    pub fn code(&self, callback: &str) -> Result<String> {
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

/// Whether `address` answers like an OwnWing (`/.well-known/openid-configuration`, 200 and JSON).
pub fn check_address(http: &dyn Transport, address: &str) -> Result<()> {
    let r = http.send(Request::new("GET", format!("{address}/.well-known/openid-configuration")))?;
    let ok = r.status == 200;
    let v: serde_json::Value = r.json().unwrap_or_default();
    if ok && v.is_object() && v.get("authorization_endpoint").is_some() { Ok(()) } else { Err(Error::NotOwnWing) }
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    expires_in: i64,
    refresh_token: Option<String>,
}

/// What a finished sign-in gives: to save in the settings.
#[derive(Debug, PartialEq, Eq)]
pub struct Linked {
    pub username: String,
    pub files_url: String,
}

/// The signed-in person on this PC.
pub struct Account {
    pub address: String,
    http: Arc<dyn Transport>,
    secrets: Arc<dyn Secrets>,
    /// (token, expires at ms); its lock is held through a refresh, so there is one at a time
    access: Mutex<Option<(String, i64)>>,
}

impl Account {
    pub fn new(address: &str, http: Arc<dyn Transport>, secrets: Arc<dyn Secrets>) -> Self {
        Account { address: address.trim_end_matches('/').into(), http, secrets, access: Mutex::new(None) }
    }

    /// Whether a refresh token is kept.
    pub fn signed_in(&self) -> bool {
        self.secrets.get(REFRESH).is_some()
    }

    fn token_request(&self, pairs: &[(&str, &str)]) -> Result<TokenAnswer> {
        let r = self.http.send(Request::new("POST", format!("{}/oauth/token", self.address)).form(pairs))?;
        if r.status == 400 || r.status == 401 {
            let v: serde_json::Value = r.json().unwrap_or_default();
            return Err(match v["error"].as_str() {
                Some("invalid_grant") => Error::SignedOut,
                _ => Error::Http { status: 400, message: v["error_description"].as_str().unwrap_or("refused").into() },
            });
        }
        r.ok_json()
    }

    /// A live access token: the one in memory, or a refresh (the new refresh token is kept before
    /// anything else). `SignedOut` when there is none, or OwnWing refuses it (it is forgotten).
    pub fn access_token(&self) -> Result<String> {
        let mut g = self.access.lock().unwrap();
        if let Some((t, exp)) = g.as_ref()
            && *exp - 30_000 > now_ms()
        {
            return Ok(t.clone());
        }
        let rt = self.secrets.get(REFRESH).ok_or(Error::SignedOut)?;
        match self.token_request(&[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", &rt)]) {
            Ok(a) => {
                if let Some(next) = &a.refresh_token {
                    self.secrets.set(REFRESH, next)?;
                }
                *g = Some((a.access_token.clone(), now_ms() + a.expires_in * 1000));
                Ok(a.access_token)
            }
            Err(Error::SignedOut) => {
                *g = None;
                self.secrets.delete(REFRESH);
                Err(Error::SignedOut)
            }
            Err(e) => Err(e),
        }
    }

    /// Forgets the access token in memory (OwnWing restarted, say): the next call refreshes.
    pub fn invalidate(&self) {
        *self.access.lock().unwrap() = None;
    }

    /// A five-minute OwnWing token for an app (`audience` = its client id), by token exchange.
    pub fn module_token(&self, audience: &str) -> Result<String> {
        for attempt in 0..2 {
            let access = self.access_token()?;
            let pairs = [("grant_type", TOKEN_EXCHANGE), ("client_id", CLIENT_ID), ("subject_token", access.as_str()), ("subject_token_type", TYPE_ACCESS), ("audience", audience)];
            let r = self.http.send(Request::new("POST", format!("{}/oauth/token", self.address)).form(&pairs))?;
            if r.status == 400 && attempt == 0 {
                let v: serde_json::Value = r.json().unwrap_or_default();
                if v["error"] == "invalid_grant" {
                    // the access token is gone at OwnWing (a restart): refresh, once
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

    /// Files' address in OwnWing's launcher (`GET /api/apps`, packages/contracts/auth/apps.json).
    pub fn files_url(&self) -> Result<String> {
        let token = self.access_token()?;
        let v: serde_json::Value = self.http.send(Request::new("GET", format!("{}/api/apps", self.address)).bearer(&token))?.ok_json()?;
        v["data"]["apps"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == FILES_CLIENT_ID))
            .and_then(|x| x["url"].as_str())
            .map(|u| u.trim_end_matches('/').to_string())
            .ok_or(Error::NoFiles)
    }

    /// Trades the callback's code for this device's tokens, finds Files and signs in to it. The
    /// refresh token is kept in the secret store; on a failure after the tokens, the device is
    /// signed out again.
    pub fn complete(self: &Arc<Self>, s: &SignIn, callback: &str, device: &str) -> Result<Linked> {
        let code = s.code(callback)?;
        let a = self
            .token_request(&[
                ("grant_type", "authorization_code"),
                ("client_id", CLIENT_ID),
                ("code", &code),
                ("redirect_uri", &s.redirect_uri),
                ("code_verifier", &s.verifier),
                ("device_name", device),
                ("device_kind", "windows"),
            ])
            .map_err(|e| match e {
                Error::SignedOut => Error::SignIn(t("drive.error.coderefused", "OwnWing didn't accept the sign-in; try again.")),
                e => e,
            })?;
        let rt = a.refresh_token.ok_or_else(|| Error::Protocol("no refresh token".into()))?;
        self.secrets.set(REFRESH, &rt)?;
        *self.access.lock().unwrap() = Some((a.access_token, now_ms() + a.expires_in * 1000));
        let linked = self.link();
        if linked.is_err() {
            self.sign_out();
        }
        linked
    }

    fn link(self: &Arc<Self>) -> Result<Linked> {
        let files_url = self.files_url()?;
        let files = Files::new(&files_url, FILES_CLIENT_ID, self.clone(), self.http.clone());
        let person = files.person()?;
        let username = person["username"].as_str().or(person["name"].as_str()).ok_or_else(|| Error::Protocol("no person from Files".into()))?.to_string();
        Ok(Linked { username, files_url })
    }

    /// Signs this PC out: the refresh token goes back to OwnWing (which ends the device session) and
    /// is forgotten whatever happens. `true` when OwnWing was told.
    pub fn sign_out(&self) -> bool {
        let told = match self.secrets.get(REFRESH) {
            Some(rt) => self.http.send(Request::new("POST", format!("{}/oauth/revoke", self.address)).form(&[("client_id", CLIENT_ID), ("token", &rt)])).is_ok_and(|r| (200..300).contains(&r.status)),
            None => true,
        };
        *self.access.lock().unwrap() = None;
        self.secrets.delete(REFRESH);
        told
    }
}

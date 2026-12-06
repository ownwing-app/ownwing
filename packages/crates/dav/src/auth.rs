//! Who is asking: HTTP Basic with an OwnWing ID app password (`tools/agent/design/workspace.md` § 3.1),
//! checked at OwnWing ID's internal address and cached a minute.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use http::HeaderMap;
use serde::Deserialize;

/// A person signed in with an app password, as OwnWing ID vouched for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    pub sub: String,
    pub username: String,
    /// `<app>:read`, `<app>:write`
    pub scopes: Vec<String>,
    /// the app password's own name ("Laptop"), when OwnWing ID says it
    pub name: Option<String>,
}

impl Principal {
    /// May they change things (any `<app>:write`)?
    pub fn can_write(&self) -> bool {
        self.scopes.iter().any(|s| s.ends_with(":write"))
    }
    pub fn can_read(&self) -> bool {
        self.scopes.iter().any(|s| s.ends_with(":read") || s.ends_with(":write"))
    }
}

/// Why a password was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthError {
    /// wrong username or password, revoked, or not for this app: 401
    Refused,
    /// too many tries: 429
    TooMany,
    /// OwnWing ID didn't answer: 503
    Unavailable(String),
}

/// Checks a username and password.
pub trait Authenticator: Send + Sync {
    fn verify(&self, username: &str, password: &str) -> Result<Principal, AuthError>;
    /// The same, telling OwnWing ID the client's own address (an IP literal): it feeds its brakes
    /// and the "last used from" of the app password. Apps without it use `verify`.
    fn verify_from(&self, username: &str, password: &str, _address: Option<&str>) -> Result<Principal, AuthError> {
        self.verify(username, password)
    }
}

/// The username and password of an `Authorization: Basic` header.
pub fn basic_credentials(h: &HeaderMap) -> Option<(String, String)> {
    let v = h.get(http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, rest) = v.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let raw = base64::engine::general_purpose::STANDARD.decode(rest.trim()).ok()?;
    let s = String::from_utf8(raw).ok()?;
    let (u, p) = s.split_once(':')?;
    Some((u.to_string(), p.to_string()))
}

/// OwnWing ID's `POST <base>/internal/app-passwords/verify {username, password, app}`, with the key to
/// its internal routes (`stack::ServiceKey::load("id")`).
pub struct AppPasswords {
    /// `http://id:3000/internal/app-passwords/verify`
    pub url: String,
    /// `calendar`, `reminders`, `contacts`, `files`
    pub app: String,
    key: stack::ServiceKey,
    agent: ureq::Agent,
}

#[derive(Deserialize)]
struct Verified {
    sub: String,
    username: String,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    name: Option<String>,
}

impl AppPasswords {
    pub fn new(url: &str, app: &str, key: stack::ServiceKey) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .timeout_connect(Some(Duration::from_secs(3)))
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        AppPasswords { url: url.into(), app: app.into(), key, agent }
    }
}

impl Authenticator for AppPasswords {
    fn verify(&self, username: &str, password: &str) -> Result<Principal, AuthError> {
        self.verify_from(username, password, None)
    }

    fn verify_from(&self, username: &str, password: &str, address: Option<&str>) -> Result<Principal, AuthError> {
        let mut body = serde_json::json!({ "username": username, "password": password, "app": self.app });
        if let Some(a) = address {
            body["address"] = a.into();
        }
        let mut req = self.agent.post(&self.url).header("accept", "application/json");
        if let Some((name, value)) = self.key.header() {
            req = req.header(name, value);
        }
        let mut res = req.send_json(&body).map_err(|e| AuthError::Unavailable(e.to_string()))?;
        match res.status().as_u16() {
            200 => {
                let v: Verified = res.body_mut().with_config().limit(64 * 1024).read_json().map_err(|e| AuthError::Unavailable(e.to_string()))?;
                Ok(Principal { sub: v.sub, username: v.username, scopes: v.scopes, name: v.name.filter(|n| !n.is_empty()) })
            }
            401 | 403 | 404 => Err(AuthError::Refused),
            429 => Err(AuthError::TooMany),
            s => Err(AuthError::Unavailable(format!("OwnWing ID answered {s}"))),
        }
    }
}

/// Any authenticator, its successes remembered for `ttl` (a minute in the apps): a sync client
/// sends its password with every request. Failures are never cached (OwnWing ID rate-limits them).
pub struct Cached<A> {
    inner: A,
    ttl: Duration,
    hits: Mutex<HashMap<(String, [u8; 32]), (Instant, Principal)>>,
}

impl<A: Authenticator> Cached<A> {
    pub fn new(inner: A, ttl: Duration) -> Self {
        Cached { inner, ttl, hits: Mutex::new(HashMap::new()) }
    }
}

/// The cache keys on the password's SHA-256, never the password itself.
fn digest(p: &str) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(p.as_bytes()).into()
}

impl<A: Authenticator> Authenticator for Cached<A> {
    fn verify(&self, username: &str, password: &str) -> Result<Principal, AuthError> {
        self.verify_from(username, password, None)
    }

    fn verify_from(&self, username: &str, password: &str, address: Option<&str>) -> Result<Principal, AuthError> {
        let key = (username.to_string(), digest(password));
        if let Some((at, p)) = self.hits.lock().unwrap().get(&key)
            && at.elapsed() < self.ttl
        {
            return Ok(p.clone());
        }
        let p = self.inner.verify_from(username, password, address)?;
        let mut hits = self.hits.lock().unwrap();
        hits.retain(|_, (at, _)| at.elapsed() < self.ttl);
        hits.insert(key, (Instant::now(), p.clone()));
        Ok(p)
    }
}

/// A test double: fixed usernames, passwords and scopes.
#[derive(Default)]
pub struct StaticAuth {
    pub people: Vec<(String, String, Principal)>,
    pub calls: Mutex<usize>,
}

impl StaticAuth {
    pub fn with(mut self, username: &str, password: &str, sub: &str, scopes: &[&str]) -> Self {
        self.people.push((username.into(), password.into(), Principal { sub: sub.into(), username: username.into(), scopes: scopes.iter().map(|s| s.to_string()).collect(), name: Some(format!("{username}'s device")) }));
        self
    }
}

impl Authenticator for StaticAuth {
    fn verify(&self, username: &str, password: &str) -> Result<Principal, AuthError> {
        *self.calls.lock().unwrap() += 1;
        self.people.iter().find(|(u, p, _)| u == username && p == password).map(|(_, _, pr)| pr.clone()).ok_or(AuthError::Refused)
    }
}

impl<A: Authenticator + ?Sized> Authenticator for std::sync::Arc<A> {
    fn verify(&self, username: &str, password: &str) -> Result<Principal, AuthError> {
        (**self).verify(username, password)
    }
    fn verify_from(&self, username: &str, password: &str, address: Option<&str>) -> Result<Principal, AuthError> {
        (**self).verify_from(username, password, address)
    }
}

//! App passwords (tools/agent/design/workspace.md § 3.1, packages/contracts/auth/README.md § App passwords): the
//! one thing a sync client that can't do OpenID Connect (the iPhone's Calendar, Reminders and
//! Contacts, macOS, Thunderbird, rclone, Windows Explorer) sends, a username and a password. One per
//! device, each scoped per app, read or read-write; made behind a step-up, shown once, kept as a
//! scrypt hash in `data/app-passwords.json` (mode 600). The apps check them on OwnWing ID's internal
//! address only (`POST /internal/app-passwords/verify`, never through the proxy), and a setup profile
//! (`.mobileconfig`, § 3.2) carries a fresh one to an iPhone or a Mac.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{St, body_json, caller, err, j, not_fresh, ok, signed_out};
use crate::audit::Entry;
use crate::env::now_ms;
use crate::lang::t;
use crate::session as s;
use crate::token::random_b64;
use crate::users::User;

/// The apps an app password can open, in the order every screen shows them.
pub const APPS: [&str; 4] = ["calendar", "reminders", "contacts", "files"];
/// What a setup profile's password holds: the phone's own Calendar, Reminders and Contacts.
pub const PROFILE_APPS: [&str; 3] = ["calendar", "reminders", "contacts"];
/// The letters an app password is made of: lowercase and digits, without 0 o 1 l (read aloud, typed
/// by hand). Four groups of four: 80 bits.
const ALPHABET: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
const LENGTH: usize = 16;
/// How many app passwords one person may keep (one per device), and so the most scrypt checks one
/// try costs: the letters carry no id to look one up by.
pub const MAX_PER_PERSON: usize = 10;
/// The failed checks a username gets from one address (an IPv6 one: its /64), and an address gets
/// for any username, per window before its checks are refused (429). Never per username alone, so
/// nobody can stop someone's sync by missing on purpose; guessing 80 random bits gets nowhere anyway.
pub const MISSES_PER_PERSON: usize = 10;
pub const MISSES_PER_ADDRESS: usize = 20;
const WINDOW_MS: u64 = 10 * 60_000;
/// How long a setup profile's link works (once).
const PROFILE_MS: u64 = 5 * 60_000;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Read,
    Write,
}

impl Access {
    pub fn parse(s: &str) -> Option<Access> {
        match s {
            "read" => Some(Access::Read),
            "write" => Some(Access::Write),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Access::Read => "read",
            Access::Write => "write",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppPassword {
    pub id: String,
    pub sub: String,
    /// the device it is for ("Alice's iPhone")
    pub name: String,
    /// app id (`APPS`) → read or write
    pub apps: BTreeMap<String, Access>,
    /// scrypt of the 16 letters (`session::hash_passcode`); never sent anywhere
    hash: String,
    pub created_at: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub last_used_at: Option<u64>,
    /// the address the last good check came from (as the app saw its client)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub last_address: Option<String>,
}

impl AppPassword {
    /// What the account page and the phone see (never the hash).
    pub fn public(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "apps": self.apps.iter().map(|(a, x)| (a.clone(), json!(x.as_str()))).collect::<serde_json::Map<_, _>>(),
            "createdAt": self.created_at, "lastUsedAt": self.last_used_at, "lastAddress": self.last_address,
        })
    }
}

/// A setup profile made and waiting for its one download.
struct Pending {
    body: String,
    expires_at: u64,
}

pub struct AppPasswords {
    file: PathBuf,
    lock: Mutex<()>,
    /// "user:<username>@<address group>" / "ip:<address group>" → when each failed check was
    misses: Mutex<HashMap<String, Vec<u64>>>,
    /// SHA-256 of a profile link's code → the profile
    profiles: Mutex<HashMap<String, Pending>>,
}

/// A new app password, as shown once: `abcd-efgh-ijkm-npqr`.
pub fn generate() -> String {
    let mut b = [0u8; LENGTH];
    rand::fill(&mut b);
    let letters: String = b.iter().map(|x| ALPHABET[(*x as usize) % ALPHABET.len()] as char).collect();
    letters.as_bytes().chunks(4).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-")
}

/// The 16 letters of an app password as typed: any case, with or without its dashes or spaces.
pub fn normalize(input: &str) -> Option<String> {
    let p: String = input.chars().filter(|c| !matches!(c, '-' | ' ')).flat_map(char::to_lowercase).collect();
    (p.len() == LENGTH && p.bytes().all(|b| ALPHABET.contains(&b))).then_some(p)
}

/// A client address as an app passes it on (`address`): an IPv4 or IPv6 literal, nothing else kept.
fn clean_address(a: Option<&str>) -> Option<String> {
    a.map(str::trim).filter(|a| !a.is_empty() && a.len() <= 45 && a.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')).map(str::to_string)
}

impl AppPasswords {
    pub fn new(dir: &str) -> Self {
        AppPasswords { file: PathBuf::from(dir).join("app-passwords.json"), lock: Mutex::new(()), misses: Mutex::default(), profiles: Mutex::default() }
    }

    fn load(&self) -> Vec<AppPassword> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, all: &[AppPassword]) -> anyhow::Result<()> {
        crate::users::write_private(&self.file, &serde_json::to_string_pretty(all)?)
    }

    /// This person's app passwords, newest first.
    pub fn list(&self, sub: &str) -> Vec<AppPassword> {
        let mut v: Vec<AppPassword> = self.load().into_iter().filter(|p| p.sub == sub).collect();
        v.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        v
    }

    /// Keeps a new one (`hash` from `session::hash_passcode` of its normalized letters).
    pub fn add(&self, sub: &str, name: &str, apps: BTreeMap<String, Access>, hash: String) -> anyhow::Result<AppPassword> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        anyhow::ensure!(all.iter().filter(|p| p.sub == sub).count() < MAX_PER_PERSON, t("err.too_many_app_passwords", "You have too many app passwords. Revoke the ones you no longer use.", &[]));
        let p = AppPassword { id: random_b64(9).replace(['-', '_'], "x"), sub: sub.into(), name: name.into(), apps, hash, created_at: now_ms(), last_used_at: None, last_address: None };
        all.push(p.clone());
        self.save(&all)?;
        Ok(p)
    }

    /// Revokes one of this person's; false when there is no such one.
    pub fn revoke(&self, sub: &str, id: &str) -> anyhow::Result<bool> {
        Ok(self.revoke_where(|p| p.sub == sub && p.id == id)? > 0)
    }

    /// Revokes every one of this person's; how many.
    pub fn revoke_all(&self, sub: &str) -> anyhow::Result<usize> {
        self.revoke_where(|p| p.sub == sub)
    }

    fn revoke_where(&self, pick: impl Fn(&AppPassword) -> bool) -> anyhow::Result<usize> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let before = all.len();
        all.retain(|p| !pick(p));
        let n = before - all.len();
        if n > 0 {
            self.save(&all)?;
        }
        Ok(n)
    }

    /// The ones of this person's that open `app`, the last used (or made) first, at most
    /// `MAX_PER_PERSON` of them: (id, hash, access).
    fn candidates(&self, sub: &str, app: &str) -> Vec<(String, String, Access)> {
        let mut v: Vec<AppPassword> = self.load().into_iter().filter(|p| p.sub == sub && p.apps.contains_key(app)).collect();
        v.sort_by_key(|p| std::cmp::Reverse(p.last_used_at.unwrap_or(0).max(p.created_at)));
        v.into_iter().take(MAX_PER_PERSON).map(|p| (p.id.clone(), p.hash.clone(), p.apps[app])).collect()
    }

    /// A password's name ("Laptop"): the apps show it beside what it did.
    fn name_of(&self, id: &str) -> Option<String> {
        self.load().into_iter().find(|p| p.id == id).map(|p| p.name)
    }

    /// A good check: when and from where (at most once a minute).
    fn touch(&self, id: &str, address: Option<&str>) {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let now = now_ms();
        let Some(p) = all.iter_mut().find(|p| p.id == id) else { return };
        if p.last_used_at.is_some_and(|t| now - t < 60_000) && p.last_address.as_deref() == address {
            return;
        }
        p.last_used_at = Some(now);
        if let Some(a) = address {
            p.last_address = Some(a.to_string());
        }
        let _ = self.save(&all);
    }

    // --- the brakes: failed checks per username from one address, and per address ---

    fn keys(username: &str, address: &str) -> [(String, usize); 2] {
        let group = crate::policy::address_group(address);
        [(format!("user:{username}@{group}"), MISSES_PER_PERSON), (format!("ip:{group}"), MISSES_PER_ADDRESS)]
    }

    fn recent(map: &HashMap<String, Vec<u64>>, key: &str, now: u64) -> Vec<u64> {
        map.get(key).map(|v| v.iter().copied().filter(|&t| t + WINDOW_MS > now).collect()).unwrap_or_default()
    }

    /// Seconds to wait when this username from this address, or this address, failed too often lately.
    pub fn limited(&self, username: &str, address: &str) -> Option<u64> {
        let now = now_ms();
        let m = self.misses.lock().unwrap();
        Self::keys(username, address)
            .into_iter()
            .filter_map(|(k, max)| {
                let v = Self::recent(&m, &k, now);
                (v.len() >= max).then(|| (v.iter().min().copied().unwrap_or(now) + WINDOW_MS - now).div_ceil(1000).max(1))
            })
            .max()
    }

    /// A failed check, counted against the username typed (known or not) from this address, and the address.
    pub fn missed(&self, username: &str, address: &str) {
        let now = now_ms();
        let mut m = self.misses.lock().unwrap();
        m.retain(|_, v| {
            v.retain(|&t| t + WINDOW_MS > now);
            !v.is_empty()
        });
        for (k, _) in Self::keys(username, address) {
            m.entry(k).or_default().push(now);
        }
    }

    // --- setup profiles waiting for their download ---

    fn keep_profile(&self, body: String) -> (String, u64) {
        let code = random_b64(32);
        let now = now_ms();
        let mut p = self.profiles.lock().unwrap();
        p.retain(|_, x| x.expires_at > now);
        let expires_at = now + PROFILE_MS;
        p.insert(crate::users::sha256_hex(&code), Pending { body, expires_at });
        (code, expires_at)
    }

    fn take_profile(&self, code: &str) -> Option<String> {
        let mut p = self.profiles.lock().unwrap();
        p.remove(&crate::users::sha256_hex(code)).filter(|x| x.expires_at > now_ms()).map(|x| x.body)
    }

    /// Profiles not yet downloaded are dropped with the person's passwords.
    fn forget_profiles(&self) {
        self.profiles.lock().unwrap().clear();
    }
}

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/account/app-passwords", get(list).post(create).delete(revoke))
        .route("/api/account/app-passwords/profile", post(profile_create))
        .route("/api/account/app-passwords/profile/{code}", get(profile_download))
        .route("/internal/app-passwords/verify", post(verify))
}

/// Revokes all of a person's app passwords (pausing or removing them, signing them out everywhere).
pub fn revoke_everything(st: &AppState, sub: &str) {
    if let Ok(n) = st.app_passwords.revoke_all(sub)
        && n > 0
    {
        st.app_passwords.forget_profiles();
    }
}

/// Whether `user` may reach `app` with an app password: they need access to it in OwnWing ID (a role,
/// the app registered and ready for them), as on the web; an app this install doesn't run is no one's.
pub fn may_reach(st: &AppState, user: &User, app: &str) -> bool {
    user.active() && crate::api::may_use(st, user, app).is_ok()
}

/// The apps this person may give an app password, in `APPS` order.
fn available(st: &AppState, user: &User) -> Vec<&'static str> {
    APPS.into_iter().filter(|a| may_reach(st, user, a)).collect()
}

/// `GET`: `{passwords:[…], apps:[ids they may choose], username}`; a browser session or the phone.
async fn list(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "passwords": st.app_passwords.list(&c.user.sub).iter().map(AppPassword::public).collect::<Vec<_>>(), "apps": available(&st, &c.user), "username": c.user.username }))
}

/// `{name, apps:{calendar:"write", files:"read", …}}` with a fresh check (a recent sign-in, the
/// phone's step-up): `{password, username, appPassword}`, the letters shown this once.
async fn create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    if !c.fresh {
        return not_fresh();
    }
    let b = body_json(&body);
    let name: String = b.get("name").and_then(Value::as_str).unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if name.is_empty() {
        return err(StatusCode::BAD_REQUEST, &t("err.name_the_app_password", "Name it after the device it's for.", &[]));
    }
    let mut apps = BTreeMap::new();
    for (app, access) in b.get("apps").and_then(Value::as_object).into_iter().flatten() {
        let Some(access) = access.as_str().and_then(Access::parse) else { return err(StatusCode::BAD_REQUEST, "Each app is \"read\" or \"write\".") };
        if !APPS.contains(&app.as_str()) || !may_reach(&st, &c.user, app) {
            return err(StatusCode::BAD_REQUEST, &t("err.app_password_app_not_yours", "You don't have {app}.", &[("app", app.as_str().into())]));
        }
        apps.insert(app.clone(), access);
    }
    if apps.is_empty() {
        return err(StatusCode::BAD_REQUEST, &t("err.app_password_pick_an_app", "Choose at least one app.", &[]));
    }
    match issue(&st, &c.user, &name, apps, &headers).await {
        Ok((password, p)) => ok(json!({ "password": password, "username": c.user.username, "appPassword": p.public() })),
        Err(r) => r,
    }
}

/// Makes, hashes and keeps a new app password; its letters and its record.
async fn issue(st: &AppState, user: &User, name: &str, apps: BTreeMap<String, Access>, headers: &HeaderMap) -> Result<(String, AppPassword), Response> {
    let password = generate();
    let letters = normalize(&password).expect("generated");
    let hash = tokio::task::spawn_blocking(move || s::hash_passcode(&letters)).await.expect("hash");
    let p = st.app_passwords.add(&user.sub, name, apps, hash).map_err(|e| err(StatusCode::BAD_REQUEST, &e.to_string()))?;
    st.audit.log(Entry { event: "apppassword.add", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "id": p.id, "name": p.name, "apps": p.public()["apps"] }) });
    Ok((password, p))
}

/// `{id}`: revokes one; `{id:"all"}`: every one of theirs (`{count}`).
async fn revoke(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let Some(id) = body_json(&body).get("id").and_then(Value::as_str).map(str::to_string) else { return err(StatusCode::BAD_REQUEST, "Which app password?") };
    let ip = s::client_ip(&headers);
    if id == "all" {
        return match st.app_passwords.revoke_all(&c.user.sub) {
            Ok(n) => {
                st.app_passwords.forget_profiles();
                st.audit.log(Entry { event: "apppassword.revoke", actor: Some(&c.user.sub), subject: None, ip: Some(&ip), detail: json!({ "id": "all", "count": n }) });
                ok(json!({ "count": n }))
            }
            Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    match st.app_passwords.revoke(&c.user.sub, &id) {
        Ok(true) => {
            st.audit.log(Entry { event: "apppassword.revoke", actor: Some(&c.user.sub), subject: None, ip: Some(&ip), detail: json!({ "id": id }) });
            ok(json!({ "count": 1 }))
        }
        Ok(false) => err(StatusCode::NOT_FOUND, &t("err.no_such_app_password", "No such app password.", &[])),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// --- the internal check the apps make ---------------------------------------------------------

fn invalid() -> Response {
    j(StatusCode::UNAUTHORIZED, json!({ "error": "invalid" }))
}

/// `POST /internal/app-passwords/verify {username, password, app, address?}` from an app on the
/// stack's network: 200 `{sub, username, scopes:["<app>:read"|"<app>:write"], name}` (`name`: the
/// password's own, for activity notes such as "through WebDAV (Laptop)"), 401 `{error:"invalid"}`,
/// 429 `{error:"rate_limited", retryAfter}`. `address` is the sync client's own address, as the app
/// saw it (for the brakes and the person's list). Only with the key to OwnWing ID's internal routes
/// (`X-OwnWing-Internal-Key`, `/run/service/id`: the apps that check app passwords hold it, no
/// extension does); else 403 `{error:"forbidden"}`.
async fn verify(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    if !st.internal_key.accepts(&headers) {
        return j(StatusCode::FORBIDDEN, json!({ "error": "forbidden" }));
    }
    let b = body_json(&body);
    let str_of = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (username, password, app) = (str_of("username").trim().to_lowercase(), str_of("password"), str_of("app"));
    let address = clean_address(b.get("address").and_then(Value::as_str));
    let addr_key = address.clone().unwrap_or_else(|| "internal".into());
    if username.is_empty() || username.len() > 64 || !APPS.contains(&app.as_str()) {
        return invalid();
    }
    if let Some(secs) = st.app_passwords.limited(&username, &addr_key) {
        let mut r = j(StatusCode::TOO_MANY_REQUESTS, json!({ "error": "rate_limited", "retryAfter": secs }));
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
        return r;
    }
    let user = st.users.by_username(&username).filter(User::active);
    let candidates = user.as_ref().map(|u| st.app_passwords.candidates(&u.sub, &app)).unwrap_or_default();
    let letters = normalize(&password);
    let found = match (&letters, candidates.is_empty()) {
        (Some(l), false) => {
            let l = l.clone();
            tokio::task::spawn_blocking(move || candidates.into_iter().find(|(_, hash, _)| s::hash_matches(&l, hash)).map(|(id, _, a)| (id, a))).await.ok().flatten()
        }
        _ => {
            // as long as a real check, so an unknown username can't be told apart
            tokio::task::spawn_blocking(move || s::waste_a_check(&password)).await.ok();
            None
        }
    };
    let (Some(user), Some((id, access))) = (user, found) else {
        st.app_passwords.missed(&username, &addr_key);
        st.audit.log(Entry { event: "apppassword.failed", actor: None, subject: None, ip: address.as_deref(), detail: json!({ "username": username, "app": app }) });
        return invalid();
    };
    if !may_reach(&st, &user, &app) {
        return invalid();
    }
    st.app_passwords.touch(&id, address.as_deref());
    let name = st.app_passwords.name_of(&id).unwrap_or_default();
    j(StatusCode::OK, json!({ "sub": user.sub, "username": user.username, "scopes": [format!("{app}:{}", access.as_str())], "name": name }))
}

// --- the setup profile (§ 3.2) ----------------------------------------------------------------

/// An app's public origin: its application in the registry, else the configuration
/// (`env::configured_origin`), for an app OwnWing ID doesn't register yet.
fn origin_of(st: &AppState, app: &str) -> Option<String> {
    st.apps.get(app).filter(|a| a.enabled).map(|a| a.home_url()).filter(|u| !u.is_empty()).or_else(|| crate::env::configured_origin(app, &st.env.seed.id_url))
}

/// `(host, port)` of an `https://host[:port]` origin.
fn host_port(origin: &str) -> Option<(String, u16)> {
    let rest = origin.strip_prefix("https://")?;
    Some(match rest.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (rest.to_string(), 443),
    })
}

/// The install's local CA root (DER, base64) when the stack uses Caddy's own CA: the file
/// `OWNWING_ID_CA_FILE` (default `<data>/ca-root.crt`, which `./ownwing up` and `./ownwing ca` keep).
fn ca_root(st: &AppState) -> Option<String> {
    let file = std::env::var("OWNWING_ID_CA_FILE").ok().filter(|f| !f.is_empty()).unwrap_or_else(|| format!("{}/ca-root.crt", st.env.data));
    pem_body(&std::fs::read_to_string(file).ok()?)
}

/// The first certificate of a PEM file, as the base64 of its DER.
pub fn pem_body(pem: &str) -> Option<String> {
    let start = pem.find("-----BEGIN CERTIFICATE-----")? + "-----BEGIN CERTIFICATE-----".len();
    let end = start + pem[start..].find("-----END CERTIFICATE-----")?;
    let b64: String = pem[start..end].chars().filter(|c| !c.is_whitespace()).collect();
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(&b64).ok().filter(|d| !d.is_empty())?;
    Some(b64)
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn uuid() -> String {
    let mut b = [0u8; 16];
    rand::fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// What goes in a profile: the CalDAV account (Calendar and Reminders share one, on Calendar's
/// host), the CardDAV account, the CA root.
pub struct Profile<'a> {
    /// OwnWing ID's own host, for the profile's identifier
    pub id_host: &'a str,
    pub username: &'a str,
    pub password: &'a str,
    pub caldav: Option<(String, u16)>,
    pub carddav: Option<(String, u16)>,
    pub ca: Option<String>,
}

/// The `.mobileconfig` (an Apple property list, unsigned).
pub fn mobileconfig(p: &Profile) -> String {
    let base: String = p.id_host.split('.').rev().collect::<Vec<_>>().join(".");
    let ident = format!("{base}.ownwing.setup");
    let mut items = String::new();
    let account = |kind: &str, ptype: &str, display: &str, (host, port): &(String, u16)| {
        format!(
            "\t\t<dict>\n\t\t\t<key>{kind}AccountDescription</key>\n\t\t\t<string>{d}</string>\n\t\t\t<key>{kind}HostName</key>\n\t\t\t<string>{h}</string>\n\t\t\t<key>{kind}Port</key>\n\t\t\t<integer>{port}</integer>\n\t\t\t<key>{kind}UseSSL</key>\n\t\t\t<true/>\n\t\t\t<key>{kind}Username</key>\n\t\t\t<string>{u}</string>\n\t\t\t<key>{kind}Password</key>\n\t\t\t<string>{pw}</string>\n\t\t\t<key>PayloadDisplayName</key>\n\t\t\t<string>{d}</string>\n\t\t\t<key>PayloadIdentifier</key>\n\t\t\t<string>{ident}.{low}</string>\n\t\t\t<key>PayloadType</key>\n\t\t\t<string>{ptype}</string>\n\t\t\t<key>PayloadUUID</key>\n\t\t\t<string>{uuid}</string>\n\t\t\t<key>PayloadVersion</key>\n\t\t\t<integer>1</integer>\n\t\t</dict>\n",
            d = xml(display),
            h = xml(host),
            u = xml(p.username),
            pw = xml(p.password),
            low = kind.to_lowercase(),
            uuid = uuid(),
        )
    };
    if let Some(c) = &p.caldav {
        items += &account("CalDAV", "com.apple.caldav.account", &t("profile.caldav", "OwnWing Calendar", &[]), c);
    }
    if let Some(c) = &p.carddav {
        items += &account("CardDAV", "com.apple.carddav.account", &t("profile.carddav", "OwnWing Contacts", &[]), c);
    }
    if let Some(der) = &p.ca {
        let name = t("profile.ca", "OwnWing certificate authority", &[]);
        items += &format!(
            "\t\t<dict>\n\t\t\t<key>PayloadCertificateFileName</key>\n\t\t\t<string>ownwing-root-ca.cer</string>\n\t\t\t<key>PayloadContent</key>\n\t\t\t<data>{der}</data>\n\t\t\t<key>PayloadDisplayName</key>\n\t\t\t<string>{n}</string>\n\t\t\t<key>PayloadIdentifier</key>\n\t\t\t<string>{ident}.ca</string>\n\t\t\t<key>PayloadType</key>\n\t\t\t<string>com.apple.security.root</string>\n\t\t\t<key>PayloadUUID</key>\n\t\t\t<string>{uuid}</string>\n\t\t\t<key>PayloadVersion</key>\n\t\t\t<integer>1</integer>\n\t\t</dict>\n",
            n = xml(&name),
            uuid = uuid(),
        );
    }
    let name = t("profile.name", "OwnWing", &[]);
    let desc = t("profile.description", "Your Calendar, Reminders and Contacts from OwnWing, signed in as {username}.", &[("username", p.username.into())]);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>PayloadContent</key>\n\t<array>\n{items}\t</array>\n\t<key>PayloadDescription</key>\n\t<string>{desc}</string>\n\t<key>PayloadDisplayName</key>\n\t<string>{name}</string>\n\t<key>PayloadIdentifier</key>\n\t<string>{ident}</string>\n\t<key>PayloadOrganization</key>\n\t<string>{name}</string>\n\t<key>PayloadRemovalDisallowed</key>\n\t<false/>\n\t<key>PayloadType</key>\n\t<string>Configuration</string>\n\t<key>PayloadUUID</key>\n\t<string>{uuid}</string>\n\t<key>PayloadVersion</key>\n\t<integer>1</integer>\n</dict>\n</plist>\n",
        desc = xml(&desc),
        name = xml(&name),
        uuid = uuid(),
    )
}

/// `{name?, device?}` with a fresh check (a recent sign-in, the phone's step-up): a new app password
/// for Calendar, Reminders and Contacts (read-write, the ones they have) in a setup profile, and
/// `{url, expiresAt, appPassword}`: the profile's address, once, for five minutes (Safari opens it).
async fn profile_create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    if !c.fresh {
        return not_fresh();
    }
    let user = &c.user;
    let b = body_json(&body);
    let apps: BTreeMap<String, Access> = PROFILE_APPS.iter().filter(|a| may_reach(&st, user, a)).map(|a| (a.to_string(), Access::Write)).collect();
    let dav = |a: &str| if apps.contains_key(a) { origin_of(&st, a).as_deref().and_then(host_port) } else { None };
    // Calendar and Reminders are one server: one CalDAV account, on Calendar's host
    let caldav = dav("calendar").or_else(|| dav("reminders"));
    let carddav = dav("contacts");
    if caldav.is_none() && carddav.is_none() {
        return err(StatusCode::NOT_FOUND, &t("err.profile_no_apps", "You don't have Calendar, Reminders or Contacts.", &[]));
    }
    let device = crate::browsers::device_of(&headers, b.get("device").and_then(Value::as_str));
    let name: String = b.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().filter(|c| !c.is_control()).take(60).collect()).unwrap_or_else(|| match device.as_str() {
        "iphone" => "iPhone".into(),
        "ipad" => "iPad".into(),
        "mac" => "Mac".into(),
        _ => t("profile.default_name", "Setup profile", &[]),
    });
    let (password, p) = match issue(&st, user, &name, apps, &headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let id_host = host_port(&st.env.seed.id_url).map(|(h, _)| h).unwrap_or_else(|| "ownwing".into());
    let body = mobileconfig(&Profile { id_host: &id_host, username: &user.username, password: &password, caldav, carddav, ca: ca_root(&st) });
    let (code, expires_at) = st.app_passwords.keep_profile(body);
    ok(json!({ "url": format!("{}/api/account/app-passwords/profile/{code}", st.env.issuer), "expiresAt": expires_at, "appPassword": p.public() }))
}

/// The profile itself, once: `application/x-apple-aspen-config`. The link is the secret (no cookie:
/// Safari opens it outside the app).
async fn profile_download(State(st): St, headers: HeaderMap, Path(code): Path<String>) -> Response {
    let Some(body) = st.app_passwords.take_profile(&code) else {
        let text = t("profile.expired", "A setup profile downloads once, within five minutes. Make a new one in OwnWing ID › Sign-in & security.", &[]);
        let title = t("profile.expired_title", "This link has expired", &[]);
        let back = t("profile.back", "Open OwnWing ID", &[]);
        return crate::page::problem(&headers, StatusCode::GONE, &text, crate::page::Problem { title: &title, text: &text, action: (&back, "/"), danger: false });
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/x-apple-aspen-config")),
            (header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"OwnWing.mobileconfig\"")),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_passwords_have_four_groups_and_normalize() {
        let p = generate();
        assert_eq!(p.len(), 19);
        assert_eq!(p.split('-').count(), 4);
        assert!(p.split('-').all(|g| g.len() == 4));
        let n = normalize(&p).unwrap();
        assert_eq!(normalize(&p.to_uppercase()).as_deref(), Some(n.as_str()));
        assert_eq!(normalize(&p.replace('-', " ")).as_deref(), Some(n.as_str()));
        assert_eq!(normalize(&n).as_deref(), Some(n.as_str()));
        assert!(normalize("abcd-efgh-ijkm-npq").is_none(), "too short");
        assert!(normalize("abcd-efgh-ijkm-npq0").is_none(), "0 is never used");
        assert_ne!(generate(), generate());
    }

    #[test]
    fn addresses_are_kept_only_as_literals() {
        assert_eq!(clean_address(Some(" 192.0.2.7 ")).as_deref(), Some("192.0.2.7"));
        assert_eq!(clean_address(Some("2001:db8::1")).as_deref(), Some("2001:db8::1"));
        assert!(clean_address(Some("<script>")).is_none());
        assert!(clean_address(None).is_none());
    }

    #[test]
    fn the_brakes_count_misses_per_person_from_an_address_and_per_address() {
        let a = AppPasswords::new(std::env::temp_dir().join("hid-apppw-brakes").to_str().unwrap());
        // misses for alice from everywhere: her own devices still sync
        for i in 0..MISSES_PER_ADDRESS * 2 {
            a.missed("alice", &format!("10.0.{i}.1"));
        }
        assert!(a.limited("alice", "10.9.9.9").is_none(), "alice from another address");
        // from one network (an IPv6 /64): that username there
        for i in 0..MISSES_PER_PERSON {
            assert!(a.limited("alice", &format!("2001:db8:7:7::{i:x}")).is_none());
            a.missed("alice", &format!("2001:db8:7:7::{i:x}"));
        }
        assert!(a.limited("alice", "2001:db8:7:7:aaaa::1").is_some_and(|s| s > 0 && s <= 600), "alice from that /64");
        assert!(a.limited("bob", "2001:db8:7:7::1").is_none(), "others there are not, yet");
        for i in 0..MISSES_PER_ADDRESS {
            a.missed(&format!("u{i}"), "10.1.1.1");
        }
        assert!(a.limited("bob", "10.1.1.1").is_some(), "that address is limited for everyone");
    }

    #[test]
    fn a_check_tries_at_most_ten_passwords_the_last_used_first() {
        let dir = std::env::temp_dir().join(format!("hid-apppw-cap-{}", random_b64(6).replace(['-', '_'], "x")));
        let a = AppPasswords::new(dir.to_str().unwrap());
        let apps: BTreeMap<String, Access> = [("calendar".to_string(), Access::Write)].into();
        for i in 0..MAX_PER_PERSON {
            a.add("owner", &format!("d{i}"), apps.clone(), format!("h{i}")).unwrap();
        }
        assert!(a.add("owner", "one more", apps.clone(), "x".into()).is_err(), "ten at most");
        // a store with more (written before the limit): only the ten last used are tried
        let mut all = a.load();
        let mut extra = all[0].clone();
        extra.id = "old".into();
        extra.created_at = 1;
        all.push(extra);
        all[3].last_used_at = Some(now_ms() + 1);
        a.save(&all).unwrap();
        let c = a.candidates("owner", "calendar");
        assert_eq!(c.len(), MAX_PER_PERSON);
        assert_eq!(c[0].0, all[3].id, "the last used first");
        assert!(!c.iter().any(|(id, _, _)| id == "old"));
        assert!(a.candidates("owner", "contacts").is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_profile_has_both_accounts_and_the_ca() {
        let pem = "-----BEGIN CERTIFICATE-----\nTUlJQg==\n-----END CERTIFICATE-----\n";
        let ca = pem_body(pem);
        assert_eq!(ca.as_deref(), Some("TUlJQg=="));
        assert!(pem_body("nothing").is_none());
        let x = mobileconfig(&Profile { id_host: "id.example.com", username: "alice", password: "abcd-efgh-ijkm-npqr", caldav: Some(("calendar.example.com".into(), 443)), carddav: Some(("contacts.example.com".into(), 8443)), ca });
        for want in [
            "<string>com.apple.caldav.account</string>",
            "<string>calendar.example.com</string>",
            "<string>com.apple.carddav.account</string>",
            "<string>contacts.example.com</string>",
            "<integer>8443</integer>",
            "<string>abcd-efgh-ijkm-npqr</string>",
            "<string>com.apple.security.root</string>",
            "<data>TUlJQg==</data>",
            "<string>com.example.id.ownwing.setup</string>",
        ] {
            assert!(x.contains(want), "{want} in\n{x}");
        }
        let no_ca = mobileconfig(&Profile { id_host: "id.example.com", username: "a&b", password: "p", caldav: None, carddav: Some(("contacts.example.com".into(), 443)), ca: None });
        assert!(!no_ca.contains("caldav") && !no_ca.contains("security.root") && no_ca.contains("a&amp;b"));
    }
}

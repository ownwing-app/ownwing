//! Notifications (packages/contracts/notifications/README.md, ADR 0019): one feed per person, every
//! app posts into it, every system shows it. The central inbox is the whole list; an app's own
//! Notifications place is the same list filtered by app.
//!
//! - **The person** (the browser session, or the phone's access token): `/api/notifications` (the
//!   list, `?app=` one app's), `/read`, `/clear`, `/settings` (an app on or off).
//! - **The apps**, on the stack's network only, never through the proxy: `POST /internal/notifications`
//!   to post, `GET /internal/notifications/person` (their language, whether it's on), and the list,
//!   `/read` and `/clear` for one person and that app only (each app's own web page reads through
//!   its server). A core app holds the key to OwnWing's internal routes and names itself; an
//!   extension holds no key and is known by its address (its manifest's `service` host, resolved
//!   on the stack's network), posting only as itself and only the kinds its manifest declares.
//!
//! One file per person, `<data>/notifications/<sub>.json` (mode 600): at most [`MAX_KEPT`], read
//! ones dropped after 30 days, any after 90.
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    Router,
    body::Bytes,
    extract::{Query, Request, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{St, body_json, caller, err, j, ok, signed_out};
use crate::env::now_ms;
use crate::lang::t;
use crate::users::User;

/// The most notifications kept per person (the oldest go first).
pub const MAX_KEPT: usize = 500;
const DAY_MS: u64 = 86_400_000;
/// Read ones are dropped after this many days, any after [`ANY_DAYS`].
const READ_DAYS: u64 = 30;
const ANY_DAYS: u64 = 90;
/// OwnWing's own notifications (a new device, an agent connected) carry this app id.
pub const OWN: &str = "ownwing";
/// The largest body an internal call may send.
const BODY_MAX: usize = 32 * 1024;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/notifications", get(list))
        .route("/api/notifications/read", post(read))
        .route("/api/notifications/clear", post(clear))
        .route("/api/notifications/settings", get(settings_get).put(settings_put))
        .route("/internal/notifications", get(internal_list).post(internal_post))
        .route("/internal/notifications/read", post(internal_read))
        .route("/internal/notifications/clear", post(internal_clear))
        .route("/internal/notifications/person", get(internal_person))
}

// --- the store -----------------------------------------------------------------------------------

/// A link a notification offers besides its own (`Try again`, `Open album`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub title: String,
    /// a path on the app's address
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub id: String,
    pub app: String,
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// a path on the app's address (made absolute when shown: an install's domain may change)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub time: u64,
    #[serde(default)]
    pub read: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// the app's own key: a later post with the same app and key replaces this one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// One person's file.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Person {
    /// newest first
    #[serde(default)]
    pub items: Vec<Stored>,
    /// the apps they turned off in Settings › Notifications
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// the language their browser or phone last asked OwnWing for (for an app's words when they chose none)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

/// What an app posts.
#[derive(Clone, Debug, Default)]
pub struct New {
    pub app: String,
    pub kind: String,
    pub title: String,
    pub body: Option<String>,
    pub url: Option<String>,
    pub actions: Vec<Action>,
    pub key: Option<String>,
}

pub struct Notifications {
    dir: PathBuf,
    lock: Mutex<()>,
}

/// A kind: lowercase letters and digits, then also `.`, `_` and `-`, up to 40.
pub fn valid_kind(k: &str) -> bool {
    (1..=40).contains(&k.len()) && k.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

/// A path on an app's address: `/` then no space, no second `/` at the start, at most 500.
fn valid_path(p: &str) -> bool {
    p.starts_with('/') && !p.starts_with("//") && p.len() <= 500 && !p.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Text as shown: control characters gone, trimmed, at most `max` characters; None when empty.
fn clean(s: Option<&str>, max: usize) -> Option<String> {
    let s: String = s?.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();
    (!s.is_empty()).then(|| s.chars().take(max).collect())
}

/// A person's file name: `owner` or `u_…` (letters, digits and `_` only), never a path.
fn safe_sub(sub: &str) -> bool {
    (1..=64).contains(&sub.len()) && sub.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Notifications {
    pub fn new(data: &str) -> Self {
        Notifications { dir: PathBuf::from(data).join("notifications"), lock: Mutex::new(()) }
    }

    fn file(&self, sub: &str) -> Option<PathBuf> {
        safe_sub(sub).then(|| self.dir.join(format!("{sub}.json")))
    }

    fn load(&self, sub: &str) -> Person {
        self.file(sub).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Change one person's file under the lock; the old ones are dropped on the way.
    fn change<R>(&self, sub: &str, f: impl FnOnce(&mut Person) -> R) -> anyhow::Result<R> {
        let file = self.file(sub).ok_or_else(|| anyhow::anyhow!("not a person"))?;
        let _g = self.lock.lock().unwrap();
        let mut p = self.load(sub);
        let r = f(&mut p);
        prune(&mut p, now_ms());
        crate::users::write_private(&file, &serde_json::to_string(&p)?)?;
        Ok(r)
    }

    /// The person's notifications and settings, the old ones left out.
    pub fn person(&self, sub: &str) -> Person {
        let mut p = self.load(sub);
        prune(&mut p, now_ms());
        p
    }

    /// Keep `n` for `sub`: its id, or None when they turned the app off. Newest first; a `key` the
    /// app used before replaces that one (unread again).
    pub fn post(&self, sub: &str, n: New) -> anyhow::Result<Option<String>> {
        self.change(sub, |p| {
            if p.off.contains(&n.app) {
                return None;
            }
            if let Some(k) = &n.key {
                p.items.retain(|x| !(x.app == n.app && x.key.as_ref() == Some(k)));
            }
            // strictly newer than the newest, so `before` pages never skip one sharing its millisecond
            let time = now_ms().max(p.items.first().map_or(0, |x| x.time + 1));
            let id = format!("n_{}", crate::token::random_b64(12).replace(['-', '_'], "x"));
            p.items.insert(0, Stored { id: id.clone(), app: n.app, kind: n.kind, title: n.title, body: n.body, url: n.url, time, read: false, actions: n.actions, key: n.key });
            Some(id)
        })
    }

    /// Mark `ids` (or all) of `app` (or every app) read; what stays unread in that view.
    pub fn mark_read(&self, sub: &str, app: Option<&str>, ids: Option<&[String]>) -> anyhow::Result<usize> {
        self.change(sub, |p| {
            for n in p.items.iter_mut().filter(|n| in_view(n, app) && ids.is_none_or(|ids| ids.contains(&n.id))) {
                n.read = true;
            }
            unread(p, app)
        })
    }

    /// Remove `ids` (or all) of `app` (or every app) for good; what stays unread in that view.
    pub fn clear(&self, sub: &str, app: Option<&str>, ids: Option<&[String]>) -> anyhow::Result<usize> {
        self.change(sub, |p| {
            p.items.retain(|n| !(in_view(n, app) && ids.is_none_or(|ids| ids.contains(&n.id))));
            unread(p, app)
        })
    }

    pub fn set_on(&self, sub: &str, app: &str, on: bool) -> anyhow::Result<()> {
        self.change(sub, |p| {
            p.off.retain(|a| a != app);
            if !on {
                p.off.push(app.to_string());
            }
        })
    }

    /// Note the language this person's browser or phone asks for (written only when it changes).
    pub fn seen_lang(&self, sub: &str, code: &str) {
        if self.load(sub).lang.as_deref() != Some(code) {
            let _ = self.change(sub, |p| p.lang = Some(code.to_string()));
        }
    }

    /// Everything about a person, when they are removed for good.
    pub fn forget(&self, sub: &str) {
        if let Some(f) = self.file(sub) {
            let _g = self.lock.lock().unwrap();
            let _ = std::fs::remove_file(f);
        }
    }
}

fn in_view(n: &Stored, app: Option<&str>) -> bool {
    app.is_none_or(|a| n.app == a)
}

fn unread(p: &Person, app: Option<&str>) -> usize {
    p.items.iter().filter(|n| !n.read && in_view(n, app)).count()
}

/// Read ones after 30 days, any after 90, and beyond the newest 500.
fn prune(p: &mut Person, now: u64) {
    p.items.retain(|n| {
        let age = now.saturating_sub(n.time);
        age < ANY_DAYS * DAY_MS && (!n.read || age < READ_DAYS * DAY_MS)
    });
    p.items.sort_by(|a, b| b.time.cmp(&a.time));
    p.items.truncate(MAX_KEPT);
}

// --- what clients see ----------------------------------------------------------------------------

/// An app as the list and Settings name it: its launcher name, address and colour.
fn app_info(st: &AppState, app: &str) -> Value {
    if app == OWN {
        return json!({ "app": OWN, "name": "OwnWing", "url": st.env.issuer });
    }
    match st.apps.get(app) {
        Some(a) => {
            let color = a.launcher(&st.env.issuer, st.users.extension(&a.id))["color"].clone();
            let mut v = json!({ "app": a.id, "name": a.name, "url": a.home_url() });
            if color.is_string() {
                v["color"] = color;
            }
            v
        }
        None => json!({ "app": app, "name": app, "url": "" }),
    }
}

/// Where an app's paths are made absolute: its public origin, OwnWing's own for [`OWN`].
fn origin_of(st: &AppState, app: &str) -> String {
    if app == OWN { st.env.issuer.clone() } else { st.apps.get(app).map(|a| a.home_url()).unwrap_or_default() }
}

fn view(st: &AppState, n: &Stored) -> Value {
    let origin = origin_of(st, &n.app);
    let abs = |p: &str| crate::workspace::absolute(&origin, p);
    let mut v = json!({ "id": n.id, "app": n.app, "kind": n.kind, "title": n.title, "time": n.time, "read": n.read });
    if let Some(b) = &n.body {
        v["body"] = json!(b);
    }
    if let Some(u) = n.url.as_deref().and_then(abs) {
        v["url"] = json!(u);
    }
    let actions: Vec<Value> = n.actions.iter().filter_map(|a| Some(json!({ "id": a.id, "title": a.title, "url": abs(&a.url)? }))).collect();
    if !actions.is_empty() {
        v["actions"] = json!(actions);
    }
    v
}

#[derive(Deserialize, Default)]
struct ListQ {
    app: Option<String>,
    since: Option<u64>,
    before: Option<u64>,
    limit: Option<usize>,
    /// the internal routes' person
    sub: Option<String>,
}

/// The list's answer (packages/contracts/notifications/README.md § The person's list).
fn answer(st: &AppState, sub: &str, app: Option<&str>, q: &ListQ) -> Value {
    let p = st.notifications.person(sub);
    let limit = q.limit.unwrap_or(50).min(100);
    let scope: Vec<&Stored> = p.items.iter().filter(|n| in_view(n, app)).collect();
    let page: Vec<&Stored> = scope.iter().copied().filter(|n| q.since.is_none_or(|s| n.time > s) && q.before.is_none_or(|b| n.time < b)).take(limit + 1).collect();
    let next = (limit > 0 && page.len() > limit).then(|| page[limit - 1].time);
    // every app present, OwnWing's own first, then the launcher's order, with its unread count
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for n in &scope {
        *counts.entry(n.app.as_str()).or_default() += usize::from(!n.read);
    }
    let order: Vec<String> = std::iter::once(OWN.to_string()).chain(st.apps.all().into_iter().map(|a| a.id)).collect();
    let mut present: Vec<&str> = counts.keys().copied().collect();
    present.sort_by_key(|a| (order.iter().position(|o| o == a).unwrap_or(usize::MAX), a.to_string()));
    let apps: Vec<Value> = present
        .into_iter()
        .map(|a| {
            let mut v = app_info(st, a);
            v["unread"] = json!(counts[a]);
            v
        })
        .collect();
    json!({
        "items": page.iter().take(limit).map(|n| view(st, n)).collect::<Vec<_>>(),
        "unread": scope.iter().filter(|n| !n.read).count(),
        "apps": apps,
        "next": next,
    })
}

/// `{"ids"?: [...]}` from a body: None for all, at most 500 ids.
fn ids_of(b: &Value) -> Option<Vec<String>> {
    b.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).take(MAX_KEPT).map(str::to_string).collect())
}

fn store_failed(e: anyhow::Error) -> Response {
    tracing::error!("notifications: {e}");
    err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())
}

// --- the person ----------------------------------------------------------------------------------

/// `GET /api/notifications?app=&since=&before=&limit=`
async fn list(State(st): St, headers: HeaderMap, Query(q): Query<ListQ>) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    st.notifications.seen_lang(&c.user.sub, crate::lang::code());
    ok(answer(&st, &c.user.sub, q.app.as_deref().filter(|a| !a.is_empty()), &q))
}

/// `POST /api/notifications/read {ids?, app?}` → `{unread}`
async fn read(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let b = body_json(&body);
    match st.notifications.mark_read(&c.user.sub, b["app"].as_str(), ids_of(&b).as_deref()) {
        Ok(n) => ok(json!({ "unread": n })),
        Err(e) => store_failed(e),
    }
}

/// `POST /api/notifications/clear {ids?, app?}` → `{unread}`
async fn clear(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let b = body_json(&body);
    match st.notifications.clear(&c.user.sub, b["app"].as_str(), ids_of(&b).as_deref()) {
        Ok(n) => ok(json!({ "unread": n })),
        Err(e) => store_failed(e),
    }
}

/// Every app that may notify this person: OwnWing first, then each app they may use.
fn settings_view(st: &AppState, user: &User) -> Value {
    let off = st.notifications.person(&user.sub).off;
    let mut apps = vec![app_info(st, OWN)];
    for a in crate::api::apps_for(st, user).as_array().into_iter().flatten() {
        if let Some(id) = a["id"].as_str() {
            apps.push(app_info(st, id));
        }
    }
    for a in &mut apps {
        let on = !off.iter().any(|o| a["app"].as_str() == Some(o));
        a["on"] = json!(on);
    }
    json!({ "apps": apps })
}

/// `GET /api/notifications/settings` → `{apps:[{app,name,url,color?,on}]}`
async fn settings_get(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(settings_view(&st, &c.user))
}

/// `PUT /api/notifications/settings {app, on}` → the same as GET
async fn settings_put(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let b = body_json(&body);
    let (Some(app), Some(on)) = (b["app"].as_str(), b["on"].as_bool()) else {
        return err(StatusCode::BAD_REQUEST, &t("err.nothing_to_change", "Nothing to change.", &[]));
    };
    let view = settings_view(&st, &c.user);
    if !view["apps"].as_array().is_some_and(|a| a.iter().any(|x| x["app"] == app)) {
        return err(StatusCode::NOT_FOUND, &t("err.no_such_app", "No such app.", &[]));
    }
    if let Err(e) = st.notifications.set_on(&c.user.sub, app, on) {
        return store_failed(e);
    }
    ok(settings_view(&st, &c.user))
}

// --- the apps ------------------------------------------------------------------------------------

/// Who is posting: a core app (OwnWing's internal key; it names itself) or an extension (known by
/// its address on the stack's network).
#[derive(Debug, PartialEq)]
enum Poster {
    Core,
    Extension(String),
}

/// How long an extension's resolved addresses are kept.
const FRESH: Duration = Duration::from_secs(30);

/// The tests' DNS: an extension's container name → its addresses.
#[cfg(test)]
pub static TEST_HOSTS: std::sync::LazyLock<Mutex<HashMap<String, Vec<IpAddr>>>> = std::sync::LazyLock::new(Mutex::default);

fn resolved() -> &'static Mutex<HashMap<String, (Vec<IpAddr>, Instant)>> {
    static R: OnceLock<Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>> = OnceLock::new();
    R.get_or_init(Mutex::default)
}

/// The addresses `host` has on the stack's network (an address literal is itself), kept half a minute.
async fn addresses(host: &str) -> Vec<IpAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return vec![ip];
    }
    #[cfg(test)]
    if let Some(a) = TEST_HOSTS.lock().unwrap().get(host) {
        return a.clone();
    }
    if let Some((a, at)) = resolved().lock().unwrap().get(host).cloned()
        && at.elapsed() < FRESH
    {
        return a;
    }
    let found: Vec<IpAddr> = match tokio::time::timeout(Duration::from_secs(1), tokio::net::lookup_host(format!("{host}:0"))).await {
        Ok(Ok(it)) => it.map(|s| s.ip()).collect(),
        _ => vec![],
    };
    resolved().lock().unwrap().insert(host.to_string(), (found.clone(), Instant::now()));
    found
}

/// The caller of an internal route, or None (it came through the proxy, or isn't an app of the stack).
async fn poster(st: &AppState, parts: &axum::http::request::Parts) -> Option<Poster> {
    if crate::session::from_outside(&parts.extensions) {
        return None;
    }
    if st.internal_key.accepts(&parts.headers) {
        return Some(Poster::Core);
    }
    let ip = parts.extensions.get::<stack::Client>()?.ip?;
    for a in st.env.seed.apps.iter().filter(|a| a.extension) {
        let Some(n) = &a.notify else { continue };
        if st.apps.enabled(&a.id).is_some() && addresses(&n.host).await.contains(&ip) {
            return Some(Poster::Extension(a.id.clone()));
        }
    }
    None
}

fn forbidden() -> Response {
    j(StatusCode::FORBIDDEN, json!({ "error": "forbidden" }))
}

fn bad(why: &str) -> Response {
    j(StatusCode::BAD_REQUEST, json!({ "error": why }))
}

/// The app a caller acts as: a core app names a core client id; an extension is itself (a name
/// it gives must be its own).
fn acting_as(p: &Poster, named: Option<&str>) -> Result<String, Response> {
    match p {
        Poster::Core => named.filter(|a| crate::users::core(a).is_some()).map(str::to_string).ok_or_else(|| bad("app: name a core app")),
        Poster::Extension(id) => match named {
            None | Some("") => Ok(id.clone()),
            Some(a) if a == id => Ok(id.clone()),
            Some(_) => Err(forbidden()),
        },
    }
}

/// The internal request split: the caller, the query, the body (at most 32 KiB).
async fn internal(st: &AppState, req: Request) -> Result<(Poster, HeaderMap, ListQ, Value), Response> {
    let (parts, body) = req.into_parts();
    let Some(p) = poster(st, &parts).await else { return Err(forbidden()) };
    let bytes = axum::body::to_bytes(body, BODY_MAX).await.map_err(|_| bad("too large"))?;
    let q = Query::<ListQ>::try_from_uri(&parts.uri).map(|Query(q)| q).unwrap_or_default();
    Ok((p, parts.headers, q, body_json(&bytes)))
}

/// The person an app names, active, who may use that app (OwnWing's own: anyone active).
fn person_for(st: &AppState, sub: &str, app: &str) -> Option<User> {
    let u = st.users.get(sub).filter(User::active)?;
    (app == OWN || crate::api::may_use(st, &u, app).is_ok()).then_some(u)
}

/// The language to write to a person in: their own, else the one they last asked for, else English.
pub fn language_of(st: &AppState, user: &User) -> String {
    user.locale().map(str::to_string).or_else(|| st.notifications.person(&user.sub).lang).unwrap_or_else(|| "en".into())
}

/// A post's fields, checked: what is kept, or why not.
fn parse_new(app: String, b: &Value, declared: Option<&[String]>) -> Result<New, &'static str> {
    let kind = b["kind"].as_str().filter(|k| valid_kind(k)).ok_or("kind: lowercase letters, digits, . _ -, up to 40")?;
    if declared.is_some_and(|d| !d.iter().any(|k| k == kind)) {
        return Err("kind: not one the manifest's notifications.kinds declares");
    }
    let title = clean(b["title"].as_str(), 120).ok_or("title: 1 to 120 characters")?;
    let body = clean(b["body"].as_str(), 500);
    let url = match b.get("url") {
        None | Some(Value::Null) => None,
        Some(u) => Some(u.as_str().filter(|p| valid_path(p)).ok_or("url: a path on the app's address (/a/42)")?.to_string()),
    };
    let mut actions = vec![];
    for a in b["actions"].as_array().into_iter().flatten() {
        let id = a["id"].as_str().filter(|k| valid_kind(k)).ok_or("actions: each has an id (a word)")?;
        let title = clean(a["title"].as_str(), 40).ok_or("actions: each has a title, up to 40 characters")?;
        let url = a["url"].as_str().filter(|p| valid_path(p)).ok_or("actions: each has a url, a path on the app's address")?;
        actions.push(Action { id: id.into(), title, url: url.into() });
    }
    if actions.len() > 3 {
        return Err("actions: at most 3");
    }
    let key = match b["key"].as_str() {
        Some(k) if !k.is_empty() && k.len() <= 80 && !k.chars().any(char::is_control) => Some(k.to_string()),
        Some(_) => return Err("key: 1 to 80 characters"),
        None => None,
    };
    Ok(New { app, kind: kind.into(), title, body, url, actions, key })
}

/// `POST /internal/notifications {sub, app?, kind, title, body?, url?, actions?, key?}`
async fn internal_post(State(st): St, req: Request) -> Response {
    let (p, _, _, b) = match internal(&st, req).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let app = match acting_as(&p, b["app"].as_str()) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let declared = match &p {
        Poster::Extension(id) => st.env.seed.apps.iter().find(|a| &a.id == id).and_then(|a| a.notify.as_ref()).map(|n| n.kinds.clone()),
        Poster::Core => None,
    };
    let new = match parse_new(app.clone(), &b, declared.as_deref()) {
        Ok(n) => n,
        Err(why) => return bad(why),
    };
    let Some(user) = b["sub"].as_str().and_then(|s| person_for(&st, s, &app)) else {
        return j(StatusCode::OK, json!({ "kept": false }));
    };
    match st.notifications.post(&user.sub, new) {
        Ok(Some(id)) => j(StatusCode::CREATED, json!({ "id": id, "kept": true })),
        Ok(None) => j(StatusCode::OK, json!({ "kept": false })),
        Err(e) => store_failed(e),
    }
}

/// `GET /internal/notifications/person?sub=&app=` → `{locale, on}`
async fn internal_person(State(st): St, req: Request) -> Response {
    let (p, _, q, _) = match internal(&st, req).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let app = match acting_as(&p, q.app.as_deref()) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match q.sub.as_deref().and_then(|s| person_for(&st, s, &app)) {
        Some(u) => j(StatusCode::OK, json!({ "locale": language_of(&st, &u), "on": !st.notifications.person(&u.sub).off.contains(&app) })),
        None => j(StatusCode::OK, json!({ "locale": "en", "on": false })),
    }
}

/// `GET /internal/notifications?sub=&app=&since=&before=&limit=`: one person's, that app's only.
async fn internal_list(State(st): St, req: Request) -> Response {
    let (p, _, q, _) = match internal(&st, req).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let app = match acting_as(&p, q.app.as_deref()) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(u) = q.sub.as_deref().and_then(|s| person_for(&st, s, &app)) else { return bad("sub: not a person of this app") };
    j(StatusCode::OK, answer(&st, &u.sub, Some(&app), &q))
}

async fn internal_change(st: &AppState, req: Request, clear: bool) -> Response {
    let (p, _, _, b) = match internal(st, req).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let app = match acting_as(&p, b["app"].as_str()) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(u) = b["sub"].as_str().and_then(|s| person_for(st, s, &app)) else { return bad("sub: not a person of this app") };
    let ids = ids_of(&b);
    let done = if clear { st.notifications.clear(&u.sub, Some(&app), ids.as_deref()) } else { st.notifications.mark_read(&u.sub, Some(&app), ids.as_deref()) };
    match done {
        Ok(n) => j(StatusCode::OK, json!({ "unread": n })),
        Err(e) => store_failed(e),
    }
}

/// `POST /internal/notifications/read {sub, app, ids?}`
async fn internal_read(State(st): St, req: Request) -> Response {
    internal_change(&st, req, false).await
}

/// `POST /internal/notifications/clear {sub, app, ids?}`
async fn internal_clear(State(st): St, req: Request) -> Response {
    internal_change(&st, req, true).await
}

// --- OwnWing's own -------------------------------------------------------------------------------

/// Post one of OwnWing's own notifications to `user`, its words in their language (`words` runs in
/// it: `t()` inside answers in that language). `url` a path on OwnWing. Never fails the caller.
pub fn own(st: &AppState, user: &User, kind: &str, url: &str, key: Option<String>, words: impl FnOnce() -> (String, Option<String>)) {
    let (title, body) = crate::lang::scoped(&language_of(st, user), words);
    let n = New { app: OWN.into(), kind: kind.into(), title, body, url: Some(url.into()), actions: vec![], key };
    if let Err(e) = st.notifications.post(&user.sub, n) {
        tracing::warn!("notifications: {e}");
    }
}

/// A phone, a Mac or the Windows app signed in to this person's account.
pub fn new_device(st: &AppState, user: &User, device: &str, name: &str) {
    own(st, user, "device.new", &format!("/security/devices/{device}"), None, || {
        (t("notifications.device_new", "New sign-in on {name}", &[("name", name.into())]), Some(t("notifications.device_new_body", "If this wasn't you, sign it out in Sign-in & security.", &[])))
    });
}

/// A coding agent was connected to this person's account.
pub fn agent_connected(st: &AppState, user: &User, name: &str) {
    own(st, user, "agent.connected", "/security/agents", None, || {
        (t("notifications.agent_connected", "{name} can now use your apps", &[("name", name.into())]), Some(t("notifications.agent_connected_body", "A coding agent was connected to your account. You can change or remove its access in Sign-in & security.", &[])))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Notifications {
        Notifications::new(std::env::temp_dir().join(format!("hid-notif-{}", crate::token::random_b64(6).replace(['-', '_'], "x"))).to_str().unwrap())
    }

    fn new(app: &str, kind: &str, key: Option<&str>) -> New {
        New { app: app.into(), kind: kind.into(), title: format!("{app} {kind}"), key: key.map(Into::into), ..Default::default() }
    }

    #[test]
    fn posts_newest_first_replaces_by_key_and_respects_off() {
        let s = store();
        let a = s.post("owner", new("files", "share", None)).unwrap().unwrap();
        let b = s.post("owner", new("photos", "storage.low", Some("disk"))).unwrap().unwrap();
        let c = s.post("owner", new("photos", "storage.low", Some("disk"))).unwrap().unwrap();
        let p = s.person("owner");
        assert_eq!(p.items.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), [c.as_str(), a.as_str()], "the keyed one replaced, newest first");
        assert!(p.items[0].time > p.items[1].time, "strictly newer");
        assert_ne!(b, c);
        s.set_on("owner", "files", false).unwrap();
        assert_eq!(s.post("owner", new("files", "share", None)).unwrap(), None, "off: nothing kept");
        s.set_on("owner", "files", true).unwrap();
        assert!(s.post("owner", new("files", "share", None)).unwrap().is_some());
    }

    #[test]
    fn read_and_clear_by_app_or_ids() {
        let s = store();
        let f = s.post("u_abc", new("files", "share", None)).unwrap().unwrap();
        s.post("u_abc", new("files", "request", None)).unwrap();
        s.post("u_abc", new("photos", "backup.done", None)).unwrap();
        assert_eq!(s.mark_read("u_abc", Some("files"), Some(&[f.clone()])).unwrap(), 1, "one of Files' left");
        assert_eq!(s.mark_read("u_abc", None, None).unwrap(), 0);
        assert_eq!(s.clear("u_abc", Some("photos"), None).unwrap(), 0);
        assert_eq!(s.person("u_abc").items.len(), 2);
        assert!(s.post("../etc", new("files", "share", None)).is_err(), "never a path");
    }

    #[test]
    fn prunes_old_and_too_many() {
        let now = 1_000 * DAY_MS;
        let mut p = Person::default();
        let at = |age_days: u64, read: bool| Stored { id: format!("{age_days}{read}"), app: "files".into(), kind: "k".into(), title: "t".into(), body: None, url: None, time: now - age_days * DAY_MS, read, actions: vec![], key: None };
        p.items = vec![at(1, true), at(31, true), at(31, false), at(91, false)];
        prune(&mut p, now);
        assert_eq!(p.items.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["1true", "31false"]);
        p.items = (0..MAX_KEPT as u64 + 5).map(|i| Stored { time: now - i, ..at(0, false) }).collect();
        prune(&mut p, now);
        assert_eq!(p.items.len(), MAX_KEPT);
    }

    #[test]
    fn kinds_and_paths() {
        for k in ["share", "backup.failed", "round-done", "a_1"] {
            assert!(valid_kind(k), "{k}");
        }
        for k in ["", "Share", ".x", "a b", &"x".repeat(41)] {
            assert!(!valid_kind(k), "{k}");
        }
        assert!(valid_path("/a/42?x=1") && !valid_path("//evil.example") && !valid_path("https://x") && !valid_path("/a b"));
        let n = parse_new("files".into(), &json!({ "kind": "share", "title": "  Shared\nwith you ", "url": "/f/1", "actions": [{ "id": "open", "title": "Open", "url": "/f/1" }] }), None).unwrap();
        assert_eq!((n.title.as_str(), n.actions.len()), ("Shared with you", 1));
        assert!(parse_new("x".into(), &json!({ "kind": "share", "title": "t" }), Some(&["round.done".to_string()])).is_err(), "an undeclared kind");
        assert!(parse_new("x".into(), &json!({ "kind": "share", "title": "t", "url": "https://elsewhere" }), None).is_err());
    }
}

//! Across the apps (packages/contracts/workspace/README.md, packages/contracts/auth/README.md § Across the apps): one
//! search over every app a person may use, what each person's data takes in each app with a soft
//! quota, and removing a person for good (every app's export, then every app's erase, then here).
//!
//! Home on the web, the iPhone and Android asks here (`/api/search`, `/api/hub`), with the browser
//! session or the phone's access token: one fan-out, the same answers on every system.
//!
//! Two ways to reach an app, both server to server:
//! - **as the person** (search, the hub): a Home token for that app minted from the person's own
//!   session, the browser's or the phone's (`amr` "device", like the phone's token exchange, never a fresh check), traded
//!   at the app's `POST /api/auth/phone` for a session of the app's own, kept a few minutes;
//! - **as OwnWing** (usage, export, erase): `X-OwnWing-Service: <event token>` whose `evt` names
//!   the call, at the application's `eventsUrl` only (the stack's network).
//!
//! An app that answers 404 has nothing there and is left out; one that fails is named.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::{
    Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::applications::{AppKind, Application};
use crate::api::{St, body_json, caller, err, j, not_fresh, ok, signed_out};
use crate::audit::Entry;
use crate::env::{now_ms, now_s};
use crate::lang::t;
use crate::token::{Event, random_b64, sign_event};
use crate::users::{Kind, Status, User};

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/search", get(search))
        .route("/api/hub", get(hub))
        .route("/api/hub/thumb", get(thumb))
        .route("/api/account/storage", get(account_storage))
        .route("/api/admin/storage", get(admin_storage))
        .route("/api/admin/people/{sub}/storage", get(person_storage))
        .route("/api/admin/people/{sub}/erase", get(erase_status).post(erase_start))
}

/// How long one app may take to answer a search or a usage question.
const ASK: Duration = Duration::from_secs(4);
/// How long OwnWing keeps the app session it traded for (apps keep theirs a day).
const KEEP_MS: u64 = 10 * 60_000;

struct Shared {
    /// short questions (search, usage, erase)
    quick: reqwest::Client,
    /// exports: as long as they take
    slow: reqwest::Client,
    /// (sub, OwnWing session, app) → (the app's session, kept until)
    sessions: Mutex<HashMap<(String, String, String), (AppAuth, u64)>>,
    /// removals for good, by person: the latest job of each
    jobs: Mutex<HashMap<String, Value>>,
}

fn shared() -> &'static Shared {
    static S: OnceLock<Shared> = OnceLock::new();
    S.get_or_init(|| Shared {
        quick: reqwest::Client::builder().timeout(ASK).build().expect("http client"),
        slow: reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).build().expect("http client"),
        sessions: Mutex::default(),
        jobs: Mutex::default(),
    })
}

/// Where OwnWing asks an app as OwnWing: its `eventsUrl` (the Docker network), only.
fn service_base(a: &Application) -> Option<String> {
    a.events_url.as_deref().map(|u| u.trim_end_matches('/').to_string()).filter(|u| !u.is_empty())
}

/// Where OwnWing asks an app as the person: its `eventsUrl` when it has one, else its public origin.
fn person_base(a: &Application) -> Option<String> {
    service_base(a).or_else(|| Some(a.home_url()).filter(|u| !u.is_empty()))
}

/// The session an app gave for the person: a token (`{"token"}`, sent as a bearer) or a cookie
/// (`Set-Cookie`, sent back as it came: Photos' sessions are cookies only).
#[derive(Clone, Debug, PartialEq, Eq)]
enum AppAuth {
    Bearer(String),
    Cookie(String),
}

impl AppAuth {
    /// The session in an exchange's answer: its `token`, else its first `Set-Cookie` (`name=value`).
    fn of(headers: &reqwest::header::HeaderMap, body: &Value) -> Option<AppAuth> {
        if let Some(t) = body["token"].as_str().filter(|t| !t.is_empty()) {
            return Some(AppAuth::Bearer(t.to_string()));
        }
        headers
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|c| c.split(';').next().map(str::trim))
            .find(|kv| kv.split_once('=').is_some_and(|(k, v)| !k.is_empty() && !v.is_empty()))
            .map(|kv| AppAuth::Cookie(kv.to_string()))
    }
}

/// A request to `a` as the person. Reached on the stack's network, it carries the app's own public
/// host, as the proxy's requests do: a server that answers two apps (Calendar and Reminders) tells
/// them apart by it.
fn as_person(req: reqwest::RequestBuilder, a: &Application, auth: Option<&AppAuth>) -> reqwest::RequestBuilder {
    let mut req = req;
    if service_base(a).is_some()
        && let Some(host) = a.home_url().split_once("://").map(|(_, h)| h.trim_end_matches('/').to_string()).filter(|h| !h.is_empty())
    {
        req = req.header(reqwest::header::HOST, host);
    }
    match auth {
        Some(AppAuth::Bearer(t)) => req.bearer_auth(t),
        Some(AppAuth::Cookie(c)) => req.header(reqwest::header::COOKIE, c),
        None => req,
    }
}

/// A service token for `evt` about `sub`, for app `aud` (packages/contracts/workspace § A service call).
pub fn service_token(st: &AppState, aud: &str, sub: &str, evt: &str) -> String {
    let t = now_s();
    sign_event(&st.key, &Event { iss: st.env.issuer.clone(), sub: sub.into(), aud: aud.into(), iat: t, exp: t + 120, jti: random_b64(16), evt: evt.into(), theme: None, locale: None, sid: None })
}

/// The apps OwnWing asks about people's data: enabled web apps with an `eventsUrl`.
fn service_apps(st: &AppState) -> Vec<Application> {
    st.apps.all().into_iter().filter(|a| a.enabled && a.kind == AppKind::Web && service_base(a).is_some()).collect()
}

/// `path` (an app's answer: a path on its own address) made absolute on its public origin.
/// An address already on the app's own origin is kept as it is (Notes answers those).
pub(crate) fn absolute(origin: &str, path: &str) -> Option<String> {
    let origin = origin.trim_end_matches('/');
    if path.starts_with('/') && !path.starts_with("//") {
        Some(format!("{origin}{path}"))
    } else if !origin.is_empty() && path.strip_prefix(origin).is_some_and(|rest| rest.starts_with('/') && !rest.starts_with("//")) {
        Some(path.to_string())
    } else {
        None
    }
}

// --- as the person -------------------------------------------------------------------------------

/// The person's session (`b_<browser>` or `d_<device>`), as the apps' sessions will be tied to it.
#[derive(Clone)]
struct Asker {
    user: User,
    sid: String,
    auth_time: i64,
}

impl Asker {
    /// The person calling: a browser session or the phone's access token (`api::caller`).
    fn of(st: &AppState, headers: &HeaderMap) -> Option<Asker> {
        let c = caller(st, headers)?;
        Some(Asker { sid: c.sid?, auth_time: c.auth_time, user: c.user })
    }
}

/// A session of `a`'s own for the person (traded for a Home token at `/api/auth/phone`), kept a
/// few minutes; `fresh` trades again (the last one was refused).
/// `Ok(None)`: the app has no sign-in for the phone (404), so nothing to ask it as the person.
async fn app_session(st: &AppState, who: &Asker, a: &Application, scopes: &[String], fresh: bool) -> Result<Option<AppAuth>, String> {
    let key = (who.user.sub.clone(), who.sid.clone(), a.id.clone());
    if !fresh && let Some((tok, until)) = shared().sessions.lock().unwrap().get(&key).cloned() && until > now_ms() {
        return Ok(Some(tok));
    }
    let base = person_base(a).ok_or("no address")?;
    let token = crate::api::mint(st, &who.user, &a.id, scopes, who.auth_time, "device", None, 60, Some(who.sid.clone()));
    let r = as_person(shared().quick.post(format!("{base}/api/auth/phone")), a, None).json(&json!({ "token": token })).send().await.map_err(|e| e.to_string())?;
    if r.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !r.status().is_success() {
        return Err(format!("{} refused the sign-in: {}", a.id, r.status()));
    }
    let headers = r.headers().clone();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    let auth = AppAuth::of(&headers, &v).ok_or_else(|| format!("{} gave no session", a.id))?;
    shared().sessions.lock().unwrap().insert(key, (auth.clone(), now_ms() + KEEP_MS));
    Ok(Some(auth))
}

/// What an app answered a person's question.
enum Answer {
    Json(Value),
    /// 404: it has nothing of the kind
    Absent,
    Failed,
}

/// `GET <app><path>` as the person, through their app session (traded again once on a 401).
async fn ask_as(st: &AppState, who: &Asker, a: &Application, scopes: &[String], path: &str) -> Answer {
    let Some(base) = person_base(a) else { return Answer::Absent };
    ask_url(st, who, a, scopes, &format!("{base}{path}")).await
}

/// `GET <url>` (on `a`'s service) as the person, through their app session (traded again once on a 401).
async fn ask_url(st: &AppState, who: &Asker, a: &Application, scopes: &[String], url: &str) -> Answer {
    for fresh in [false, true] {
        let tok = match app_session(st, who, a, scopes, fresh).await {
            Ok(Some(tok)) => tok,
            Ok(None) => return Answer::Absent,
            Err(e) => {
                tracing::warn!("{}: no session for {}: {e}", a.id, who.user.username);
                return Answer::Failed;
            }
        };
        let r = match as_person(shared().quick.get(url), a, Some(&tok)).send().await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("{} didn't answer: {e}", a.id);
                return Answer::Failed;
            }
        };
        match r.status() {
            StatusCode::UNAUTHORIZED if !fresh => continue,
            StatusCode::NOT_FOUND => return Answer::Absent,
            s if s.is_success() => return r.json().await.map_or(Answer::Failed, Answer::Json),
            s => {
                tracing::warn!("{} answered {s}", a.id);
                return Answer::Failed;
            }
        }
    }
    Answer::Failed
}

/// The web apps the person may use now, each with their scopes there.
fn usable(st: &AppState, user: &User) -> Vec<(Application, Vec<String>)> {
    st.apps.all().into_iter().filter(|a| a.enabled && a.kind == AppKind::Web).filter_map(|a| crate::api::may_use(st, user, &a.id).ok().map(|s| (a, s))).collect()
}

/// Where `a` answers the Home search, on its service: every core app at `/api/search`; an extension
/// only when its manifest declares `search` (read from the manifests now, so a removed extension is
/// gone at once); None: it isn't asked.
pub(crate) fn search_url(st: &AppState, a: &Application) -> Option<String> {
    if crate::users::core(&a.id).is_some() {
        return person_base(a).map(|b| format!("{b}/api/search"));
    }
    st.env.seed.apps.iter().find(|s| s.extension && s.id == a.id).and_then(|s| s.search.clone())
}

#[derive(Deserialize)]
struct SearchQ {
    #[serde(default)]
    q: String,
    limit: Option<usize>,
}

/// `GET /api/search?q=&limit=`: every app the person may use that answers search (every core app,
/// an extension that declares it), asked at once as them, 4 s each, grouped by app in the
/// launcher's order (packages/contracts/workspace § Search). The browser's session or the phone's.
async fn search(State(st): St, headers: HeaderMap, Query(q): Query<SearchQ>) -> Response {
    let Some(who) = Asker::of(&st, &headers) else { return signed_out() };
    let text = q.q.trim().chars().take(200).collect::<String>();
    if text.is_empty() {
        return ok(json!({ "groups": [], "unavailable": [] }));
    }
    let limit = q.limit.unwrap_or(8).clamp(1, 50);
    let query = format!("q={}&limit={limit}", urlencoding::encode(&text));
    let mut set = tokio::task::JoinSet::new();
    let apps = usable(&st, &who.user);
    for (i, (a, scopes)) in apps.into_iter().enumerate() {
        let Some(url) = search_url(&st, &a) else { continue };
        let (st, who, url) = (st.clone(), who.clone(), format!("{url}{}{query}", if url.contains('?') { '&' } else { '?' }));
        set.spawn(async move {
            // one app's whole answer (its sign-in included) is time-boxed: a slow app is named, never waited for
            let answer = tokio::time::timeout(ASK, ask_url(&st, &who, &a, &scopes, &url)).await.unwrap_or_else(|_| {
                tracing::warn!("{} took longer than {} s to search", a.id, ASK.as_secs());
                Answer::Failed
            });
            (i, a, answer)
        });
    }
    let mut got = vec![];
    while let Some(Ok(x)) = set.join_next().await {
        got.push(x);
    }
    got.sort_by_key(|(i, _, _)| *i);
    let (mut groups, mut unavailable) = (vec![], vec![]);
    for (_, a, answer) in got {
        match answer {
            Answer::Json(v) => {
                let origin = a.home_url();
                let items: Vec<Value> = v["items"].as_array().into_iter().flatten().take(limit).filter_map(|it| hit(it, &origin, &a.id)).collect();
                if !items.is_empty() {
                    groups.push(json!({ "app": a.id, "name": a.name, "url": origin, "items": items }));
                }
            }
            Answer::Absent => {}
            Answer::Failed => unavailable.push(a.id.clone()),
        }
    }
    ok(json!({ "groups": groups, "unavailable": unavailable }))
}

/// One app's hit, checked and with its addresses made absolute; a malformed one is dropped.
fn hit(it: &Value, origin: &str, app: &str) -> Option<Value> {
    let id = match &it["id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let title = it["title"].as_str()?;
    let url = absolute(origin, it["url"].as_str()?)?;
    let mut v = json!({ "id": id, "title": title, "kind": it["kind"].as_str().unwrap_or("item"), "url": url });
    if let Some(s) = it["subtitle"].as_str() {
        v["subtitle"] = json!(s);
    }
    if let Some(d) = it["date"].as_i64() {
        v["date"] = json!(d);
    }
    if let Some(path) = it["thumb"].as_str().and_then(|p| absolute(origin, p)).and_then(|u| u.strip_prefix(origin).map(str::to_string)).filter(|p| thumb_path_ok(p)) {
        v["thumb"] = json!(thumb_url(app, &path));
    }
    Some(v)
}

/// A picture from an app, served by OwnWing itself: Home can't show an app's own thumbnail
/// address, because each app's cookie stays on its own site (and private names are each their own
/// site), so OwnWing fetches it as the person, like the lists around it.
fn thumb_url(app: &str, path: &str) -> String {
    format!("/api/hub/thumb?app={}&path={}", urlencoding::encode(app), urlencoding::encode(path))
}

/// Only an app's thumbnail paths (`/t/<id>/<size>`, with its `?v=`): nothing else is fetched.
fn thumb_path_ok(p: &str) -> bool {
    p.starts_with("/t/") && p.len() <= 200 && !p.contains("..") && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/?=&._-".contains(&b))
}

#[derive(Deserialize)]
struct ThumbQ {
    app: String,
    path: String,
}

/// `GET /api/hub/thumb?app=&path=`: one thumbnail from an app the person may use, as them (the browser or the phone).
async fn thumb(State(st): St, headers: HeaderMap, Query(q): Query<ThumbQ>) -> Response {
    let Some(who) = Asker::of(&st, &headers) else { return signed_out() };
    if !thumb_path_ok(&q.path) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some((a, scopes)) = usable(&st, &who.user).into_iter().find(|(a, _)| a.id == q.app) else { return StatusCode::NOT_FOUND.into_response() };
    let Some(base) = person_base(&a) else { return StatusCode::NOT_FOUND.into_response() };
    for fresh in [false, true] {
        let Ok(Some(tok)) = app_session(&st, &who, &a, &scopes, fresh).await else { return StatusCode::NOT_FOUND.into_response() };
        let Ok(r) = as_person(shared().quick.get(format!("{base}{}", q.path)), &a, Some(&tok)).send().await else { return StatusCode::BAD_GATEWAY.into_response() };
        if r.status() == StatusCode::UNAUTHORIZED && !fresh {
            continue;
        }
        let kind = r.headers().get(axum::http::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        if !r.status().is_success() || !kind.starts_with("image/") {
            return StatusCode::NOT_FOUND.into_response();
        }
        let Ok(body) = r.bytes().await else { return StatusCode::BAD_GATEWAY.into_response() };
        return ([(axum::http::header::CONTENT_TYPE, kind), (axum::http::header::CACHE_CONTROL, "private, max-age=3600".to_string())], body).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

#[derive(Deserialize)]
struct HubQ {
    tz: Option<String>,
}

/// `GET /api/hub?tz=America/Toronto`: what Home shows above the apps on every system: Today, the next events and the
/// reminders due (`calendar`, `reminders`: `/api/today?days=1`), by time; empty when neither app is
/// the person's or has anything. `tz` is the device's zone, whose day it is (without it, each server's own). The browser's session
/// or the phone's.
async fn hub(State(st): St, headers: HeaderMap, Query(q): Query<HubQ>) -> Response {
    let Some(who) = Asker::of(&st, &headers) else { return signed_out() };
    let apps = usable(&st, &who.user);
    let zone = q.tz.filter(|z| z.len() <= 64 && z.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b))).map(|z| format!("&tz={z}")).unwrap_or_default();
    let day = format!("/api/today?days=1{zone}");
    let mut today = vec![];
    for id in ["calendar", "reminders"] {
        let Some((a, scopes)) = apps.iter().find(|(a, _)| a.id == id) else { continue };
        if let Answer::Json(v) = ask_as(&st, &who, a, scopes, &day).await {
            let origin = a.home_url();
            for it in v["items"].as_array().into_iter().flatten().take(20) {
                let Some(url) = it["url"].as_str().and_then(|u| absolute(&origin, u)) else { continue };
                let mut x = it.clone();
                x["url"] = json!(url);
                x["app"] = json!(a.id);
                today.push(x);
            }
        }
    }
    // by time: an event's start, a reminder's due (none: today, first)
    today.sort_by_key(|x| x["start"].as_i64().or(x["due"].as_i64()).unwrap_or(0));
    ok(json!({ "today": today }))
}

// --- storage -------------------------------------------------------------------------------------

/// What `user`'s data takes in every app (packages/contracts/workspace § Storage), asked at once.
pub async fn storage_of(st: &Arc<AppState>, user: &User) -> Value {
    let mut set = tokio::task::JoinSet::new();
    for (i, a) in service_apps(st).into_iter().enumerate() {
        let (st, sub) = (st.clone(), user.sub.clone());
        set.spawn(async move {
            let base = service_base(&a).unwrap_or_default();
            let r = shared().quick.get(format!("{base}/api/usage")).header("x-ownwing-service", service_token(&st, &a.id, &sub, "usage")).send().await;
            let answer = match r {
                Ok(r) if r.status() == StatusCode::NOT_FOUND => Answer::Absent,
                Ok(r) if r.status().is_success() => r.json().await.map_or(Answer::Failed, Answer::Json),
                _ => Answer::Failed,
            };
            (i, a, answer)
        });
    }
    let mut got = vec![];
    while let Some(Ok(x)) = set.join_next().await {
        got.push(x);
    }
    got.sort_by_key(|(i, _, _)| *i);
    let (mut apps, mut unavailable, mut total) = (vec![], vec![], 0u64);
    for (_, a, answer) in got {
        match answer {
            Answer::Json(v) => {
                let bytes = v["bytes"].as_u64().unwrap_or(0);
                total = total.saturating_add(bytes);
                let mut row = json!({ "app": a.id, "name": a.name, "bytes": bytes });
                if let Some(n) = v["items"].as_u64() {
                    row["items"] = json!(n);
                }
                apps.push(row);
            }
            Answer::Absent => {}
            Answer::Failed => unavailable.push(a.id.clone()),
        }
    }
    json!({ "sub": user.sub, "total": total, "quotaBytes": user.quota_bytes, "over": user.quota_bytes.is_some_and(|q| total > q), "apps": apps, "unavailable": unavailable })
}

/// `GET /api/account/storage`: the person's own (a browser, or the phone).
async fn account_storage(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(storage_of(&st, &c.user).await)
}

/// The calling admin; `change`: they must have proved who they are just now.
fn admin(st: &AppState, headers: &HeaderMap, change: bool) -> Result<User, Response> {
    let Some(c) = caller(st, headers) else { return Err(signed_out()) };
    if c.user.kind != Kind::Admin {
        return Err(err(StatusCode::FORBIDDEN, &t("err.only_ownwing_admin_can_do", "Only an OwnWing admin can do this.", &[])));
    }
    if change && !c.fresh {
        return Err(not_fresh());
    }
    Ok(c.user)
}

/// `GET /api/admin/storage`: every person's.
async fn admin_storage(State(st): St, headers: HeaderMap) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    let mut people = vec![];
    for u in st.users.all().into_iter().filter(|u| u.status != Status::Removed) {
        people.push(storage_of(&st, &u).await);
    }
    ok(json!({ "people": people }))
}

/// `GET /api/admin/people/<sub>/storage`: one person's.
async fn person_storage(State(st): St, headers: HeaderMap, Path(sub): Path<String>) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    match st.users.get(&sub).filter(|u| u.status != Status::Removed) {
        Some(u) => ok(storage_of(&st, &u).await),
        None => err(StatusCode::NOT_FOUND, &t("err.no_such_person", "No such person.", &[])),
    }
}

// --- removing a person for good ------------------------------------------------------------------

/// Where exports land: `OWNWING_ID_ARCHIVE`, else `<data>/archive`.
fn archive_root(st: &AppState) -> PathBuf {
    std::env::var("OWNWING_ID_ARCHIVE").ok().filter(|v| !v.trim().is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(&st.env.data).join("archive"))
}

/// `YYYY-MM-DD` of a Unix time in seconds (UTC).
fn day(secs: i64) -> String {
    // Howard Hinnant's civil_from_days
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn set_job(sub: &str, f: impl FnOnce(&mut Value)) {
    let mut jobs = shared().jobs.lock().unwrap();
    if let Some(j) = jobs.get_mut(sub) {
        f(j);
    }
}

/// `GET /api/admin/people/<sub>/erase`: the latest removal of this person, while OwnWing runs.
async fn erase_status(State(st): St, headers: HeaderMap, Path(sub): Path<String>) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    match shared().jobs.lock().unwrap().get(&sub) {
        Some(job) => ok(job.clone()),
        None => err(StatusCode::NOT_FOUND, &t("err.no_removal", "Nothing is being removed for this person.", &[])),
    }
}

/// `POST /api/admin/people/<sub>/erase {confirm}`: export everything of theirs from every app, then
/// erase it there, then remove them. Fresh, typed: `confirm` is their username.
async fn erase_start(State(st): St, headers: HeaderMap, Path(sub): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    if by.sub == sub {
        return err(StatusCode::FORBIDDEN, &t("err.not_your_own_account", "You can't do this to your own account.", &[]));
    }
    let Some(user) = st.users.get(&sub).filter(|u| u.status != Status::Removed) else {
        return err(StatusCode::NOT_FOUND, &t("err.no_such_person", "No such person.", &[]));
    };
    if user.is_owner() {
        return err(StatusCode::FORBIDDEN, &t("err.owner_never_erased", "The owner can never be removed.", &[]));
    }
    if body_json(&body)["confirm"].as_str().map(str::trim) != Some(user.username.as_str()) {
        return err(StatusCode::BAD_REQUEST, &t("err.type_their_username", "Type their username to confirm.", &[]));
    }
    let apps = service_apps(&st);
    let folder = format!("{}-{}", user.username, day(now_s()));
    let job = json!({
        "sub": user.sub, "username": user.username, "state": "exporting", "archive": folder,
        "apps": apps.iter().map(|a| json!({ "app": a.id, "name": a.name, "exported": false, "erased": false })).collect::<Vec<_>>(),
        "startedAt": now_ms(),
    });
    {
        let mut jobs = shared().jobs.lock().unwrap();
        if jobs.get(&sub).is_some_and(|j| matches!(j["state"].as_str(), Some("exporting" | "erasing"))) {
            return err(StatusCode::CONFLICT, &t("err.removal_running", "This person is already being removed.", &[]));
        }
        jobs.insert(sub.clone(), job.clone());
    }
    // paused first (as Remove asks): nothing new of theirs arrives while the apps export; a failed
    // export leaves them paused, to resume or try again
    if user.status != Status::Suspended {
        if let Err(e) = st.users.set_status(&sub, Status::Suspended) {
            shared().jobs.lock().unwrap().remove(&sub);
            return err(StatusCode::BAD_REQUEST, &e.to_string());
        }
        crate::api::sign_out_everywhere(&st, &sub, "admin");
    }
    let ip = crate::session::client_ip(&headers);
    let st2 = st.clone();
    tokio::spawn(async move { run_erase(st2, by, user, apps, folder, ip).await });
    j(StatusCode::ACCEPTED, json!({ "ok": true, "data": job }))
}

/// The removal itself: every export, then (all of them done) every erase, then OwnWing.
async fn run_erase(st: Arc<AppState>, by: User, user: User, apps: Vec<Application>, folder: String, ip: String) {
    let sub = user.sub.clone();
    let dir = archive_root(&st).join(&folder);
    let outcome = erase_steps(&st, &user, &apps, &dir).await;
    let state = match &outcome {
        Ok(()) => {
            // as Remove does: never reused, signed out everywhere, passkeys forgotten
            match st.users.set_status(&sub, Status::Removed) {
                Ok(_) => {
                    let _ = st.passkeys.remove(&sub, None);
                    st.notifications.forget(&sub);
                    crate::api::sign_out_everywhere(&st, &sub, "admin");
                    "done"
                }
                Err(e) => {
                    set_job(&sub, |j| j["error"] = json!(e.to_string()));
                    "failed"
                }
            }
        }
        Err(e) => {
            set_job(&sub, |j| j["error"] = json!(e));
            "failed"
        }
    };
    set_job(&sub, |j| {
        j["state"] = json!(state);
        j["finishedAt"] = json!(now_ms());
    });
    let detail = shared().jobs.lock().unwrap().get(&sub).cloned().unwrap_or_default();
    st.outpost.forget_all();
    st.audit.log(Entry { event: "admin.erase", actor: Some(&by.sub), subject: Some(&sub), ip: Some(&ip), detail: json!({ "username": user.username, "state": state, "archive": folder, "apps": detail["apps"], "error": detail["error"] }) });
    tracing::info!("removal of {} for good: {state}", user.username);
}

fn mark(sub: &str, app: &str, field: &str, v: Value) {
    set_job(sub, |j| {
        if let Some(row) = j["apps"].as_array_mut().and_then(|a| a.iter_mut().find(|r| r["app"] == app)) {
            row[field] = v;
        }
    });
}

async fn erase_steps(st: &AppState, user: &User, apps: &[Application], dir: &std::path::Path) -> Result<(), String> {
    let sub = &user.sub;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for a in apps {
        let base = service_base(a).unwrap_or_default();
        let r = shared().slow.post(format!("{base}/api/export")).header("x-ownwing-service", service_token(st, &a.id, sub, "export")).send().await;
        let mut r = match r {
            Ok(r) => r,
            Err(e) => {
                mark(sub, &a.id, "error", json!(e.to_string()));
                return Err(format!("{} could not export: {e}", a.name));
            }
        };
        match r.status() {
            StatusCode::NOT_FOUND | StatusCode::NO_CONTENT => {}
            s if s.is_success() => {
                use std::io::Write;
                let path = dir.join(format!("{}.zip", a.id));
                let mut f = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                loop {
                    match r.chunk().await {
                        Ok(Some(b)) => f.write_all(&b).map_err(|e| format!("{}: {e}", path.display()))?,
                        Ok(None) => break,
                        Err(e) => {
                            mark(sub, &a.id, "error", json!(e.to_string()));
                            return Err(format!("{} could not export: {e}", a.name));
                        }
                    }
                }
                f.sync_all().map_err(|e| format!("{}: {e}", path.display()))?;
            }
            s => {
                mark(sub, &a.id, "error", json!(format!("{s}")));
                return Err(format!("{} could not export: {s}", a.name));
            }
        }
        mark(sub, &a.id, "exported", json!(true));
    }
    set_job(sub, |j| j["state"] = json!("erasing"));
    for a in apps {
        let base = service_base(a).unwrap_or_default();
        let r = shared().quick.post(format!("{base}/api/erase")).timeout(Duration::from_secs(600)).header("x-ownwing-service", service_token(st, &a.id, sub, "erase")).send().await;
        match r {
            Ok(r) if r.status().is_success() || r.status() == StatusCode::NOT_FOUND => mark(sub, &a.id, "erased", json!(true)),
            Ok(r) => {
                mark(sub, &a.id, "error", json!(format!("{}", r.status())));
                return Err(format!("{} could not erase: {}", a.name, r.status()));
            }
            Err(e) => {
                mark(sub, &a.id, "error", json!(e.to_string()));
                return Err(format!("{} could not erase: {e}", a.name));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_796_083_200), "2026-12-01");
        assert_eq!(day(951_782_400), "2000-02-29");
    }

    #[test]
    fn hits_are_checked_and_made_absolute() {
        let o = "https://files.example.com";
        let h = hit(&json!({ "id": 14, "title": "Lease.pdf", "kind": "pdf", "url": "/drive/3?open=14", "thumb": "/t/14/s?v=ab_1", "date": 5 }), o, "files").unwrap();
        assert_eq!(h, json!({ "id": "14", "title": "Lease.pdf", "kind": "pdf", "url": "https://files.example.com/drive/3?open=14", "date": 5, "thumb": "/api/hub/thumb?app=files&path=%2Ft%2F14%2Fs%3Fv%3Dab_1" }));
        // a thumbnail is only ever one of the app's own /t/ paths
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "/a", "thumb": "/api/export" }), o, "files").unwrap().get("thumb").is_none());
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "/a", "thumb": "/t/../api/erase" }), o, "files").unwrap().get("thumb").is_none());
        // an address elsewhere is never passed on
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "https://evil.example.com/" }), o, "files").is_none());
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "//evil.example.com/" }), o, "files").is_none());
        // an address on the app's own origin stays; one that only starts like it doesn't
        assert_eq!(hit(&json!({ "id": "n_1", "title": "Tart", "kind": "note", "url": "https://files.example.com/note/n_1" }), o, "notes").unwrap()["url"], "https://files.example.com/note/n_1");
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "https://files.example.com.evil.example/a" }), o, "files").is_none());
        assert!(hit(&json!({ "id": "1", "title": "x", "url": "https://files.example.com//evil.example.com/" }), o, "files").is_none());
        assert!(hit(&json!({ "id": "1", "url": "/a" }), o, "files").is_none());
        let h = hit(&json!({ "id": "1", "title": "x", "url": "/a", "thumb": "javascript:alert(1)" }), o, "files").unwrap();
        assert!(h.get("thumb").is_none());
    }
}

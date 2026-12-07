//! Living together, at the gateway (tools/agent/design/multi-user.md § Family and shared albums). Two
//! more libraries run beside the people's, each an ordinary `photos serve` on its own folder:
//!
//! - **The family library** (`_family`, `<users>/_family/Photos`): everyone in the family (the
//!   `library` and `shared` scopes) sees it and changes it, like their own. A client asks for it
//!   with `space=family|both` on `/api/timeline`: its photos come back with the high bit of their
//!   id set (`FAMILY_BIT`), and every per-photo route with such an id (`/api/asset/{id}…`,
//!   `/api/full|original|video/{id}`, the `ids` of `/api/assets/{flags,trash,restore,meta}`) goes to
//!   the family library; `/t/{key}` falls back to it. `POST /api/family/move` moves photos in and
//!   out: the source library moves its own files into the other library's folder, which then
//!   reads them (`family.rs`). The phone's backup sends some by itself (`sweep`, the person's rules).
//! - **Shared albums** (`_shared`, `<users>/_family/Shared Albums`): who may see or add is kept
//!   here, in `gateway.db` (`shared_album`, `shared_grant`, `shared_left`, `shared_item`: who added
//!   what), with the grant shape every OwnWing app uses (`{"grantee":{"kind":"person"|"family",
//!   "sub":…},"role":"viewer"|"editor"}`). The photos are copies, made by the contributor's own
//!   library into the album's folder of `_shared`, where each album is an album with an internal
//!   link; a member's view goes through that link's routes, so the store itself confines it to
//!   the album. No library ever reads another's files or catalogue.
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use tracing::warn;

use crate::gateway::{Gateway, Paths, Person, gw_err, proxy_with};

pub const FAMILY: &str = "_family";
pub const SHARED: &str = "_shared";
/// A family photo's id as clients see it: the family library's id with this bit set.
pub const FAMILY_BIT: u64 = 0x8000_0000;
const ALL_SCOPES: &str = "library purge links shared";

/// Whether a library id is one of the shared spaces.
pub fn is_space(id: &str) -> bool {
    id == FAMILY || id == SHARED
}

/// A space's folders, made if missing: (library, data, appdata).
pub fn space_dirs(paths: &Paths, id: &str) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let lib = match id {
        FAMILY => paths.users_root.join("_family").join("Photos"),
        SHARED => paths.users_root.join("_family").join("Shared Albums"),
        _ => bail!("not a space"),
    };
    let (data, appdata) = (paths.people_data.join(id), paths.people_appdata.join(id));
    for d in [&lib, &data, &appdata] {
        std::fs::create_dir_all(d).with_context(|| format!("make {}", d.display()))?;
    }
    Ok((lib, data, appdata))
}

/// The tables in gateway.db.
pub fn init(c: &rusqlite::Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS shared_album(id INTEGER PRIMARY KEY, owner TEXT NOT NULL, name TEXT NOT NULL,
           store_album INTEGER NOT NULL, token TEXT NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS shared_grant(album_id INTEGER NOT NULL, kind TEXT NOT NULL, sub TEXT NOT NULL, role TEXT NOT NULL,
           PRIMARY KEY(album_id, kind, sub)) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS shared_left(album_id INTEGER NOT NULL, sub TEXT NOT NULL, PRIMARY KEY(album_id, sub)) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS shared_item(album_id INTEGER NOT NULL, asset_id INTEGER NOT NULL, added_by TEXT NOT NULL,
           added_at INTEGER NOT NULL, via TEXT, PRIMARY KEY(album_id, asset_id)) WITHOUT ROWID;",
    )?;
    // which coding agent added it, for a database from before it was kept
    let _ = c.execute("ALTER TABLE shared_item ADD COLUMN via TEXT", []);
    Ok(())
}

/// In the family: has a library of their own and takes part in sharing.
pub fn in_family(p: &Person) -> bool {
    p.can("library") && p.can("shared")
}

/// Who a person is when they reach the family library: themselves, without public links (a
/// family photo's link would have no library to go to).
fn as_family(p: &Person) -> Person {
    Person { scopes: p.scopes.iter().filter(|s| *s != "links").cloned().collect(), ..p.clone() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Editor,
    Owner,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Editor => "editor",
            Role::Owner => "owner",
        }
    }
    fn grant(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "editor" => Some(Role::Editor),
            _ => None,
        }
    }
}

// ---------- talking to libraries ----------

impl Gateway {
    /// The socket of any library: a person's (by sub), the owner's, or a space.
    pub(crate) async fn socket_of(&self, lib: &str) -> Result<PathBuf> {
        let username = if lib == "owner" || is_space(lib) { lib.to_string() } else { self.username_of(lib).context("whose library")? };
        self.library(lib, &username).await
    }

    /// Where a library's files are, as the gateway gave them to it.
    pub(crate) fn library_root(&self, lib: &str) -> Result<PathBuf> {
        if lib == "owner" {
            return Ok(self.paths.owner.library.clone());
        }
        if is_space(lib) {
            return Ok(space_dirs(&self.paths, lib)?.0);
        }
        let u = self.username_of(lib).context("whose library")?;
        Ok(self.paths.users_root.join(u).join("Photos"))
    }
}

fn with_body(method: Method, uri: &str, headers: Option<&HeaderMap>, body: Body) -> Request {
    let mut req = Request::builder().method(method).uri(uri).body(body).expect("request");
    if let Some(h) = headers {
        for (k, v) in h {
            if k != header::CONTENT_LENGTH && k != header::HOST {
                req.headers_mut().append(k.clone(), v.clone());
            }
        }
    }
    req
}

/// A call the gateway makes itself, as the library's own (`x-photos-internal`): its JSON answer.
pub(crate) async fn internal(gw: &Gateway, lib: &str, method: Method, path: &str, body: Value) -> Result<Value> {
    let sock = gw.socket_of(lib).await?;
    let me = Person { sub: lib.to_string(), username: lib.to_string(), scopes: ALL_SCOPES.split(' ').map(str::to_string).collect(), checked_at: 0 };
    let mut req = with_body(method, path, None, Body::from(body.to_string()));
    req.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let res = proxy_with(gw, &sock, req, Some(&me), "gateway", true).await;
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 32 << 20).await?;
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if !status.is_success() {
        bail!("{lib} {path}: {status} {v}");
    }
    Ok(v)
}

/// Passes a request to a library as `who`.
async fn pass(gw: &Gateway, lib: &str, req: Request, who: &Person, client: &str) -> Response {
    match gw.socket_of(lib).await {
        Ok(sock) => proxy_with(gw, &sock, req, Some(who), client, false).await,
        Err(e) => {
            warn!("{lib}: {e:#}");
            gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering")
        }
    }
}

fn json_res(v: Value) -> Response {
    axum::Json(v).into_response()
}

fn err500(e: anyhow::Error) -> Response {
    warn!("spaces: {e:#}");
    gw_err(StatusCode::INTERNAL_SERVER_ERROR, "photos.api.internal", "Something went wrong on the server. Try again in a moment.")
}

fn ids_of(v: &Value) -> Vec<u64> {
    v.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()
}

// ---------- the entry point ----------

/// Answers what belongs to the family library and the shared albums; gives back every other
/// request untouched (`Err`), for the person's own library.
pub async fn route(gw: &Arc<Gateway>, who: &Person, req: Request, client: &str) -> Result<Response, Request> {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    if path == "/api/sharing/people" && method == Method::GET {
        return Ok(if who.can("shared") { json_res(people(gw, who)) } else { forbidden() });
    }
    if path == "/api/shared-albums" || path.starts_with("/api/shared-albums/") {
        if !who.can("shared") {
            return Ok(forbidden());
        }
        return Ok(shared(gw, who, req, client).await);
    }
    if !in_family(who) {
        return Err(req);
    }
    match (method.clone(), path.as_str()) {
        (Method::GET, "/api/family") => return Ok(family_info(gw).await),
        (Method::POST, "/api/family/move") => return Ok(family_move(gw, who, req).await),
        (Method::GET, "/api/timeline") => {
            let space = query_value(req.uri(), "space").unwrap_or_default();
            let view = query_value(req.uri(), "view").unwrap_or_else(|| "library".into());
            if (space == "family" || space == "both") && matches!(view.as_str(), "library" | "favorites" | "videos" | "live") {
                return Ok(space_timeline(gw, who, req, space == "both", client).await);
            }
            return Err(req);
        }
        _ => {}
    }
    if let Some(p) = family_path(&path) {
        let q = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
        let rewrite = method == Method::GET && path.starts_with("/api/asset/") && path.matches('/').count() == 3;
        let (parts, body) = req.into_parts();
        let fwd = with_body(parts.method, &format!("{p}{q}"), Some(&parts.headers), body);
        let res = pass(gw, FAMILY, fwd, &as_family(who), client).await;
        return Ok(if rewrite { tag_asset(res).await } else { res });
    }
    if path.starts_with("/t/") && matches!(method, Method::GET | Method::HEAD) {
        let (uri, headers) = (req.uri().to_string(), req.headers().clone());
        let res = pass(gw, &who.sub, req, who, client).await;
        if res.status() != StatusCode::NOT_FOUND {
            return Ok(res);
        }
        return Ok(pass(gw, FAMILY, with_body(method, &uri, Some(&headers), Body::empty()), &as_family(who), client).await);
    }
    if method == Method::POST && matches!(path.as_str(), "/api/assets/flags" | "/api/assets/trash" | "/api/assets/restore" | "/api/assets/meta") {
        let (parts, body) = req.into_parts();
        let Ok(bytes) = axum::body::to_bytes(body, 4 << 20).await else { return Ok(gw_err(StatusCode::BAD_REQUEST, "photos.api.not_found", "not found")) };
        let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let ids = ids_of(&v);
        if !ids.iter().any(|i| i & FAMILY_BIT != 0) {
            return Err(with_body(parts.method, &parts.uri.to_string(), Some(&parts.headers), Body::from(bytes)));
        }
        let (fam, mine): (Vec<u64>, Vec<u64>) = ids.into_iter().partition(|i| i & FAMILY_BIT != 0);
        let mut last = None;
        for (lib, part) in [(FAMILY, fam.iter().map(|i| i & !FAMILY_BIT).collect::<Vec<_>>()), (who.sub.as_str(), mine)] {
            if part.is_empty() {
                continue;
            }
            let mut b = v.clone();
            b["ids"] = json!(part);
            let as_who = if lib == FAMILY { as_family(who) } else { who.clone() };
            let r = pass(gw, lib, with_body(parts.method.clone(), &parts.uri.to_string(), Some(&parts.headers), Body::from(b.to_string())), &as_who, client).await;
            if !r.status().is_success() {
                return Ok(r);
            }
            last = Some(r);
        }
        return Ok(last.expect("one part at least"));
    }
    Err(req)
}

fn forbidden() -> Response {
    gw_err(StatusCode::FORBIDDEN, "photos.api.shared.not_yours", "That isn't shared with you.")
}

fn query_value(uri: &Uri, key: &str) -> Option<String> {
    uri.query()?.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == key).then(|| v.to_string())
    })
}

/// A per-photo route for a family photo, with the family library's own id.
fn family_path(path: &str) -> Option<String> {
    for prefix in ["/api/asset/", "/api/full/", "/api/original/", "/api/video/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            let (id, tail) = match rest.split_once('/') {
                Some((a, b)) => (a, format!("/{b}")),
                None => (rest, String::new()),
            };
            let id: u64 = id.parse().ok()?;
            if id & FAMILY_BIT == 0 || id > u32::MAX as u64 {
                return None;
            }
            return Some(format!("{prefix}{}{tail}", id & !FAMILY_BIT));
        }
    }
    None
}

/// A family photo's Info, with the ids clients know it by (its albums are the family library's,
/// not theirs: left out).
async fn tag_asset(res: Response) -> Response {
    if !res.status().is_success() {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 8 << 20).await else { return gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering") };
    let Ok(mut v) = serde_json::from_slice::<Value>(&bytes) else { return Response::from_parts(parts, Body::from(bytes)) };
    for k in ["id", "live_video_id", "raw_id"] {
        if let Some(n) = v.get(k).and_then(Value::as_u64) {
            v[k] = json!(n | FAMILY_BIT);
        }
    }
    v["albums"] = json!([]);
    v["family"] = json!(true);
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::ETAG);
    Response::from_parts(parts, Body::from(v.to_string()))
}

// ---------- the family library ----------

async fn family_info(gw: &Arc<Gateway>) -> Response {
    let st = internal(gw, FAMILY, Method::GET, "/api/status", json!({})).await;
    match st {
        Ok(s) => json_res(json!({"photos": s["photos"].as_i64().unwrap_or(0), "videos": s["videos"].as_i64().unwrap_or(0)})),
        Err(e) => err500(e),
    }
}

/// The family photos of a timeline, ids marked; with `both`, merged with the person's own.
async fn space_timeline(gw: &Arc<Gateway>, who: &Person, req: Request, both: bool, client: &str) -> Response {
    let q: String = req.uri().query().unwrap_or("").split('&').filter(|kv| !kv.starts_with("space=")).collect::<Vec<_>>().join("&");
    let inm = req.headers().get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).map(str::to_string);
    let uri = format!("/api/timeline?{q}");
    let fetch = |lib: &'static str, me: Person| {
        let uri = uri.clone();
        async move {
            let lib = if lib.is_empty() { me.sub.clone() } else { lib.to_string() };
            let res = pass(gw, &lib, with_body(Method::GET, &uri, None, Body::empty()), &me, client).await;
            let ok = res.status().is_success();
            let etag = res.headers().get(header::ETAG).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            let bytes = axum::body::to_bytes(res.into_body(), 256 << 20).await.unwrap_or_default();
            (ok, etag, bytes)
        }
    };
    let (fok, fetag, fam) = fetch(FAMILY, as_family(who)).await;
    if !fok {
        return gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering");
    }
    let mut fam = fam.to_vec();
    for rec in fam.chunks_exact_mut(32) {
        let id = u32::from_le_bytes(rec[0..4].try_into().unwrap()) | FAMILY_BIT as u32;
        rec[0..4].copy_from_slice(&id.to_le_bytes());
    }
    let (body, tag) = if both {
        let (mok, metag, mine) = fetch("", who.clone()).await;
        if !mok {
            return gw_err(StatusCode::BAD_GATEWAY, "photos.api.library_down", "Your library isn't answering. Try again in a moment.");
        }
        (merge(&mine, &fam), format!("{metag}|{fetag}"))
    } else {
        (fam, fetag)
    };
    let etag = format!("W/\"{}-{}\"", if both { "both" } else { "family" }, &blake3::hash(tag.as_bytes()).to_hex()[..16]);
    if inm.as_deref() == Some(etag.as_str()) {
        return StatusCode::NOT_MODIFIED.into_response();
    }
    let mut res = Response::new(Body::from(body));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    h.insert(header::ETAG, HeaderValue::from_str(&etag).expect("etag"));
    res
}

/// Two timelines (32-byte records, newest first, undated last) as one, in the same order.
pub fn merge(a: &[u8], b: &[u8]) -> Vec<u8> {
    let key = |r: &[u8]| {
        let undated = r[26] & 64 != 0;
        let taken = i64::from_le_bytes(r[12..20].try_into().unwrap());
        (undated, std::cmp::Reverse(taken))
    };
    let (mut x, mut y) = (a.chunks_exact(32).peekable(), b.chunks_exact(32).peekable());
    let mut out = Vec::with_capacity(a.len() + b.len());
    loop {
        let pick_x = match (x.peek(), y.peek()) {
            (Some(p), Some(q)) => key(p) <= key(q),
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        out.extend_from_slice(if pick_x { x.next().unwrap() } else { y.next().unwrap() });
    }
    out
}

/// Copies or moves photos from one library into another's folder, which then reads them: the new
/// photos' ids there.
async fn transfer(gw: &Gateway, from: &str, ids: &[u64], to: &str, folder: &str, mv: bool, album: Option<i64>) -> Result<Vec<i64>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let dest = gw.library_root(to)?.join(folder);
    let v = internal(gw, from, Method::POST, "/api/internal/export", json!({"ids": ids, "dest": dest, "move": mv})).await?;
    let paths: Vec<Value> = v["files"].as_array().into_iter().flatten().flat_map(|f| f["paths"].as_array().cloned().unwrap_or_default()).collect();
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let v = internal(gw, to, Method::POST, "/api/internal/ingest", json!({"paths": paths, "album": album})).await?;
    Ok(v["ids"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect())
}

/// `POST /api/family/move {ids, to: "family"|"personal"}`: the person's photos into the family
/// library (its folder `<username>/`), or family photos into theirs (`Family/`).
async fn family_move(gw: &Arc<Gateway>, who: &Person, req: Request) -> Response {
    let Ok(bytes) = axum::body::to_bytes(req.into_body(), 1 << 20).await else { return forbidden() };
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let ids = ids_of(&v);
    let r = match v["to"].as_str() {
        Some("family") => {
            let mine: Vec<u64> = ids.into_iter().filter(|i| i & FAMILY_BIT == 0).collect();
            let folder = gw.username_of(&who.sub).unwrap_or_else(|| who.username.clone());
            transfer(gw, &who.sub, &mine, FAMILY, &folder, true, None).await
        }
        Some("personal") => {
            let fam: Vec<u64> = ids.into_iter().filter(|i| i & FAMILY_BIT != 0).map(|i| i & !FAMILY_BIT).collect();
            transfer(gw, FAMILY, &fam, &who.sub, "Family", true, None).await
        }
        _ => return gw_err(StatusCode::BAD_REQUEST, "photos.api.family.where", "say where the photos go: family or personal"),
    };
    match r {
        Ok(ids) => json_res(json!({"moved": ids.len()})),
        Err(e) => err500(e),
    }
}

/// The phone's backup, sent on by each running person's own rules (`family.rs`). Returns how
/// many photos went to the family library.
pub async fn sweep(gw: &Arc<Gateway>) -> usize {
    let mut n = 0;
    for sub in gw.running().await {
        if is_space(&sub) {
            continue;
        }
        let due = match internal(gw, &sub, Method::POST, "/api/internal/family-due", json!({})).await {
            Ok(v) => ids_of(&v),
            Err(e) => {
                warn!("family rules of {sub}: {e:#}");
                continue;
            }
        };
        if due.is_empty() {
            continue;
        }
        let folder = gw.username_of(&sub).unwrap_or_else(|| sub.clone());
        match transfer(gw, &sub, &due, FAMILY, &folder, true, None).await {
            Ok(ids) => n += ids.len(),
            Err(e) => warn!("family rules of {sub}: {e:#}"),
        }
    }
    n
}

// ---------- shared albums ----------

/// The people Photos knows (they signed in once), to share with: everyone but the one asking.
fn people(gw: &Gateway, who: &Person) -> Value {
    let c = gw.sessions.db.lock().unwrap();
    let rows: Vec<Value> = c
        .prepare("SELECT sub, name, username FROM person WHERE sub<>?1 AND username IS NOT NULL ORDER BY coalesce(name, username)")
        .and_then(|mut q| q.query_map([&who.sub], |r| Ok(json!({"sub": r.get::<_, String>(0)?, "name": r.get::<_, Option<String>>(1)?, "username": r.get::<_, String>(2)?})))?.collect())
        .unwrap_or_default();
    json!({"people": rows})
}

struct Album {
    id: i64,
    owner: String,
    name: String,
    store: i64,
    token: String,
    updated_at: i64,
}

fn album_row(c: &rusqlite::Connection, id: i64) -> Option<Album> {
    c.query_row("SELECT id, owner, name, store_album, token, updated_at FROM shared_album WHERE id=?1", [id], |r| {
        Ok(Album { id: r.get(0)?, owner: r.get(1)?, name: r.get(2)?, store: r.get(3)?, token: r.get(4)?, updated_at: r.get(5)? })
    })
    .optional()
    .ok()
    .flatten()
}

/// What a person may do in an album: its owner everything; a grant to them, or to the family when
/// they are in it, unless they left.
fn role_of(c: &rusqlite::Connection, a: &Album, who: &Person) -> Option<Role> {
    if a.owner == who.sub {
        return Some(Role::Owner);
    }
    let left: bool = c.query_row("SELECT 1 FROM shared_left WHERE album_id=?1 AND sub=?2", params![a.id, who.sub], |_| Ok(true)).optional().ok().flatten().unwrap_or(false);
    if left {
        return None;
    }
    let mut q = c.prepare("SELECT kind, sub, role FROM shared_grant WHERE album_id=?1").ok()?;
    let grants: Vec<(String, String, String)> = q.query_map([a.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok()?.filter_map(Result::ok).collect();
    grants
        .iter()
        .filter(|(k, s, _)| (k == "person" && *s == who.sub) || (k == "family" && in_family(who)))
        .filter_map(|(_, _, r)| Role::grant(r))
        .max()
}

fn name_of(c: &rusqlite::Connection, sub: &str) -> Value {
    if sub == FAMILY {
        return Value::Null;
    }
    c.query_row("SELECT coalesce(name, username) FROM person WHERE sub=?1", [sub], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten().map(Value::String).unwrap_or(Value::Null)
}

fn shared_err(status: StatusCode) -> Response {
    match status {
        StatusCode::NOT_FOUND => gw_err(status, "photos.api.shared.not_found", "That album isn't shared with you."),
        _ => gw_err(status, "photos.api.shared.not_allowed", "Only its owner can do that."),
    }
}

async fn shared(gw: &Arc<Gateway>, who: &Person, req: Request, client: &str) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    let rest = path.trim_start_matches("/api/shared-albums").trim_start_matches('/').to_string();
    if rest.is_empty() {
        return match method {
            Method::GET => list(gw, who).await,
            Method::POST => {
                let b = body_json(req).await;
                create(gw, who, &b).await
            }
            _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
        };
    }
    let (id, tail) = rest.split_once('/').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((rest.clone(), String::new()));
    let Ok(id) = id.parse::<i64>() else { return shared_err(StatusCode::NOT_FOUND) };
    let (album, role) = {
        let c = gw.sessions.db.lock().unwrap();
        let Some(a) = album_row(&c, id) else { return shared_err(StatusCode::NOT_FOUND) };
        let r = role_of(&c, &a, who);
        (a, r)
    };
    let Some(role) = role else { return shared_err(StatusCode::NOT_FOUND) };
    // the album's photos, through the store's link to this album only
    let media = ["timeline", "t/", "full/", "video/", "original/"].iter().any(|p| tail == *p || tail.starts_with(p));
    if media && matches!(method, Method::GET | Method::HEAD) {
        let q = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
        let uri = format!("/api/public/{}/{tail}{q}", album.token);
        let fwd = with_body(method, &uri, Some(req.headers()), Body::empty());
        return match gw.socket_of(SHARED).await {
            Ok(sock) => proxy_with(gw, &sock, fwd, None, client, false).await,
            Err(e) => err500(e),
        };
    }
    match (method, tail.as_str()) {
        (Method::GET, "") => detail(gw, &album, role),
        (Method::PATCH, "") => {
            if role != Role::Owner {
                return shared_err(StatusCode::FORBIDDEN);
            }
            let b = body_json(req).await;
            let Some(name) = b["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) else {
                return gw_err(StatusCode::BAD_REQUEST, "photos.api.album_name", "give the album a name");
            };
            {
                let c = gw.sessions.db.lock().unwrap();
                let _ = c.execute("UPDATE shared_album SET name=?2, updated_at=?3 WHERE id=?1", params![id, name, crate::db::now()]);
            }
            let _ = internal(gw, SHARED, Method::PATCH, &format!("/api/albums/{}", album.store), json!({"name": name})).await;
            json_res(json!({"ok": true}))
        }
        (Method::DELETE, "") => {
            if role != Role::Owner {
                return shared_err(StatusCode::FORBIDDEN);
            }
            let items: Vec<i64> = {
                let c = gw.sessions.db.lock().unwrap();
                let mut q = c.prepare("SELECT asset_id FROM shared_item WHERE album_id=?1").expect("sql");
                q.query_map([id], |r| r.get(0)).map(|r| r.filter_map(Result::ok).collect()).unwrap_or_default()
            };
            if !items.is_empty()
                && let Err(e) = internal(gw, SHARED, Method::POST, "/api/assets/trash", json!({"ids": items})).await
            {
                return err500(e);
            }
            if let Err(e) = internal(gw, SHARED, Method::DELETE, &format!("/api/albums/{}", album.store), json!({})).await {
                return err500(e);
            }
            let c = gw.sessions.db.lock().unwrap();
            for t in ["shared_item", "shared_grant", "shared_left"] {
                let _ = c.execute(&format!("DELETE FROM {t} WHERE album_id=?1"), [id]);
            }
            let _ = c.execute("DELETE FROM shared_album WHERE id=?1", [id]);
            json_res(json!({"ok": true}))
        }
        (Method::POST, "grants") | (Method::DELETE, "grants") if role != Role::Owner => shared_err(StatusCode::FORBIDDEN),
        (Method::POST, "grants") => {
            let b = body_json(req).await;
            match grant_of(&b) {
                Some((kind, sub, Some(r))) => {
                    let c = gw.sessions.db.lock().unwrap();
                    let _ = c.execute("INSERT OR REPLACE INTO shared_grant(album_id, kind, sub, role) VALUES(?1,?2,?3,?4)", params![id, kind, sub, r.as_str()]);
                    if kind == "person" {
                        let _ = c.execute("DELETE FROM shared_left WHERE album_id=?1 AND sub=?2", params![id, sub]);
                    }
                    detail_locked(&c, &album, role)
                }
                _ => gw_err(StatusCode::BAD_REQUEST, "photos.api.shared.bad_grant", "share with a person or the family, as a viewer or a contributor"),
            }
        }
        (Method::DELETE, "grants") => {
            let b = body_json(req).await;
            match grant_of(&b) {
                Some((kind, sub, _)) => {
                    let c = gw.sessions.db.lock().unwrap();
                    let _ = c.execute("DELETE FROM shared_grant WHERE album_id=?1 AND kind=?2 AND sub=?3", params![id, kind, sub]);
                    detail_locked(&c, &album, role)
                }
                None => gw_err(StatusCode::BAD_REQUEST, "photos.api.shared.bad_grant", "share with a person or the family, as a viewer or a contributor"),
            }
        }
        (Method::POST, "leave") => {
            if role == Role::Owner {
                return gw_err(StatusCode::BAD_REQUEST, "photos.api.shared.owner_stays", "You own this album: delete it instead.");
            }
            let c = gw.sessions.db.lock().unwrap();
            let _ = c.execute("DELETE FROM shared_grant WHERE album_id=?1 AND kind='person' AND sub=?2", params![id, who.sub]);
            let _ = c.execute("INSERT OR IGNORE INTO shared_left(album_id, sub) VALUES(?1,?2)", params![id, who.sub]);
            json_res(json!({"ok": true}))
        }
        (Method::POST, "items") => {
            if role < Role::Editor || !who.can("library") {
                return gw_err(StatusCode::FORBIDDEN, "photos.api.shared.contributors", "Only contributors can add photos to this album.");
            }
            let ids = ids_of(&body_json(req).await);
            let (fam, mine): (Vec<u64>, Vec<u64>) = ids.into_iter().partition(|i| i & FAMILY_BIT != 0);
            let fam: Vec<u64> = if in_family(who) { fam.into_iter().map(|i| i & !FAMILY_BIT).collect() } else { vec![] };
            let folder = album.id.to_string();
            let mut added = Vec::new();
            for (from, part) in [(who.sub.as_str(), mine), (FAMILY, fam)] {
                match transfer(gw, from, &part, SHARED, &folder, false, Some(album.store)).await {
                    Ok(v) => added.extend(v),
                    Err(e) => return err500(e),
                }
            }
            // a coding agent adding for them (mcp.rs): "added by Alice, through Claude Code"
            let via = crate::mcp::ACTOR.try_with(|a| a.clone()).ok();
            let c = gw.sessions.db.lock().unwrap();
            let now = crate::db::now();
            for a in &added {
                let _ = c.execute("INSERT OR IGNORE INTO shared_item(album_id, asset_id, added_by, added_at, via) VALUES(?1,?2,?3,?4,?5)", params![id, a, who.sub, now, via]);
            }
            let _ = c.execute("UPDATE shared_album SET updated_at=?2 WHERE id=?1", params![id, now]);
            drop(c);
            crate::notify::album_changed(gw, who, id, &album.name, added.len());
            json_res(json!({"added": added.len()}))
        }
        (Method::DELETE, "items") => {
            let ids: Vec<i64> = ids_of(&body_json(req).await).into_iter().map(|i| i as i64).collect();
            let mine: Vec<i64> = {
                let c = gw.sessions.db.lock().unwrap();
                ids.into_iter()
                    .filter(|a| {
                        c.query_row("SELECT added_by FROM shared_item WHERE album_id=?1 AND asset_id=?2", params![id, a], |r| r.get::<_, String>(0))
                            .optional()
                            .ok()
                            .flatten()
                            .is_some_and(|by| by == who.sub || role == Role::Owner)
                    })
                    .collect()
            };
            if mine.is_empty() {
                return gw_err(StatusCode::FORBIDDEN, "photos.api.shared.not_yours_to_remove", "You can remove only what you added.");
            }
            if let Err(e) = internal(gw, SHARED, Method::DELETE, &format!("/api/albums/{}/assets", album.store), json!({"ids": mine})).await {
                return err500(e);
            }
            let _ = internal(gw, SHARED, Method::POST, "/api/assets/trash", json!({"ids": mine})).await;
            let c = gw.sessions.db.lock().unwrap();
            for a in &mine {
                let _ = c.execute("DELETE FROM shared_item WHERE album_id=?1 AND asset_id=?2", params![id, a]);
            }
            json_res(json!({"removed": mine.len()}))
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

async fn body_json(req: Request) -> Value {
    let bytes = axum::body::to_bytes(req.into_body(), 1 << 20).await.unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

/// A grant in OwnWing's shape: (kind, sub, role). The family's sub is `_family`.
fn grant_of(b: &Value) -> Option<(String, String, Option<Role>)> {
    let g = &b["grantee"];
    let kind = g["kind"].as_str()?;
    let sub = match kind {
        "family" => FAMILY.to_string(),
        "person" => g["sub"].as_str().filter(|s| crate::ownwing_id::valid_sub(s))?.to_string(),
        _ => return None,
    };
    Some((kind.to_string(), sub, b["role"].as_str().and_then(Role::grant)))
}

async fn create(gw: &Arc<Gateway>, who: &Person, b: &Value) -> Response {
    if !who.can("library") {
        return forbidden();
    }
    let Some(name) = b["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string) else {
        return gw_err(StatusCode::BAD_REQUEST, "photos.api.album_name", "give the album a name");
    };
    let made = async {
        let a = internal(gw, SHARED, Method::POST, "/api/albums", json!({"name": name})).await?;
        let store = a["id"].as_i64().context("album id")?;
        let s = internal(gw, SHARED, Method::POST, "/api/shares", json!({"album_id": store, "title": name})).await?;
        let token = s["token"].as_str().context("token")?.to_string();
        anyhow::Ok((store, token))
    }
    .await;
    let (store, token) = match made {
        Ok(x) => x,
        Err(e) => return err500(e),
    };
    let c = gw.sessions.db.lock().unwrap();
    let now = crate::db::now();
    if let Err(e) = c.execute("INSERT INTO shared_album(owner, name, store_album, token, created_at, updated_at) VALUES(?1,?2,?3,?4,?5,?5)", params![who.sub, name, store, token, now]) {
        return err500(e.into());
    }
    let id = c.last_insert_rowid();
    for g in b["grants"].as_array().into_iter().flatten() {
        if let Some((kind, sub, Some(r))) = grant_of(g)
            && sub != who.sub
        {
            let _ = c.execute("INSERT OR REPLACE INTO shared_grant(album_id, kind, sub, role) VALUES(?1,?2,?3,?4)", params![id, kind, sub, r.as_str()]);
        }
    }
    json_res(json!({"id": id}))
}

async fn list(gw: &Arc<Gateway>, who: &Person) -> Response {
    let mine: Vec<(Album, Role)> = {
        let c = gw.sessions.db.lock().unwrap();
        let ids: Vec<i64> = c.prepare("SELECT id FROM shared_album ORDER BY updated_at DESC").and_then(|mut q| q.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
        ids.into_iter().filter_map(|i| album_row(&c, i)).filter_map(|a| role_of(&c, &a, who).map(|r| (a, r))).collect()
    };
    // counts and covers from the store, when there is anything to show
    let store: Vec<Value> = if mine.is_empty() { vec![] } else { internal(gw, SHARED, Method::GET, "/api/albums", json!({})).await.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default() };
    let c = gw.sessions.db.lock().unwrap();
    let albums: Vec<Value> = mine
        .iter()
        .map(|(a, r)| {
            let s = store.iter().find(|s| s["id"].as_i64() == Some(a.store)).cloned().unwrap_or(json!({}));
            json!({
                "id": a.id, "name": a.name, "owner": {"sub": a.owner, "name": name_of(&c, &a.owner)}, "role": r.as_str(),
                "count": s["count"].as_i64().unwrap_or(0), "cover": s["cover"], "color": s["color"], "from": s["from"], "to": s["to"],
                "updated_at": a.updated_at,
            })
        })
        .collect();
    json_res(json!({"albums": albums}))
}

fn detail(gw: &Gateway, a: &Album, role: Role) -> Response {
    let c = gw.sessions.db.lock().unwrap();
    detail_locked(&c, a, role)
}

fn detail_locked(c: &rusqlite::Connection, a: &Album, role: Role) -> Response {
    let grants: Vec<(String, String, String)> = c
        .prepare("SELECT kind, sub, role FROM shared_grant WHERE album_id=?1 ORDER BY kind DESC, sub")
        .and_then(|mut q| q.query_map([a.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect())
        .unwrap_or_default();
    let items: Vec<(i64, String, i64, Option<String>)> = c
        .prepare("SELECT asset_id, added_by, added_at, via FROM shared_item WHERE album_id=?1 ORDER BY added_at DESC, asset_id DESC")
        .and_then(|mut q| q.query_map([a.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect())
        .unwrap_or_default();
    let mut names = serde_json::Map::new();
    for s in std::iter::once(&a.owner).chain(grants.iter().map(|g| &g.1)).chain(items.iter().map(|i| &i.1)) {
        if s != FAMILY && !names.contains_key(s) {
            names.insert(s.clone(), name_of(c, s));
        }
    }
    json_res(json!({
        "id": a.id, "name": a.name, "owner": a.owner, "role": role.as_str(),
        "grants": grants.iter().map(|(k, s, r)| json!({"grantee": {"kind": k, "sub": s}, "role": r})).collect::<Vec<_>>(),
        "items": items.iter().map(|(i, by, at, via)| {
            let mut o = json!({"id": i, "added_by": by, "added_at": at});
            // added for them by a coding agent: its name ("Claude Code")
            if let Some(via) = via {
                o["via"] = json!(via);
            }
            o
        }).collect::<Vec<_>>(),
        "names": names,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: u32, taken: i64, undated: bool) -> Vec<u8> {
        let mut r = vec![0u8; 32];
        r[0..4].copy_from_slice(&id.to_le_bytes());
        r[12..20].copy_from_slice(&taken.to_le_bytes());
        r[26] = if undated { 64 } else { 0 };
        r
    }

    #[test]
    fn both_timelines_keep_one_order() {
        let a = [rec(1, 300, false), rec(2, 100, false), rec(3, 50, true)].concat();
        let b = [rec(9, 200, false), rec(8, 90, true)].concat();
        let m = merge(&a, &b);
        let ids: Vec<u32> = m.chunks_exact(32).map(|r| u32::from_le_bytes(r[0..4].try_into().unwrap())).collect();
        assert_eq!(ids, vec![1, 9, 2, 8, 3], "newest first, undated last");
    }

    #[test]
    fn family_ids_route_to_the_family() {
        assert_eq!(family_path("/api/asset/2147483653"), Some("/api/asset/5".into()));
        assert_eq!(family_path("/api/asset/2147483653/edit"), Some("/api/asset/5/edit".into()));
        assert_eq!(family_path("/api/full/2147483648"), Some("/api/full/0".into()));
        assert_eq!(family_path("/api/asset/5"), None, "a person's own");
        assert_eq!(family_path("/api/asset/99999999999"), None);
        assert_eq!(family_path("/api/albums/2147483653"), None);
    }

    #[test]
    fn grants_take_one_shape() {
        let g = |v: Value| grant_of(&v).map(|(k, s, r)| (k, s, r));
        assert_eq!(g(json!({"grantee": {"kind": "person", "sub": "u_abcdefgh23"}, "role": "editor"})), Some(("person".into(), "u_abcdefgh23".into(), Some(Role::Editor))));
        assert_eq!(g(json!({"grantee": {"kind": "family", "sub": "anything"}, "role": "viewer"})), Some(("family".into(), FAMILY.into(), Some(Role::Viewer))));
        assert_eq!(g(json!({"grantee": {"kind": "person", "sub": "../x"}, "role": "viewer"})), None);
        assert_eq!(g(json!({"grantee": {"kind": "person", "sub": "u_abcdefgh23"}, "role": "owner"})).unwrap().2, None, "owner is never granted");
    }
}

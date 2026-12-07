//! Links (P2): a page anyone with the address can open (an item to view, or a folder to drop files
//! in: a file request), with an expiry, a password and downloads off; and their public side.
//!
//! **Home network and tailnet only.** A link answers only a client whose address is in
//! `FILES_LINK_NETWORKS` (CIDR list; by default loopback, the private ranges, Tailscale's
//! 100.64.0.0/10 and the IPv6 private and link-local ranges; `none` turns links off). The address is
//! the proxy's `X-Real-IP` (`Caddyfile` `(upstream)`: the connection's own address, which a client
//! can't choose), believed only when the connection comes from the proxy (`OWNWING_PROXY_HOST`,
//! `stack::proxy`), else the connection's own (a development server, another container: its own
//! address, whatever it claims). Files has no host port, so only the proxy and the stack's network
//! reach it; a request with no address is refused. Nothing is exposed to the
//! internet by default, and a link stays home-only even when someone puts Files' site on a public
//! address (unless they widen the list).
//!
//! Tokens are 256-bit random, kept as blake3 hashes (shown once, when made). Passwords are argon2
//! hashes; a right one sets an unlock cookie for that link's own API path; wrong ones are throttled
//! per link and client. Expiry is checked on every request. "Downloads off" serves previews only
//! (the kinds a browser shows inline) and never a ZIP or an attachment: it can't stop a screenshot,
//! and the share sheet says so.
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::activity;
use crate::api::{ApiError, App, Me, R, blocking};
use crate::lang::t;
use crate::session;
use crate::share::{FileQ, Role, View, ZipQ, view_chunk, view_thumb, view_zip};
use crate::space::{FAMILY, Node, ROOT, Space, not_found, now_ms, refuse};
use crate::{serve, upload};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS share_link(
  id TEXT PRIMARY KEY,
  token_hash TEXT NOT NULL UNIQUE,  -- blake3 of the token; the token itself is shown once
  owner TEXT NOT NULL,              -- the owner's sub, or _family
  node INTEGER NOT NULL,
  kind TEXT NOT NULL,               -- view | request (upload only)
  expires_at INTEGER,
  password TEXT,                    -- argon2
  downloads INTEGER NOT NULL DEFAULT 1,
  by TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  opened INTEGER NOT NULL DEFAULT 0,
  uploads INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS share_link_owner ON share_link(owner, node);
";

/// The networks links answer when `FILES_LINK_NETWORKS` is empty: this machine, the home network's
/// private ranges and the tailnet. Not 172.16.0.0/12: it is Docker's own range, and where Caddy sees
/// Docker's gateway as the client (IPv6 through docker-proxy, rootless Docker, Docker Desktop) every
/// outside visitor would count as home. A home network on 172.16/12 lists it in `FILES_LINK_NETWORKS`.
pub const DEFAULT_NETWORKS: &str = "127.0.0.0/8,10.0.0.0/8,192.168.0.0/16,100.64.0.0/10,169.254.0.0/16,::1/128,fc00::/7,fe80::/10";

// ---------- networks ----------

/// One CIDR block.
#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    addr: IpAddr,
    bits: u8,
}

impl Net {
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip.to_canonical()) {
            (IpAddr::V4(n), IpAddr::V4(a)) => self.bits == 0 || (u32::from(n) ^ u32::from(a)) >> (32 - self.bits as u32) == 0,
            (IpAddr::V6(n), IpAddr::V6(a)) => self.bits == 0 || (u128::from(n) ^ u128::from(a)) >> (128 - self.bits as u32) == 0,
            _ => false,
        }
    }
}

/// `FILES_LINK_NETWORKS`: comma-separated CIDR blocks (a bare address is one host); `none` = no
/// network (links off). Returns the blocks and the entries left out.
pub fn networks(v: &str) -> (Vec<Net>, Vec<String>) {
    let v = v.trim();
    if v.eq_ignore_ascii_case("none") {
        return (vec![], vec![]);
    }
    let v = if v.is_empty() { DEFAULT_NETWORKS } else { v };
    let mut out = vec![];
    let mut bad = vec![];
    for e in v.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (a, b) = e.split_once('/').unwrap_or((e, ""));
        let parsed = a.parse::<IpAddr>().ok().and_then(|addr| {
            let max = if addr.is_ipv4() { 32 } else { 128 };
            let bits = if b.is_empty() { Some(max) } else { b.parse::<u8>().ok().filter(|n| *n <= max) }?;
            Some(Net { addr, bits })
        });
        match parsed {
            Some(n) => out.push(n),
            None => bad.push(e.to_string()),
        }
    }
    (out, bad)
}

/// The client's address, as `stack::proxy::layer` (in front of every route) found it: the proxy's
/// `X-Real-IP`, else the connection's.
pub struct Client(pub Option<IpAddr>);

impl<S: Send + Sync> FromRequestParts<S> for Client {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Client(parts.extensions.get::<stack::Client>().and_then(|c| c.ip)))
    }
}

pub(crate) fn allowed(app: &App, client: &Client) -> R<IpAddr> {
    match client.0 {
        Some(ip) if app.cfg.link_networks.iter().any(|n| n.contains(ip)) => Ok(ip),
        _ => Err(ApiError(StatusCode::FORBIDDEN, t("files.err.link_home_only", "This link opens only at home or on the tailnet.", &[]))),
    }
}

// ---------- passwords ----------

fn hash_password(pw: &str) -> Result<String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| anyhow!("{e}"))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
    Ok(Argon2::default().hash_password(pw.as_bytes(), &salt).map_err(|e| anyhow!("{e}"))?.to_string())
}

fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
}

/// Wrong passwords per link and client: after 5, each further try waits (30 s more each time, at
/// most 10 minutes). One person guessing never locks out anyone else.
static THROTTLE: LazyLock<Mutex<HashMap<String, (u32, Option<Instant>)>>> = LazyLock::new(Default::default);

fn throttled(key: &str) -> bool {
    THROTTLE.lock().unwrap().get(key).and_then(|e| e.1).is_some_and(|u| u > Instant::now())
}

fn failed(key: &str) {
    let mut m = THROTTLE.lock().unwrap();
    if m.len() > 10_000 {
        m.retain(|_, e| e.1.is_some_and(|u| u > Instant::now()));
    }
    let e = m.entry(key.to_string()).or_insert((0, None));
    e.0 += 1;
    if e.0 >= 5 {
        e.1 = Some(Instant::now() + Duration::from_secs((30 * (e.0 as u64 - 4)).min(600)));
    }
}

fn hash(token: &str) -> String {
    blake3::hash(token.as_bytes()).to_hex().to_string()
}

fn cookie_name(token: &str) -> String {
    format!("fl_{}", &hash(token)[..16])
}

/// What the unlock cookie holds: tied to the token and the password's hash, so a new password
/// locks every browser out again.
fn unlock_value(token: &str, pw_hash: &str) -> String {
    blake3::hash(format!("{token}\n{pw_hash}").as_bytes()).to_hex().to_string()
}

// ---------- the store ----------

#[derive(Clone, Debug)]
pub struct Link {
    pub id: String,
    pub owner: String,
    pub node: i64,
    pub kind: String,
    pub expires_at: Option<i64>,
    pub password: Option<String>,
    pub downloads: bool,
    pub by: String,
    pub created_at: i64,
    pub opened: i64,
    pub uploads: i64,
}

const LINK_COLS: &str = "id, owner, node, kind, expires_at, password, downloads, by, created_at, opened, uploads";

fn link_of(r: &rusqlite::Row) -> rusqlite::Result<Link> {
    Ok(Link {
        id: r.get(0)?,
        owner: r.get(1)?,
        node: r.get(2)?,
        kind: r.get(3)?,
        expires_at: r.get(4)?,
        password: r.get(5)?,
        downloads: r.get(6)?,
        by: r.get(7)?,
        created_at: r.get(8)?,
        opened: r.get(9)?,
        uploads: r.get(10)?,
    })
}

fn link(c: &Connection, id: &str) -> Option<Link> {
    c.query_row(&format!("SELECT {LINK_COLS} FROM share_link WHERE id=?1"), [id], link_of).optional().ok().flatten()
}

impl Link {
    fn expired(&self) -> bool {
        self.expires_at.is_some_and(|e| e <= now_ms())
    }

    /// As the links manager shows it (never the token).
    fn json(&self, node: Option<&Node>, by: &str) -> Value {
        json!({
            "id": self.id, "kind": self.kind, "space": if self.owner == FAMILY { "family" } else { "own" },
            "node": node.map(|n| json!({ "id": n.id, "name": if n.parent.is_none() { "Family".into() } else { n.name.clone() }, "folder": n.folder, "kind": n.kind })),
            "expiresAt": self.expires_at, "expired": self.expired(), "password": self.password.is_some(), "downloads": self.downloads,
            "by": by, "createdAt": self.created_at, "opened": self.opened, "uploads": self.uploads,
        })
    }
}

/// The links on one item of `space`, for its share sheet.
pub fn on(app: &App, space: &Space, node: i64) -> Result<Vec<Value>> {
    let c = space.db.lock().unwrap();
    on_locked(app, space, &c, node)
}

pub fn on_locked(app: &App, space: &Space, c: &Connection, node: i64) -> Result<Vec<Value>> {
    let rows: Vec<Link> = {
        let db = app.shares.db();
        let mut q = db.prepare(&format!("SELECT {LINK_COLS} FROM share_link WHERE owner=?1 AND node=?2 ORDER BY created_at DESC"))?;
        q.query_map(params![space.sub, node], link_of)?.filter_map(Result::ok).collect()
    };
    let n = space.node(c, node).ok();
    Ok(rows.iter().map(|l| l.json(n.as_ref(), &by_name(app, &l.by))).collect())
}

fn by_name(app: &App, sub: &str) -> String {
    app.shares.someone(sub).map(|p| p.name).unwrap_or_default()
}

// ---------- the API ----------

pub fn routes(chunk: usize) -> Router<Arc<App>> {
    Router::new()
        .route("/api/links", get(list).post(create))
        .route("/api/links/{id}", patch(change).delete(remove))
        .route("/api/public/{token}", get(public))
        .route("/api/public/{token}/unlock", post(unlock))
        .route("/api/public/{token}/nodes/{id}/children", get(public_children))
        .route("/api/public/{token}/files/{id}", get(public_file))
        .route("/api/public/{token}/t/{id}/{size}", get(public_thumb))
        .route("/api/public/{token}/zip", get(public_zip))
        .route("/api/public/{token}/uploads", post(public_upload_new))
        .route("/api/public/{token}/uploads/{id}/{n}", put(public_upload_chunk).layer(DefaultBodyLimit::max(chunk + (1 << 20))))
}

type St = State<Arc<App>>;

/// The space a link may be made in or managed from: `me`'s own, or the family's when they are in it.
fn space_for(app: &Arc<App>, me: &Me, family: bool) -> Result<Arc<Space>> {
    if family {
        if !app.shares.in_family(&me.person.sub) {
            return Err(not_found());
        }
        return app.family();
    }
    Ok(me.space.clone())
}

/// GET /api/links: every link on one's own items, and the family space's.
async fn list(State(app): St, me: Me) -> R<Json<Value>> {
    blocking(move || {
        let mut out = vec![];
        let mut spaces = vec![me.space.clone()];
        if app.shares.in_family(&me.person.sub) {
            spaces.push(app.family()?);
        }
        for s in spaces {
            let rows: Vec<Link> = {
                let db = app.shares.db();
                let mut q = db.prepare(&format!("SELECT {LINK_COLS} FROM share_link WHERE owner=?1 ORDER BY created_at DESC"))?;
                q.query_map([&s.sub], link_of)?.filter_map(Result::ok).collect()
            };
            let c = s.db.lock().unwrap();
            for l in rows {
                let n = s.node(&c, l.node).ok().filter(|_| !s.is_gone(&c, l.node).unwrap_or(true));
                out.push(l.json(n.as_ref(), &by_name(&app, &l.by)));
            }
        }
        Ok(Json(json!({ "links": out })))
    })
    .await
}

#[derive(Deserialize)]
pub(crate) struct NewLink {
    pub(crate) node: i64,
    /// "family": an item of the family space
    #[serde(default)]
    pub(crate) space: Option<String>,
    /// view | request
    #[serde(default)]
    pub(crate) kind: Option<String>,
    #[serde(default, rename = "expiresAt")]
    pub(crate) expires_at: Option<i64>,
    #[serde(default)]
    pub(crate) password: Option<String>,
    #[serde(default)]
    pub(crate) downloads: Option<bool>,
}

fn check_password(pw: &str) -> Result<()> {
    if pw.chars().count() < 4 || pw.len() > 256 {
        return Err(refuse(400, t("files.err.link_password_length", "A link's password has 4 to 256 characters.", &[])));
    }
    Ok(())
}

/// POST /api/links: a new link; the answer carries its address, once.
async fn create(State(app): St, me: Me, Json(b): Json<NewLink>) -> R<Json<Value>> {
    blocking(move || Ok(Json(json!({ "link": make(&app, &me.person, &me.space, &me.person.name, b)? })))).await
}

/// Makes a link for `person` (the web's `create`, and the MCP server's `create_link`): the
/// person's own item, or the family space's; `actor` is how the activity names who made it.
pub(crate) fn make(app: &Arc<App>, person: &session::Person, own: &Arc<Space>, actor: &str, b: NewLink) -> Result<Value> {
    if !person.can("links") {
        return Err(refuse(403, t("files.err.no_links_role", "Your OwnWing role doesn't include links.", &[])));
    }
    let s = if b.space.as_deref() == Some("family") {
        if !app.shares.in_family(&person.sub) {
            return Err(not_found());
        }
        app.family()?
    } else {
        own.clone()
    };
    let kind = b.kind.unwrap_or_else(|| "view".into());
    if kind != "view" && kind != "request" {
        return Err(refuse(400, t("files.err.link_kind", "A link is to view or to request files.", &[])));
    }
    if let Some(pw) = &b.password {
        check_password(pw)?;
    }
    if b.expires_at.is_some_and(|e| e <= now_ms()) {
        return Err(refuse(400, t("files.err.link_expiry_past", "Choose an expiry in the future.", &[])));
    }
    let c = s.db.lock().unwrap();
    if b.node == ROOT && s.sub != FAMILY {
        return Err(refuse(400, t("files.err.share_my_drive", "Share folders or files inside My Drive, not all of it.", &[])));
    }
    crate::vault::not_shared(&c, b.node)?;
    let n = s.node(&c, b.node)?;
    if s.is_gone(&c, b.node)? {
        return Err(refuse(409, t("files.err.restore_it_from_the_trash_first", "Restore it from the trash first.", &[])));
    }
    if kind == "request" {
        if !n.folder {
            return Err(refuse(400, t("files.err.request_needs_folder", "A file request needs a folder for the files to land in.", &[])));
        }
        s.writable(&c, n.id)?;
    }
    let token = session::random_token(32);
    let id = session::random_token(9);
    let pw = b.password.as_deref().map(hash_password).transpose()?;
    app.shares.db().execute(
        &format!("INSERT INTO share_link({LINK_COLS}, token_hash) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,0,0,?10)"),
        params![id, s.sub, n.id, kind, b.expires_at, pw, b.downloads.unwrap_or(true), person.sub, now_ms(), hash(&token)],
    )?;
    activity::note(&s, &c, n.id, &person.sub, actor, "link", Some(&kind));
    let l = link(&app.shares.db(), &id).ok_or_else(not_found)?;
    let mut v = l.json(Some(&n), &person.name);
    v["url"] = json!(format!("{}/s/{token}", app.cfg.public_url));
    v["token"] = json!(token);
    Ok(v)
}

/// A link `me` may manage (on their own items, or the family space's when they are in it).
fn managed(app: &Arc<App>, me: &Me, id: &str) -> Result<(Link, Arc<Space>)> {
    let l = link(&app.shares.db(), id).ok_or_else(not_found)?;
    let s = if l.owner == me.space.sub {
        me.space.clone()
    } else if l.owner == FAMILY {
        space_for(app, me, true)?
    } else {
        return Err(not_found());
    };
    Ok((l, s))
}

#[derive(Deserialize)]
struct LinkChange {
    /// a date (ms), or null for none; absent leaves it
    #[serde(default, rename = "expiresAt", deserialize_with = "some")]
    expires_at: Option<Option<i64>>,
    /// a new password, or null to remove it; absent leaves it
    #[serde(default, deserialize_with = "some")]
    password: Option<Option<String>>,
    #[serde(default)]
    downloads: Option<bool>,
}

fn some<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

async fn change(State(app): St, me: Me, Path(id): Path<String>, Json(b): Json<LinkChange>) -> R<Json<Value>> {
    if !me.person.can("links") {
        return Err(ApiError(StatusCode::FORBIDDEN, t("files.err.no_links_role", "Your OwnWing role doesn't include links.", &[])));
    }
    blocking(move || {
        let (l, s) = managed(&app, &me, &id)?;
        if let Some(e) = b.expires_at {
            if e.is_some_and(|e| e <= now_ms()) {
                return Err(refuse(400, t("files.err.link_expiry_past", "Choose an expiry in the future.", &[])));
            }
            app.shares.db().execute("UPDATE share_link SET expires_at=?2 WHERE id=?1", params![l.id, e])?;
        }
        if let Some(pw) = b.password {
            let h = match pw {
                Some(p) => {
                    check_password(&p)?;
                    Some(hash_password(&p)?)
                }
                None => None,
            };
            app.shares.db().execute("UPDATE share_link SET password=?2 WHERE id=?1", params![l.id, h])?;
        }
        if let Some(d) = b.downloads {
            app.shares.db().execute("UPDATE share_link SET downloads=?2 WHERE id=?1", params![l.id, d])?;
        }
        let l = link(&app.shares.db(), &l.id).ok_or_else(not_found)?;
        let c = s.db.lock().unwrap();
        let n = s.node(&c, l.node).ok();
        Ok(Json(json!({ "link": l.json(n.as_ref(), &by_name(&app, &l.by)) })))
    })
    .await
}

async fn remove(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let (l, s) = managed(&app, &me, &id)?;
        app.shares.db().execute("DELETE FROM share_link WHERE id=?1", [&l.id])?;
        let c = s.db.lock().unwrap();
        activity::note(&s, &c, l.node, &me.person.sub, &me.person.name, "unlink", Some(&l.kind));
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

// ---------- the public side ----------

/// A link as its token opens it: from an allowed network, not expired, unlocked when it has a
/// password (`locked` otherwise), with its view (the item, a viewer, downloads as set).
struct Opened {
    link: Link,
    view: View,
    locked: bool,
}

fn open(app: &Arc<App>, token: &str, headers: &HeaderMap) -> Result<Opened> {
    if token.len() < 20 || token.len() > 64 {
        return Err(not_found());
    }
    let l = app.shares.db().query_row(&format!("SELECT {LINK_COLS} FROM share_link WHERE token_hash=?1"), [hash(token)], link_of).optional()?.ok_or_else(not_found)?;
    if l.expired() {
        return Err(refuse(410, t("files.err.link_expired", "This link has expired.", &[])));
    }
    let locked = match &l.password {
        Some(pw) => session::cookie(headers, &cookie_name(token)).is_none_or(|v| v != unlock_value(token, pw)),
        None => false,
    };
    let space = app.space_of(&l.owner)?;
    let title = {
        let c = space.db.lock().unwrap();
        if space.is_gone(&c, l.node)? {
            return Err(not_found());
        }
        let n = space.node(&c, l.node)?;
        if n.parent.is_none() { t("files.family.name", "Family", &[]) } else { n.name }
    };
    let owner = if l.owner == FAMILY { t("files.family.name", "Family", &[]) } else { by_name(app, &l.owner) };
    let view = View { space, root: l.node, role: Role::Viewer, downloads: l.downloads, key: l.id.clone(), owner: json!({ "name": owner }), title };
    Ok(Opened { link: l, view, locked })
}

/// The link, opened for reading or uploading: refused while locked.
fn unlocked(app: &Arc<App>, token: &str, headers: &HeaderMap, want: &str) -> Result<Opened> {
    let o = open(app, token, headers)?;
    if o.locked {
        return Err(refuse(401, t("files.err.link_locked", "This link needs its password.", &[])));
    }
    if o.link.kind != want {
        return Err(if want == "view" {
            refuse(403, t("files.err.link_upload_only", "This link only takes files.", &[]))
        } else {
            refuse(403, t("files.err.link_view_only", "This link doesn't take files.", &[]))
        });
    }
    Ok(o)
}

/// GET /api/public/{token}: what the link is.
async fn public(State(app): St, client: Client, headers: HeaderMap, Path(token): Path<String>) -> R<Json<Value>> {
    allowed(&app, &client)?;
    blocking(move || {
        let o = open(&app, &token, &headers)?;
        let node = if o.locked {
            Value::Null
        } else {
            app.shares.db().execute("UPDATE share_link SET opened=opened+1 WHERE id=?1", [&o.link.id])?;
            let c = o.view.space.db.lock().unwrap();
            json!(o.view.node(&c, o.view.root)?)
        };
        Ok(Json(json!({
            "link": { "kind": o.link.kind, "downloads": o.link.downloads, "expiresAt": o.link.expires_at, "password": o.link.password.is_some() },
            "owner": o.view.owner, "title": if o.locked { Value::Null } else { json!(o.view.title) }, "node": node, "locked": o.locked,
        })))
    })
    .await
}

#[derive(Deserialize)]
struct Unlock {
    password: String,
}

/// POST /api/public/{token}/unlock {password}: the unlock cookie, for this link's own API path.
async fn unlock(State(app): St, client: Client, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Unlock>) -> R<Response> {
    let ip = allowed(&app, &client)?;
    let secure = app.cfg.secure_cookies;
    blocking(move || {
        let o = open(&app, &token, &headers)?;
        let Some(pw) = o.link.password.clone() else { return Ok(Json(json!({ "ok": true })).into_response()) };
        let key = format!("{}\n{ip}", o.link.id);
        if throttled(&key) {
            return Err(refuse(429, t("files.err.link_too_many_tries", "Too many wrong passwords. Wait a few minutes and try again.", &[])));
        }
        if !verify_password(&b.password, &pw) {
            failed(&key);
            return Err(refuse(401, t("files.err.link_wrong_password", "That isn't the password.", &[])));
        }
        THROTTLE.lock().unwrap().remove(&key);
        let cookie = format!("{}={}; Path=/api/public/{token}; HttpOnly; SameSite=Strict; Max-Age=86400{}", cookie_name(&token), unlock_value(&token, &pw), if secure { "; Secure" } else { "" });
        let mut r = Json(json!({ "ok": true })).into_response();
        r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie)?);
        Ok(r)
    })
    .await
}

async fn public_children(State(app): St, client: Client, headers: HeaderMap, Path((token, id)): Path<(String, String)>) -> R<Json<Value>> {
    allowed(&app, &client)?;
    blocking(move || {
        let o = unlocked(&app, &token, &headers, "view")?;
        let id = o.view.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        let c = o.view.space.db.lock().unwrap();
        Ok(Json(o.view.children(&c, id)?))
    })
    .await
}

/// The kinds a browser shows inline: what "downloads off" still serves.
fn previewable(n: &Node) -> bool {
    matches!(n.kind, "pdf" | "video" | "audio" | "text" | "code") || matches!(n.mime.as_str(), "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/avif")
}

async fn public_file(State(app): St, client: Client, headers: HeaderMap, Path((token, id)): Path<(String, i64)>, Query(q): Query<FileQ>) -> R<Response> {
    allowed(&app, &client)?;
    blocking(move || {
        let o = unlocked(&app, &token, &headers, "view")?;
        let c = o.view.space.db.lock().unwrap();
        let n = o.view.node(&c, id)?;
        if !o.view.downloads && (q.download.is_some() || !previewable(&n)) {
            return Err(refuse(403, t("files.err.link_downloads_off", "Downloads are off for this link.", &[])));
        }
        let f = o.view.open_file(&c, id)?;
        drop(c);
        let mut r = serve::file(&n, f, &headers, q.download.is_some())?;
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
        Ok(r)
    })
    .await
}

async fn public_thumb(State(app): St, client: Client, headers: HeaderMap, Path((token, id, size)): Path<(String, i64, String)>) -> R<Response> {
    allowed(&app, &client)?;
    let h = headers.clone();
    let o = blocking(move || unlocked(&app, &token, &h, "view")).await?;
    view_thumb(o.view, id, size, &headers).await
}

async fn public_zip(State(app): St, client: Client, headers: HeaderMap, Path(token): Path<String>, Query(q): Query<ZipQ>) -> R<Response> {
    allowed(&app, &client)?;
    blocking(move || {
        let o = unlocked(&app, &token, &headers, "view")?;
        if !o.view.downloads {
            return Err(refuse(403, t("files.err.link_downloads_off", "Downloads are off for this link.", &[])));
        }
        let c = o.view.space.db.lock().unwrap();
        view_zip(&app, &o.view, &c, &q.ids)
    })
    .await
}

#[derive(Deserialize)]
struct PublicUpload {
    name: String,
    size: i64,
    #[serde(default)]
    mtime: Option<i64>,
    /// who is sending, as they typed it (optional)
    #[serde(default)]
    from: Option<String>,
}

/// What a file request remembers about an upload on its way: who said they were sending it.
static SENDERS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

/// POST /api/public/{token}/uploads: a file into a file request's folder (never over anything:
/// "keep both"); the sender sees nothing of what is already there.
async fn public_upload_new(State(app): St, client: Client, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<PublicUpload>) -> R<Json<upload::Status>> {
    allowed(&app, &client)?;
    let (chunk, quota) = (app.cfg.chunk as i64, app.cfg.quota);
    blocking(move || {
        let o = unlocked(&app, &token, &headers, "request")?;
        let c = o.view.space.db.lock().unwrap();
        let nu = upload::NewUpload { parent: o.view.root, dirs: vec![], name: b.name, size: b.size, mtime: b.mtime, conflict: Some("keep".into()) };
        let mut st = upload::create(&o.view.space, &c, &nu, chunk, if o.view.space.sub == FAMILY { None } else { quota })?;
        let from: String = b.from.unwrap_or_default().trim().chars().filter(|c| !c.is_control()).take(80).collect();
        if !from.is_empty() {
            let mut m = SENDERS.lock().unwrap();
            if m.len() > 10_000 {
                m.clear();
            }
            m.insert(st.id.clone(), from);
        }
        st.node = None;
        Ok(Json(st))
    })
    .await
}

async fn public_upload_chunk(State(app): St, client: Client, headers: HeaderMap, Path((token, id, n)): Path<(String, String, i64)>, body: Bytes) -> R<Json<Value>> {
    allowed(&app, &client)?;
    let h = headers.clone();
    let a = app.clone();
    let o = blocking(move || unlocked(&a, &token, &h, "request")).await?;
    let link_id = o.link.id.clone();
    let from = SENDERS.lock().unwrap().get(&id).cloned().unwrap_or_else(|| t("files.activity.someone_with_link", "Someone with the link", &[]));
    let (link, folder) = (o.link.clone(), o.view.title.clone());
    let sender = from.clone();
    let r = view_chunk(o.view, id.clone(), n, &headers, body, format!("link:{link_id}"), from, "request").await?;
    if r.0["done"] == true {
        crate::notify::request_filled(&app, &link, &folder, &sender, r.0["node"]["name"].as_str().unwrap_or_default());
        SENDERS.lock().unwrap().remove(&id);
        let _ = blocking(move || {
            app.shares.db().execute("UPDATE share_link SET uploads=uploads+1 WHERE id=?1", [&link_id])?;
            Ok(())
        })
        .await;
        // the sender learns it arrived, not where nor beside what
        return Ok(Json(json!({ "done": true })));
    }
    Ok(r)
}

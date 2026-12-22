//! The HTTP API (packages/contracts/notes/README.md) and the OwnWing sign-in.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::Config;
use crate::doc::{self, Block};
use crate::i18n::{self, Messages, Translator};
use crate::lang::t;
use crate::live::{self, Peer, Rooms};
use crate::names::{self, new_id, valid_id};
use crate::ownwing_id::{self, OwnWingId};
use crate::page::{self, Problem, Symbol};
use crate::session::{self, Person, Sessions};
use crate::store::{Directory, Grant, Library, Refusal, Role, Summary, blocks_of_state, now_ms, refuse};
use crate::{import, md, pdf};

pub struct App {
    pub cfg: Config,
    pub ownwing_id: OwnWingId,
    pub sessions: Sessions,
    pub dir: Directory,
    pub rooms: Rooms,
    /// the catalogs of the pages the server words itself (page.rs)
    pub i18n: Arc<Messages>,
    libs: Mutex<HashMap<String, Arc<Library>>>,
    /// ends the MCP sessions' streams when the server stops
    pub stop: tokio_util::sync::CancellationToken,
    /// OwnWing's notifications: what Notes posts, and its own Notifications page (notify.rs)
    pub notifier: stack::Notifier,
}

impl App {
    pub fn new(cfg: Config, ownwing_id: OwnWingId) -> Result<Arc<Self>> {
        Self::with_notifier(cfg, ownwing_id, stack::Notifier::from_env())
    }

    /// [`App::new`] with another way to reach OwnWing's notifications (the tests').
    pub fn with_notifier(cfg: Config, ownwing_id: OwnWingId, notifier: stack::Notifier) -> Result<Arc<Self>> {
        std::fs::create_dir_all(&cfg.data)?;
        Ok(Arc::new(App {
            sessions: Sessions::open(&cfg.data.join("notes.db"))?,
            dir: Directory::open(&cfg.data.join("notes.db"))?,
            ownwing_id,
            rooms: Rooms::default(),
            libs: Default::default(),
            stop: Default::default(),
            notifier,
            i18n: Arc::new(i18n::load_or_empty(&cfg.locales)),
            cfg,
        }))
    }

    /// The language for a page the server words itself: the signed-in person's, else the
    /// browser's `Accept-Language`, else English.
    pub fn translator(&self, h: &HeaderMap) -> Translator<'_> {
        let own = session::token_of(h).and_then(|t| self.sessions.person(&t)).and_then(|p| self.sessions.locale(&p.sub));
        let accept = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).map(i18n::accept_language).unwrap_or_default();
        self.i18n.translator(self.i18n.negotiate(own.as_deref(), &accept))
    }

    /// A person's library, opened on first use.
    pub fn library(&self, sub: &str) -> Result<Arc<Library>> {
        if !ownwing_id::valid_sub(sub) {
            anyhow::bail!("not a person: {sub:?}");
        }
        let mut m = self.libs.lock().unwrap();
        if let Some(l) = m.get(sub) {
            return Ok(l.clone());
        }
        let l = Arc::new(Library::open(&self.cfg.data, sub)?);
        m.insert(sub.to_string(), l.clone());
        Ok(l)
    }

    /// A person's library leaves memory (their data is about to be erased).
    pub fn close_library(&self, sub: &str) {
        self.libs.lock().unwrap().remove(sub);
    }

    /// Every library on disk (housekeeping).
    fn all_libraries(&self) -> Vec<Arc<Library>> {
        let Ok(rd) = std::fs::read_dir(self.cfg.data.join("people")) else { return vec![] };
        rd.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).filter_map(|s| self.library(&s).ok()).collect()
    }

    /// Every few minutes: the trash's auto-empty, idle rooms out of memory.
    pub async fn housekeeping(self: Arc<Self>) {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            self.rooms.sweep();
            let app = self.clone();
            let _ = tokio::task::spawn_blocking(move || app.sweep_trash()).await;
        }
    }

    pub fn sweep_trash(&self) {
        let before = now_ms() - self.cfg.trash_days * 86_400_000;
        for lib in self.all_libraries() {
            let c = lib.db.lock().unwrap();
            match lib.empty_trash(&c, Some(before)) {
                Ok(ids) => {
                    for id in &ids {
                        self.dir.forget(id);
                        self.rooms.drop_note(id);
                    }
                    if !ids.is_empty() {
                        tracing::info!("trash of {}: {} note(s) older than {} days deleted", lib.sub, ids.len(), self.cfg.trash_days);
                    }
                }
                Err(e) => tracing::warn!("trash of {}: {e:#}", lib.sub),
            }
        }
    }
}

pub(crate) type St = State<Arc<App>>;

// ---------- errors ----------

pub struct ApiError(pub StatusCode, pub String, pub bool);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut v = json!({ "error": self.1 });
        if self.2 {
            v["stepUp"] = true.into();
        }
        (self.0, Json(v)).into_response()
    }
}

/// A locked note asked for without an unlocked session.
#[derive(Debug)]
pub struct Locked;
impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("locked")
    }
}
impl std::error::Error for Locked {}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        if let Some(Refusal(code, msg)) = e.downcast_ref::<Refusal>() {
            return ApiError(StatusCode::from_u16(*code).unwrap_or(StatusCode::BAD_REQUEST), msg.clone(), false);
        }
        if e.downcast_ref::<Locked>().is_some() {
            return ApiError(StatusCode::FORBIDDEN, t("notes.err.locked", "This note is locked. Confirm it's you to open it.", &[]), true);
        }
        tracing::error!("{e:#}");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("notes.err.something_went_wrong", "Something went wrong on the server.", &[]), false)
    }
}

pub(crate) type R<T> = Result<T, ApiError>;

/// Runs blocking work (SQLite, the disk) off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(crate::lang::carry(f)).await.map_err(|e| ApiError::from(anyhow::anyhow!("task: {e}")))?.map_err(ApiError::from)
}

pub(crate) fn not_found<T>() -> Result<T> {
    refuse(404, t("notes.err.not_found", "This note isn't here, or it isn't shared with you.", &[]))
}

pub(crate) fn read_only<T>() -> Result<T> {
    refuse(403, t("notes.err.view_only", "You can only read this note.", &[]))
}

// ---------- who is asking ----------

/// A signed-in person and their session token.
#[derive(Clone)]
pub struct Me {
    pub person: Person,
    pub token: String,
}

impl FromRequestParts<Arc<App>> for Me {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, Self::Rejection> {
        let token = session::token_of(&parts.headers).ok_or_else(sign_in_first)?;
        let person = app.sessions.person(&token).ok_or_else(sign_in_first)?;
        Ok(Me { person, token })
    }
}

fn sign_in_first() -> ApiError {
    ApiError(StatusCode::UNAUTHORIZED, t("notes.err.sign_in_first", "Sign in first.", &[]), false)
}

impl Me {
    pub(crate) fn sub(&self) -> &str {
        &self.person.sub
    }
    pub(crate) fn by(&self) -> (String, String) {
        (self.person.sub.clone(), self.person.name.clone())
    }
    /// Their own library: only with `notes` in their role.
    pub(crate) fn own(&self, app: &App) -> Result<Arc<Library>> {
        if !self.person.can("notes") {
            return refuse(403, t("notes.err.no_notes", "Your OwnWing role doesn't include notes of your own.", &[]));
        }
        app.library(&self.person.sub)
    }
}

/// What `me` may do with a note or a folder (`n_…`, `f_…`), and the library it is in.
pub(crate) fn access(app: &App, me: &Me, id: &str) -> Result<(Arc<Library>, Role)> {
    if !(valid_id('n', id) || valid_id('f', id)) {
        return not_found();
    }
    let Some(owner) = app.dir.owner(id) else { return not_found() };
    let lib = app.library(&owner)?;
    if owner == me.person.sub {
        if !me.person.can("notes") {
            return not_found();
        }
        return Ok((lib, Role::Owner));
    }
    if !me.person.can("shared") && !me.person.can("notes") {
        return not_found();
    }
    let chain = {
        let c = lib.db.lock().unwrap();
        let folder: Option<String> = if id.starts_with('n') {
            c.query_row("SELECT folder FROM note WHERE id=?1 AND trashed_at IS NULL", [id], |r| r.get(0)).map_err(|_| Refusal(404, String::new()))?
        } else {
            c.query_row("SELECT parent FROM folder WHERE id=?1", [id], |r| r.get(0)).map_err(|_| Refusal(404, String::new()))?
        };
        let mut chain = vec![id.to_string()];
        chain.extend(lib.ancestors(&c, folder)?);
        chain
    };
    match app.dir.role_on(&chain, &me.person.sub) {
        Some(r) => Ok((lib, r)),
        None => not_found(),
    }
}

/// A locked note opens only on a session unlocked by a fresh check.
pub(crate) fn ensure_open(app: &App, me: &Me, locked: bool) -> Result<()> {
    if locked && app.sessions.unlocked_until(&me.token) < session::now() {
        return Err(Locked.into());
    }
    Ok(())
}

// ---------- the router ----------

pub fn router(app: Arc<App>) -> Router {
    let upload = app.cfg.max_upload;
    let api = Router::new()
        .route("/api/me", get(me))
        .merge(crate::notify::routes())
        .route("/api/folders", get(folders).post(new_folder))
        .route("/api/folders/{id}", axum::routing::patch(change_folder).delete(delete_folder))
        .route("/api/folders/{id}/export", get(export_folder))
        .route("/api/notes", get(list_notes).post(new_note))
        .route("/api/notes/{id}", get(get_note).patch(change_note).delete(purge_note))
        .route("/api/notes/{id}/blocks", put(put_blocks))
        .route("/api/notes/{id}/update", post(post_update).layer(DefaultBodyLimit::max(upload)))
        .route("/api/notes/{id}/trash", post(trash_note))
        .route("/api/notes/{id}/restore", post(restore_note))
        .route("/api/notes/{id}/versions", get(versions).post(keep_version))
        .route("/api/notes/{id}/versions/{v}", get(version))
        .route("/api/notes/{id}/versions/{v}/restore", post(restore_version))
        .route("/api/notes/{id}/export", get(export_note))
        .route("/api/notes/{id}/live", get(live_note))
        .route("/api/trash", axum::routing::delete(empty_trash))
        .route("/api/shares/{kind}/{id}", get(get_shares).put(put_shares))
        .route("/api/tags", get(tags))
        .route("/api/search", get(search))
        .route("/api/attachments", post(upload_attachment).layer(DefaultBodyLimit::max(upload)))
        .route("/api/attachments/{id}", get(attachment))
        .route("/api/import", post(import_notes).layer(DefaultBodyLimit::max(upload)))
        .route("/api/unlock", post(unlock))
        .route("/api/logout", post(logout))
        .route("/auth/login", get(login))
        .route("/auth/account", get(account))
        .route("/auth/apps", get(apps))
        .route("/auth/logout", get(ownwing_logout))
        .route("/auth/callback", get(callback))
        .route("/api/auth/phone", post(exchange))
        .route("/auth/events", post(ownwing_event))
        // OwnWing's service calls about one person (service.rs): no session, a signed token
        .route("/api/usage", get(crate::service::usage))
        .route("/api/export", post(crate::service::export))
        .route("/api/erase", post(crate::service::erase))
        .layer(middleware::from_fn_with_state(app.clone(), guard));
    let web = tower_http::services::ServeDir::new(&app.cfg.web)
        .precompressed_gzip()
        .fallback(tower_http::services::ServeFile::new(app.cfg.web.join("index.html")).precompressed_gzip());
    // Notes' own MCP server, for the gateway only (the proxy refuses /mcp on every host): its own
    // sign-in, an agent's exchanged token (crate::mcp)
    let mcp = Router::new().route_service("/mcp", crate::mcp::service(app.clone())).route_layer(middleware::from_fn_with_state(app.clone(), crate::mcp::guard));
    api.merge(mcp).fallback_service(web)
        .layer(middleware::from_fn(app_headers))
        .layer(middleware::from_fn_with_state(app.clone(), crate::lang::layer))
        .with_state(app)
}

fn origin_ok(app: &App, h: &HeaderMap) -> bool {
    match h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => true,
        Some(o) => o == app.cfg.public_url || (app.cfg.insecure_dev() && same_host(o, h)),
    }
}

/// State-changing API calls must come from Notes' own pages: a custom header a cross-site form
/// can't send, and, when the browser names it, Notes' own origin.
async fn guard(State(app): St, req: Request, next: Next) -> Response {
    let m = req.method();
    let p = req.uri().path();
    let exempt = p == "/api/auth/phone" || p == "/auth/events" || p == "/api/export" || p == "/api/erase" || !(p.starts_with("/api/") || p.starts_with("/auth/"));
    if !exempt && !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS) {
        let h = req.headers();
        if h.get("x-notes").and_then(|v| v.to_str().ok()) != Some("1") {
            return ApiError(StatusCode::FORBIDDEN, "Missing X-Notes header.".into(), false).into_response();
        }
        if !origin_ok(&app, h) {
            return ApiError(StatusCode::FORBIDDEN, "Cross-site request refused.".into(), false).into_response();
        }
    }
    next.run(req).await
}

/// Development servers only (`NOTES_INSECURE_COOKIES`): the origin is the Host the browser used.
fn same_host(origin: &str, h: &HeaderMap) -> bool {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    !host.is_empty() && (origin == format!("http://{host}") || origin == format!("https://{host}"))
}

/// The app's own pages get a strict CSP (attachments carry their own).
async fn app_headers(req: Request, next: Next) -> Response {
    let asset = req.uri().path().starts_with("/assets/");
    let mut r = next.run(req).await;
    let ok = r.status().is_success();
    let h = r.headers_mut();
    if !h.contains_key("content-security-policy") {
        h.insert(
            "content-security-policy",
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; connect-src 'self'; font-src 'self' data:; object-src 'none'; frame-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'",
            ),
        );
        h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
        h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    }
    if asset && ok {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    }
    r
}

// ---------- shapes ----------

/// A note's summary as the API answers it: its role for `me`, whether it is shared, and whose it
/// is when it isn't theirs.
pub(crate) fn note_json(app: &App, me: &Me, lib: &Library, s: &Summary, role: Role) -> Value {
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["role"] = role.name().into();
    v["shared"] = app.dir.has_grants(&s.id).into();
    if lib.sub != me.person.sub {
        v["owner"] = json!({"sub": lib.sub, "name": app.sessions.name_of(&lib.sub).unwrap_or_default()});
    }
    v
}

fn sort_notes(v: &mut [Value]) {
    v.sort_by(|a, b| b["pinned"].as_bool().cmp(&a["pinned"].as_bool()).then(b["updatedAt"].as_i64().cmp(&a["updatedAt"].as_i64())));
}

/// The whole note: its summary, document, blocks and version.
pub(crate) fn full_note(app: &App, me: &Me, lib: &Library, id: &str, role: Role) -> Result<Value> {
    let s = {
        let c = lib.db.lock().unwrap();
        lib.summary(&c, id)?
    };
    let Some(s) = s else { return not_found() };
    ensure_open(app, me, s.locked)?;
    let (state, blocks, version) = match app.rooms.open(id) {
        Some(room) => {
            let d = room.doc.lock().unwrap();
            (doc::state(&d), doc::blocks(&d), doc::version(&d))
        }
        None => {
            let st = {
                let c = lib.db.lock().unwrap();
                lib.doc_state(&c, id)?.unwrap_or_default()
            };
            let d = doc::load(&st)?;
            (st, doc::blocks(&d), doc::version(&d))
        }
    };
    let mut v = note_json(app, me, lib, &s, role);
    // a locked note's summary hides its words; the open note shows them
    let dg = doc::digest(&blocks);
    v["snippet"] = dg.snippet.into();
    v["tags"] = json!(dg.tags);
    v["words"] = dg.words.into();
    v["doc"] = B64.encode(state).into();
    v["version"] = B64.encode(version).into();
    v["blocks"] = serde_json::to_value(&blocks)?;
    Ok(v)
}

// ---------- me ----------

async fn me(State(app): St, me: Me) -> R<Json<Value>> {
    let p = me.person.clone();
    let theme = app.sessions.theme(&p.sub);
    let locale = app.sessions.locale(&p.sub);
    let a = app.clone();
    let storage = blocking(move || {
        if !me.person.can("notes") {
            return Ok(Value::Null);
        }
        let lib = me.own(&a)?;
        let c = lib.db.lock().unwrap();
        let (n, f, v) = lib.usage(&c)?;
        Ok(json!({"used": n + f + v, "notes": n, "attachments": f, "versions": v}))
    })
    .await?;
    Ok(Json(json!({ "person": p, "scopes": p.scopes, "theme": theme, "locale": locale, "storage": storage, "trashDays": app.cfg.trash_days })))
}

// ---------- folders ----------

pub(crate) fn folder_json(app: &App, me: &Me, lib: &Library, c: &rusqlite::Connection, f: &crate::store::Folder, role: Role, top: bool) -> Result<Value> {
    let mut v = serde_json::to_value(f)?;
    v["count"] = lib.note_count(c, &f.id)?.into();
    v["role"] = role.name().into();
    v["shared"] = app.dir.has_grants(&f.id).into();
    if lib.sub != me.person.sub {
        v["owner"] = json!({"sub": lib.sub, "name": app.sessions.name_of(&lib.sub).unwrap_or_default()});
        if top {
            v["parent"] = Value::Null;
        }
    }
    Ok(v)
}

async fn folders(State(app): St, me: Me) -> R<Json<Value>> {
    blocking(move || Ok(Json(json!({ "folders": folders_of(&app, &me)? })))).await
}

/// Every folder `me` has: their own, then the ones shared with them (the web's list and the agents').
pub(crate) fn folders_of(app: &App, me: &Me) -> Result<Vec<Value>> {
    let mut out = vec![];
    if me.person.can("notes") {
        let lib = me.own(app)?;
        let c = lib.db.lock().unwrap();
        for f in lib.folders(&c)? {
            out.push(folder_json(app, me, &lib, &c, &f, Role::Owner, false)?);
        }
    }
    for (item, kind, owner) in app.dir.shared_with(me.sub()) {
        if kind != "folder" {
            continue;
        }
        let Ok((lib, role)) = access(app, me, &item) else { continue };
        let _ = owner;
        let c = lib.db.lock().unwrap();
        for id in lib.subtree(&c, &item)? {
            if let Some(f) = lib.folder(&c, &id)? {
                out.push(folder_json(app, me, &lib, &c, &f, role, id == item)?);
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct NewFolder {
    name: String,
    parent: Option<String>,
}

pub(crate) fn folder_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 120 || n.chars().any(char::is_control) {
        return refuse(400, t("notes.err.folder_name", "Give the folder a name (up to 120 characters).", &[]));
    }
    Ok(n.to_string())
}

async fn new_folder(State(app): St, me: Me, Json(b): Json<NewFolder>) -> R<Json<Value>> {
    blocking(move || {
        let name = folder_name(&b.name)?;
        let (lib, role) = match b.parent.as_deref() {
            Some(p) => access(&app, &me, p)?,
            None => (me.own(&app)?, Role::Owner),
        };
        if !role.can_write() {
            return read_only();
        }
        let id = new_id("f");
        let n = now_ms();
        let c = lib.db.lock().unwrap();
        c.execute("INSERT INTO folder(id, parent, name, created_at, updated_at) VALUES(?1,?2,?3,?4,?4)", params![id, b.parent, name, n])?;
        app.dir.set_owner(&id, &lib.sub)?;
        let f = lib.folder(&c, &id)?.unwrap();
        Ok(Json(json!({ "folder": folder_json(&app, &me, &lib, &c, &f, role, false)? })))
    })
    .await
}

#[derive(Deserialize)]
struct ChangeFolder {
    name: Option<String>,
    #[serde(default, deserialize_with = "some")]
    parent: Option<Option<String>>,
}

/// A field that may be sent as null (to clear it): absent = None, null = Some(None).
fn some<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

async fn change_folder(State(app): St, me: Me, Path(id): Path<String>, Json(b): Json<ChangeFolder>) -> R<Json<Value>> {
    blocking(move || Ok(Json(json!({ "folder": change_folder_of(&app, &me, &id, b.name.as_deref(), b.parent)? })))).await
}

/// Renames a folder and/or moves it (the web's PATCH and the agents' `move`): its answer.
pub(crate) fn change_folder_of(app: &App, me: &Me, id: &str, name: Option<&str>, parent: Option<Option<String>>) -> Result<Value> {
    let (lib, role) = access(app, me, id)?;
    if !role.can_write() {
        return read_only();
    }
    let c = lib.db.lock().unwrap();
    if let Some(n) = name {
        c.execute("UPDATE folder SET name=?2, updated_at=?3 WHERE id=?1", params![id, folder_name(n)?, now_ms()])?;
    }
    if let Some(p) = &parent {
        if let Some(p) = p {
            if lib.folder(&c, p)?.is_none() || lib.subtree(&c, id)?.contains(p) {
                return refuse(400, t("notes.err.folder_inside_itself", "A folder can't go inside itself.", &[]));
            }
        }
        if role != Role::Owner {
            return read_only();
        }
        c.execute("UPDATE folder SET parent=?2, updated_at=?3 WHERE id=?1", params![id, p, now_ms()])?;
    }
    let f = lib.folder(&c, id)?.ok_or_else(|| Refusal(404, String::new()))?;
    folder_json(app, me, &lib, &c, &f, role, false)
}

async fn delete_folder(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let (lib, role) = access(&app, &me, &id)?;
        if role != Role::Owner {
            return read_only();
        }
        let c = lib.db.lock().unwrap();
        let n = now_ms();
        for f in lib.subtree(&c, &id)? {
            c.execute("UPDATE note SET trashed_at=?2, folder=NULL WHERE folder=?1 AND trashed_at IS NULL", params![f, n])?;
            c.execute("DELETE FROM folder WHERE id=?1", [&f])?;
            app.dir.forget(&f);
        }
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

// ---------- notes ----------

#[derive(Deserialize)]
struct ListQ {
    view: Option<String>,
    folder: Option<String>,
    tag: Option<String>,
}

async fn list_notes(State(app): St, me: Me, Query(q): Query<ListQ>) -> R<Json<Value>> {
    blocking(move || {
        let mut out: Vec<Value> = vec![];
        if let Some(f) = q.folder.as_deref() {
            let (lib, role) = access(&app, &me, f)?;
            let c = lib.db.lock().unwrap();
            for s in lib.summaries(&c, "folder=?1 AND trashed_at IS NULL", &[&f])? {
                out.push(note_json(&app, &me, &lib, &s, role));
            }
        } else if q.view.as_deref() == Some("shared") {
            for (item, kind, _) in app.dir.shared_with(me.sub()) {
                let Ok((lib, role)) = access(&app, &me, &item) else { continue };
                let c = lib.db.lock().unwrap();
                let list = if kind == "note" {
                    lib.summaries(&c, "id=?1 AND trashed_at IS NULL", &[&item])?
                } else {
                    let mut v = vec![];
                    for f in lib.subtree(&c, &item)? {
                        v.extend(lib.summaries(&c, "folder=?1 AND trashed_at IS NULL", &[&f])?);
                    }
                    v
                };
                for s in list {
                    if !out.iter().any(|x| x["id"] == s.id.as_str()) {
                        out.push(note_json(&app, &me, &lib, &s, role));
                    }
                }
            }
        } else {
            let lib = me.own(&app)?;
            let c = lib.db.lock().unwrap();
            let filter = match q.view.as_deref() {
                Some("pinned") => "pinned=1 AND trashed_at IS NULL",
                Some("recent") => "trashed_at IS NULL ORDER BY updated_at DESC LIMIT 30",
                Some("trash") => "trashed_at IS NOT NULL ORDER BY trashed_at DESC",
                Some("locked") => "locked=1 AND trashed_at IS NULL",
                _ => "trashed_at IS NULL",
            };
            for s in lib.summaries(&c, filter, &[])? {
                if let Some(tag) = q.tag.as_deref()
                    && !s.tags.iter().any(|x| x.eq_ignore_ascii_case(tag))
                {
                    continue;
                }
                out.push(note_json(&app, &me, &lib, &s, Role::Owner));
            }
        }
        if !matches!(q.view.as_deref(), Some("recent") | Some("trash")) {
            sort_notes(&mut out);
        }
        Ok(Json(json!({ "notes": out })))
    })
    .await
}

#[derive(Deserialize, Default)]
struct NewNote {
    folder: Option<String>,
    blocks: Option<Vec<Block>>,
    markdown: Option<String>,
}

/// A new note in `lib` holding `blocks`: stored, and its owner recorded.
pub(crate) fn create_note(app: &App, lib: &Library, folder: Option<&str>, blocks: &[Block], by: &str) -> Result<String> {
    let id = new_id("n");
    let d = doc::from_blocks(blocks);
    let dg = doc::digest(&doc::blocks(&d));
    {
        let c = lib.db.lock().unwrap();
        lib.create(&c, &id, folder, &doc::state(&d), &dg, now_ms(), by)?;
    }
    app.dir.set_owner(&id, &lib.sub)?;
    Ok(id)
}

async fn new_note(State(app): St, me: Me, Json(b): Json<NewNote>) -> R<Json<Value>> {
    blocking(move || {
        let (lib, role) = match b.folder.as_deref() {
            Some(f) => access(&app, &me, f)?,
            None => (me.own(&app)?, Role::Owner),
        };
        if !role.can_write() {
            return read_only();
        }
        let blocks = match (&b.blocks, &b.markdown) {
            (Some(bl), _) => bl.clone(),
            (None, Some(m)) => md::from_markdown(m),
            _ => vec![],
        };
        let id = create_note(&app, &lib, b.folder.as_deref(), &blocks, me.sub())?;
        Ok(Json(json!({ "note": full_note(&app, &me, &lib, &id, role)? })))
    })
    .await
}

async fn get_note(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let (lib, role) = access(&app, &me, &id)?;
        Ok(Json(full_note(&app, &me, &lib, &id, role)?))
    })
    .await
}

#[derive(Deserialize)]
struct ChangeNote {
    #[serde(default, deserialize_with = "some")]
    folder: Option<Option<String>>,
    pinned: Option<bool>,
    locked: Option<bool>,
}

async fn change_note(State(app): St, me: Me, Path(id): Path<String>, Json(b): Json<ChangeNote>) -> R<Json<Value>> {
    blocking(move || Ok(Json(json!({ "note": change_note_of(&app, &me, &id, b.folder, b.pinned, b.locked)? })))).await
}

/// Moves, pins or locks a note (the web's PATCH and the agents' `move` and `pin`): its summary.
pub(crate) fn change_note_of(app: &App, me: &Me, id: &str, folder: Option<Option<String>>, pinned: Option<bool>, locked: Option<bool>) -> Result<Value> {
    let (lib, role) = access(app, me, id)?;
    if !role.can_write() {
        return read_only();
    }
    let c = lib.db.lock().unwrap();
    let s = lib.summary(&c, id)?.ok_or_else(|| Refusal(404, String::new()))?;
    if let Some(f) = &folder {
        if let Some(f) = f
            && lib.folder(&c, f)?.is_none()
        {
            return not_found();
        }
        c.execute("UPDATE note SET folder=?2 WHERE id=?1", params![id, f])?;
    }
    if let Some(p) = pinned {
        c.execute("UPDATE note SET pinned=?2 WHERE id=?1", params![id, p])?;
    }
    if let Some(l) = locked {
        if role != Role::Owner {
            return refuse(403, t("notes.err.only_owner_locks", "Only the note's owner can lock or unlock it.", &[]));
        }
        // taking the lock off is opening it for good: the same fresh check as opening it
        if !l {
            ensure_open(app, me, s.locked)?;
        }
        c.execute("UPDATE note SET locked=?2 WHERE id=?1", params![id, l])?;
    }
    let s = lib.summary(&c, id)?.ok_or_else(|| Refusal(404, String::new()))?;
    app.rooms.notify(id);
    Ok(note_json(app, me, &lib, &s, role))
}

/// A note `me` may change, open (a locked one unlocked), and its library.
pub(crate) fn writable_note(app: &App, me: &Me, id: &str) -> Result<Arc<Library>> {
    let (lib, role) = access(app, me, id)?;
    if !role.can_write() {
        return read_only();
    }
    let locked = {
        let c = lib.db.lock().unwrap();
        lib.summary(&c, id)?.ok_or_else(|| Refusal(404, String::new()))?.locked
    };
    ensure_open(app, me, locked)?;
    Ok(lib)
}

#[derive(Deserialize)]
struct PutBlocks {
    base: Option<Vec<Block>>,
    blocks: Vec<Block>,
}

/// The phone's edit: a three-way merge into the live document (packages/contracts/notes § Merging).
async fn put_blocks(State(app): St, me: Me, Path(id): Path<String>, Json(b): Json<PutBlocks>) -> R<Json<Value>> {
    blocking(move || {
        let lib = writable_note(&app, &me, &id)?;
        let room = app.rooms.get(&lib, &id)?;
        let (sub, name) = me.by();
        room.change(&lib, (&sub, &name), "", |d| Ok(doc::apply_blocks(d, b.base.as_deref(), &b.blocks)))?;
        let role = access(&app, &me, &id)?.1;
        Ok(Json(full_note(&app, &me, &lib, &id, role)?))
    })
    .await
}

/// A Yjs update over plain HTTP (a client without its socket).
async fn post_update(State(app): St, me: Me, Path(id): Path<String>, body: Bytes) -> R<Json<Value>> {
    blocking(move || {
        let lib = writable_note(&app, &me, &id)?;
        let room = app.rooms.get(&lib, &id)?;
        let (sub, name) = me.by();
        room.change(&lib, (&sub, &name), "", |d| doc::apply_update(d, &body).map_err(|e| Refusal(400, e.to_string()).into()))?;
        let v = doc::version(&room.doc.lock().unwrap());
        Ok(Json(json!({ "version": B64.encode(v) })))
    })
    .await
}

async fn trash_note(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        trash_note_of(&app, &me, &id)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

/// A note to the trash (the web's and the agents').
pub(crate) fn trash_note_of(app: &App, me: &Me, id: &str) -> Result<()> {
    let (lib, role) = access(app, me, id)?;
    if !role.can_write() {
        return read_only();
    }
    lib.db.lock().unwrap().execute("UPDATE note SET trashed_at=?2 WHERE id=?1 AND trashed_at IS NULL", params![id, now_ms()])?;
    app.rooms.notify(id);
    Ok(())
}

/// A note of `me`'s own (the trash is the owner's alone).
pub(crate) fn own_note(app: &App, me: &Me, id: &str) -> Result<Arc<Library>> {
    let lib = me.own(app)?;
    if !valid_id('n', id) || app.dir.owner(id).as_deref() != Some(me.sub()) {
        return not_found();
    }
    Ok(lib)
}

async fn restore_note(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        restore_note_of(&app, &me, &id)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

/// A note out of the trash, back in its folder, or at the top when the folder is gone.
pub(crate) fn restore_note_of(app: &App, me: &Me, id: &str) -> Result<()> {
    let lib = own_note(app, me, id)?;
    let c = lib.db.lock().unwrap();
    c.execute("UPDATE note SET trashed_at=NULL, folder=CASE WHEN folder IN (SELECT id FROM folder) THEN folder END WHERE id=?1", [id])?;
    drop(c);
    app.rooms.notify(id);
    Ok(())
}

async fn purge_note(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let lib = own_note(&app, &me, &id)?;
        let c = lib.db.lock().unwrap();
        lib.purge(&c, &id)?;
        app.dir.forget(&id);
        app.rooms.drop_note(&id);
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn empty_trash(State(app): St, me: Me) -> R<Json<Value>> {
    blocking(move || {
        let lib = me.own(&app)?;
        let c = lib.db.lock().unwrap();
        let ids = lib.empty_trash(&c, None)?;
        for id in &ids {
            app.dir.forget(id);
            app.rooms.drop_note(id);
        }
        Ok(Json(json!({ "deleted": ids.len() })))
    })
    .await
}

// ---------- versions ----------

/// A note `me` may read, open (a locked one unlocked), its library and role.
pub(crate) fn readable_note(app: &App, me: &Me, id: &str) -> Result<(Arc<Library>, Role, Summary)> {
    let (lib, role) = access(app, me, id)?;
    let s = {
        let c = lib.db.lock().unwrap();
        lib.summary(&c, id)?.ok_or_else(|| Refusal(404, String::new()))?
    };
    ensure_open(app, me, s.locked)?;
    Ok((lib, role, s))
}

async fn versions(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let (lib, _, _) = readable_note(&app, &me, &id)?;
        let c = lib.db.lock().unwrap();
        Ok(Json(json!({ "versions": lib.versions(&c, &id)? })))
    })
    .await
}

async fn version(State(app): St, me: Me, Path((id, v)): Path<(String, String)>) -> R<Json<Value>> {
    blocking(move || {
        let (lib, _, _) = readable_note(&app, &me, &id)?;
        let (meta, state) = {
            let c = lib.db.lock().unwrap();
            lib.version(&c, &id, &v)?.ok_or_else(|| Refusal(404, t("notes.err.no_version", "That version isn't here any more.", &[])))?
        };
        Ok(Json(json!({ "version": meta, "blocks": blocks_of_state(&state)? })))
    })
    .await
}

async fn keep_version(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let lib = writable_note(&app, &me, &id)?;
        let room = app.rooms.get(&lib, &id)?;
        let d = room.doc.lock().unwrap();
        let state = doc::state(&d);
        let dg = doc::digest(&doc::blocks(&d));
        let (sub, name) = me.by();
        let c = lib.db.lock().unwrap();
        let v = lib.keep_version(&c, &id, &state, &dg, (&sub, &name))?;
        let meta = lib.version(&c, &id, &v)?.map(|x| x.0).unwrap_or_default();
        Ok(Json(json!({ "version": meta })))
    })
    .await
}

/// An earlier version back: the text as it is now is kept as a version first, then the earlier
/// blocks are written into the live document (so everyone in the note sees the change).
async fn restore_version(State(app): St, me: Me, Path((id, v)): Path<(String, String)>) -> R<Json<Value>> {
    blocking(move || {
        let lib = restore_version_of(&app, &me, &id, &v)?;
        let role = access(&app, &me, &id)?.1;
        Ok(Json(full_note(&app, &me, &lib, &id, role)?))
    })
    .await
}

pub(crate) fn restore_version_of(app: &App, me: &Me, id: &str, v: &str) -> Result<Arc<Library>> {
    let lib = writable_note(app, me, id)?;
    let old = {
        let c = lib.db.lock().unwrap();
        lib.version(&c, id, v)?.ok_or_else(|| Refusal(404, t("notes.err.no_version", "That version isn't here any more.", &[])))?.1
    };
    let blocks = blocks_of_state(&old)?;
    let room = app.rooms.get(&lib, id)?;
    let (sub, name) = me.by();
    {
        let d = room.doc.lock().unwrap();
        let c = lib.db.lock().unwrap();
        lib.keep_version(&c, id, &doc::state(&d), &doc::digest(&doc::blocks(&d)), (&sub, &name))?;
    }
    room.change(&lib, (&sub, &name), "", |d| Ok(doc::apply_blocks(d, None, &blocks)))?;
    Ok(lib)
}

// ---------- export ----------

#[derive(Deserialize)]
struct ExportQ {
    format: Option<String>,
}

fn download(bytes: Vec<u8>, mime: &'static str, name: &str) -> Response {
    let mut r = Body::from(bytes).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename*=UTF-8''{}", names::pct_encode(name))) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub(crate) fn current_blocks(app: &App, lib: &Library, id: &str) -> Result<Vec<Block>> {
    if let Some(room) = app.rooms.open(id) {
        return Ok(doc::blocks(&room.doc.lock().unwrap()));
    }
    let c = lib.db.lock().unwrap();
    blocks_of_state(&lib.doc_state(&c, id)?.unwrap_or_default())
}

async fn export_note(State(app): St, me: Me, Path(id): Path<String>, Query(q): Query<ExportQ>) -> R<Response> {
    blocking(move || {
        let (lib, _, s) = readable_note(&app, &me, &id)?;
        let blocks = current_blocks(&app, &lib, &id)?;
        let base = app.cfg.public_url.clone();
        let name = names::file_name(&s.title, "Note");
        Ok(match q.format.as_deref() {
            Some("pdf") => download(pdf::render(&s.title, &blocks), "application/pdf", &format!("{name}.pdf")),
            _ => download(md::to_markdown(&blocks, &mut |a, _| format!("{base}{}{a}", doc::ATTACHMENTS)).into_bytes(), "text/markdown; charset=utf-8", &format!("{name}.md")),
        })
    })
    .await
}

async fn export_folder(State(app): St, me: Me, Path(id): Path<String>, Query(q): Query<ExportQ>) -> R<Response> {
    blocking(move || {
        let (lib, _) = access(&app, &me, &id)?;
        let (folders, notes) = {
            let c = lib.db.lock().unwrap();
            let fs: Vec<crate::store::Folder> = lib.subtree(&c, &id)?.into_iter().filter_map(|f| lib.folder(&c, &f).ok().flatten()).collect();
            let mut ns = vec![];
            for f in &fs {
                ns.extend(lib.summaries(&c, "folder=?1 AND trashed_at IS NULL AND locked=0 ORDER BY title COLLATE NOCASE", &[&f.id])?);
            }
            (fs, ns)
        };
        let path_of = |fid: &str| -> String {
            let mut parts = vec![];
            let mut cur = Some(fid.to_string());
            while let Some(c) = cur {
                let Some(f) = folders.iter().find(|f| f.id == c) else { break };
                parts.push(names::file_name(&f.name, "Folder"));
                cur = if f.id == id { None } else { f.parent.clone() };
            }
            parts.reverse();
            parts.join("/")
        };
        let top = folders.iter().find(|f| f.id == id).map(|f| names::file_name(&f.name, "Notes")).unwrap_or_else(|| "Notes".into());
        if q.format.as_deref() == Some("pdf") {
            let mut all = vec![];
            for n in &notes {
                if !all.is_empty() {
                    all.push(Block::divider());
                }
                all.extend(current_blocks(&app, &lib, &n.id)?);
            }
            return Ok(download(pdf::render(&top, &all), "application/pdf", &format!("{top}.pdf")));
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            let mut used: Vec<String> = vec![];
            for n in &notes {
                let dir = path_of(n.folder.as_deref().unwrap_or(&id));
                let blocks = current_blocks(&app, &lib, &n.id)?;
                let mut files: Vec<(String, String)> = vec![];
                let text = md::to_markdown(&blocks, &mut |a, name| {
                    let f = format!("attachments/{a}-{}", names::file_name(name, "file"));
                    files.push((a.to_string(), f.clone()));
                    names::pct_encode(&f).replace("%2F", "/")
                });
                let mut file = format!("{dir}/{}.md", names::file_name(&n.title, "Note"));
                let mut k = 2;
                while used.contains(&file) {
                    file = format!("{dir}/{} ({k}).md", names::file_name(&n.title, "Note"));
                    k += 1;
                }
                used.push(file.clone());
                z.start_file(file.as_str(), opts)?;
                z.write_all(text.as_bytes())?;
                for (a, f) in files {
                    let p = format!("{dir}/{f}");
                    if used.contains(&p) || !valid_id('a', &a) {
                        continue;
                    }
                    if let Ok(bytes) = std::fs::read(lib.attachment_path(&a)) {
                        used.push(p.clone());
                        z.start_file(p.as_str(), opts)?;
                        z.write_all(&bytes)?;
                    }
                }
            }
            z.finish()?;
        }
        Ok(download(buf.into_inner(), "application/zip", &format!("{top}.zip")))
    })
    .await
}

// ---------- sharing ----------

pub(crate) fn share_target(app: &App, me: &Me, kind: &str, id: &str) -> Result<Arc<Library>> {
    let ok = match kind {
        "note" => valid_id('n', id),
        "folder" => valid_id('f', id),
        _ => false,
    };
    if !ok {
        return not_found();
    }
    let (lib, role) = access(app, me, id)?;
    if role != Role::Owner {
        return refuse(403, t("notes.err.only_owner_shares", "Only its owner can share it.", &[]));
    }
    Ok(lib)
}

pub(crate) fn people(app: &App, me: &Me) -> Vec<Value> {
    app.sessions.people().into_iter().filter(|(s, _, _)| s != me.sub()).map(|(sub, username, name)| json!({"sub": sub, "username": username, "name": name})).collect()
}

async fn get_shares(State(app): St, me: Me, Path((kind, id)): Path<(String, String)>) -> R<Json<Value>> {
    blocking(move || {
        share_target(&app, &me, &kind, &id)?;
        Ok(Json(json!({ "grants": app.dir.grants(&id), "people": people(&app, &me) })))
    })
    .await
}

#[derive(Deserialize)]
struct PutShares {
    grants: Vec<Grant>,
}

async fn put_shares(State(app): St, me: Me, Path((kind, id)): Path<(String, String)>, Json(b): Json<PutShares>) -> R<Json<Value>> {
    blocking(move || Ok(Json(json!({ "grants": set_shares(&app, &me, &kind, &id, &b.grants)? })))).await
}

/// Replaces a note's or folder's grants (the web's and the agents'): owner only, with `share`.
pub(crate) fn set_shares(app: &App, me: &Me, kind: &str, id: &str, grants: &[Grant]) -> Result<Vec<Grant>> {
    let lib = share_target(app, me, kind, id)?;
    if !me.person.can("share") {
        return refuse(403, t("notes.err.no_share", "Your OwnWing role doesn't include sharing.", &[]));
    }
    for g in grants {
        let who_ok = match g.grantee.kind.as_str() {
            "person" => ownwing_id::valid_sub(&g.grantee.sub) && g.grantee.sub != me.person.sub,
            "family" => g.grantee.sub == "family",
            _ => false,
        };
        if !who_ok || Role::of(&g.role).is_none() {
            return refuse(400, t("notes.err.bad_grant", "Share with a person or the family, as a viewer or an editor.", &[]));
        }
    }
    let before = app.dir.grants(id);
    app.dir.set_grants(id, kind, &lib.sub, grants)?;
    crate::notify::shared(app, me, kind, id, &lib, grants.iter().filter(|g| !before.iter().any(|b| b.grantee == g.grantee)));
    Ok(app.dir.grants(id))
}

// ---------- tags and search ----------

async fn tags(State(app): St, me: Me) -> R<Json<Value>> {
    blocking(move || {
        let lib = me.own(&app)?;
        let c = lib.db.lock().unwrap();
        let v: Vec<Value> = lib.tags(&c)?.into_iter().map(|(tag, count)| json!({"tag": tag, "count": count})).collect();
        Ok(Json(json!({ "tags": v })))
    })
    .await
}

#[derive(Deserialize)]
struct SearchQ {
    q: Option<String>,
    limit: Option<i64>,
}

/// Search across apps (§ 3.5): the person's notes and those shared with them, best first.
async fn search(State(app): St, me: Me, Query(q): Query<SearchQ>) -> R<Json<Value>> {
    blocking(move || {
        let hits = search_notes(&app, &me, &q.q.unwrap_or_default(), q.limit.unwrap_or(20).clamp(1, 200))?;
        let items: Vec<Value> = hits
            .iter()
            .map(|s| json!({"id": s.id, "title": s.title, "subtitle": s.snippet, "kind": "note", "url": format!("{}/note/{}", app.cfg.public_url, s.id), "date": s.updated_at}))
            .collect();
        Ok(Json(json!({ "app": "notes", "items": items })))
    })
    .await
}

/// The notes whose words match `text`: the person's own and those shared with them, best first.
/// Locked and trashed notes never match.
pub(crate) fn search_notes(app: &App, me: &Me, text: &str, limit: i64) -> Result<Vec<Summary>> {
    let mut hits: Vec<Summary> = vec![];
    if me.person.can("notes") {
        let lib = me.own(app)?;
        let c = lib.db.lock().unwrap();
        hits.extend(lib.search(&c, text, limit)?);
    }
    let mut owners: Vec<String> = app.dir.shared_with(me.sub()).into_iter().map(|(_, _, o)| o).collect();
    owners.sort();
    owners.dedup();
    for o in owners {
        let lib = app.library(&o)?;
        let found = {
            let c = lib.db.lock().unwrap();
            lib.search(&c, text, limit)?
        };
        hits.extend(found.into_iter().filter(|s| access(app, me, &s.id).is_ok()));
    }
    hits.truncate(limit as usize);
    Ok(hits)
}

// ---------- attachments ----------

#[derive(Deserialize)]
struct UploadQ {
    note: String,
}

/// Stores a file for a note of `lib`; answers its record.
fn store_attachment(app: &App, lib: &Library, note: &str, name: &str, mime: &str, bytes: &[u8]) -> Result<Value> {
    let id = new_id("a");
    let name: String = name.chars().filter(|c| !c.is_control() && *c != '/' && *c != '\\').take(200).collect();
    let name = if name.trim().is_empty() { "file".to_string() } else { name };
    let mime = if mime.is_empty() || !mime.contains('/') || mime.len() > 120 { "application/octet-stream" } else { mime };
    std::fs::write(lib.attachment_path(&id), bytes)?;
    lib.db.lock().unwrap().execute(
        "INSERT INTO attachment(id, note, name, mime, size, created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![id, note, name, mime, bytes.len() as i64, now_ms()],
    )?;
    app.dir.set_owner(&id, &lib.sub)?;
    Ok(json!({"id": id, "name": name, "mime": mime, "size": bytes.len()}))
}

async fn upload_attachment(State(app): St, me: Me, Query(q): Query<UploadQ>, headers: HeaderMap, body: Bytes) -> R<Json<Value>> {
    blocking(move || {
        let lib = writable_note(&app, &me, &q.note)?;
        let name = headers.get("x-filename").and_then(|v| v.to_str().ok()).map(names::pct_decode).unwrap_or_default();
        let mime = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        Ok(Json(json!({ "attachment": store_attachment(&app, &lib, &q.note, &name, &mime, &body)? })))
    })
    .await
}

/// Kinds shown in the browser; everything else downloads.
const INLINE: [&str; 6] = ["image/png", "image/jpeg", "image/gif", "image/webp", "image/heic", "application/pdf"];

async fn attachment(State(app): St, me: Me, Path(id): Path<String>) -> R<Response> {
    blocking(move || {
        if !valid_id('a', &id) {
            return not_found();
        }
        let Some(owner) = app.dir.owner(&id) else { return not_found() };
        let lib = app.library(&owner)?;
        let Some((note, name, mime, _)) = ({
            let c = lib.db.lock().unwrap();
            lib.attachment(&c, &id)?
        }) else {
            return not_found();
        };
        readable_note(&app, &me, &note)?;
        let bytes = std::fs::read(lib.attachment_path(&id))?;
        let mut r = Body::from(bytes).into_response();
        let h = r.headers_mut();
        let inline = INLINE.contains(&mime.as_str());
        h.insert(header::CONTENT_TYPE, HeaderValue::from_str(if inline { &mime } else { "application/octet-stream" }).unwrap_or(HeaderValue::from_static("application/octet-stream")));
        if let Ok(v) = HeaderValue::from_str(&format!("{}; filename*=UTF-8''{}", if inline { "inline" } else { "attachment" }, names::pct_encode(&name))) {
            h.insert(header::CONTENT_DISPOSITION, v);
        }
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
        h.insert("content-security-policy", HeaderValue::from_static("default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; sandbox"));
        Ok(r)
    })
    .await
}

// ---------- import ----------

#[derive(Deserialize)]
struct ImportQ {
    format: String,
    folder: Option<String>,
    name: Option<String>,
}

async fn import_notes(State(app): St, me: Me, Query(q): Query<ImportQ>, body: Bytes) -> R<Json<Value>> {
    blocking(move || {
        let (lib, role) = match q.folder.as_deref() {
            Some(f) => access(&app, &me, f)?,
            None => (me.own(&app)?, Role::Owner),
        };
        if !role.can_write() {
            return read_only();
        }
        let limit = app.cfg.max_upload * 4;
        let bad = |e: anyhow::Error| -> anyhow::Error { Refusal(400, t("notes.err.import", "This file couldn't be read: {reason}", &[("reason", e.to_string().as_str().into())])).into() };
        let notes = match q.format.as_str() {
            "keep" => import::keep(&body, limit).map_err(bad)?,
            "enex" => import::enex(&body).map_err(bad)?,
            "markdown" => import::markdown(&body, q.name.as_deref().unwrap_or(""), limit).map_err(bad)?,
            _ => return refuse(400, t("notes.err.import_format", "Import from Google Keep, Evernote or Markdown.", &[])),
        };
        // Markdown folders become folders, under the one imported into
        let mut made: HashMap<Vec<String>, String> = HashMap::new();
        let mut ids = vec![];
        for n in notes {
            let mut parent = q.folder.clone();
            for i in 0..n.path.len() {
                let key = n.path[..=i].to_vec();
                if let Some(f) = made.get(&key) {
                    parent = Some(f.clone());
                    continue;
                }
                let id = new_id("f");
                let at = now_ms();
                lib.db.lock().unwrap().execute("INSERT INTO folder(id, parent, name, created_at, updated_at) VALUES(?1,?2,?3,?4,?4)", params![id, parent, folder_name(&n.path[i]).unwrap_or_else(|_| "Folder".into()), at])?;
                app.dir.set_owner(&id, &lib.sub)?;
                made.insert(key, id.clone());
                parent = Some(id);
            }
            let id = create_note(&app, &lib, parent.as_deref(), &[], me.sub())?;
            let mut blocks = n.blocks;
            for (i, (name, mime, bytes)) in n.files.iter().enumerate() {
                let a = store_attachment(&app, &lib, &id, name, mime, bytes)?;
                let real = a["id"].as_str().unwrap_or_default().to_string();
                for b in blocks.iter_mut().filter(|b| b.attachment.as_deref() == Some(&format!("#{i}"))) {
                    b.attachment = Some(real.clone());
                }
            }
            let d = doc::from_blocks(&blocks);
            let dg = doc::digest(&doc::blocks(&d));
            let c = lib.db.lock().unwrap();
            lib.save(&c, &id, &doc::state(&d), &dg, (me.sub(), &me.person.name), i64::MAX)?;
            let at = now_ms();
            c.execute(
                "UPDATE note SET pinned=?2, created_at=?3, updated_at=?4 WHERE id=?1",
                params![id, n.pinned, n.created.unwrap_or(at), n.updated.or(n.created).unwrap_or(at)],
            )?;
            ids.push(id);
        }
        Ok(Json(json!({ "imported": ids.len(), "folders": made.len(), "notes": ids })))
    })
    .await
}

// ---------- locked notes ----------

/// Opens locked notes on this session for a while: after a fresh web sign-in (`auth_time` within
/// five minutes), or with a step-up token from the phone (`X-OwnWing-Step-Up`: Face ID or the
/// passcode, within a minute, for this person). Not encryption: a gate (packages/contracts/notes § Locked notes).
async fn unlock(State(app): St, me: Me, headers: HeaderMap) -> R<Json<Value>> {
    let now = session::now();
    let fresh = match headers.get("x-ownwing-step-up").and_then(|v| v.to_str().ok()) {
        Some(tok) => match app.ownwing_id.check(tok.trim(), None, now) {
            Ok(c) => matches!(c.acr.as_deref(), Some("bio") | Some("passcode")) && now - c.auth_time <= 60 && c.sub == me.person.sub,
            Err(e) => {
                tracing::warn!("step-up refused: {e}");
                false
            }
        },
        None => now - app.sessions.auth_time(&me.token) <= 300,
    };
    if !fresh {
        return Err(ApiError(StatusCode::FORBIDDEN, t("notes.err.confirm_first", "Confirm it's you with OwnWing first.", &[]), true));
    }
    let until = now + app.cfg.unlock_secs;
    app.sessions.unlock(&me.token, until);
    Ok(Json(json!({ "ok": true, "until": until * 1000 })))
}

// ---------- live editing ----------

async fn live_note(State(app): St, me: Me, headers: HeaderMap, Path(id): Path<String>, ws: WebSocketUpgrade) -> R<Response> {
    if !origin_ok(&app, &headers) {
        return Err(ApiError(StatusCode::FORBIDDEN, "Cross-site request refused.".into(), false));
    }
    let a = app.clone();
    let m = me.clone();
    let i = id.clone();
    let (lib, role, room) = blocking(move || {
        let (lib, role, _) = readable_note(&a, &m, &i)?;
        let room = a.rooms.get(&lib, &i)?;
        Ok((lib, role, room))
    })
    .await?;
    let peer = Peer { id: crate::session::random_token(9), sub: me.person.sub.clone(), name: me.person.name.clone(), color: String::new() };
    let conn = peer.id.clone();
    let r2 = room.clone();
    let by = me.by();
    let save: Arc<dyn Fn(Vec<u8>) -> Result<Vec<u8>> + Send + Sync> = Arc::new(move |bytes: Vec<u8>| r2.change(&lib, (&by.0, &by.1), &conn, |d| doc::apply_update(d, &bytes)));
    Ok(ws.max_message_size(16 << 20).on_upgrade(move |socket| live::serve(socket, room, peer, role, save)))
}

// ---------- sign-in (packages/contracts/auth § Web sign-in) ----------

fn found(location: &str, cookies: &[String]) -> Response {
    let mut r = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(location) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    for c in cookies {
        if let Ok(v) = HeaderValue::from_str(c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    r
}

pub fn safe_next(n: Option<&str>) -> &str {
    match n {
        Some(n) if n.starts_with('/') && !n.starts_with("//") && !n.starts_with("/\\") && !n.chars().any(char::is_control) => n,
        _ => "/",
    }
}

#[derive(Deserialize)]
struct LoginQ {
    next: Option<String>,
    prompt: Option<String>,
    max_age: Option<String>,
}

async fn login(State(app): St, headers: HeaderMap, Query(q): Query<LoginQ>) -> Response {
    if let Err(e) = app.ownwing_id.ready() {
        let again = retry(safe_next(q.next.as_deref()));
        let tr = app.translator(&headers);
        return turn_away(page::wants_html(&headers), StatusCode::INTERNAL_SERVER_ERROR, e, not_set_up(&tr, &again), &tr);
    }
    let p = ownwing_id::Pending::new(safe_next(q.next.as_deref()));
    let fresh = ownwing_id::Fresh::of(q.prompt.as_deref(), q.max_age.as_deref());
    found(&app.ownwing_id.authorize_url(&p, &fresh), &[session::state_cookie(&p.cookie_value(), app.cfg.secure_cookies)])
}

async fn account(State(app): St) -> Response {
    found(&app.ownwing_id.account_url(), &[])
}

async fn apps(State(app): St) -> Response {
    found(&app.ownwing_id.apps_url(), &[])
}

async fn ownwing_logout(State(app): St) -> Response {
    found(&app.ownwing_id.logout_url(), &[])
}

#[derive(Deserialize)]
struct CallbackQ {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

fn turn_away(html: bool, status: StatusCode, msg: &str, p: Problem, tr: &Translator) -> Response {
    if html { page::problem(status, &p, tr) } else { ApiError(status, msg.into(), false).into_response() }
}

fn retry(next: &str) -> String {
    format!("/auth/login?next={}", names::pct_encode(next))
}

fn not_set_up<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("notes.page.not_set_up.title", "Sign-in isn't set up", &[]),
        text: tr.t("notes.page.not_set_up.text", "This server isn't connected to OwnWing yet. Whoever runs it can finish the setup.", &[]),
        action: tr.t("notes.page.try_again", "Try again", &[]),
        href: again,
    }
}

fn server_failed<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("notes.page.server_failed.title", "Notes couldn't sign you in", &[]),
        text: tr.t("notes.page.server_failed.text", "Something went wrong on this server. Try again in a moment.", &[]),
        action: tr.t("notes.page.try_again", "Try again", &[]),
        href: again,
    }
}

fn person_of(c: &ownwing_id::Claims) -> Result<Person, ApiError> {
    let username = c.usr.clone().filter(|u| names::valid_username(u)).ok_or_else(|| ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("notes.err.no_username", "OwnWing didn't say who you are (no username).", &[]), false))?;
    Ok(Person { sub: c.sub.clone(), name: c.name.clone().unwrap_or_else(|| username.clone()), username, scopes: ownwing_id::scopes_of(c) })
}

const INTERACTION: [&str; 4] = ["login_required", "consent_required", "interaction_required", "account_selection_required"];

async fn callback(State(app): St, method: Method, headers: HeaderMap, Query(q): Query<CallbackQ>) -> Response {
    if method == Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let secure = app.cfg.secure_cookies;
    let clear = |mut r: Response| {
        if let Ok(v) = HeaderValue::from_str(&session::clear_state(secure)) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
        r
    };
    let html = page::wants_html(&headers);
    let tr = app.translator(&headers);
    let fail = |status: StatusCode, msg: &str, p: Problem| clear(turn_away(html, status, msg, p, &tr));
    let pending = session::cookie(&headers, session::STATE_COOKIE).and_then(|c| ownwing_id::Pending::from_cookie(&c));
    let again = retry(pending.as_ref().map_or("/", |p| safe_next(Some(&p.next))));
    let try_again = || tr.t("notes.page.try_again", "Try again", &[]);
    let sign_in_again = || tr.t("notes.page.sign_in_again", "Sign in again", &[]);
    let expired = || Problem {
        symbol: Symbol::Expired,
        title: tr.t("notes.page.expired.title", "This sign-in expired", &[]),
        text: tr.t("notes.page.expired.text", "It took too long, or it was started in another tab or browser. Start again from here.", &[]),
        action: sign_in_again(),
        href: &again,
    };
    let refused = Problem {
        symbol: Symbol::Failed,
        title: tr.t("notes.page.refused.title", "Sign-in wasn't accepted", &[]),
        text: tr.t("notes.page.refused.text", "OwnWing's answer couldn't be verified, or it was already used. Try again.", &[]),
        action: try_again(),
        href: &again,
    };
    let Some(p) = pending else {
        return fail(StatusCode::BAD_REQUEST, "This sign-in expired; try again.", expired());
    };
    if q.state.as_deref() != Some(p.state.as_str()) {
        return fail(StatusCode::BAD_REQUEST, "This sign-in doesn't match; try again.", expired());
    }
    if q.iss.as_deref() != Some(app.ownwing_id.issuer.as_str()) {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("notes.page.untrusted.title", "This sign-in can't be trusted", &[]),
            text: tr.t("notes.page.untrusted.text", "Its answer didn't come from your OwnWing server, so Notes ignored it. Start again from here.", &[]),
            action: sign_in_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "This sign-in's answer didn't come from OwnWing.", p);
    }
    let next = safe_next(Some(&p.next)).to_string();
    if let Some(e) = q.error.as_deref() {
        if INTERACTION.contains(&e) {
            return clear(found(&format!("/auth/login?next={}", names::pct_encode(&next)), &[]));
        }
        let code: String = e.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect();
        tracing::warn!("OwnWing answered {code}");
        if code == "access_denied" {
            let p = Problem {
                symbol: Symbol::Locked,
                title: tr.t("notes.page.denied.title", "No access to Notes", &[]),
                text: tr.t("notes.page.denied.text", "Your OwnWing account doesn't include Notes, or the sign-in was cancelled. Ask whoever runs OwnWing if you should have it.", &[]),
                action: tr.t("notes.page.denied.action", "Back to OwnWing", &[]),
                href: "/auth/apps",
            };
            return fail(StatusCode::FORBIDDEN, "OwnWing didn't let you into Notes.", p);
        }
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("notes.page.answered.title", "OwnWing didn't sign you in", &[]),
            text: tr.t("notes.page.answered.text", "It answered \u{201c}{code}\u{201d}. Try again; if it keeps happening, ask whoever runs OwnWing.", &[("code", code.as_str().into())]),
            action: try_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, &format!("OwnWing didn't sign you in ({code})."), p);
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("notes.page.no_code.title", "Sign-in didn't finish", &[]),
            text: tr.t("notes.page.no_code.text", "OwnWing's answer was missing its code. Try again.", &[]),
            action: try_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "No code.", p);
    };
    if let Err(e) = app.ownwing_id.ready() {
        return fail(StatusCode::INTERNAL_SERVER_ERROR, e, not_set_up(&tr, &again));
    }
    let a = app.clone();
    let verifier = p.verifier.clone();
    let id_token = match tokio::task::spawn_blocking(move || a.ownwing_id.redeem(&code, &verifier)).await {
        Ok(Ok(t)) => t,
        Ok(Err(ownwing_id::Redeem::Refused(e))) => {
            tracing::warn!("OwnWing refused the code: {e}");
            return fail(StatusCode::UNAUTHORIZED, "OwnWing's answer was refused.", refused);
        }
        Ok(Err(ownwing_id::Redeem::Unreachable(e))) => {
            tracing::warn!("OwnWing's token endpoint: {e}");
            let p = Problem {
                symbol: Symbol::Offline,
                title: tr.t("notes.page.offline.title", "OwnWing isn't answering", &[]),
                text: tr.t("notes.page.offline.text", "Notes couldn't reach it to finish signing you in. Try again in a moment.", &[]),
                action: try_again(),
                href: &again,
            };
            return fail(StatusCode::BAD_GATEWAY, "OwnWing isn't answering; try again in a moment.", p);
        }
        Err(e) => {
            tracing::warn!("sign-in: {e}");
            return fail(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.", server_failed(&tr, &again));
        }
    };
    let claims = match app.ownwing_id.check(&id_token, Some(&p.nonce), session::now()) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("sign-in refused: {e}");
            return fail(StatusCode::UNAUTHORIZED, "OwnWing's answer was refused.", refused);
        }
    };
    let person = match person_of(&claims) {
        Ok(p) => p,
        Err(e) => return fail(e.0, &e.1, server_failed(&tr, &again)),
    };
    let old = session::token_of(&headers);
    match app.sessions.create(&person, old.as_deref(), Some(ownwing_id::theme_of(claims.theme.as_deref())), ownwing_id::locale_of(claims.locale.as_deref()), claims.auth_time) {
        Ok(t) => {
            tracing::info!("{} signed in", person.username);
            found(&next, &[session::session_cookie(&t, secure), session::clear_state(secure)])
        }
        Err(e) => {
            let e = ApiError::from(e);
            fail(e.0, &e.1, server_failed(&tr, &again))
        }
    }
}

/// The phone: a device OwnWing token for a session token (`Authorization: Bearer`).
async fn exchange(State(app): St, headers: HeaderMap, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into(), false))?;
    let c = app.ownwing_id.check(tok, None, session::now()).map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e, false))?;
    let p = person_of(&c)?;
    let old = session::token_of(&headers);
    // a module token is no fresh check: the phone unlocks with a step-up token (`/api/unlock`)
    let t = app.sessions.create(&p, old.as_deref(), Some(ownwing_id::theme_of(c.theme.as_deref())), ownwing_id::locale_of(c.locale.as_deref()), 0)?;
    Ok(Json(json!({ "token": t, "person": p })))
}

async fn ownwing_event(State(app): St, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into(), false))?;
    match app.ownwing_id.check_event(tok, session::now()).map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e, false))? {
        ownwing_id::OwnWingEvent::Revoke(sub) => {
            let n = app.sessions.revoke(&sub);
            tracing::info!("OwnWing revoked {sub}: {n} session(s) ended");
        }
        ownwing_id::OwnWingEvent::Prefs { sub, theme, locale } => {
            app.sessions.set_theme(&sub, theme);
            if let Some(l) = locale {
                app.sessions.set_locale(&sub, ownwing_id::locale_of(Some(&l)));
            }
        }
        ownwing_id::OwnWingEvent::Other(evt) => tracing::info!("OwnWing event {evt:?} ignored"),
    }
    Ok(Json(json!({ "ok": true })))
}

async fn logout(State(app): St, headers: HeaderMap) -> Response {
    if let Some(t) = session::token_of(&headers) {
        app.sessions.delete(&t);
    }
    ([(header::SET_COOKIE, session::clear_cookie(app.cfg.secure_cookies))], Json(json!({ "ok": true }))).into_response()
}

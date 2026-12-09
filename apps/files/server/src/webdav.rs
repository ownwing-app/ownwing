//! WebDAV at `/OwnWing/` (P5, `tools/agent/design/drive.md` § 2): Finder, Windows Explorer, rclone and Linux
//! file managers see a person's drive as a share. The protocol is `packages/crates/dav` (`dav::WebDav`); this
//! is Files' side of it:
//!
//! - **Who:** HTTP Basic with an OwnWing app password for `files` (`dav::AppPasswords`, a good
//!   answer cached a minute; the client's address goes along). A read-only password lists and
//!   downloads; it changes nothing. The person's own `Space`, never a path built from the request.
//! - **What:** the drive as the web shows it. Hidden top-level names (`.files/`, `#recycle`, …) and
//!   Finder's and Windows' leftovers never appear; the Vault is neither listed nor reachable (it
//!   answers 404, locked or not: only the web and the phone open it); read-only managed folders
//!   refuse changes (403); app folders keep their names and places.
//! - **Writes** go through the same `ops` and `versions` the web uses: a `PUT` over a file keeps
//!   what it had as an earlier version (like the web's Replace), a `DELETE` goes to the trash, a
//!   `MOVE` is a rename or a move. Activity notes name the way in: "Alice, through WebDAV (Laptop)".
//! - **Streaming:** `PUT` writes the body to a staging file in `.files/uploads/` as it arrives and
//!   puts it in place when it's whole (nothing half-written is ever visible), `GET` is the web's
//!   file response (ranges).
use std::sync::Arc;

use anyhow::Result;
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use dav::webdav::{Entry, Fs, FsError, FsResult, WebDav};
use futures_util::StreamExt;
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::AtFlags;
use tokio::io::AsyncWriteExt;

use crate::activity;
use crate::api::App;
use crate::names;
use crate::ops;
use crate::scan;
use crate::serve;
use crate::session::Person;
use crate::space::{NODE_COLS, Node, ROOT, Refusal, Space, node_of, refuse};
use crate::{upload, vault, versions};

/// What `/OwnWing/` runs on: the protocol, and who is let in.
pub struct Mount {
    pub wd: WebDav,
    pub auth: Box<dyn dav::Authenticator>,
}

impl Mount {
    pub fn new(auth: Box<dyn dav::Authenticator>) -> Self {
        Mount { wd: WebDav::new("/OwnWing"), auth }
    }
}

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/OwnWing", any(handle)).route("/OwnWing/", any(handle)).route("/OwnWing/{*rest}", any(handle))
}

/// Windows' WebClient asks `OPTIONS /` before anything (and never signs in for it): the same answer
/// as under `/OwnWing/`. Every other request for `/` goes on to the web app.
pub async fn root_options(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    if req.method() == Method::OPTIONS && req.uri().path() == "/" {
        return app.dav.wd.options().map(Body::from);
    }
    next.run(req).await
}

fn plain(s: StatusCode, msg: &str) -> Response {
    (s, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], format!("{msg}\n")).into_response()
}

/// The client's address, as `stack::proxy::layer` (in front of every route) found it: the proxy's
/// `X-Real-IP`, else the connection's.
fn address(ext: &axum::http::Extensions) -> Option<String> {
    ext.get::<stack::Client>().and_then(|c| c.ip).map(|i| i.to_string())
}

async fn handle(State(app): State<Arc<App>>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    if parts.method == Method::OPTIONS {
        return app.dav.wd.options().map(Body::from);
    }
    let addr = address(&parts.extensions);
    // who: OwnWing answers over the network, off the async threads
    let a = app.clone();
    let h = parts.headers.clone();
    let who = tokio::task::spawn_blocking(move || dav::authenticate_from(a.dav.auth.as_ref(), &h, "OwnWing Files", addr.as_deref())).await;
    let p = match who {
        Ok(Ok(p)) => p,
        Ok(Err(r)) => return r.map(Body::from),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let person = Person { sub: p.sub.clone(), username: p.username.clone(), name: p.username.clone(), scopes: vec!["files".into()] };
    let a = app.clone();
    let space = match tokio::task::spawn_blocking(move || a.space(&person)).await {
        Ok(Ok(s)) => s,
        _ => return plain(StatusCode::SERVICE_UNAVAILABLE, "Your drive isn't ready: try again in a moment."),
    };
    let actor = match p.name.as_deref() {
        Some(n) => format!("{}, through WebDAV ({n})", p.username),
        None => format!("{}, through WebDAV", p.username),
    };
    let drive = Drive { app: app.clone(), space, sub: p.sub.clone(), actor };
    let uri_path = parts.uri.path().to_string();
    match parts.method.as_str() {
        "GET" | "HEAD" => get(drive, &uri_path, parts.headers).await,
        "PUT" => put(drive, &p, &uri_path, parts.headers, body).await,
        m => {
            let Ok(bytes) = axum::body::to_bytes(body, 1 << 20).await else { return plain(StatusCode::PAYLOAD_TOO_LARGE, "That request is too big.") };
            let m = m.to_string();
            let p2 = p.clone();
            let out = tokio::task::spawn_blocking(vault::carry(move || drive.app.clone().dav.wd.handle(&drive, &p2, &m, &uri_path, &parts.headers, &bytes))).await;
            match out {
                Ok(r) => r.map(Body::from),
                Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        }
    }
}

// ---------- the drive as a file system ----------

pub struct Drive {
    app: Arc<App>,
    space: Arc<Space>,
    sub: String,
    /// how activity names the actor: "Alice, through WebDAV (Laptop)"
    actor: String,
}

/// A refusal of Files' own, as the protocol says it.
fn fail(e: anyhow::Error) -> FsError {
    if let Some(Refusal(status, msg)) = e.downcast_ref::<Refusal>() {
        return match *status {
            // the Vault is not there for WebDAV, open or not
            404 | 423 => FsError::NotFound,
            403 => FsError::Forbidden(msg.clone()),
            409 => FsError::Conflict(msg.clone()),
            507 => FsError::Full,
            400 | 413 | 415 | 422 => FsError::Invalid(msg.clone()),
            _ => FsError::Internal(msg.clone()),
        };
    }
    tracing::error!("webdav: {e:#}");
    FsError::Internal(e.to_string())
}

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

fn entry(n: &Node) -> Entry {
    Entry {
        name: n.name.clone(),
        dir: n.folder,
        size: if n.folder { 0 } else { n.size.max(0) as u64 },
        modified: n.mtime,
        created: n.added.min(n.mtime).max(0),
        etag: format!("\"{}\"", n.ver),
        content_type: if n.folder { "httpd/unix-directory".into() } else if n.mime.is_empty() { "application/octet-stream".into() } else { n.mime.clone() },
    }
}

/// A name in a folder is never shown (and so never reached) when the server keeps it.
fn shown(parent: i64, name: &str) -> bool {
    if parent == ROOT { !names::hidden_at_top(name) } else { !names::hidden(name) }
}

impl Drive {
    /// The child of `parent` called `name`, in the index: the disk has been looked at first.
    fn child(&self, c: &Connection, parent: i64, name: &str) -> Result<Option<Node>> {
        let Ok(name) = names::clean(name) else { return Ok(None) };
        if !shown(parent, &name) {
            return Ok(None);
        }
        if scan::refresh(&self.space, c, parent)? {
            self.space.changed(&[parent]);
        }
        let n = c
            .query_row(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND fold=?2 AND trashed_at IS NULL AND missing_since IS NULL"), params![parent, names::fold(&name)], node_of)
            .optional()?;
        // the Vault, and everything in it, is not here
        Ok(n.filter(|n| vault::id(c) != Some(n.id)))
    }

    fn resolve(&self, c: &Connection, path: &str) -> Result<Option<Node>> {
        let mut cur = self.space.node(c, ROOT)?;
        for seg in path.split('/').filter(|s| !s.is_empty()) {
            if !cur.folder {
                return Ok(None);
            }
            match self.child(c, cur.id, seg)? {
                Some(n) => cur = n,
                None => return Ok(None),
            }
        }
        Ok(Some(cur))
    }

    fn folder(&self, c: &Connection, path: &str) -> Result<Node> {
        match self.resolve(c, path)? {
            Some(n) if n.folder => Ok(n),
            Some(_) => Err(refuse(409, "That isn't a folder.")),
            None => Err(refuse(409, "The folder above doesn't exist.")),
        }
    }

    fn note(&self, c: &Connection, node: i64, what: &str, detail: Option<&str>) {
        activity::note(&self.space, c, node, &self.sub, &self.actor, what, detail);
    }

    fn trash_node(&self, c: &Connection, n: &Node) -> Result<()> {
        let folders = ops::trash(&self.space, c, &[n.id])?;
        self.note(c, n.id, "trash", None);
        self.space.changed(&folders);
        self.space.changed(&[0]);
        Ok(())
    }
}

impl Fs for Drive {
    fn stat(&self, path: &str) -> FsResult<Option<Entry>> {
        let c = self.space.db.lock().unwrap();
        Ok(self.resolve(&c, path).map_err(fail)?.map(|n| entry(&n)))
    }

    fn list(&self, path: &str) -> FsResult<Vec<Entry>> {
        let c = self.space.db.lock().unwrap();
        let f = self.resolve(&c, path).map_err(fail)?.filter(|n| n.folder).ok_or(FsError::NotFound)?;
        scan::refresh(&self.space, &c, f.id).map_err(fail)?;
        let vault = vault::id(&c);
        let mut q = c.prepare(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL ORDER BY fold")).map_err(|e| fail(e.into()))?;
        let rows: Vec<Node> = q.query_map([f.id], node_of).map_err(|e| fail(e.into()))?.filter_map(Result::ok).collect();
        Ok(rows.iter().filter(|n| Some(n.id) != vault && shown(f.id, &n.name)).map(entry).collect())
    }

    fn mkcol(&self, path: &str) -> FsResult<()> {
        let (up, name) = split(path);
        let c = self.space.db.lock().unwrap();
        let parent = self.folder(&c, up).map_err(fail)?;
        if names::hidden(name) || (parent.id == ROOT && names::hidden_at_top(name)) {
            return Err(FsError::Forbidden("That name is kept for the server.".into()));
        }
        let n = ops::mkdir(&self.space, &c, parent.id, name, false, &self.sub).map_err(fail)?;
        self.note(&c, n.id, "folder", None);
        self.space.changed(&[parent.id]);
        Ok(())
    }

    fn delete(&self, path: &str) -> FsResult<()> {
        let c = self.space.db.lock().unwrap();
        let n = self.resolve(&c, path).map_err(fail)?.ok_or(FsError::NotFound)?;
        self.trash_node(&c, &n).map_err(fail)
    }

    fn copy(&self, from: &str, to: &str, replace: bool) -> FsResult<()> {
        let (up, name) = split(to);
        let c = self.space.db.lock().unwrap();
        let src = self.resolve(&c, from).map_err(fail)?.ok_or(FsError::NotFound)?;
        let parent = self.folder(&c, up).map_err(fail)?;
        let name = names::clean(name).map_err(FsError::Invalid)?;
        if replace && let Some(old) = self.child(&c, parent.id, &name).map_err(fail)? {
            self.trash_node(&c, &old).map_err(fail)?;
        }
        let made = ops::copy_to(&self.space, &c, &[src.id], parent.id, &self.sub).map_err(fail)?;
        let mut n = made.into_iter().next().ok_or(FsError::NotFound)?;
        if n.name != name {
            n = ops::rename(&self.space, &c, n.id, &name).map_err(fail)?;
        }
        self.note(&c, n.id, "upload", None);
        self.space.changed(&[parent.id]);
        Ok(())
    }

    fn rename(&self, from: &str, to: &str, replace: bool) -> FsResult<()> {
        let (up, name) = split(to);
        let c = self.space.db.lock().unwrap();
        let src = self.resolve(&c, from).map_err(fail)?.ok_or(FsError::NotFound)?;
        let parent = self.folder(&c, up).map_err(fail)?;
        let name = names::clean(name).map_err(FsError::Invalid)?;
        if replace && let Some(old) = self.child(&c, parent.id, &name).map_err(fail)?
            && old.id != src.id
        {
            self.trash_node(&c, &old).map_err(fail)?;
        }
        let before = src.name.clone();
        let from_parent = src.parent.unwrap_or(ROOT);
        let mut changed = vec![from_parent, parent.id];
        let mut n = src;
        if from_parent != parent.id {
            let (moved, folders) = ops::move_to(&self.space, &c, &[n.id], parent.id).map_err(fail)?;
            n = moved.into_iter().next().ok_or(FsError::NotFound)?;
            changed.extend(folders);
            self.note(&c, n.id, "move", None);
        }
        if n.name != name {
            n = ops::rename(&self.space, &c, n.id, &name).map_err(fail)?;
            self.note(&c, n.id, "rename", Some(&before));
        }
        self.space.changed(&changed);
        Ok(())
    }

    fn set_modified(&self, path: &str, ms: i64) -> FsResult<()> {
        let c = self.space.db.lock().unwrap();
        let n = self.resolve(&c, path).map_err(fail)?.ok_or(FsError::NotFound)?;
        if n.folder {
            return Ok(());
        }
        self.space.writable(&c, n.id).map_err(fail)?;
        let f = self.space.open_file(&c, n.id).map_err(fail)?;
        let ts = rustix::fs::Timespec { tv_sec: (ms.div_euclid(1000)) as _, tv_nsec: (ms.rem_euclid(1000) * 1_000_000) as _ };
        rustix::fs::futimens(&f, &rustix::fs::Timestamps { last_access: ts, last_modification: ts }).map_err(|e| FsError::Internal(e.to_string()))?;
        let st = rustix::fs::fstat(&f).map_err(|e| FsError::Internal(e.to_string()))?;
        c.execute("UPDATE node SET mtime=?2 WHERE id=?1", params![n.id, crate::space::mtime_ms(&st)]).map_err(|e| fail(e.into()))?;
        let parent = n.parent.unwrap_or(ROOT);
        self.space.changed(&[parent]);
        Ok(())
    }

    fn quota(&self) -> Option<(u64, u64)> {
        let c = self.space.db.lock().unwrap();
        let (used, trash) = self.space.usage(&c).ok()?;
        let (free, _) = self.space.disk();
        let used = used.max(0) as u64;
        Some((used, match self.app.cfg.quota {
            Some(q) => q.saturating_sub(used + trash.max(0) as u64).min(free),
            None => free,
        }))
    }
}

// ---------- GET ----------

async fn get(drive: Drive, uri_path: &str, headers: HeaderMap) -> Response {
    let path = match drive.app.dav.wd.path(uri_path) {
        Ok(p) => p,
        Err(r) => return r.map(Body::from),
    };
    let out = tokio::task::spawn_blocking(vault::carry(move || -> Result<Response, Response> {
        let c = drive.space.db.lock().unwrap();
        let n = drive.resolve(&c, &path).map_err(|e| fail_response(fail(e)))?.ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        if n.folder {
            return Err(plain(StatusCode::METHOD_NOT_ALLOWED, "That's a folder: list it with PROPFIND."));
        }
        let f = drive.space.open_file(&c, n.id).map_err(|e| fail_response(fail(e)))?;
        drop(c);
        // the web's own file response: ranges, the ETag, the safety headers; a save, never an inline view
        let mut r = serve::file(&n, f, &headers, true).map_err(|e| fail_response(fail(e)))?;
        r.headers_mut().remove(header::CONTENT_DISPOSITION);
        Ok(r)
    }))
    .await;
    match out {
        Ok(Ok(r)) | Ok(Err(r)) => r,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn fail_response(e: FsError) -> Response {
    match e {
        FsError::NotFound => plain(StatusCode::NOT_FOUND, "Not found."),
        FsError::Forbidden(m) => plain(StatusCode::FORBIDDEN, &m),
        FsError::Conflict(m) => plain(StatusCode::CONFLICT, &m),
        FsError::Full => plain(StatusCode::INSUFFICIENT_STORAGE, "There is no room for that."),
        FsError::Invalid(m) => plain(StatusCode::BAD_REQUEST, &m),
        FsError::Internal(_) => plain(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server."),
    }
}

// ---------- PUT ----------

/// What a `PUT` is about, worked out before the body is read.
enum Plan {
    /// Finder's `._name` and `.DS_Store`, Windows' `Thumbs.db`: accepted and dropped (the drive
    /// never shows them), so a copy doesn't fail over its leftovers
    Drop,
    Write { parent: i64, name: String, room: Room },
}

/// How many bytes a `PUT` may bring: checked against `Content-Length` before the body is read, and
/// again as it streams in (a body without a length, chunked, is held to the same limits).
#[derive(Clone, Copy, Debug)]
struct Room {
    /// what the person's quota leaves (none: no quota)
    quota: Option<u64>,
    /// the disk's free space, less the 1 GB kept free
    disk: u64,
}

impl Room {
    /// The refusal for a body of `n` bytes, if it is too big.
    fn refuse(&self, n: u64) -> Option<Response> {
        if n > upload::MAX_FILE as u64 {
            return Some(plain(StatusCode::PAYLOAD_TOO_LARGE, "Files up to 50 GB can be uploaded."));
        }
        if self.quota.is_some_and(|q| n > q) {
            return Some(plain(StatusCode::INSUFFICIENT_STORAGE, "Your drive is full. Empty the trash or delete something first."));
        }
        if n > self.disk {
            return Some(plain(StatusCode::INSUFFICIENT_STORAGE, "The server is out of space for this file."));
        }
        None
    }
}

fn plan(drive: &Drive, path: &str, headers: &HeaderMap, length: Option<u64>) -> Result<Plan, Response> {
    let (up, name) = split(path);
    if path.is_empty() {
        return Err(plain(StatusCode::METHOD_NOT_ALLOWED, "That's the drive itself."));
    }
    let name = names::clean(name).map_err(|m| plain(StatusCode::BAD_REQUEST, &m))?;
    let c = drive.space.db.lock().unwrap();
    let parent = drive.folder(&c, up).map_err(|e| match fail(e) {
        FsError::Conflict(m) => plain(StatusCode::CONFLICT, &m),
        e => fail_response(e),
    })?;
    if names::hidden(&name) {
        return Ok(Plan::Drop);
    }
    if !shown(parent.id, &name) {
        return Err(plain(StatusCode::FORBIDDEN, "That name is kept for the server."));
    }
    drive.space.writable(&c, parent.id).map_err(|e| fail_response(fail(e)))?;
    drive.space.top_name_ok(parent.id, &name).map_err(|e| fail_response(fail(e)))?;
    let existing = drive.child(&c, parent.id, &name).map_err(|e| fail_response(fail(e)))?;
    if existing.as_ref().is_some_and(|n| n.folder) {
        return Err(plain(StatusCode::METHOD_NOT_ALLOWED, "That's a folder."));
    }
    let etag = existing.as_ref().map(|n| format!("\"{}\"", n.ver));
    let inm = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).map(str::trim);
    if inm == Some("*") && existing.is_some() || inm.is_some_and(|v| etag.as_ref().is_some_and(|e| v.split(',').any(|x| x.trim() == e))) {
        return Err(plain(StatusCode::PRECONDITION_FAILED, "It exists already."));
    }
    if let Some(im) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok()).map(str::trim) {
        let ok = im == "*" && existing.is_some() || etag.as_ref().is_some_and(|e| im.split(',').any(|x| x.trim() == e));
        if !ok {
            return Err(plain(StatusCode::PRECONDITION_FAILED, "It changed since you read it."));
        }
    }
    // the room it has, as a web upload counts it (the trash and unfinished uploads take space too;
    // the file it replaces gives its own back)
    let (used, trash) = drive.space.usage(&c).map_err(|e| fail_response(fail(e)))?;
    let pending: i64 = c.query_row("SELECT COALESCE(SUM(size),0) FROM upload WHERE node IS NULL", [], |r| r.get(0)).map_err(|e| fail_response(fail(e.into())))?;
    let old = existing.as_ref().map_or(0, |n| n.size.max(0));
    let taken = (used + trash + pending - old).max(0) as u64;
    let (free, _) = drive.space.disk();
    let room = Room { quota: drive.app.cfg.quota.map(|q| q.saturating_sub(taken)), disk: free.saturating_sub(1 << 30) };
    if let Some(r) = length.and_then(|len| room.refuse(len)) {
        return Err(r);
    }
    Ok(Plan::Write { parent: parent.id, name, room })
}

async fn put(drive: Drive, p: &dav::Principal, uri_path: &str, headers: HeaderMap, body: Body) -> Response {
    let wd = &drive.app.dav.wd;
    let path = match wd.path(uri_path) {
        Ok(p) => p,
        Err(r) => return r.map(Body::from),
    };
    if let Err(r) = wd.check_write(p, &path, &headers) {
        return r.map(Body::from);
    }
    let length = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    let drive = Arc::new(drive);
    let (d, pa, hd) = (drive.clone(), path.clone(), headers.clone());
    let planned = tokio::task::spawn_blocking(vault::carry(move || plan(&d, &pa, &hd, length))).await;
    let (parent, name, room) = match planned {
        Ok(Ok(Plan::Write { parent, name, room })) => (parent, name, room),
        Ok(Ok(Plan::Drop)) => return StatusCode::CREATED.into_response(),
        Ok(Err(r)) => return r,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    // the body, as it comes, into a staging file beside the drive's own (never visible half-written)
    let Ok(_permit) = upload::WRITES.acquire().await else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let d = drive.clone();
    let staged = tokio::task::spawn_blocking(move || versions::stage(&d.space)).await;
    let Ok(Ok((stage_name, file))) = staged else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let discard = |d: Arc<Drive>, n: String| {
        let _ = rustix::fs::unlinkat(d.space.uploads_dir(), n.as_str(), AtFlags::empty());
    };
    let mut out = tokio::fs::File::from_std(file);
    let mut got: u64 = 0;
    let mut stream = body.into_data_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(chunk) = chunk else {
            discard(drive.clone(), stage_name);
            return plain(StatusCode::BAD_REQUEST, "The upload was cut short.");
        };
        got += chunk.len() as u64;
        // a body with no length (or a wrong one) stops at the quota and the disk's room too
        if let Some(r) = room.refuse(got) {
            discard(drive.clone(), stage_name);
            return r;
        }
        if out.write_all(&chunk).await.is_err() {
            discard(drive.clone(), stage_name);
            return plain(StatusCode::INSUFFICIENT_STORAGE, "There is no room for that.");
        }
    }
    let synced = async {
        out.flush().await?;
        out.sync_data().await
    }
    .await;
    if synced.is_err() || length.is_some_and(|l| l != got) {
        discard(drive.clone(), stage_name);
        return plain(StatusCode::BAD_REQUEST, "The upload doesn't match its size: send it again.");
    }
    let mtime = headers.get("x-oc-mtime").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<f64>().ok()).map(|s| (s * 1000.0) as i64).filter(|m| *m > 0);
    let std_file = out.into_std().await;
    let d = drive.clone();
    let st2 = stage_name.clone();
    let done = tokio::task::spawn_blocking(vault::carry(move || finish(&d, &std_file, &st2, parent, &name, mtime))).await;
    match done {
        Ok(Ok((created, etag))) => {
            // read by the AI pass at once, like a web upload (P4)
            crate::ai::kick(&drive.app, &drive.space);
            let mut r = (if created { StatusCode::CREATED } else { StatusCode::NO_CONTENT }).into_response();
            r.headers_mut().insert(header::ETAG, header::HeaderValue::from_str(&etag).unwrap_or(header::HeaderValue::from_static("\"\"")));
            if mtime.is_some() {
                r.headers_mut().insert("x-oc-mtime", header::HeaderValue::from_static("accepted"));
            }
            r
        }
        Ok(Err(e)) => {
            discard(drive.clone(), stage_name);
            fail_response(fail(e))
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Puts the staged file in place: over a file that is there (its content kept as an earlier
/// version, the file keeping its id), or as a new one. Returns whether it is new, and its ETag.
fn finish(d: &Drive, staged: &std::fs::File, stage_name: &str, parent: i64, name: &str, mtime: Option<i64>) -> Result<(bool, String)> {
    if let Some(ms) = mtime {
        let ts = rustix::fs::Timespec { tv_sec: (ms.div_euclid(1000)) as _, tv_nsec: (ms.rem_euclid(1000) * 1_000_000) as _ };
        let _ = rustix::fs::futimens(staged, &rustix::fs::Timestamps { last_access: ts, last_modification: ts });
    }
    let s = &d.space;
    let c = s.db.lock().unwrap();
    s.live_folder(&c, parent)?;
    s.writable(&c, parent)?;
    let via = format!("WebDAV{}", d.actor.split_once("through WebDAV").map_or(String::new(), |(_, r)| r.to_string()));
    let node = match d.child(&c, parent, name)? {
        Some(old) if !old.folder => {
            let before: i64 = c.query_row("SELECT COALESCE(MAX(id),0) FROM version WHERE node=?1", [old.id], |r| r.get(0))?;
            let n = versions::swap_in(s, &c, old.id, stage_name, &d.sub)?;
            c.execute("UPDATE version SET via=?1 WHERE node=?2 AND id>?3", params![via, old.id, before])?;
            (false, n)
        }
        Some(_) => return Err(refuse(405, "That's a folder.")),
        None => {
            let dir = s.open_folder(&c, parent)?;
            rustix::fs::renameat_with(s.uploads_dir(), stage_name, &dir, name, rustix::fs::RenameFlags::NOREPLACE).map_err(|e| match e {
                rustix::io::Errno::EXIST => refuse(409, "Something named that is already there."),
                e => crate::space::io_refusal(e.into(), "That file"),
            })?;
            let id = s.insert_from_disk(&c, &dir, parent, name, Some(&d.sub))?;
            s.touch_folder(&c, parent);
            let _ = crate::textindex::index_node(s, &c, id);
            (true, s.node(&c, id)?)
        }
    };
    activity::note(s, &c, node.1.id, &d.sub, &d.actor, "upload", None);
    s.changed(&[parent]);
    Ok((node.0, format!("\"{}\"", node.1.ver)))
}

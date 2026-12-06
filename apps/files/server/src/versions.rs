//! Earlier versions of a file (P3, tools/agent/design/drive.md § 3): whenever Files replaces a file's
//! content (an upload over it with "Replace", a text saved in place, a version put back), the
//! content it had is kept first, as a reflink in `<username>/.files/versions/<version id>` (a copy
//! where the filesystem can't share blocks). The file keeps its id, so its star, tags, comments and
//! versions follow it.
//!
//! Kept: every version for 30 days and at most 100 per file; one marked "keep forever" stays until
//! its file is deleted for good. A change made outside Files (over SMB) has no earlier version: the
//! disk already lost it.
use std::io::Write;
use std::os::fd::OwnedFd;
use std::sync::Arc;

use anyhow::Result;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::{AtFlags, Mode, OFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::{App, Me, R, blocking, node_id};
use crate::lang::t;
use crate::space::{Base, Node, ROOT, Space, mtime_ms, now_ms, refuse};

/// How long a version is kept unless marked "keep forever".
pub const KEEP_DAYS: i64 = 30;
/// The most versions kept per file (besides those kept forever).
pub const MAX_PER_FILE: i64 = 100;
/// The biggest text saved in place.
pub const MAX_TEXT: usize = 5 << 20;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Version {
    pub id: i64,
    pub size: i64,
    /// the content's last change (ms)
    pub mtime: i64,
    /// when it was replaced and kept here (ms)
    pub created: i64,
    /// who replaced it (an OwnWing person's id)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// the coding agent it came through (MCP), as "Claude Code"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// kept forever
    pub keep: bool,
}

fn version_of(r: &rusqlite::Row) -> rusqlite::Result<Version> {
    Ok(Version { id: r.get(0)?, size: r.get(1)?, mtime: r.get(2)?, created: r.get(3)?, by: r.get(4)?, keep: r.get(5)?, via: r.get(6)? })
}

const COLS: &str = "id, size, mtime, created_at, by, keep, via";

pub fn list(c: &Connection, node: i64) -> Result<Vec<Version>> {
    let mut q = c.prepare(&format!("SELECT {COLS} FROM version WHERE node=?1 ORDER BY created_at DESC, id DESC"))?;
    Ok(q.query_map([node], version_of)?.filter_map(Result::ok).collect())
}

fn one(c: &Connection, node: i64, vid: i64) -> Result<Version> {
    c.query_row(&format!("SELECT {COLS} FROM version WHERE node=?1 AND id=?2"), params![node, vid], version_of)
        .optional()?
        .ok_or_else(|| refuse(404, t("files.err.version_gone", "That version isn't here any more.", &[])))
}

/// Copies `src` to `name` in `dir`: a reflink where the filesystem has them, else the bytes.
/// The copy keeps the source's last change.
pub(crate) fn clone_into(src: &std::fs::File, dir: &OwnedFd, name: &str) -> Result<()> {
    let out = rustix::fs::openat(dir, name, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW, Mode::from_raw_mode(0o640))?;
    let st = rustix::fs::fstat(src)?;
    if rustix::fs::ioctl_ficlone(&out, src).is_err() {
        let mut r = src.try_clone()?;
        use std::io::Seek;
        r.seek(std::io::SeekFrom::Start(0))?;
        let mut w = std::fs::File::from(out.try_clone()?);
        std::io::copy(&mut r, &mut w)?;
        w.sync_data()?;
    }
    let ts = rustix::fs::Timestamps {
        last_access: rustix::fs::Timespec { tv_sec: st.st_atime as _, tv_nsec: st.st_atime_nsec as _ },
        last_modification: rustix::fs::Timespec { tv_sec: st.st_mtime as _, tv_nsec: st.st_mtime_nsec as _ },
    };
    let _ = rustix::fs::futimens(&out, &ts);
    Ok(())
}

/// Keeps the file's current content as a version. Returns its id.
pub fn keep_current(space: &Space, c: &Connection, id: i64, by: &str) -> Result<i64> {
    let n = space.node(c, id)?;
    let f = space.open_file(c, id)?;
    let st = rustix::fs::fstat(&f)?;
    c.execute(
        "INSERT INTO version(node, size, mtime, created_at, by, keep) VALUES(?1,?2,?3,?4,?5,0)",
        params![n.id, st.st_size, mtime_ms(&st), now_ms(), by],
    )?;
    let vid = c.last_insert_rowid();
    let dir = space.versions_dir()?;
    if let Err(e) = clone_into(&f, &dir, &vid.to_string()) {
        c.execute("DELETE FROM version WHERE id=?1", [vid])?;
        return Err(e);
    }
    Ok(vid)
}

/// Puts `staged` (a file in `.files/uploads/`) in place of a file's content, keeping what it had as
/// a version first. The file keeps its id, name and place.
pub fn swap_in(space: &Space, c: &Connection, id: i64, staged: &str, by: &str) -> Result<Node> {
    let n = space.node(c, id)?;
    if n.folder {
        return Err(refuse(400, t("files.err.that_isn_t_a_file", "That isn't a file.", &[])));
    }
    space.writable(c, id)?;
    if space.locate(c, id)?.0 != Base::Files {
        return Err(refuse(409, t("files.err.in_the_trash_restore_first", "That file is in the trash; restore it first.", &[])));
    }
    keep_current(space, c, id, by)?;
    let parent = n.parent.unwrap_or(ROOT);
    let dir = space.open_folder(c, parent)?;
    rustix::fs::renameat(space.uploads_dir(), staged, &dir, n.name.as_str())?;
    let st = rustix::fs::statat(&dir, n.name.as_str(), AtFlags::SYMLINK_NOFOLLOW)?;
    c.execute("UPDATE node SET size=?2, mtime=?3, inode=?4, missing_since=NULL WHERE id=?1", params![id, st.st_size, mtime_ms(&st), st.st_ino as i64])?;
    space.touch_folder(c, parent);
    prune(space, c, Some(id))?;
    let _ = crate::textindex::index_node(space, c, id);
    space.node(c, id)
}

pub(crate) fn stage(space: &Space) -> Result<(String, std::fs::File)> {
    let name = format!("v{}", crate::session::random_token(12));
    let fd = rustix::fs::openat(space.uploads_dir(), name.as_str(), OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW, Mode::from_raw_mode(0o640))?;
    Ok((name, std::fs::File::from(fd)))
}

/// Text and Markdown edited in place: saves `body` over the file, keeping the old text as a
/// version. `if_ver`: the version the editor opened; another change since answers 409.
pub fn save_text(space: &Space, c: &Connection, id: i64, body: &[u8], if_ver: Option<&str>, by: &str) -> Result<Node> {
    let n = space.node(c, id)?;
    if !matches!(n.kind, "text" | "code") {
        return Err(refuse(415, t("files.err.not_text", "Only text, Markdown and code can be edited here.", &[])));
    }
    if body.len() > MAX_TEXT {
        return Err(refuse(413, t("files.err.text_too_big", "That's too long to save here (5 MB at most).", &[])));
    }
    if std::str::from_utf8(body).is_err() {
        return Err(refuse(400, t("files.err.text_not_utf8", "The text isn't UTF-8.", &[])));
    }
    if let Some(v) = if_ver.filter(|v| !v.is_empty())
        && v != n.ver
    {
        return Err(refuse(409, t("files.err.changed_since_opened", "\"{name}\" changed since you opened it. Copy your text, then open it again.", &[("name", n.name.as_str().into())])));
    }
    let (name, mut f) = stage(space)?;
    let written = (|| -> Result<()> {
        f.write_all(body)?;
        f.sync_data()?;
        Ok(())
    })();
    if let Err(e) = written {
        let _ = rustix::fs::unlinkat(space.uploads_dir(), name.as_str(), AtFlags::empty());
        return Err(e);
    }
    drop(f);
    swap_in(space, c, id, &name, by).inspect_err(|_| {
        let _ = rustix::fs::unlinkat(space.uploads_dir(), name.as_str(), AtFlags::empty());
    })
}

/// Opens a version's content.
pub fn open(space: &Space, c: &Connection, id: i64, vid: i64) -> Result<(Version, std::fs::File)> {
    space.node(c, id)?;
    let v = one(c, id, vid)?;
    let dir = space.versions_dir()?;
    let fd = crate::space::open_beneath(&dir, &vid.to_string(), OFlags::RDONLY | OFlags::NOFOLLOW).map_err(|e| crate::space::io_refusal(e, "That version"))?;
    Ok((v, std::fs::File::from(fd)))
}

/// Puts a version back: the current content becomes a version itself, so nothing is lost.
pub fn restore(space: &Space, c: &Connection, id: i64, vid: i64, by: &str) -> Result<Node> {
    let (_, f) = open(space, c, id, vid)?;
    let (name, staged) = stage(space)?;
    drop(staged);
    let _ = rustix::fs::unlinkat(space.uploads_dir(), name.as_str(), AtFlags::empty());
    clone_into(&f, space.uploads_dir(), &name)?;
    // it is a change made now: its time is now, so Recent and the sort see it
    if let Ok(fd) = crate::space::open_beneath(space.uploads_dir(), &name, OFlags::WRONLY | OFlags::NOFOLLOW) {
        let _ = rustix::fs::futimens(&fd, &rustix::fs::Timestamps { last_access: now_ts(), last_modification: now_ts() });
    }
    swap_in(space, c, id, &name, by).inspect_err(|_| {
        let _ = rustix::fs::unlinkat(space.uploads_dir(), name.as_str(), AtFlags::empty());
    })
}

fn now_ts() -> rustix::fs::Timespec {
    let ms = now_ms();
    rustix::fs::Timespec { tv_sec: (ms / 1000) as _, tv_nsec: ((ms % 1000) * 1_000_000) as _ }
}

pub fn set_keep(space: &Space, c: &Connection, id: i64, vid: i64, keep: bool) -> Result<Version> {
    space.node(c, id)?;
    space.writable(c, id)?;
    one(c, id, vid)?;
    c.execute("UPDATE version SET keep=?3 WHERE node=?1 AND id=?2", params![id, vid, keep])?;
    one(c, id, vid)
}

pub fn delete(space: &Space, c: &Connection, id: i64, vid: i64) -> Result<()> {
    space.node(c, id)?;
    space.writable(c, id)?;
    one(c, id, vid)?;
    drop_version(space, c, vid)
}

fn drop_version(space: &Space, c: &Connection, vid: i64) -> Result<()> {
    let dir = space.versions_dir()?;
    match rustix::fs::unlinkat(&dir, vid.to_string().as_str(), AtFlags::empty()) {
        Ok(()) | Err(rustix::io::Errno::NOENT) => {}
        Err(e) => return Err(e.into()),
    }
    c.execute("DELETE FROM version WHERE id=?1", [vid])?;
    Ok(())
}

/// The prune policy: versions of files deleted for good go; the others after [`KEEP_DAYS`] or past
/// the [`MAX_PER_FILE`] newest, unless kept forever. `node`: only that file's. Returns how many went.
pub fn prune(space: &Space, c: &Connection, node: Option<i64>) -> Result<usize> {
    let old = now_ms() - KEEP_DAYS * 86_400_000;
    let ids: Vec<i64> = {
        let mut q = c.prepare(
            "SELECT v.id FROM version v WHERE (?1 IS NULL OR v.node=?1) AND (
               NOT EXISTS(SELECT 1 FROM node n WHERE n.id=v.node)
               OR (v.keep=0 AND (v.created_at < ?2 OR (SELECT COUNT(*) FROM version w WHERE w.node=v.node AND w.keep=0 AND (w.created_at > v.created_at OR (w.created_at = v.created_at AND w.id > v.id))) >= ?3)))",
        )?;
        q.query_map(params![node, old, MAX_PER_FILE], |r| r.get(0))?.filter_map(Result::ok).collect()
    };
    for v in &ids {
        drop_version(space, c, *v)?;
    }
    Ok(ids.len())
}

// ---------- the API (packages/contracts/files/README.md § Versions) ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/nodes/{id}/versions", get(list_versions))
        .route("/api/nodes/{id}/versions/{vid}", axum::routing::patch(keep_version).delete(delete_version))
        .route("/api/nodes/{id}/versions/{vid}/restore", post(restore_version))
        .route("/api/nodes/{id}/versions/{vid}/file", get(version_file))
        .route("/api/nodes/{id}/content", put(save))
}

async fn list_versions(me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        let items = if n.folder { vec![] } else { list(&c, id)? };
        Ok(Json(json!({ "items": items, "keepDays": KEEP_DAYS, "max": MAX_PER_FILE })))
    })
    .await
}

#[derive(Deserialize)]
struct Keep {
    keep: bool,
}

async fn keep_version(me: Me, Path((id, vid)): Path<(i64, i64)>, Json(b): Json<Keep>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(json!({ "version": set_keep(&s, &c, id, vid, b.keep)? })))
    })
    .await
}

async fn delete_version(me: Me, Path((id, vid)): Path<(i64, i64)>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        delete(&s, &c, id, vid)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn restore_version(me: Me, Path((id, vid)): Path<(i64, i64)>) -> R<Json<Value>> {
    let s = me.space;
    let by = me.person.sub.clone();
    let name = me.person.name.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = restore(&s, &c, id, vid, &by)?;
        crate::activity::note(&s, &c, n.id, &by, &name, "version", None);
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        Ok(Json(json!({ "node": n })))
    })
    .await
}

/// A version's bytes, always as a download (`attachment`).
async fn version_file(me: Me, Path((id, vid)): Path<(i64, i64)>, headers: HeaderMap) -> R<Response> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let mut n = s.node(&c, id)?;
        let (v, f) = open(&s, &c, id, vid)?;
        drop(c);
        n.size = v.size;
        n.mtime = v.mtime;
        n.ver = format!("v{}", v.id);
        crate::serve::file(&n, f, &headers, true)
    })
    .await
}

/// PUT /api/nodes/{id}/content (body = the new text, `If-Match: <ver>`): saves a text in place.
async fn save(me: Me, Path(id): Path<i64>, headers: HeaderMap, body: Bytes) -> R<Json<Value>> {
    let s = me.space;
    let by = me.person.sub.clone();
    let if_ver = headers.get(axum::http::header::IF_MATCH).and_then(|v| v.to_str().ok()).map(|v| v.trim().trim_matches('"').to_string());
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = save_text(&s, &c, id, &body, if_ver.as_deref(), &by)?;
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        Ok(Json(json!({ "node": n })))
    })
    .await
}

//! Resumable uploads, on the same plan as Photos' phone backup (apps/photos/server/src/backup.rs):
//! a manifest first, then chunks in any order, each with its own SHA-256 `Content-Digest`,
//! written with `pwrite` into a sparse staging file in `.files/uploads/` (the same volume as the
//! drive). When the last chunk lands the file is checked whole (its size) and renamed into place
//! atomically, never over anything: "keep both" takes "name (2)", "replace" puts it in place of the
//! old file, which keeps its id and becomes an earlier version (`versions.rs`). A dropped connection resumes by asking which chunks are still missing.
use crate::lang::t;
use std::os::unix::fs::FileExt;
use std::sync::LazyLock;

use anyhow::Result;
use base64::Engine;
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::{Mode, OFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::names;
use crate::space::{Node, Space, now_ms, refuse};

/// The biggest single file (a long ProRes video).
pub const MAX_FILE: i64 = 50 << 30;
/// Chunk writes at once, for everyone (the drives are HDDs).
pub static WRITES: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(4));
/// An unfinished upload is dropped after this long.
const KEEP_MS: i64 = 7 * 86_400_000;

#[derive(Deserialize)]
pub struct NewUpload {
    pub parent: i64,
    /// folders to make under `parent` first (a folder upload's relative path)
    #[serde(default)]
    pub dirs: Vec<String>,
    pub name: String,
    pub size: i64,
    /// the file's own last change (ms), kept on the uploaded copy
    #[serde(default)]
    pub mtime: Option<i64>,
    /// "keep" (default) or "replace"
    #[serde(default)]
    pub conflict: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Status {
    pub id: String,
    pub size: i64,
    pub chunk: i64,
    pub chunks: i64,
    /// the chunks the server has
    pub received: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<Node>,
}

fn chunks(size: i64, chunk: i64) -> i64 {
    if size == 0 { 1 } else { (size + chunk - 1) / chunk }
}

/// Starts an upload: checks the name, the folder and the room, and makes the sparse staging file.
pub fn create(space: &Space, c: &Connection, b: &NewUpload, chunk: i64, quota: Option<u64>) -> Result<Status> {
    let name = names::clean(&b.name).map_err(|m| refuse(400, m))?;
    for d in &b.dirs {
        names::clean(d).map_err(|m| refuse(400, t("files.err.name_in_folder_path", "{reason} ({name})", &[("reason", m.into()), ("name", d.as_str().into())])))?;
    }
    if b.dirs.len() > 64 {
        return Err(refuse(400, t("files.err.folders_nest_too_deep", "Folders nest too deep.", &[])));
    }
    if !(0..=MAX_FILE).contains(&b.size) {
        return Err(refuse(413, t("files.err.files_up_to_50_gb_can_be_uploaded", "Files up to 50 GB can be uploaded.", &[])));
    }
    let conflict = b.conflict.clone().unwrap_or_else(|| "keep".into());
    if conflict != "keep" && conflict != "replace" {
        return Err(refuse(400, t("files.err.conflict_is_keep_or_replace", "conflict is keep or replace", &[])));
    }
    space.live_folder(c, b.parent)?;
    space.writable(c, b.parent)?;
    space.top_name_ok(b.parent, b.dirs.first().unwrap_or(&name))?;
    let (used, trash) = space.usage(c)?;
    let pending: i64 = c.query_row("SELECT COALESCE(SUM(size),0) FROM upload WHERE node IS NULL", [], |r| r.get(0))?;
    if let Some(q) = quota
        && (used + trash + pending + b.size) as u64 > q
    {
        return Err(refuse(507, t("files.err.your_drive_is_full_empty_the_trash_or", "Your drive is full. Empty the trash or delete something first.", &[])));
    }
    let (free, _) = space.disk();
    if b.size as u64 + (1 << 30) > free {
        return Err(refuse(507, t("files.err.the_server_is_out_of_space_for_this", "The server is out of space for this file.", &[])));
    }
    let id = crate::session::random_token(16);
    let fd = rustix::fs::openat(space.uploads_dir(), id.as_str(), OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW, Mode::from_raw_mode(0o640))?;
    std::fs::File::from(fd).set_len(b.size as u64)?;
    c.execute(
        "INSERT INTO upload(id, parent, dirs, name, size, mtime, chunk, conflict, created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, b.parent, serde_json::to_string(&b.dirs)?, name, b.size, b.mtime, chunk, conflict, now_ms()],
    )?;
    status(space, c, &id)
}

pub fn status(space: &Space, c: &Connection, id: &str) -> Result<Status> {
    let (size, chunk, node): (i64, i64, Option<i64>) =
        c.query_row("SELECT size, chunk, node FROM upload WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(|| refuse(404, t("files.err.that_upload_isn_t_here_any_more_start", "That upload isn't here any more; start it again.", &[])))?;
    let mut q = c.prepare("SELECT n FROM upload_chunk WHERE upload=?1 ORDER BY n")?;
    let received = q.query_map([id], |r| r.get(0))?.filter_map(Result::ok).collect();
    Ok(Status { id: id.to_string(), size, chunk, chunks: chunks(size, chunk), received, node: node.and_then(|n| space.node(c, n).ok()) })
}

/// Checks a `Content-Digest: sha-256=:<base64>:` header against the bytes.
pub fn digest_ok(header: Option<&str>, bytes: &[u8]) -> bool {
    let Some(h) = header else { return true };
    let Some(v) = h.split(',').find_map(|p| p.trim().strip_prefix("sha-256=")) else { return true };
    let v = v.trim().trim_matches(':');
    let Ok(want) = base64::engine::general_purpose::STANDARD.decode(v) else { return false };
    Sha256::digest(bytes).as_slice() == want.as_slice()
}

/// Writes one chunk. The database is not held while the bytes go to disk.
pub fn write_chunk(space: &Space, id: &str, n: i64, bytes: &[u8]) -> Result<()> {
    let (size, chunk) = {
        let c = space.db.lock().unwrap();
        let (size, chunk, node): (i64, i64, Option<i64>) =
            c.query_row("SELECT size, chunk, node FROM upload WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(|| refuse(404, t("files.err.that_upload_isn_t_here_any_more_start", "That upload isn't here any more; start it again.", &[])))?;
        if node.is_some() {
            return Ok(());
        }
        (size, chunk)
    };
    if n < 0 || n >= chunks(size, chunk) {
        return Err(refuse(400, t("files.err.no_such_chunk", "No such chunk.", &[])));
    }
    let want = if size == 0 { 0 } else { chunk.min(size - n * chunk) };
    if bytes.len() as i64 != want {
        return Err(refuse(400, t("files.err.chunk_size", "Chunk {n} should be {want} bytes, not {got}.", &[("n", n.into()), ("want", want.into()), ("got", bytes.len().into())])));
    }
    let fd = crate::space::open_beneath(space.uploads_dir(), id, OFlags::WRONLY | OFlags::NOFOLLOW).map_err(|_| refuse(404, t("files.err.that_upload_isn_t_here_any_more_start", "That upload isn't here any more; start it again.", &[])))?;
    let f = std::fs::File::from(fd);
    f.write_all_at(bytes, (n * chunk) as u64)?;
    f.sync_data()?;
    space.db.lock().unwrap().execute("INSERT OR IGNORE INTO upload_chunk(upload, n) VALUES(?1, ?2)", params![id, n])?;
    Ok(())
}

/// When every chunk is in: places the file and returns it (None while chunks are missing).
pub fn finish(space: &Space, c: &Connection, id: &str, by: &str) -> Result<Option<(Node, Vec<i64>)>> {
    let st = status(space, c, id)?;
    if let Some(n) = st.node {
        return Ok(Some((n, vec![])));
    }
    if (st.received.len() as i64) < st.chunks {
        return Ok(None);
    }
    let (parent, dirs, name, size, mtime, conflict): (i64, String, String, i64, Option<i64>, String) =
        c.query_row("SELECT parent, dirs, name, size, mtime, conflict FROM upload WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
    let staged = crate::space::open_beneath(space.uploads_dir(), id, OFlags::RDWR | OFlags::NOFOLLOW)?;
    let real = rustix::fs::fstat(&staged)?;
    if real.st_size != size {
        return Err(refuse(500, t("files.err.the_upload_s_size_doesn_t_match_start", "The upload's size doesn't match; start it again.", &[])));
    }
    if let Some(ms) = mtime.filter(|m| *m > 0) {
        let ts = rustix::fs::Timespec { tv_sec: (ms / 1000) as _, tv_nsec: ((ms % 1000) * 1_000_000) as _ };
        let _ = rustix::fs::futimens(&staged, &rustix::fs::Timestamps { last_access: ts, last_modification: ts });
    }
    drop(staged);
    let dirs: Vec<String> = serde_json::from_str(&dirs)?;
    let folder = crate::ops::ensure_dirs(space, c, parent, &dirs, by)?;
    space.live_folder(c, folder)?;
    space.writable(c, folder)?;
    space.top_name_ok(folder, &name)?;
    let dir = space.open_folder(c, folder)?;
    let changed = vec![folder];
    if conflict == "replace" {
        let old: Option<(i64, bool)> = c
            .query_row("SELECT id, folder FROM node WHERE parent=?1 AND fold=?2 AND trashed_at IS NULL AND missing_since IS NULL", params![folder, names::fold(&name)], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        // the file keeps its id; what it had becomes an earlier version (P3)
        if let Some((old, false)) = old {
            let node = crate::versions::swap_in(space, c, old, id, by)?;
            c.execute("UPDATE upload SET node=?2 WHERE id=?1", params![id, old])?;
            c.execute("DELETE FROM upload_chunk WHERE upload=?1", [id])?;
            return Ok(Some((node, changed)));
        }
    }
    let final_name = space.free_name(c, &dir, folder, &name, false)?;
    rustix::fs::renameat_with(space.uploads_dir(), id, &dir, final_name.as_str(), rustix::fs::RenameFlags::NOREPLACE)?;
    let node = space.insert_from_disk(c, &dir, folder, &final_name, Some(by))?;
    c.execute("UPDATE upload SET node=?2 WHERE id=?1", params![id, node])?;
    c.execute("DELETE FROM upload_chunk WHERE upload=?1", [id])?;
    space.touch_folder(c, folder);
    // its words, at once for a small document (P3); bigger ones on the scanner's next pass
    let _ = crate::textindex::index_node(space, c, node);
    Ok(Some((space.node(c, node)?, changed)))
}

pub fn cancel(space: &Space, c: &Connection, id: &str) -> Result<()> {
    let placed: Option<Option<i64>> = c.query_row("SELECT node FROM upload WHERE id=?1", [id], |r| r.get(0)).optional()?;
    if placed == Some(None) {
        let _ = rustix::fs::unlinkat(space.uploads_dir(), id, rustix::fs::AtFlags::empty());
    }
    c.execute("DELETE FROM upload_chunk WHERE upload=?1", [id])?;
    c.execute("DELETE FROM upload WHERE id=?1", [id])?;
    Ok(())
}

/// Drops uploads left unfinished for a week, and the records of finished ones after a day.
pub fn sweep(space: &Space, c: &Connection) -> Result<usize> {
    let now = now_ms();
    let old: Vec<String> = {
        let mut q = c.prepare("SELECT id FROM upload WHERE (node IS NULL AND created_at < ?1) OR (node IS NOT NULL AND created_at < ?2)")?;
        q.query_map(params![now - KEEP_MS, now - 86_400_000], |r| r.get(0))?.filter_map(Result::ok).collect()
    };
    for id in &old {
        cancel(space, c, id)?;
    }
    Ok(old.len())
}

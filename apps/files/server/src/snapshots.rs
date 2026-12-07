//! Earlier days of a folder (P5, `tools/agent/design/drive.md` § 2 "Restore a folder to an earlier day"),
//! from the snapshots the filesystem already keeps. Files makes none and never reaches the pool:
//! when the owner schedules read-only Btrfs or ZFS snapshots of the Users share and shows them to
//! Files (`FILES_SNAPSHOTS`, a folder with one subfolder per snapshot, each laid out like the
//! share: `<snapshot>/<username>/…`), a folder's details list the days it can go back to, and one
//! day can be brought back. Without `FILES_SNAPSHOTS` the feature is off: the list says so
//! (`enabled: false`) and the web and the phone show nothing.
//!
//! **Restoring never deletes.** What the day had and the folder lacks is copied back; a file that
//! has changed since is replaced by the day's copy, and what it had becomes an earlier version
//! (`versions.rs`), so even a restore can be undone; what is in the folder and wasn't on that day
//! stays. Everything goes through the person's `Space` (names, app folders' rules, read-only
//! folders skipped, the Vault never touched); the snapshot is read through a handle with
//! `RESOLVE_BENEATH` and only by a name found in the configured folder, never by a path from the
//! request.
use std::os::fd::OwnedFd;
use std::path::Path as FsPath;
use std::sync::Arc;

use anyhow::Result;
use axum::extract::Path;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::{AtFlags, FileType, Mode, OFlags};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::activity;
use crate::api::{App, Me, R, blocking, node_id};
use crate::lang::t;
use crate::names;
use crate::scan;
use crate::space::{Base, NODE_COLS, Node, ROOT, Space, mtime_ms, node_of, not_found, open_beneath, refuse};
use crate::{ops, vault, versions};

/// How many days back the list goes.
const MAX_DAYS: usize = 120;
/// A file whose size and modified time (to the second) match is "the same".
const SAME_MS: i64 = 1000;

/// One day a folder can go back to.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Day {
    /// `2026-12-01`
    pub day: String,
    /// the snapshot folder's name (opaque to clients)
    pub snapshot: String,
    /// what the folder held then
    pub items: usize,
}

/// The `YYYY-MM-DD` a snapshot's name carries (`daily-2026-12-01_03-00`, `users-20261201`).
pub fn day_of(name: &str) -> Option<String> {
    let b = name.as_bytes();
    let digits = |from: usize, n: usize| b.get(from..from + n).is_some_and(|s| s.iter().all(u8::is_ascii_digit));
    for i in 0..b.len() {
        if i > 0 && b[i - 1].is_ascii_digit() {
            continue;
        }
        if digits(i, 4) && b.get(i + 4) == Some(&b'-') && digits(i + 5, 2) && b.get(i + 7) == Some(&b'-') && digits(i + 8, 2) {
            let d = &name[i..i + 10];
            if valid(&d[..4], &d[5..7], &d[8..10]) {
                return Some(d.to_string());
            }
        }
        if digits(i, 8) && !digits(i, 9) {
            let (y, m, d) = (&name[i..i + 4], &name[i + 4..i + 6], &name[i + 6..i + 8]);
            if valid(y, m, d) {
                return Some(format!("{y}-{m}-{d}"));
            }
        }
    }
    None
}

fn valid(y: &str, m: &str, d: &str) -> bool {
    let (y, m, d): (u32, u32, u32) = (y.parse().unwrap_or(0), m.parse().unwrap_or(0), d.parse().unwrap_or(0));
    (2000..=2999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)
}

/// The snapshots in `root`, newest day first, the latest of each day.
pub fn days(root: &FsPath) -> Vec<(String, String)> {
    let Ok(rd) = std::fs::read_dir(root) else { return vec![] };
    let mut all: Vec<(String, String)> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some((day_of(&name)?, name))
        })
        .collect();
    // newest first: by day, then by name (a later time of day sorts after)
    all.sort_by(|a, b| b.cmp(a));
    all.dedup_by(|b, a| a.0 == b.0);
    all.truncate(MAX_DAYS);
    all
}

fn root_fd(root: &FsPath) -> Option<OwnedFd> {
    rustix::fs::open(root, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).ok()
}

/// The folder's place in a snapshot, opened read-only beneath the snapshots folder.
fn folder_in(root: &OwnedFd, snapshot: &str, username: &str, rel: &str) -> Option<OwnedFd> {
    let path = if rel.is_empty() { format!("{snapshot}/{username}") } else { format!("{snapshot}/{username}/{rel}") };
    open_beneath(root, &path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW).ok()
}

struct Seen {
    name: String,
    folder: bool,
    size: i64,
    mtime: i64,
}

/// What a snapshot's folder holds (files and folders the drive would show).
fn read(dir: &OwnedFd, at_top: bool) -> Vec<Seen> {
    let mut out = vec![];
    let Ok(mut d) = rustix::fs::Dir::read_from(dir) else { return out };
    while let Some(Ok(e)) = d.next() {
        let Ok(name) = e.file_name().to_str() else { continue };
        if name == "." || name == ".." || names::clean(name).as_deref() != Ok(name) || (if at_top { names::hidden_at_top(name) } else { names::hidden(name) }) {
            continue;
        }
        let Ok(st) = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) else { continue };
        match FileType::from_raw_mode(st.st_mode) {
            FileType::Directory => out.push(Seen { name: name.into(), folder: true, size: 0, mtime: mtime_ms(&st) }),
            FileType::RegularFile => out.push(Seen { name: name.into(), folder: false, size: st.st_size, mtime: mtime_ms(&st) }),
            _ => {}
        }
    }
    out.sort_by_key(|s| names::fold(&s.name));
    out
}

/// The live child (the Vault is never one: a name it takes is the Vault's).
fn live_child(c: &Connection, parent: i64, name: &str) -> Result<Option<Node>> {
    Ok(c.query_row(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND fold=?2 AND trashed_at IS NULL AND missing_since IS NULL"), params![parent, names::fold(name)], node_of).optional()?)
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum State {
    /// not in the folder now
    Missing,
    /// there, but not as it was (a file's size or time; a different kind)
    Changed,
    Same,
}

fn state(live: Option<&Node>, s: &Seen) -> State {
    match live {
        None => State::Missing,
        Some(n) if n.folder != s.folder => State::Changed,
        Some(n) if s.folder || (n.size == s.size && (n.mtime - s.mtime).abs() < SAME_MS) => State::Same,
        Some(_) => State::Changed,
    }
}

/// The folder, as a live one in the person's drive, and where it is on disk.
fn target(s: &Space, c: &Connection, id: i64) -> Result<(Node, String)> {
    let n = s.live_folder(c, id)?;
    let (base, rel) = s.locate(c, id)?;
    if base != Base::Files {
        return Err(refuse(409, t("files.err.that_folder_is_in_the_trash", "That folder is in the trash.", &[])));
    }
    Ok((n, rel))
}

fn snapshot_named(app: &App, snap: &str) -> Result<(OwnedFd, String)> {
    let root = app.cfg.snapshots.as_deref().ok_or_else(not_found)?;
    let (day, _) = days(root).into_iter().find(|(_, n)| n == snap).ok_or_else(not_found)?;
    Ok((root_fd(root).ok_or_else(not_found)?, day))
}

// ---------- the API (packages/contracts/files/README.md § Earlier days) ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/nodes/{id}/snapshots", get(list_days))
        .route("/api/nodes/{id}/snapshots/{snap}", get(day_items))
        .route("/api/nodes/{id}/snapshots/{snap}/restore", post(restore_day))
}

/// `{enabled, days:[{day, snapshot, items}]}`: the days this folder existed in a snapshot.
async fn list_days(me: Me, app: axum::extract::State<Arc<App>>, Path(id): Path<String>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let Some(root) = app.cfg.snapshots.clone() else { return Ok(Json(json!({ "enabled": false, "days": [] }))) };
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let (_, rel) = target(&s, &c, id)?;
        drop(c);
        let Some(fd) = root_fd(&root) else { return Ok(Json(json!({ "enabled": true, "days": [] }))) };
        let mut out = vec![];
        for (day, snapshot) in days(&root) {
            if let Some(dir) = folder_in(&fd, &snapshot, &s.username, &rel) {
                let items = read(&dir, id == ROOT).len();
                out.push(Day { day, snapshot, items });
            }
        }
        Ok(Json(json!({ "enabled": true, "days": out })))
    })
    .await
}

/// `{day, items:[{name, folder, size, mtime, state}]}`: the folder on that day, each item set
/// against what is in the folder now.
async fn day_items(me: Me, app: axum::extract::State<Arc<App>>, Path((id, snap)): Path<(String, String)>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let app = app.0;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let (_, rel) = target(&s, &c, id)?;
        let (fd, day) = snapshot_named(&app, &snap)?;
        let dir = folder_in(&fd, &snap, &s.username, &rel).ok_or_else(|| refuse(404, t("files.err.not_on_that_day", "This folder wasn't there on that day.", &[])))?;
        if scan::refresh(&s, &c, id)? {
            s.changed(&[id]);
        }
        let vault_id = vault::id(&c);
        let mut items = vec![];
        for e in read(&dir, id == ROOT) {
            let live = live_child(&c, id, &e.name)?;
            if live.as_ref().is_some_and(|n| Some(n.id) == vault_id) {
                continue;
            }
            let st = state(live.as_ref(), &e);
            items.push(json!({ "name": e.name, "folder": e.folder, "size": e.size, "mtime": e.mtime, "state": st }));
        }
        Ok(Json(json!({ "day": day, "snapshot": snap, "items": items })))
    })
    .await
}

#[derive(Deserialize, Default)]
struct RestoreBody {
    /// only these items (names in the folder); none: everything that is missing or changed
    #[serde(default)]
    names: Option<Vec<String>>,
}

#[derive(Default, Serialize, Debug, PartialEq)]
pub struct Outcome {
    /// files and folders put back
    pub restored: usize,
    /// files that had changed: the day's copy is in, what they had is an earlier version
    pub replaced: usize,
    /// left alone: a read-only folder, a file where a folder was
    pub skipped: usize,
}

async fn restore_day(me: Me, app: axum::extract::State<Arc<App>>, Path((id, snap)): Path<(String, String)>, body: Option<Json<RestoreBody>>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let app = app.0;
    let s = me.space;
    let (by, who) = (me.person.sub.clone(), me.person.name.clone());
    let only = body.and_then(|b| b.0.names);
    blocking(move || {
        let c = s.db.lock().unwrap();
        let (node, rel) = target(&s, &c, id)?;
        s.writable(&c, id)?;
        let (fd, day) = snapshot_named(&app, &snap)?;
        let dir = folder_in(&fd, &snap, &s.username, &rel).ok_or_else(|| refuse(404, t("files.err.not_on_that_day", "This folder wasn't there on that day.", &[])))?;
        let mut out = Outcome::default();
        let mut changed = vec![];
        restore_folder(&s, &c, &node, &dir, only.as_deref(), &by, &mut out, &mut changed, 0)?;
        if out.restored + out.replaced > 0 {
            activity::note(&s, &c, id, &by, &who, "snapshot", Some(&day));
        }
        s.changed(&changed);
        Ok(Json(json!({ "day": day, "restored": out.restored, "replaced": out.replaced, "skipped": out.skipped })))
    })
    .await
}

/// Brings one folder's day back into the live folder `to`, and what is below it.
#[allow(clippy::too_many_arguments)]
pub fn restore_folder(s: &Space, c: &Connection, to: &Node, snap: &OwnedFd, only: Option<&[String]>, by: &str, out: &mut Outcome, changed: &mut Vec<i64>, depth: usize) -> Result<()> {
    if depth > 64 {
        out.skipped += 1;
        return Ok(());
    }
    if s.writable(c, to.id).is_err() {
        out.skipped += 1;
        return Ok(());
    }
    if scan::refresh(s, c, to.id)? {
        changed.push(to.id);
    }
    let vault_id = vault::id(c);
    for e in read(snap, to.id == ROOT) {
        if depth == 0 && let Some(list) = only && !list.iter().any(|n| names::fold(n) == names::fold(&e.name)) {
            continue;
        }
        let live = live_child(c, to.id, &e.name)?;
        if live.as_ref().is_some_and(|n| Some(n.id) == vault_id) {
            continue;
        }
        match (e.folder, live) {
            (true, None) => {
                if s.top_name_ok(to.id, &e.name).is_err() {
                    out.skipped += 1;
                    continue;
                }
                let made = ops::mkdir(s, c, to.id, &e.name, false, by)?;
                changed.push(to.id);
                out.restored += 1;
                let sub = open_beneath(snap, &e.name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW)?;
                restore_folder(s, c, &made, &sub, None, by, out, changed, depth + 1)?;
            }
            (true, Some(n)) if n.folder => {
                let sub = open_beneath(snap, &e.name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW)?;
                restore_folder(s, c, &n, &sub, None, by, out, changed, depth + 1)?;
            }
            (false, live) => {
                if live.as_ref().is_some_and(|n| n.folder) {
                    out.skipped += 1;
                    continue;
                }
                if live.as_ref().is_some_and(|n| state(Some(n), &e) == State::Same) {
                    continue;
                }
                let src = open_beneath(snap, &e.name, OFlags::RDONLY | OFlags::NOFOLLOW)?;
                let src = std::fs::File::from(src);
                let stage = format!("s{}", crate::session::random_token(12));
                versions::clone_into(&src, s.uploads_dir(), &stage)?;
                let done = (|| -> Result<()> {
                    match live {
                        Some(n) => {
                            versions::swap_in(s, c, n.id, &stage, by)?;
                            out.replaced += 1;
                        }
                        None => {
                            if s.top_name_ok(to.id, &e.name).is_err() {
                                out.skipped += 1;
                                let _ = rustix::fs::unlinkat(s.uploads_dir(), stage.as_str(), AtFlags::empty());
                                return Ok(());
                            }
                            let dir = s.open_folder(c, to.id)?;
                            rustix::fs::renameat_with(s.uploads_dir(), stage.as_str(), &dir, e.name.as_str(), rustix::fs::RenameFlags::NOREPLACE).map_err(|er| crate::space::io_refusal(er.into(), "That file"))?;
                            let new = s.insert_from_disk(c, &dir, to.id, &e.name, Some(by))?;
                            s.touch_folder(c, to.id);
                            let _ = crate::textindex::index_node(s, c, new);
                            out.restored += 1;
                        }
                    }
                    Ok(())
                })();
                if let Err(err) = done {
                    let _ = rustix::fs::unlinkat(s.uploads_dir(), stage.as_str(), AtFlags::empty());
                    return Err(err);
                }
                changed.push(to.id);
            }
            // a file where the day had a folder
            (true, Some(_)) => out.skipped += 1,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::day_of;

    #[test]
    fn days_are_read_from_snapshot_names() {
        assert_eq!(day_of("daily-2026-12-01_03-00").as_deref(), Some("2026-12-01"));
        assert_eq!(day_of("users-20261201").as_deref(), Some("2026-12-01"));
        assert_eq!(day_of("2026-12-01").as_deref(), Some("2026-12-01"));
        assert_eq!(day_of("zfs-auto-snap_daily-2026-12-03-0300").as_deref(), Some("2026-12-03"));
        assert_eq!(day_of("snap-1234"), None);
        assert_eq!(day_of("2026-13-40"), None);
        assert_eq!(day_of("users"), None);
    }
}

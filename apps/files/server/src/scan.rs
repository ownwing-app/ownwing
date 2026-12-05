//! The disk is the truth, the index a cache (ADR 0007). A folder is reconciled when it is opened
//! and its mtime moved since the last look, and every folder during a full scan (at start and
//! every `FILES_RESCAN_SECS`). Something renamed or moved outside Files keeps its id, stars and
//! shares: it is matched by inode. Symlinks and other special files are never indexed.
use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Connection, params};
use rustix::fs::{AtFlags, FileType};

use crate::names;
use crate::space::{Base, Space, mime_of, mtime_ms, now_ms};

struct Entry {
    name: String,
    folder: bool,
    size: i64,
    mtime: i64,
    inode: i64,
}

/// What a folder holds on disk (files and folders only).
fn read_disk(space: &Space, c: &Connection, folder: i64) -> Result<Option<(Vec<Entry>, i64)>> {
    let Ok(dir) = space.read_folder(c, folder) else { return Ok(None) };
    let st = rustix::fs::fstat(&dir)?;
    let mut out = vec![];
    let mut d = rustix::fs::Dir::read_from(&dir)?;
    while let Some(e) = d.next() {
        let e = e?;
        let Ok(name) = e.file_name().to_str() else { continue };
        let hidden = if folder == crate::space::ROOT { names::hidden_at_top(name) } else { names::hidden(name) };
        if name == "." || name == ".." || hidden {
            continue;
        }
        let Ok(s) = rustix::fs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) else { continue };
        let ft = FileType::from_raw_mode(s.st_mode);
        if ft != FileType::RegularFile && ft != FileType::Directory {
            continue;
        }
        out.push(Entry { name: name.to_string(), folder: ft == FileType::Directory, size: if ft == FileType::Directory { 0 } else { s.st_size }, mtime: mtime_ms(&s), inode: s.st_ino as i64 });
    }
    Ok(Some((out, mtime_ms(&st))))
}

/// Makes the index of one folder match the disk. Returns whether anything changed.
pub fn reconcile(space: &Space, c: &Connection, folder: i64) -> Result<bool> {
    if space.locate(c, folder)?.0 != Base::Files {
        return Ok(false);
    }
    let Some((disk, dir_mtime)) = read_disk(space, c, folder)? else { return Ok(false) };
    let tx = c.unchecked_transaction()?;
    let mut rows: HashMap<String, (i64, bool, i64, i64, Option<i64>)> = HashMap::new();
    {
        let mut q = c.prepare("SELECT id, name, folder, size, mtime, inode FROM node WHERE parent=?1 AND trashed_at IS NULL")?;
        for r in q.query_map([folder], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<i64>>(5)?)))? {
            let (id, name, f, size, mtime, inode) = r?;
            rows.insert(name, (id, f, size, mtime, inode));
        }
    }
    let mut changed = false;
    let now = now_ms();
    for e in &disk {
        match rows.remove(&e.name) {
            Some((id, f, size, mtime, inode)) if f == e.folder => {
                if size != e.size || mtime != e.mtime || inode != Some(e.inode) {
                    c.execute("UPDATE node SET size=?2, mtime=?3, inode=?4, missing_since=NULL WHERE id=?1", params![id, e.size, e.mtime, e.inode])?;
                    changed = true;
                } else {
                    c.execute("UPDATE node SET missing_since=NULL WHERE id=?1 AND missing_since IS NOT NULL", [id])?;
                }
            }
            other => {
                if let Some((id, ..)) = other {
                    // a file became a folder (or the reverse): a new item
                    drop_subtree(c, id)?;
                }
                // renamed in this folder outside Files: an unmatched row here with the same inode
                let here = rows.iter().find(|(_, r)| r.4 == Some(e.inode) && r.1 == e.folder).map(|(_, r)| r.0);
                // moved here from another folder: a row the disk lost elsewhere, same inode
                let moved = here.or_else(|| {
                    c.query_row(
                        "SELECT id FROM node WHERE inode=?1 AND folder=?2 AND gone=0 AND missing_since IS NOT NULL AND parent != ?3 LIMIT 1",
                        params![e.inode, e.folder, folder],
                        |r| r.get(0),
                    )
                    .ok()
                });
                if let Some(id) = moved {
                    rows.retain(|_, r| r.0 != id);
                    c.execute(
                        "UPDATE node SET parent=?2, name=?3, fold=?4, size=?5, mtime=?6, missing_since=NULL, mime=CASE WHEN folder=1 THEN NULL ELSE ?7 END WHERE id=?1",
                        params![id, folder, e.name, names::fold(&e.name), e.size, e.mtime, mime_of(&e.name)],
                    )?;
                } else {
                    c.execute(
                        "INSERT INTO node(parent, name, fold, folder, size, mtime, added, inode, mime) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                        params![folder, e.name, names::fold(&e.name), e.folder, e.size, e.mtime, now, e.inode, if e.folder { None } else { Some(mime_of(&e.name)) }],
                    )?;
                }
                changed = true;
            }
        }
    }
    // what the disk no longer has here: missing until a full scan finds it elsewhere
    for (_, (id, ..)) in rows {
        c.execute("UPDATE node SET missing_since=?2 WHERE id=?1 AND missing_since IS NULL", params![id, now])?;
        changed = true;
    }
    c.execute("UPDATE node SET dir_mtime=?2 WHERE id=?1", params![folder, dir_mtime])?;
    tx.commit()?;
    Ok(changed)
}

/// Reconciles a folder if the disk changed it since the last look (cheap: one stat).
pub fn refresh(space: &Space, c: &Connection, folder: i64) -> Result<bool> {
    // a folder that can't be opened (gone, or now a symlink leading out) is refused, not listed
    let dir = space.open_folder(c, folder)?;
    let st = rustix::fs::fstat(&dir)?;
    let known: Option<i64> = c.query_row("SELECT dir_mtime FROM node WHERE id=?1", [folder], |r| r.get(0))?;
    if known == Some(mtime_ms(&st)) {
        return Ok(false);
    }
    reconcile(space, c, folder)
}

/// First pass of a full scan: marks what each folder lost, so the second pass can recognise it
/// (by inode) wherever it went, whichever folder it reaches first.
fn mark_missing(space: &Space, c: &Connection, folder: i64) -> Result<()> {
    let Some((disk, _)) = read_disk(space, c, folder)? else { return Ok(()) };
    let present: std::collections::HashSet<(&str, bool)> = disk.iter().map(|e| (e.name.as_str(), e.folder)).collect();
    let rows: Vec<(i64, String, bool)> = {
        let mut q = c.prepare("SELECT id, name, folder FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL")?;
        q.query_map([folder], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.filter_map(Result::ok).collect()
    };
    let now = now_ms();
    for (id, name, f) in rows {
        if !present.contains(&(name.as_str(), f)) {
            c.execute("UPDATE node SET missing_since=?2 WHERE id=?1", params![id, now])?;
        }
    }
    Ok(())
}

fn subfolders(c: &Connection, f: i64) -> Result<Vec<i64>> {
    let mut q = c.prepare("SELECT id FROM node WHERE parent=?1 AND folder=1 AND trashed_at IS NULL AND missing_since IS NULL")?;
    Ok(q.query_map([f], |r| r.get::<_, i64>(0))?.filter_map(Result::ok).collect())
}

/// Every folder of the drive, then drops what is still missing. Returns the folders that changed.
pub fn full(space: &Space) -> Result<Vec<i64>> {
    let _one = space.scanning.lock().unwrap();
    let started = now_ms();
    let mut queue = vec![crate::space::ROOT];
    while let Some(f) = queue.pop() {
        let c = space.db.lock().unwrap();
        mark_missing(space, &c, f)?;
        queue.extend(subfolders(&c, f)?);
    }
    let mut changed = vec![];
    let mut queue = vec![crate::space::ROOT];
    while let Some(f) = queue.pop() {
        {
            let c = space.db.lock().unwrap();
            if reconcile(space, &c, f)? {
                changed.push(f);
            }
            queue.extend(subfolders(&c, f)?);
        }
    }
    let c = space.db.lock().unwrap();
    let gone: Vec<(i64, Option<i64>)> = {
        let mut q = c.prepare("SELECT id, parent FROM node WHERE missing_since IS NOT NULL AND missing_since <= ?1")?;
        q.query_map([started.max(now_ms())], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(Result::ok).collect()
    };
    for (id, parent) in gone {
        drop_subtree(&c, id)?;
        if let Some(p) = parent {
            changed.push(p);
        }
    }
    Ok(changed)
}

/// Forgets an item and everything inside it (the index only; the disk is untouched).
pub fn drop_subtree(c: &Connection, id: i64) -> Result<()> {
    c.execute(
        "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id) DELETE FROM node WHERE id IN (SELECT id FROM sub)",
        [id],
    )?;
    Ok(())
}

/// Reconciles a folder and everything inside it (a folder Files just copied).
pub fn reconcile_tree(space: &Space, c: &Connection, top: i64) -> Result<()> {
    let mut queue = vec![top];
    while let Some(f) = queue.pop() {
        reconcile(space, c, f)?;
        queue.extend(subfolders(c, f)?);
    }
    Ok(())
}

//! The local state, one SQLite file per account on this computer:
//!
//! - `remote`: the mirror of My Drive as Files last said (only the folders being synced), each row
//!   stamped with `seq` when it changed; `gone` the ids that left it (the File Provider's change
//!   anchors are these numbers);
//! - `folders`: each listed folder's ETag;
//! - `synced`: what the local side was last made to match (the planner's base): the remote id, its
//!   local path, the version and the local size and time it had then;
//! - `uploads`: an upload under way per local path (resumed after a restart);
//! - `settings`: paused, the folders left out.
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};

use crate::Result;
use crate::files::{Node, ROOT};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS remote (id INTEGER PRIMARY KEY, parent INTEGER, name TEXT NOT NULL, folder INTEGER NOT NULL,
  size INTEGER NOT NULL, mtime INTEGER NOT NULL, ver TEXT NOT NULL, readonly INTEGER NOT NULL DEFAULT 0, seq INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS remote_parent ON remote(parent);
CREATE INDEX IF NOT EXISTS remote_seq ON remote(seq);
CREATE TABLE IF NOT EXISTS gone (id INTEGER PRIMARY KEY, seq INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS folders (id INTEGER PRIMARY KEY, etag TEXT);
CREATE TABLE IF NOT EXISTS synced (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, folder INTEGER NOT NULL,
  ver TEXT NOT NULL, size INTEGER NOT NULL, local_mtime INTEGER NOT NULL, local_size INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS uploads (path TEXT PRIMARY KEY, upload_id TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// What the local side was last made to match.
#[derive(Clone, Debug, PartialEq)]
pub struct Synced {
    pub id: i64,
    /// relative to the sync root, `/`-separated
    pub path: String,
    pub folder: bool,
    pub ver: String,
    pub size: i64,
    /// the local file's time and size right after that sync (a change since = a local edit)
    pub local_mtime: i64,
    pub local_size: i64,
}

pub struct Db {
    c: Mutex<Connection>,
}

fn node_of(r: &rusqlite::Row) -> rusqlite::Result<Node> {
    Ok(Node { id: r.get(0)?, parent: r.get(1)?, name: r.get(2)?, folder: r.get(3)?, size: r.get(4)?, mtime: r.get(5)?, ver: r.get(6)?, readonly: r.get(7)?, app: None })
}

const COLS: &str = "id, parent, name, folder, size, mtime, ver, readonly";

fn synced_of(r: &rusqlite::Row) -> rusqlite::Result<Synced> {
    Ok(Synced { id: r.get(0)?, path: r.get(1)?, folder: r.get(2)?, ver: r.get(3)?, size: r.get(4)?, local_mtime: r.get(5)?, local_size: r.get(6)? })
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        Self::with(c)
    }

    pub fn memory() -> Result<Self> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(c: Connection) -> Result<Self> {
        c.execute_batch(SCHEMA)?;
        Ok(Db { c: Mutex::new(c) })
    }

    fn bump(c: &Connection) -> rusqlite::Result<i64> {
        let n: i64 = c.query_row("SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM settings WHERE key='seq'), 0) + 1", [], |r| r.get(0))?;
        c.execute("INSERT INTO settings(key, value) VALUES('seq', ?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [n.to_string()])?;
        Ok(n)
    }

    /// The newest change number (the File Provider's current anchor).
    pub fn anchor(&self) -> Result<i64> {
        Ok(self.get("seq")?.and_then(|s| s.parse().ok()).unwrap_or(0))
    }

    // --- the remote mirror ---

    /// Records a node; true when it is new or changed (and then stamped with a new change number).
    pub fn put_remote(&self, n: &Node) -> Result<bool> {
        let c = self.c.lock().unwrap();
        let old = c.query_row(&format!("SELECT {COLS} FROM remote WHERE id=?1"), [n.id], node_of).optional()?;
        if old.as_ref().is_some_and(|o| Node { app: None, ..n.clone() } == *o) {
            return Ok(false);
        }
        let seq = Self::bump(&c)?;
        c.execute(
            "INSERT OR REPLACE INTO remote (id, parent, name, folder, size, mtime, ver, readonly, seq) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![n.id, n.parent, n.name, n.folder, n.size, n.mtime, n.ver, n.readonly, seq],
        )?;
        c.execute("DELETE FROM gone WHERE id=?1", [n.id])?;
        Ok(true)
    }

    /// Takes an item and everything under it out of the mirror; returns the ids removed.
    pub fn remove_remote(&self, id: i64) -> Result<Vec<i64>> {
        let c = self.c.lock().unwrap();
        let mut ids = vec![];
        let mut todo = vec![id];
        while let Some(i) = todo.pop() {
            let mut st = c.prepare("SELECT id FROM remote WHERE parent=?1")?;
            todo.extend(st.query_map([i], |r| r.get::<_, i64>(0))?.filter_map(|r| r.ok()));
            ids.push(i);
        }
        let seq = Self::bump(&c)?;
        for i in &ids {
            c.execute("DELETE FROM remote WHERE id=?1", [i])?;
            c.execute("DELETE FROM folders WHERE id=?1", [i])?;
            c.execute("INSERT OR REPLACE INTO gone (id, seq) VALUES (?1, ?2)", params![i, seq])?;
        }
        Ok(ids)
    }

    pub fn remote(&self, id: i64) -> Result<Option<Node>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row(&format!("SELECT {COLS} FROM remote WHERE id=?1"), [id], node_of).optional()?)
    }

    pub fn remote_children(&self, parent: i64) -> Result<Vec<Node>> {
        let c = self.c.lock().unwrap();
        let mut st = c.prepare(&format!("SELECT {COLS} FROM remote WHERE parent=?1 ORDER BY name"))?;
        Ok(st.query_map([parent], node_of)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn remote_all(&self) -> Result<Vec<Node>> {
        let c = self.c.lock().unwrap();
        let mut st = c.prepare(&format!("SELECT {COLS} FROM remote ORDER BY id"))?;
        Ok(st.query_map([], node_of)?.collect::<rusqlite::Result<_>>()?)
    }

    /// What changed after `anchor`: the items new or changed, the ids gone, and the new anchor.
    pub fn changes_since(&self, anchor: i64) -> Result<(Vec<Node>, Vec<i64>, i64)> {
        let c = self.c.lock().unwrap();
        let mut st = c.prepare(&format!("SELECT {COLS} FROM remote WHERE seq > ?1 ORDER BY seq"))?;
        let changed = st.query_map([anchor], node_of)?.collect::<rusqlite::Result<_>>()?;
        let mut st = c.prepare("SELECT id FROM gone WHERE seq > ?1")?;
        let gone = st.query_map([anchor], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        drop(st);
        let now: i64 = c.query_row("SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM settings WHERE key='seq'), 0)", [], |r| r.get(0))?;
        Ok((changed, gone, now))
    }

    pub fn etag(&self, folder: i64) -> Result<Option<String>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT etag FROM folders WHERE id=?1", [folder], |r| r.get(0)).optional()?.flatten())
    }

    pub fn set_etag(&self, folder: i64, etag: Option<&str>) -> Result<()> {
        let c = self.c.lock().unwrap();
        c.execute("INSERT OR REPLACE INTO folders (id, etag) VALUES (?1, ?2)", params![folder, etag])?;
        Ok(())
    }

    pub fn listed(&self, folder: i64) -> Result<bool> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT 1 FROM folders WHERE id=?1", [folder], |_| Ok(())).optional()?.is_some())
    }

    /// The item's path from My Drive (`/`-separated), when its whole chain is mirrored.
    pub fn remote_path(&self, id: i64) -> Result<Option<String>> {
        let mut parts = vec![];
        let mut at = id;
        while at != ROOT {
            let Some(n) = self.remote(at)? else { return Ok(None) };
            parts.push(n.name);
            match n.parent {
                Some(p) => at = p,
                None => return Ok(None),
            }
        }
        parts.reverse();
        Ok(Some(parts.join("/")))
    }

    // --- what was last synced ---

    pub fn synced_all(&self) -> Result<Vec<Synced>> {
        let c = self.c.lock().unwrap();
        let mut st = c.prepare("SELECT id, path, folder, ver, size, local_mtime, local_size FROM synced ORDER BY path")?;
        Ok(st.query_map([], synced_of)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn synced(&self, id: i64) -> Result<Option<Synced>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT id, path, folder, ver, size, local_mtime, local_size FROM synced WHERE id=?1", [id], synced_of).optional()?)
    }

    pub fn synced_at(&self, path: &str) -> Result<Option<Synced>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT id, path, folder, ver, size, local_mtime, local_size FROM synced WHERE path=?1", [path], synced_of).optional()?)
    }

    pub fn put_synced(&self, s: &Synced) -> Result<()> {
        let c = self.c.lock().unwrap();
        c.execute("DELETE FROM synced WHERE path=?1 AND id<>?2", params![s.path, s.id])?;
        c.execute(
            "INSERT OR REPLACE INTO synced (id, path, folder, ver, size, local_mtime, local_size) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![s.id, s.path, s.folder, s.ver, s.size, s.local_mtime, s.local_size],
        )?;
        Ok(())
    }

    /// Forgets an item and, for a folder, everything under its path.
    pub fn remove_synced(&self, id: i64) -> Result<()> {
        let c = self.c.lock().unwrap();
        if let Some(path) = c.query_row("SELECT path FROM synced WHERE id=?1", [id], |r| r.get::<_, String>(0)).optional()? {
            c.execute("DELETE FROM synced WHERE path=?1 OR substr(path, 1, length(?1) + 1) = ?1 || '/'", [path])?;
        }
        Ok(())
    }

    /// A folder moved or renamed: its path and those under it.
    pub fn move_synced(&self, from: &str, to: &str) -> Result<()> {
        let c = self.c.lock().unwrap();
        c.execute(
            "UPDATE synced SET path = ?2 || substr(path, length(?1) + 1) WHERE path=?1 OR substr(path, 1, length(?1) + 1) = ?1 || '/'",
            params![from, to],
        )?;
        Ok(())
    }

    // --- uploads under way ---

    pub fn upload_id(&self, path: &str) -> Result<Option<String>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT upload_id FROM uploads WHERE path=?1", [path], |r| r.get(0)).optional()?)
    }

    pub fn set_upload(&self, path: &str, id: Option<&str>) -> Result<()> {
        let c = self.c.lock().unwrap();
        match id {
            Some(i) => c.execute("INSERT OR REPLACE INTO uploads (path, upload_id) VALUES (?1, ?2)", params![path, i])?,
            None => c.execute("DELETE FROM uploads WHERE path=?1", [path])?,
        };
        Ok(())
    }

    // --- settings ---

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        let c = self.c.lock().unwrap();
        Ok(c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        let c = self.c.lock().unwrap();
        c.execute("INSERT INTO settings(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
        Ok(())
    }

    pub fn paused(&self) -> Result<bool> {
        Ok(self.get("paused")?.as_deref() == Some("1"))
    }

    pub fn set_paused(&self, on: bool) -> Result<()> {
        self.set("paused", if on { "1" } else { "0" })
    }

    /// The folders left out of the sync (selective sync): their ids.
    pub fn excluded(&self) -> Result<Vec<i64>> {
        Ok(self.get("excluded")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub fn set_excluded(&self, ids: &[i64]) -> Result<()> {
        self.set("excluded", &serde_json::to_string(ids).unwrap_or_else(|_| "[]".into()))
    }
}

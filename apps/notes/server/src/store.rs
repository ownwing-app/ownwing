//! Where notes live. Each person has a library: `<data>/people/<sub>/notes.db` (folders, notes with
//! their Yjs documents, versions, attachments' records, the search index) and `attachments/` beside
//! it. The app's own `<data>/notes.db` keeps what crosses people: whose library each id is in, and
//! the grants (sharing).
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::doc::{self, Block, Digest};

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// A refusal the API answers as is: a status and a sentence in the person's language.
#[derive(Debug)]
pub struct Refusal(pub u16, pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Refusal {}

pub fn refuse<T>(code: u16, msg: String) -> Result<T> {
    Err(Refusal(code, msg).into())
}

/// What someone may do with a note or a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Editor,
    Owner,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Editor => "editor",
            Role::Owner => "owner",
        }
    }
    pub fn of(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "editor" => Some(Role::Editor),
            _ => None,
        }
    }
    pub fn can_write(self) -> bool {
        self >= Role::Editor
    }
}

// ---------- a person's library ----------

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS folder(id TEXT PRIMARY KEY, parent TEXT, name TEXT NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS note(id TEXT PRIMARY KEY, folder TEXT, title TEXT NOT NULL DEFAULT '', snippet TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '', tags TEXT NOT NULL DEFAULT '', words INTEGER NOT NULL DEFAULT 0, thumb TEXT,
  pinned INTEGER NOT NULL DEFAULT 0, locked INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  trashed_at INTEGER, doc BLOB NOT NULL, versioned_at INTEGER NOT NULL DEFAULT 0, edited_by TEXT);
CREATE INDEX IF NOT EXISTS note_folder ON note(folder);
CREATE TABLE IF NOT EXISTS version(id TEXT PRIMARY KEY, note TEXT NOT NULL, created_at INTEGER NOT NULL, by_sub TEXT NOT NULL, by_name TEXT NOT NULL,
  title TEXT NOT NULL, words INTEGER NOT NULL, doc BLOB NOT NULL);
CREATE INDEX IF NOT EXISTS version_note ON version(note, created_at);
CREATE TABLE IF NOT EXISTS attachment(id TEXT PRIMARY KEY, note TEXT NOT NULL, name TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL, created_at INTEGER NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS note_fts USING fts5(id UNINDEXED, title, body, tokenize='unicode61 remove_diacritics 2');
";

pub struct Library {
    pub sub: String,
    pub dir: PathBuf,
    pub db: Mutex<Connection>,
}

pub const NOTE_COLS: &str = "id, folder, title, snippet, tags, pinned, locked, created_at, updated_at, trashed_at, thumb, words";

/// A note's row, as lists show it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub folder: Option<String>,
    pub title: String,
    pub snippet: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub locked: bool,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    pub words: i64,
}

pub fn summary_of(r: &rusqlite::Row) -> rusqlite::Result<Summary> {
    let locked: bool = r.get(6)?;
    Ok(Summary {
        id: r.get(0)?,
        folder: r.get(1)?,
        title: r.get(2)?,
        snippet: if locked { String::new() } else { r.get(3)? },
        tags: if locked { vec![] } else { r.get::<_, String>(4)?.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect() },
        pinned: r.get(5)?,
        locked,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        trashed_at: r.get(9)?,
        thumb: if locked { None } else { r.get(10)? },
        words: if locked { 0 } else { r.get(11)? },
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Library {
    pub fn open(root: &Path, sub: &str) -> Result<Self> {
        let dir = root.join("people").join(sub);
        std::fs::create_dir_all(dir.join("attachments"))?;
        let c = Connection::open(dir.join("notes.db"))?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(SCHEMA)?;
        Ok(Library { sub: sub.into(), dir, db: Mutex::new(c) })
    }

    pub fn attachment_path(&self, id: &str) -> PathBuf {
        self.dir.join("attachments").join(id)
    }

    pub fn folders(&self, c: &Connection) -> Result<Vec<Folder>> {
        let mut st = c.prepare("SELECT id, parent, name, created_at, updated_at FROM folder ORDER BY name COLLATE NOCASE")?;
        let v = st.query_map([], |r| Ok(Folder { id: r.get(0)?, parent: r.get(1)?, name: r.get(2)?, created_at: r.get(3)?, updated_at: r.get(4)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn folder(&self, c: &Connection, id: &str) -> Result<Option<Folder>> {
        Ok(c.query_row("SELECT id, parent, name, created_at, updated_at FROM folder WHERE id=?1", [id], |r| {
            Ok(Folder { id: r.get(0)?, parent: r.get(1)?, name: r.get(2)?, created_at: r.get(3)?, updated_at: r.get(4)? })
        })
        .optional()?)
    }

    /// The folder and every folder inside it, at any depth.
    pub fn subtree(&self, c: &Connection, id: &str) -> Result<Vec<String>> {
        let mut st = c.prepare("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT folder.id FROM folder JOIN t ON folder.parent=t.id) SELECT id FROM t")?;
        let v = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(v)
    }

    /// The folders a note or folder is in, nearest first.
    pub fn ancestors(&self, c: &Connection, mut folder: Option<String>) -> Result<Vec<String>> {
        let mut out = vec![];
        while let Some(f) = folder {
            if out.contains(&f) || out.len() > 64 {
                break;
            }
            folder = c.query_row("SELECT parent FROM folder WHERE id=?1", [&f], |r| r.get(0)).optional()?.flatten();
            out.push(f);
        }
        Ok(out)
    }

    pub fn note_count(&self, c: &Connection, folder: &str) -> Result<i64> {
        Ok(c.query_row("SELECT COUNT(*) FROM note WHERE folder=?1 AND trashed_at IS NULL", [folder], |r| r.get(0))?)
    }

    pub fn summary(&self, c: &Connection, id: &str) -> Result<Option<Summary>> {
        Ok(c.query_row(&format!("SELECT {NOTE_COLS} FROM note WHERE id=?1"), [id], summary_of).optional()?)
    }

    pub fn summaries(&self, c: &Connection, filter: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Summary>> {
        let mut st = c.prepare(&format!("SELECT {NOTE_COLS} FROM note WHERE {filter}"))?;
        let v = st.query_map(args, summary_of)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn doc_state(&self, c: &Connection, id: &str) -> Result<Option<Vec<u8>>> {
        Ok(c.query_row("SELECT doc FROM note WHERE id=?1", [id], |r| r.get(0)).optional()?)
    }

    /// A new note holding `state` (a document).
    pub fn create(&self, c: &Connection, id: &str, folder: Option<&str>, state: &[u8], dg: &Digest, at: i64, by: &str) -> Result<()> {
        c.execute(
            "INSERT INTO note(id, folder, title, snippet, body, tags, words, thumb, created_at, updated_at, doc, edited_by) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?9,?10,?11)",
            params![id, folder, dg.title, dg.snippet, dg.body, dg.tags.join(" "), dg.words, dg.thumb, at, state, by],
        )?;
        c.execute("INSERT INTO note_fts(id, title, body) VALUES(?1,?2,?3)", params![id, dg.title, dg.body])?;
        Ok(())
    }

    /// Stores a note's document and what is read from it; keeps a version when the last one is
    /// older than `every` ms (and `by` made the change).
    pub fn save(&self, c: &Connection, id: &str, state: &[u8], dg: &Digest, by: (&str, &str), every: i64) -> Result<()> {
        let n = now_ms();
        let versioned: i64 = c.query_row("SELECT versioned_at FROM note WHERE id=?1", [id], |r| r.get(0)).optional()?.unwrap_or(0);
        c.execute(
            "UPDATE note SET doc=?2, title=?3, snippet=?4, body=?5, tags=?6, words=?7, thumb=?8, updated_at=?9, edited_by=?10 WHERE id=?1",
            params![id, state, dg.title, dg.snippet, dg.body, dg.tags.join(" "), dg.words, dg.thumb, n, by.0],
        )?;
        c.execute("DELETE FROM note_fts WHERE id=?1", [id])?;
        c.execute("INSERT INTO note_fts(id, title, body) VALUES(?1,?2,?3)", params![id, dg.title, dg.body])?;
        if n - versioned >= every {
            self.keep_version(c, id, state, dg, by)?;
        }
        Ok(())
    }

    /// A version of the note as it is: `state` its document.
    pub fn keep_version(&self, c: &Connection, id: &str, state: &[u8], dg: &Digest, by: (&str, &str)) -> Result<String> {
        let v = crate::names::new_id("v");
        let n = now_ms();
        c.execute(
            "INSERT INTO version(id, note, created_at, by_sub, by_name, title, words, doc) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![v, id, n, by.0, by.1, dg.title, dg.words, state],
        )?;
        c.execute("UPDATE note SET versioned_at=?2 WHERE id=?1", params![id, n])?;
        // at most 200 versions a note: the oldest go
        c.execute("DELETE FROM version WHERE note=?1 AND id NOT IN (SELECT id FROM version WHERE note=?1 ORDER BY created_at DESC LIMIT 200)", [id])?;
        Ok(v)
    }

    pub fn versions(&self, c: &Connection, id: &str) -> Result<Vec<Value>> {
        let mut st = c.prepare("SELECT id, created_at, by_sub, by_name, title, words FROM version WHERE note=?1 ORDER BY created_at DESC")?;
        let v = st
            .query_map([id], |r| {
                Ok(json!({"id": r.get::<_, String>(0)?, "createdAt": r.get::<_, i64>(1)?, "by": {"sub": r.get::<_, String>(2)?, "name": r.get::<_, String>(3)?}, "title": r.get::<_, String>(4)?, "words": r.get::<_, i64>(5)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn version(&self, c: &Connection, note: &str, v: &str) -> Result<Option<(Value, Vec<u8>)>> {
        Ok(c.query_row("SELECT id, created_at, by_sub, by_name, title, words, doc FROM version WHERE note=?1 AND id=?2", [note, v], |r| {
            Ok((
                json!({"id": r.get::<_, String>(0)?, "createdAt": r.get::<_, i64>(1)?, "by": {"sub": r.get::<_, String>(2)?, "name": r.get::<_, String>(3)?}, "title": r.get::<_, String>(4)?, "words": r.get::<_, i64>(5)?}),
                r.get(6)?,
            ))
        })
        .optional()?)
    }

    /// Deletes a note for good: its versions, attachments and index entry too.
    pub fn purge(&self, c: &Connection, id: &str) -> Result<()> {
        let mut st = c.prepare("SELECT id FROM attachment WHERE note=?1")?;
        let files = st.query_map([id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for f in files {
            let _ = std::fs::remove_file(self.attachment_path(&f));
        }
        c.execute("DELETE FROM attachment WHERE note=?1", [id])?;
        c.execute("DELETE FROM version WHERE note=?1", [id])?;
        c.execute("DELETE FROM note_fts WHERE id=?1", [id])?;
        c.execute("DELETE FROM note WHERE id=?1", [id])?;
        Ok(())
    }

    /// Notes trashed before `before` (ms), deleted for good; how many.
    pub fn empty_trash(&self, c: &Connection, before: Option<i64>) -> Result<Vec<String>> {
        let mut st = c.prepare("SELECT id FROM note WHERE trashed_at IS NOT NULL AND trashed_at < ?1")?;
        let ids = st.query_map([before.unwrap_or(i64::MAX)], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for id in &ids {
            self.purge(c, id)?;
        }
        Ok(ids)
    }

    /// Full-text search over titles and bodies (FTS5, prefix match on each word).
    pub fn search(&self, c: &Connection, q: &str, limit: i64) -> Result<Vec<Summary>> {
        let words: Vec<String> = q.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect::<String>()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}\"*")).collect();
        if words.is_empty() {
            return Ok(vec![]);
        }
        let cols = NOTE_COLS.split(", ").map(|c| format!("note.{c}")).collect::<Vec<_>>().join(", ");
        let mut st = c.prepare(&format!(
            "SELECT {cols} FROM note_fts JOIN note ON note.id=note_fts.id WHERE note_fts MATCH ?1 AND note.trashed_at IS NULL AND note.locked=0 ORDER BY bm25(note_fts, 0, 5.0, 1.0), note.updated_at DESC LIMIT ?2"
        ))?;
        let v = st.query_map(params![words.join(" AND "), limit], summary_of)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    /// Bytes: the notes' documents, their attachments, their versions.
    pub fn usage(&self, c: &Connection) -> Result<(i64, i64, i64)> {
        let notes: i64 = c.query_row("SELECT COALESCE(SUM(LENGTH(doc)), 0) FROM note", [], |r| r.get(0))?;
        let files: i64 = c.query_row("SELECT COALESCE(SUM(size), 0) FROM attachment", [], |r| r.get(0))?;
        let versions: i64 = c.query_row("SELECT COALESCE(SUM(LENGTH(doc)), 0) FROM version", [], |r| r.get(0))?;
        Ok((notes, files, versions))
    }

    pub fn tags(&self, c: &Connection) -> Result<Vec<(String, i64)>> {
        let mut st = c.prepare("SELECT tags FROM note WHERE trashed_at IS NULL AND locked=0 AND tags != ''")?;
        let mut counts: std::collections::BTreeMap<String, i64> = Default::default();
        for t in st.query_map([], |r| r.get::<_, String>(0))?.flatten() {
            for x in t.split(' ').filter(|s| !s.is_empty()) {
                *counts.entry(x.to_string()).or_default() += 1;
            }
        }
        Ok(counts.into_iter().collect())
    }

    /// An attachment's record: (note, name, mime, size).
    pub fn attachment(&self, c: &Connection, id: &str) -> Result<Option<(String, String, String, i64)>> {
        Ok(c.query_row("SELECT note, name, mime, size FROM attachment WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?)
    }
}

/// A note's blocks from its stored document.
pub fn blocks_of_state(state: &[u8]) -> Result<Vec<Block>> {
    Ok(doc::blocks(&doc::load(state)?))
}

// ---------- the app's own database: owners and grants ----------

/// A grant (the suite's sharing shape).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Grant {
    pub grantee: Grantee,
    pub role: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Grantee {
    pub kind: String,
    pub sub: String,
}

pub struct Directory {
    db: Mutex<Connection>,
}

impl Directory {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL;
             -- whose library every note and folder is in
             CREATE TABLE IF NOT EXISTS owner(id TEXT PRIMARY KEY, sub TEXT NOT NULL);
             -- sharing: an item (a note or a folder) given to a person or the family
             CREATE TABLE IF NOT EXISTS share(item TEXT NOT NULL, kind TEXT NOT NULL, owner TEXT NOT NULL, grantee_kind TEXT NOT NULL,
               grantee TEXT NOT NULL, role TEXT NOT NULL, created_at INTEGER NOT NULL, PRIMARY KEY(item, grantee_kind, grantee));
             CREATE INDEX IF NOT EXISTS share_grantee ON share(grantee);",
        )?;
        Ok(Directory { db: Mutex::new(c) })
    }

    pub fn set_owner(&self, id: &str, sub: &str) -> Result<()> {
        self.db.lock().unwrap().execute("INSERT OR REPLACE INTO owner(id, sub) VALUES(?1,?2)", [id, sub])?;
        Ok(())
    }

    pub fn owner(&self, id: &str) -> Option<String> {
        self.db.lock().unwrap().query_row("SELECT sub FROM owner WHERE id=?1", [id], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn forget(&self, id: &str) {
        let c = self.db.lock().unwrap();
        let _ = c.execute("DELETE FROM owner WHERE id=?1", [id]);
        let _ = c.execute("DELETE FROM share WHERE item=?1", [id]);
    }

    /// A person erased: what they own and every grant of theirs goes, and every grant naming them.
    /// What others own and shared with them stays with its owner.
    pub fn erase_person(&self, sub: &str) -> Result<()> {
        let mut c = self.db.lock().unwrap();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM share WHERE item IN (SELECT id FROM owner WHERE sub=?1) OR owner=?1 OR (grantee_kind='person' AND grantee=?1)", [sub])?;
        tx.execute("DELETE FROM owner WHERE sub=?1", [sub])?;
        tx.commit()?;
        Ok(())
    }

    pub fn grants(&self, item: &str) -> Vec<Grant> {
        let c = self.db.lock().unwrap();
        let Ok(mut st) = c.prepare("SELECT grantee_kind, grantee, role FROM share WHERE item=?1 ORDER BY grantee_kind DESC, created_at") else { return vec![] };
        st.query_map([item], |r| Ok(Grant { grantee: Grantee { kind: r.get(0)?, sub: r.get(1)? }, role: r.get(2)? })).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    pub fn has_grants(&self, item: &str) -> bool {
        self.db.lock().unwrap().query_row("SELECT 1 FROM share WHERE item=?1 LIMIT 1", [item], |_| Ok(())).optional().ok().flatten().is_some()
    }

    /// Replaces an item's grants.
    pub fn set_grants(&self, item: &str, kind: &str, owner: &str, grants: &[Grant]) -> Result<()> {
        let mut c = self.db.lock().unwrap();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM share WHERE item=?1", [item])?;
        for g in grants {
            tx.execute(
                "INSERT OR REPLACE INTO share(item, kind, owner, grantee_kind, grantee, role, created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![item, kind, owner, g.grantee.kind, g.grantee.sub, g.role, now_ms()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The best role `sub` holds on any of `items` (a note, then the folders it is in).
    pub fn role_on(&self, items: &[String], sub: &str) -> Option<Role> {
        let c = self.db.lock().unwrap();
        let mut best = None;
        for it in items {
            let Ok(mut st) = c.prepare_cached("SELECT role FROM share WHERE item=?1 AND ((grantee_kind='person' AND grantee=?2) OR grantee_kind='family')") else { continue };
            for r in st.query_map([it.as_str(), sub], |r| r.get::<_, String>(0)).into_iter().flatten().flatten() {
                best = best.max(Role::of(&r));
            }
        }
        best
    }

    /// What others share with `sub`: (item, kind, owner).
    pub fn shared_with(&self, sub: &str) -> Vec<(String, String, String)> {
        let c = self.db.lock().unwrap();
        let Ok(mut st) = c.prepare("SELECT DISTINCT item, kind, owner FROM share WHERE owner != ?1 AND ((grantee_kind='person' AND grantee=?1) OR grantee_kind='family')") else { return vec![] };
        st.query_map([sub], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|it| it.flatten().collect()).unwrap_or_default()
    }
}

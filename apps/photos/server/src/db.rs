//! SQLite catalogue: one writer connection plus a small pool of readers (WAL mode).
use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

const SCHEMA_V1: &str = include_str!("schema.sql");
const SCHEMA_V2: &str = "
CREATE TABLE session (
  token_hash TEXT PRIMARY KEY, created_at INTEGER NOT NULL, last_seen INTEGER NOT NULL,
  expires_at INTEGER NOT NULL, user_agent TEXT
) WITHOUT ROWID;
CREATE TABLE passkey (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, data TEXT NOT NULL, created_at INTEGER NOT NULL, last_used INTEGER
) WITHOUT ROWID;
CREATE TABLE trash_item (
  asset_id INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  orig_path TEXT NOT NULL, trash_path TEXT NOT NULL, role TEXT NOT NULL,
  size INTEGER NOT NULL, trashed_at INTEGER NOT NULL, batch TEXT,
  PRIMARY KEY (asset_id, orig_path)
) WITHOUT ROWID;
CREATE INDEX trash_item_time ON trash_item(trashed_at);
";

#[derive(Clone)]
pub struct Db {
    inner: Arc<Inner>,
}
struct Inner {
    path: PathBuf,
    writer: Mutex<Connection>,
    readers: Mutex<Vec<Connection>>,
    available: Condvar,
}

fn tune(c: &Connection) -> Result<()> {
    c.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
         PRAGMA busy_timeout=10000; PRAGMA temp_store=MEMORY; PRAGMA mmap_size=268435456;
         PRAGMA cache_size=-65536;",
    )?;
    Ok(())
}

impl Db {
    pub fn open(path: &Path, readers: usize) -> Result<Db> {
        let writer = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
        tune(&writer)?;
        migrate(&writer)?;
        crate::scan::register_functions(&writer)?;
        let mut rs = Vec::new();
        for _ in 0..readers {
            let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
            tune(&c)?;
            rs.push(c);
        }
        Ok(Db { inner: Arc::new(Inner { path: path.to_owned(), writer: Mutex::new(writer), readers: Mutex::new(rs), available: Condvar::new() }) })
    }

    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// Run `f` with the single writer connection (blocking; call from spawn_blocking in async code).
    pub fn write<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut c = self.inner.writer.lock().unwrap();
        f(&mut c)
    }

    /// Run `f` with a read-only connection from the pool.
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut pool = self.inner.readers.lock().unwrap();
        while pool.is_empty() {
            pool = self.inner.available.wait(pool).unwrap();
        }
        let c = pool.pop().unwrap();
        drop(pool);
        let r = f(&c);
        self.inner.readers.lock().unwrap().push(c);
        self.inner.available.notify_one();
        r
    }

    pub async fn read_async<T: Send + 'static>(&self, f: impl FnOnce(&Connection) -> Result<T> + Send + 'static) -> Result<T> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.read(f)).await?
    }
    pub async fn write_async<T: Send + 'static>(&self, f: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static) -> Result<T> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.write(f)).await?
    }

    /// Consistent online copy of the catalogue (SQLite VACUUM INTO), used for backups.
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        let tmp = dest.with_extension("tmp");
        let _ = std::fs::remove_file(&tmp);
        self.write(|c| {
            c.execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
            Ok(())
        })?;
        std::fs::rename(&tmp, dest)?;
        Ok(())
    }
}

fn migrate(c: &Connection) -> Result<()> {
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v < 1 {
        c.execute_batch(&format!("BEGIN; {SCHEMA_V1}; PRAGMA user_version=1; COMMIT;"))
            .context("apply schema v1")?;
    }
    if v < 2 {
        c.execute_batch(&format!("BEGIN; {SCHEMA_V2}; PRAGMA user_version=2; COMMIT;")).context("apply schema v2")?;
    }
    if v < 4 {
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS sorter_log (
               id INTEGER PRIMARY KEY, path TEXT NOT NULL, category TEXT NOT NULL, reason TEXT NOT NULL, dest TEXT NOT NULL,
               final_path TEXT, applied INTEGER NOT NULL, batch TEXT, at INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS sorter_log_path ON sorter_log(path);
             CREATE INDEX IF NOT EXISTS sorter_log_at ON sorter_log(at);
             COMMIT;",
        ).context("sorter table")?;
    }
    if v < 3 {
        c.execute_batch("BEGIN; ALTER TABLE asset ADD COLUMN faces_ok INTEGER NOT NULL DEFAULT 0; PRAGMA user_version=3; COMMIT;").context("apply schema v3")?;
    }
    if v < 4 {
        c.execute_batch("PRAGMA user_version=4;")?;
    }
    if v < 5 {
        // the timeline asks every row whether a RAW rides on it (stack_id): without this index that
        // was a full scan per photo, about 7 s for the whole library
        c.execute_batch("BEGIN; CREATE INDEX IF NOT EXISTS asset_stack ON asset(stack_id) WHERE stack_id IS NOT NULL; PRAGMA user_version=5; COMMIT;")
            .context("apply schema v5")?;
    }
    if v < 6 {
        // one row per photo and analysis stage (embed, faces, later ocr, caption...) at the model
        // version that made it: a model upgrade re-runs only its own stage. Filled from what exists.
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS analysis (
               asset_id INTEGER NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
               stage    TEXT NOT NULL,
               version  INTEGER NOT NULL,
               ok       INTEGER NOT NULL DEFAULT 1,
               at       INTEGER NOT NULL,
               PRIMARY KEY (asset_id, stage)) WITHOUT ROWID;
             INSERT OR IGNORE INTO analysis(asset_id, stage, version, ok, at) SELECT asset_id, 'embed', 1, 1, 0 FROM embedding;
             INSERT OR IGNORE INTO analysis(asset_id, stage, version, ok, at) SELECT asset_id, 'embed', 1, 0, 0 FROM job WHERE kind='embed' AND state='failed';
             INSERT OR IGNORE INTO analysis(asset_id, stage, version, ok, at) SELECT id, 'faces', 1, 1, 0 FROM asset WHERE faces_ok=1;
             PRAGMA user_version=6;
             COMMIT;",
        ).context("apply schema v6")?;
    }
    if v < 7 {
        // models learned from the library itself (the sorter's probe, later the taste score)
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS model_store (
               name TEXT PRIMARY KEY, version INTEGER NOT NULL, blob BLOB NOT NULL, metrics TEXT NOT NULL, trained_at INTEGER NOT NULL);
             PRAGMA user_version=7;
             COMMIT;",
        ).context("apply schema v7")?;
    }
    if v < 8 {
        // text read in pictures, written descriptions, private photos; full-text search gains the
        // text and the description (a contentless table cannot gain columns: it is made again and
        // refilled at the next start, see scan::rebuild_fts)
        c.execute_batch(
            "BEGIN;
             ALTER TABLE asset ADD COLUMN private INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE asset ADD COLUMN private_by TEXT;
             ALTER TABLE asset ADD COLUMN private_reason TEXT;
             CREATE INDEX IF NOT EXISTS asset_private ON asset(private) WHERE private = 1;
             CREATE TABLE IF NOT EXISTS ocr (asset_id INTEGER PRIMARY KEY REFERENCES asset(id) ON DELETE CASCADE, text TEXT NOT NULL, langs TEXT, conf REAL);
             CREATE TABLE IF NOT EXISTS caption (asset_id INTEGER PRIMARY KEY REFERENCES asset(id) ON DELETE CASCADE, text TEXT NOT NULL, model TEXT NOT NULL);
             DROP TABLE IF EXISTS fts_asset;
             CREATE VIRTUAL TABLE fts_asset USING fts5(
               name, folder, description, place, people, text, caption, content='', contentless_delete=1, tokenize='trigram remove_diacritics 1');
             INSERT INTO kv(k, v) VALUES('fts_rebuild', '1') ON CONFLICT(k) DO UPDATE SET v='1';
             PRAGMA user_version=8;
             COMMIT;",
        ).context("apply schema v8")?;
    }
    if v < 9 {
        // technical quality per photo (quality.rs) and the blended score (quality + taste, learn.rs)
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS quality (asset_id INTEGER PRIMARY KEY REFERENCES asset(id) ON DELETE CASCADE, sharp REAL NOT NULL, exposure REAL NOT NULL);
             ALTER TABLE asset ADD COLUMN score REAL;
             PRAGMA user_version=9;
             COMMIT;",
        ).context("apply schema v9")?;
    }
    if v < 10 {
        // vectors of photos the owner threw away, kept after the trash empties (the taste model)
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS taste_sample (asset_id INTEGER PRIMARY KEY, vec BLOB NOT NULL, kept INTEGER NOT NULL, at INTEGER NOT NULL);
             PRAGMA user_version=10;
             COMMIT;",
        ).context("apply schema v10")?;
    }
    if v < 11 {
        // the owner's answers to "Same person?" and "Maybe this person", never asked again
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS person_not_same (a INTEGER NOT NULL, b INTEGER NOT NULL, PRIMARY KEY (a, b)) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS face_not (face_id INTEGER NOT NULL, person_id INTEGER NOT NULL, PRIMARY KEY (face_id, person_id)) WITHOUT ROWID;
             PRAGMA user_version=11;
             COMMIT;",
        ).context("apply schema v11")?;
    }
    if v < 12 {
        // where each line of text sits on the photo (JSON), and the thumbnail it was read from: an edit
        // or a turn makes a new one, and the photo is read again (ml.rs, OCR_V 2 reads them all once)
        c.execute_batch(
            "BEGIN;
             ALTER TABLE ocr ADD COLUMN lines TEXT;
             ALTER TABLE ocr ADD COLUMN thumb_key INTEGER;
             PRAGMA user_version=12;
             COMMIT;",
        ).context("apply schema v12")?;
    }
    if v < 13 {
        // phone backup (backup.rs): devices, photos in flight, their files, and every hash ever
        // backed up (kept after a device is forgotten, so a photo is never sent twice); the SHA-256
        // of library files is what the phone can compute, for its dedupe
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS backup_device (
               id INTEGER PRIMARY KEY, install_id TEXT NOT NULL UNIQUE, name TEXT NOT NULL, folder TEXT NOT NULL,
               model TEXT, created_at INTEGER NOT NULL, last_seen INTEGER NOT NULL, paused INTEGER NOT NULL DEFAULT 0,
               report TEXT, report_at INTEGER);
             CREATE TABLE IF NOT EXISTS backup_asset (
               id INTEGER PRIMARY KEY, device_id INTEGER NOT NULL REFERENCES backup_device(id) ON DELETE CASCADE,
               key TEXT NOT NULL, fingerprint TEXT NOT NULL,
               state TEXT NOT NULL CHECK (state IN ('receiving','verifying','placed','filed','done','failed')), error TEXT,
               taken INTEGER, tz INTEGER, lat REAL, lon REAL, favorite INTEGER NOT NULL DEFAULT 0,
               lib_asset INTEGER, placed_at INTEGER, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
               UNIQUE (device_id, key, fingerprint));
             CREATE INDEX IF NOT EXISTS backup_asset_state ON backup_asset(state);
             CREATE INDEX IF NOT EXISTS backup_asset_key ON backup_asset(device_id, key);
             CREATE TABLE IF NOT EXISTS backup_upload (
               id TEXT PRIMARY KEY, asset_id INTEGER NOT NULL REFERENCES backup_asset(id) ON DELETE CASCADE,
               role TEXT NOT NULL, name TEXT NOT NULL, size INTEGER NOT NULL, sha256 TEXT NOT NULL,
               chunk_size INTEGER NOT NULL, received BLOB NOT NULL, staging TEXT NOT NULL, inbox_rel TEXT, final_rel TEXT);
             CREATE INDEX IF NOT EXISTS backup_upload_asset ON backup_upload(asset_id);
             CREATE TABLE IF NOT EXISTS backup_hash (
               sha256 TEXT PRIMARY KEY, device_id INTEGER, device_name TEXT NOT NULL, size INTEGER NOT NULL,
               at INTEGER NOT NULL, lib_asset INTEGER) WITHOUT ROWID;
             CREATE INDEX IF NOT EXISTS backup_hash_asset ON backup_hash(lib_asset) WHERE lib_asset IS NOT NULL;
             ALTER TABLE file ADD COLUMN sha256 TEXT;
             CREATE INDEX IF NOT EXISTS file_sha256 ON file(sha256) WHERE sha256 IS NOT NULL;
             PRAGMA user_version=13;
             COMMIT;",
        ).context("apply schema v13")?;
    }
    if v < 14 {
        // phone "Free up space" (backup.rs `verify`): what the phone sent is found again by its
        // SHA-256, and a file whose missing date or place the server filled in is found by the
        // hash of the bytes it actually stored
        c.execute_batch(
            "BEGIN;
             ALTER TABLE backup_upload ADD COLUMN stored_sha256 TEXT;
             CREATE INDEX IF NOT EXISTS backup_upload_sha256 ON backup_upload(sha256);
             PRAGMA user_version=14;
             COMMIT;",
        ).context("apply schema v14")?;
    }
    if v < 15 {
        // leftovers of the passcode and passkey sign-in, gone since OwnWing ID
        c.execute_batch(
            "BEGIN;
             DROP TABLE IF EXISTS passkey;
             DELETE FROM kv WHERE k='owner_password';
             PRAGMA user_version=15;
             COMMIT;",
        ).context("apply schema v15")?;
    }
    if v < 16 {
        // the OwnWing ID session each sign-in came from: its `logout` event ends only those
        c.execute_batch(
            "BEGIN;
             ALTER TABLE session ADD COLUMN sid TEXT;
             PRAGMA user_version=16;
             COMMIT;",
        ).context("apply schema v16")?;
    }
    if v < 17 {
        // what a coding agent (the MCP server, mcp.rs) changed for someone: who it acted for,
        // which agent, and the request; a batch of the op log points at its row (`by` in /api/ops)
        c.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS activity (
               id INTEGER PRIMARY KEY, at INTEGER NOT NULL, sub TEXT, actor TEXT NOT NULL,
               method TEXT NOT NULL, path TEXT NOT NULL, body TEXT, batch TEXT);
             CREATE INDEX IF NOT EXISTS activity_batch ON activity(batch) WHERE batch IS NOT NULL;
             PRAGMA user_version=17;
             COMMIT;",
        ).context("apply schema v17")?;
    }
    Ok(())
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// A whole-number setting from the kv table, within [lo, hi], or the default.
pub fn setting(c: &Connection, k: &str, default: i64, lo: i64, hi: i64) -> i64 {
    kv_get(c, k).ok().flatten().and_then(|v| v.parse::<i64>().ok()).map(|v| v.clamp(lo, hi)).unwrap_or(default)
}

pub fn kv_get(c: &Connection, k: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(c.query_row("SELECT v FROM kv WHERE k=?1", [k], |r| r.get(0)).optional()?)
}
pub fn kv_set(c: &Connection, k: &str, v: &str) -> Result<()> {
    c.execute("INSERT INTO kv(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", [k, v])?;
    Ok(())
}

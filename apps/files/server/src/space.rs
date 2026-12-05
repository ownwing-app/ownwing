//! A person's space: their drive folder and their index, and the only way to reach either.
//!
//! Isolation (ADR 0007): a `Space` holds an open handle on `<users>/<username>` (and on `.files/`
//! inside it, which the drive never lists) and its own SQLite index. Every file is reached with `openat2` relative
//! to one of those handles with `RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS`, so the kernel refuses
//! `..`, absolute paths and symlinks that lead outside, whatever a name or the disk says. Handlers
//! never build a path from a string and there is no shared table of files: a request only ever
//! gets the `Space` of the person its session names.
use crate::lang::t;
use std::os::fd::{AsFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::{AtFlags, Mode, OFlags, ResolveFlags};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::names;

/// The root folder's id in every index.
pub const ROOT: i64 = 1;

/// The family space's folder under the Users share, and its key wherever a person's sub would be.
pub const FAMILY: &str = "_family";

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Where a node lives on disk: under the drive folder, or in the trash (by the trashed item's id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    Files,
    Trash,
}

/// An error people can be shown, with its HTTP status.
#[derive(Debug)]
pub struct Refusal(pub u16, pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Refusal {}

pub fn refuse(status: u16, msg: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(Refusal(status, msg.into()))
}

pub fn not_found() -> anyhow::Error {
    refuse(404, t("files.err.that_item_isn_t_here_any_more", "That item isn't here any more.", &[]))
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Node {
    pub id: i64,
    pub parent: Option<i64>,
    pub name: String,
    pub folder: bool,
    pub size: i64,
    /// last change on disk, ms
    pub mtime: i64,
    /// when Files first saw it, ms
    pub added: i64,
    pub kind: &'static str,
    pub mime: String,
    pub starred: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<i64>,
    /// changes whenever the content does (thumbnail and cache key)
    pub ver: String,
    /// a thumbnail can be made (picture, PDF, video)
    pub thumb: bool,
    /// inside a top-level folder another OwnWing app uses: that app's id ("photos", an extension's)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Files only reads it (a read-only app folder): open, download, star; no rename, move, trash, upload
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub readonly: bool,
    /// its tags (P3), as typed
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// the person's Vault (P3): it opens after a fresh OwnWing ID check
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub vault: bool,
}

pub const NODE_COLS: &str = "id, parent, name, folder, size, mtime, added, mime, starred, color, emoji, trashed_at, opened_at, inode";

pub fn node_of(r: &rusqlite::Row) -> rusqlite::Result<Node> {
    let name: String = r.get(2)?;
    let folder: bool = r.get(3)?;
    let mime: String = r.get::<_, Option<String>>(7)?.unwrap_or_default();
    let size: i64 = r.get(4)?;
    let mtime: i64 = r.get(5)?;
    let inode: Option<i64> = r.get(13)?;
    let kind = kind_of(&name, &mime, folder);
    Ok(Node {
        id: r.get(0)?,
        parent: r.get(1)?,
        folder,
        size,
        mtime,
        added: r.get(6)?,
        starred: r.get(8)?,
        color: r.get(9)?,
        emoji: r.get(10)?,
        trashed_at: r.get(11)?,
        opened_at: r.get(12)?,
        ver: format!("{:x}", (mtime as u64).wrapping_mul(31).wrapping_add(size as u64).wrapping_mul(31).wrapping_add(inode.unwrap_or(0) as u64)),
        thumb: matches!(kind, "image" | "pdf" | "video"),
        app: None,
        readonly: false,
        tags: vec![],
        vault: false,
        kind,
        mime,
        name,
    })
}

/// The family a file belongs to, for icons, previews and the search's type filter.
pub fn kind_of(name: &str, mime: &str, folder: bool) -> &'static str {
    if folder {
        return "folder";
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "heic" | "heif" | "avif" | "jpg" | "jpeg" | "png" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "dng" => return "image",
        "pdf" => return "pdf",
        "doc" | "docx" | "odt" | "rtf" | "pages" => return "doc",
        "xls" | "xlsx" | "ods" | "csv" | "tsv" | "numbers" => return "sheet",
        "ppt" | "pptx" | "odp" | "key" => return "slides",
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "dmg" | "iso" => return "archive",
        "md" | "markdown" | "txt" | "log" | "srt" | "vtt" => return "text",
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "py" | "go" | "java" | "kt" | "swift" | "c" | "h" | "cpp" | "hpp" | "cs" | "rb" | "php" | "sh"
        | "bash" | "zsh" | "fish" | "sql" | "json" | "yaml" | "yml" | "toml" | "ini" | "xml" | "html" | "htm" | "css" | "scss" | "vue" | "svelte"
        | "lua" | "r" | "dart" | "dockerfile" | "env" | "conf" | "svg" => return "code",
        _ => {}
    }
    match mime.split('/').next() {
        Some("image") => "image",
        Some("video") => "video",
        Some("audio") => "audio",
        Some("text") => "text",
        _ => "other",
    }
}

pub fn mime_of(name: &str) -> String {
    mime_guess::from_path(name).first().map(|m| m.essence_str().to_string()).unwrap_or_else(|| "application/octet-stream".into())
}

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
PRAGMA foreign_keys=OFF;
CREATE TABLE IF NOT EXISTS node(
  id INTEGER PRIMARY KEY,
  parent INTEGER,
  name TEXT NOT NULL,
  fold TEXT NOT NULL,
  folder INTEGER NOT NULL,
  size INTEGER NOT NULL DEFAULT 0,
  mtime INTEGER NOT NULL DEFAULT 0,
  added INTEGER NOT NULL,
  inode INTEGER,
  mime TEXT,
  starred INTEGER NOT NULL DEFAULT 0,
  color TEXT,
  emoji TEXT,
  trashed_at INTEGER,        -- only on the item that was trashed (its contents follow it)
  trashed_from INTEGER,      -- the folder it was in
  gone INTEGER NOT NULL DEFAULT 0,  -- in the trash, itself or inside a trashed folder
  opened_at INTEGER,
  dir_mtime INTEGER,         -- folders: the disk's mtime when last reconciled
  missing_since INTEGER,     -- not found on disk by the last look; dropped after a full scan
  added_by TEXT
);
CREATE INDEX IF NOT EXISTS node_parent ON node(parent, fold);
CREATE INDEX IF NOT EXISTS node_inode ON node(inode);
CREATE INDEX IF NOT EXISTS node_trash ON node(trashed_at) WHERE trashed_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS node_star ON node(starred) WHERE starred=1;
CREATE INDEX IF NOT EXISTS node_mtime ON node(mtime);
CREATE VIRTUAL TABLE IF NOT EXISTS node_name USING fts5(name, content='node', content_rowid='id', tokenize='trigram');
CREATE TRIGGER IF NOT EXISTS node_ai AFTER INSERT ON node BEGIN INSERT INTO node_name(rowid, name) VALUES (new.id, new.name); END;
CREATE TRIGGER IF NOT EXISTS node_ad AFTER DELETE ON node BEGIN INSERT INTO node_name(node_name, rowid, name) VALUES('delete', old.id, old.name); END;
CREATE TRIGGER IF NOT EXISTS node_au AFTER UPDATE OF name ON node BEGIN
  INSERT INTO node_name(node_name, rowid, name) VALUES('delete', old.id, old.name);
  INSERT INTO node_name(rowid, name) VALUES (new.id, new.name);
END;
-- P3: earlier versions (their content in .files/versions/<id>), comments, tags, the words inside files
CREATE TABLE IF NOT EXISTS version(id INTEGER PRIMARY KEY, node INTEGER NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, created_at INTEGER NOT NULL, by TEXT, keep INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS version_node ON version(node, created_at);
CREATE TABLE IF NOT EXISTS comment(id INTEGER PRIMARY KEY, node INTEGER NOT NULL, author TEXT NOT NULL, name TEXT NOT NULL, username TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS comment_node ON comment(node);
CREATE TABLE IF NOT EXISTS tag(node INTEGER NOT NULL, tag TEXT NOT NULL, fold TEXT NOT NULL, UNIQUE(node, fold));
CREATE INDEX IF NOT EXISTS tag_fold ON tag(fold);
CREATE VIRTUAL TABLE IF NOT EXISTS doc_text USING fts5(body, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS doc_seen(node INTEGER PRIMARY KEY, size INTEGER NOT NULL, mtime INTEGER NOT NULL, inode INTEGER);
CREATE TABLE IF NOT EXISTS upload(
  id TEXT PRIMARY KEY,
  parent INTEGER NOT NULL,
  dirs TEXT NOT NULL,         -- JSON array of folder names to make under parent
  name TEXT NOT NULL,
  size INTEGER NOT NULL,
  mtime INTEGER,
  chunk INTEGER NOT NULL,
  conflict TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  node INTEGER                -- once placed
);
CREATE TABLE IF NOT EXISTS upload_chunk(upload TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY(upload, n)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT);
";

/// Columns added after the first schema (`SCHEMA` only creates): `version.via`, the coding agent a
/// change came through (MCP, `src/mcp/`), so a version reads "Alice, through Claude Code".
fn upgrade(c: &Connection) -> Result<()> {
    if !c.prepare("SELECT 1 FROM pragma_table_info('version') WHERE name='via'")?.exists([])? {
        c.execute_batch("ALTER TABLE version ADD COLUMN via TEXT")?;
    }
    Ok(())
}

/// One person's drive.
pub struct Space {
    pub sub: String,
    pub username: String,
    /// `<users>/<username>`: My Drive is the person's whole folder on the NAS
    files: OwnedFd,
    /// `<users>/<username>/.files/trash`
    trash: OwnedFd,
    /// `<users>/<username>/.files/uploads`
    uploads: OwnedFd,
    /// how the drive folder is named on the NAS
    pub label: String,
    pub db: Mutex<Connection>,
    pub thumbs: PathBuf,
    /// tells open pages what changed (folder ids), as JSON
    pub events: broadcast::Sender<String>,
    /// one full scan at a time
    pub scanning: Mutex<()>,
    /// the top-level folders other OwnWing apps keep here (`Config::app_folders`)
    apps: names::AppFolders,
}

/// Opens `name` (one folder, right in `base`) without following a symlink: `RESOLVE_NO_SYMLINKS`
/// refuses one anywhere on the way, so a person who swaps `.files` (or `trash` in it) for a link to
/// someone else's never gets a handle on it.
fn open_dir_in(base: &OwnedFd, name: &str, flags: OFlags) -> std::io::Result<OwnedFd> {
    Ok(rustix::fs::openat2(
        base.as_fd(),
        name,
        flags | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )?)
}

/// Makes the folder `name` in `base` when it is missing (mode 0750: no one else on the NAS reads
/// it), then opens it; a symlink there is refused, never followed. `what` names it in errors.
fn make_dir_in(base: &OwnedFd, name: &str, what: &str) -> Result<OwnedFd> {
    let made = match rustix::fs::mkdirat(base, name, Mode::from_raw_mode(0o750)) {
        Ok(()) => true,
        Err(rustix::io::Errno::EXIST) => false,
        Err(e) => return Err(std::io::Error::from(e)).with_context(|| format!("make {what}")),
    };
    let refused = |e: std::io::Error| match e.raw_os_error() {
        Some(x) if x == rustix::io::Errno::LOOP.raw_os_error() || x == rustix::io::Errno::NOTDIR.raw_os_error() || x == rustix::io::Errno::XDEV.raw_os_error() => {
            refuse(409, t("files.err.linked_folder", "{what} on the server is a link or not a folder, so Files won't use it. Ask the owner to look at it.", &[("what", what.into())]))
        }
        _ => anyhow::Error::new(e).context(format!("open {what}")),
    };
    if made {
        // the umask may have trimmed the mode: set it on the folder just made, through a handle
        let fd = open_dir_in(base, name, OFlags::RDONLY).map_err(refused)?;
        let _ = rustix::fs::fchmod(&fd, Mode::from_raw_mode(0o750));
    }
    open_dir_in(base, name, OFlags::PATH).map_err(refused)
}

impl Space {
    /// Opens (and the first time makes) a person's space: `<users>/<username>/` with `.files/` in it, and
    /// `<data>/spaces/<sub>/`.
    pub fn open(cfg: &crate::config::Config, sub: &str, username: &str) -> Result<Space> {
        if !crate::ownwing_id::valid_sub(sub) {
            bail!("not a person's id");
        }
        if !names::valid_username(username) {
            bail!("not a username: {username:?}");
        }
        anyhow::ensure!(cfg.users_root.is_dir(), "the Users share isn't mounted at {}", cfg.users_root.display());
        // every folder below the share is made and opened through the handle of the one above it,
        // never by path: a symlink at `<username>`, `.files`, `trash` or `uploads` is refused
        let users = rustix::fs::open(&cfg.users_root, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())
            .with_context(|| format!("open {}", cfg.users_root.display()))?;
        let files = make_dir_in(&users, username, &format!("{username}/"))?;
        let own = make_dir_in(&files, ".files", &format!("{username}/.files"))?;
        let trash = make_dir_in(&own, "trash", &format!("{username}/.files/trash"))?;
        let uploads = make_dir_in(&own, "uploads", &format!("{username}/.files/uploads"))?;
        let data = cfg.data.join("spaces").join(sub);
        std::fs::create_dir_all(data.join("thumbs"))?;
        // a space belongs to one username for good (OwnWing ID never reuses or renames them)
        let marker = data.join("username");
        match std::fs::read_to_string(&marker) {
            Ok(u) if u.trim() != username => bail!("this space belongs to {}, not {username}", u.trim()),
            Ok(_) => {}
            Err(_) => std::fs::write(&marker, username)?,
        }
        let c = Connection::open(data.join("index.db"))?;
        c.busy_timeout(std::time::Duration::from_secs(10))?;
        c.execute_batch(SCHEMA)?;
        upgrade(&c)?;
        c.execute_batch(crate::ai::SCHEMA)?;
        let st = rustix::fs::fstat(&files)?;
        c.execute(
            "INSERT OR IGNORE INTO node(id, parent, name, fold, folder, added, inode, mtime) VALUES(?1, NULL, '', '', 1, ?2, ?3, ?4)",
            params![ROOT, now_ms(), st.st_ino as i64, mtime_ms(&st)],
        )?;
        // My Drive moved (it was <username>/Files until 2026-11-30): what is at the top is matched
        // again by name on the next look, so items, stars and ids that are still there are kept
        c.execute("UPDATE node SET inode=?2, dir_mtime=NULL WHERE id=?1 AND inode IS NOT ?2", params![ROOT, st.st_ino as i64])?;
        let (tx, _) = broadcast::channel(64);
        Ok(Space {
            sub: sub.to_string(),
            username: username.to_string(),
            files,
            trash,
            uploads,
            label: format!("{}/{username}", cfg.users_label.trim_end_matches('/')),
            db: Mutex::new(c),
            thumbs: data.join("thumbs"),
            events: tx,
            scanning: Mutex::new(()),
            apps: cfg.app_folders.clone(),
        })
    }

    /// The family space (P2, `tools/agent/design/drive.md` § 3): `<users>/_family/Files/`, its trash and
    /// uploads in `.files/` inside it like a person's, its index in `<data>/spaces/_family/`. It
    /// belongs to no one: everyone in the family reaches it through `share::View` as an editor, and
    /// no app keeps a folder in it.
    pub fn open_family(cfg: &crate::config::Config) -> Result<Space> {
        anyhow::ensure!(cfg.users_root.is_dir(), "the Users share isn't mounted at {}", cfg.users_root.display());
        let users = rustix::fs::open(&cfg.users_root, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())
            .with_context(|| format!("open {}", cfg.users_root.display()))?;
        let family = make_dir_in(&users, FAMILY, &format!("{FAMILY}/"))?;
        let files = make_dir_in(&family, "Files", &format!("{FAMILY}/Files"))?;
        let own = make_dir_in(&files, ".files", &format!("{FAMILY}/Files/.files"))?;
        let trash = make_dir_in(&own, "trash", &format!("{FAMILY}/Files/.files/trash"))?;
        let uploads = make_dir_in(&own, "uploads", &format!("{FAMILY}/Files/.files/uploads"))?;
        let data = cfg.data.join("spaces").join(FAMILY);
        std::fs::create_dir_all(data.join("thumbs"))?;
        let c = Connection::open(data.join("index.db"))?;
        c.busy_timeout(std::time::Duration::from_secs(10))?;
        c.execute_batch(SCHEMA)?;
        upgrade(&c)?;
        c.execute_batch(crate::ai::SCHEMA)?;
        let st = rustix::fs::fstat(&files)?;
        c.execute(
            "INSERT OR IGNORE INTO node(id, parent, name, fold, folder, added, inode, mtime) VALUES(?1, NULL, '', '', 1, ?2, ?3, ?4)",
            params![ROOT, now_ms(), st.st_ino as i64, mtime_ms(&st)],
        )?;
        let (tx, _) = broadcast::channel(64);
        Ok(Space {
            sub: FAMILY.to_string(),
            username: FAMILY.to_string(),
            files,
            trash,
            uploads,
            label: format!("{}/{FAMILY}/Files", cfg.users_label.trim_end_matches('/')),
            db: Mutex::new(c),
            thumbs: data.join("thumbs"),
            events: tx,
            scanning: Mutex::new(()),
            apps: names::AppFolders::none(),
        })
    }

    pub fn base(&self, b: Base) -> &OwnedFd {
        match b {
            Base::Files => &self.files,
            Base::Trash => &self.trash,
        }
    }

    pub fn uploads_dir(&self) -> &OwnedFd {
        &self.uploads
    }

    /// `<username>/.files/versions` (P3), made on first use, never through a symlink.
    pub fn versions_dir(&self) -> Result<OwnedFd> {
        let own = make_dir_in(&self.files, ".files", &format!("{}/.files", self.username))?;
        make_dir_in(&own, "versions", &format!("{}/.files/versions", self.username))
    }

    /// Tells this person's open pages that these folders changed.
    pub fn changed(&self, folders: &[i64]) {
        let mut f: Vec<i64> = folders.to_vec();
        f.sort_unstable();
        f.dedup();
        let _ = self.events.send(serde_json::json!({ "type": "changed", "folders": f }).to_string());
    }

    // ---------- reaching files: always beneath a base handle ----------

    /// Opens `rel` beneath `base`; the kernel refuses anything that leaves it.
    pub fn open_at(&self, base: Base, rel: &str, flags: OFlags) -> std::io::Result<OwnedFd> {
        open_beneath(self.base(base), rel, flags)
    }

    /// The node's location: its base and its path below it.
    pub fn locate(&self, c: &Connection, id: i64) -> Result<(Base, String)> {
        crate::vault::check(c, id)?;
        let mut parts: Vec<String> = Vec::new();
        let mut cur = id;
        for _ in 0..4096 {
            let (parent, name, trashed): (Option<i64>, String, Option<i64>) =
                c.query_row("SELECT parent, name, trashed_at FROM node WHERE id=?1", [cur], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?.ok_or_else(not_found)?;
            if trashed.is_some() {
                // a trashed item lives in the trash as its id
                parts.push(cur.to_string());
                parts.reverse();
                return Ok((Base::Trash, parts.join("/")));
            }
            match parent {
                None => {
                    parts.reverse();
                    return Ok((Base::Files, parts.join("/")));
                }
                Some(p) => {
                    parts.push(name);
                    cur = p;
                }
            }
        }
        Err(anyhow!("folder chain too deep"))
    }

    /// Opens a node's folder (to make, rename or list things in it).
    pub fn open_folder(&self, c: &Connection, id: i64) -> Result<OwnedFd> {
        let (b, rel) = self.locate(c, id)?;
        self.open_at(b, &rel, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC).map_err(|e| io_refusal(e, "That folder"))
    }

    /// Opens a node's folder to read what is in it.
    pub fn read_folder(&self, c: &Connection, id: i64) -> Result<OwnedFd> {
        let (b, rel) = self.locate(c, id)?;
        self.open_at(b, &rel, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC).map_err(|e| io_refusal(e, "That folder"))
    }

    /// Opens a node's file to read.
    pub fn open_file(&self, c: &Connection, id: i64) -> Result<std::fs::File> {
        let (b, rel) = self.locate(c, id)?;
        let fd = self.open_at(b, &rel, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC).map_err(|e| io_refusal(e, "That file"))?;
        let st = rustix::fs::fstat(&fd)?;
        if rustix::fs::FileType::from_raw_mode(st.st_mode) != rustix::fs::FileType::RegularFile {
            return Err(refuse(400, t("files.err.that_isn_t_a_file", "That isn't a file.", &[])));
        }
        Ok(std::fs::File::from(fd))
    }

    // ---------- the index ----------

    pub fn node(&self, c: &Connection, id: i64) -> Result<Node> {
        let mut n = c.query_row(&format!("SELECT {NODE_COLS} FROM node WHERE id=?1 AND missing_since IS NULL"), [id], node_of).optional()?.ok_or_else(not_found)?;
        crate::vault::check(c, id)?;
        self.tag(c, &mut n);
        Ok(n)
    }

    /// The other OwnWing app whose top-level folder holds `id` (itself or inside it).
    pub fn app_of(&self, c: &Connection, id: i64) -> Option<&names::AppFolder> {
        let (top, folder): (i64, bool) = c
            .query_row(
                "WITH RECURSIVE up(id, parent) AS (SELECT id, parent FROM node WHERE id=?1 UNION ALL SELECT n.id, n.parent FROM node n JOIN up ON n.id = up.parent)
                 SELECT up.id, n.folder FROM up JOIN node n ON n.id = up.id WHERE up.parent = ?2 LIMIT 1",
                params![id, ROOT],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        if !folder {
            return None;
        }
        let name: String = c.query_row("SELECT name FROM node WHERE id=?1", [top], |r| r.get(0)).ok()?;
        self.apps.of(&name)
    }

    /// Marks a node that sits in another app's folder (not in the trash: the trash is Files' own).
    pub fn tag(&self, c: &Connection, n: &mut Node) {
        n.tags = crate::tags::of(c, &[n.id]).remove(&n.id).unwrap_or_default();
        n.vault = crate::vault::id(c) == Some(n.id);
        if n.trashed_at.is_some() || n.parent.is_none() {
            return;
        }
        if let Some(a) = self.app_of(c, n.id) {
            n.app = Some(a.app.clone());
            n.readonly = a.readonly;
        }
    }

    /// Marks a list of nodes, one lookup per parent folder.
    pub fn tag_all(&self, c: &Connection, nodes: &mut [Node]) {
        let mut tags = crate::tags::of(c, &nodes.iter().map(|n| n.id).collect::<Vec<_>>());
        let vault = crate::vault::id(c);
        for n in nodes.iter_mut() {
            n.tags = tags.remove(&n.id).unwrap_or_default();
            n.vault = vault == Some(n.id);
        }
        let mut by_parent: std::collections::HashMap<i64, Option<&names::AppFolder>> = std::collections::HashMap::new();
        for n in nodes.iter_mut() {
            let Some(p) = n.parent.filter(|_| n.trashed_at.is_none()) else { continue };
            let found = if p == ROOT {
                if n.folder { self.apps.of(&n.name) } else { None }
            } else {
                *by_parent.entry(p).or_insert_with(|| self.app_of(c, p))
            };
            if let Some(a) = found {
                n.app = Some(a.app.clone());
                n.readonly = a.readonly;
            }
        }
    }

    /// Refuses to change anything in a read-only app folder: Files only reads it.
    pub fn writable(&self, c: &Connection, id: i64) -> Result<()> {
        if id != ROOT && let Some(a) = self.app_of(c, id).filter(|a| a.readonly) {
            return Err(refuse(403, t("files.err.app_folder_read_only", "The {folder} folder is managed by its app: you can open and download its files, but not change them in Files.", &[("folder", a.name.as_str().into())])));
        }
        Ok(())
    }

    /// Refuses to rename, move or trash an app's own top-level folder (`Photos`, an extension's):
    /// the app reads it by that path. What is inside a folder that isn't read-only stays free to change.
    pub fn not_app_root(&self, n: &Node) -> Result<()> {
        if n.vault {
            return Err(refuse(403, t("files.err.vault_kept", "The Vault keeps its place at the top of My Drive.", &[])));
        }
        if n.parent == Some(ROOT) && n.folder && let Some(a) = self.apps.of(&n.name) {
            return Err(refuse(
                403,
                if a.app == "photos" {
                    t("files.err.photos_folder_kept", "The {folder} folder holds the Photos library: it keeps its name and place.", &[("folder", n.name.as_str().into())])
                } else {
                    t("files.err.app_folder_kept_by_its_app", "The {folder} folder belongs to its app: it keeps its name and place.", &[("folder", n.name.as_str().into())])
                },
            ));
        }
        Ok(())
    }

    /// A name something may take at My Drive's top level: not hidden there, and not the name of an
    /// app folder an extension makes itself (Photos' library may be made here too).
    pub fn top_name_ok(&self, parent: i64, name: &str) -> Result<()> {
        if parent != ROOT {
            return Ok(());
        }
        if names::hidden_at_top(name) {
            return Err(refuse(400, t("files.err.names_starting_with_or_are_kept_for_the", "Names starting with . # or @ are kept for the server at the top of My Drive; put it in a folder.", &[])));
        }
        if self.apps.of(name).is_some_and(|a| a.app != "photos") {
            return Err(refuse(409, t("files.err.kept_for_an_app", "\"{name}\" is kept for an app's own folder.", &[("name", name.into())])));
        }
        Ok(())
    }

    /// A folder that is in the drive (not trashed), or a refusal.
    pub fn live_folder(&self, c: &Connection, id: i64) -> Result<Node> {
        let gone: bool = c.query_row("SELECT gone FROM node WHERE id=?1 AND missing_since IS NULL", [id], |r| r.get(0)).optional()?.ok_or_else(not_found)?;
        let n = self.node(c, id)?;
        if !n.folder {
            return Err(refuse(400, t("files.err.that_isn_t_a_folder", "That isn't a folder.", &[])));
        }
        if gone {
            return Err(refuse(409, t("files.err.that_folder_is_in_the_trash", "That folder is in the trash.", &[])));
        }
        Ok(n)
    }

    pub fn is_gone(&self, c: &Connection, id: i64) -> Result<bool> {
        Ok(c.query_row("SELECT gone FROM node WHERE id=?1", [id], |r| r.get(0)).optional()?.unwrap_or(true))
    }

    /// The folders from the root down to `id` (the root first, named "My Drive").
    pub fn path(&self, c: &Connection, id: i64) -> Result<Vec<(i64, String)>> {
        let mut out = vec![];
        let mut cur = Some(id);
        while let Some(i) = cur {
            let (p, name): (Option<i64>, String) = c.query_row("SELECT parent, name FROM node WHERE id=?1", [i], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(not_found)?;
            out.push((i, if p.is_none() { "My Drive".to_string() } else { name }));
            cur = p;
            if out.len() > 4096 {
                bail!("folder chain too deep");
            }
        }
        out.reverse();
        Ok(out)
    }

    /// Whether `id` is `ancestor` or inside it.
    pub fn is_within(&self, c: &Connection, id: i64, ancestor: i64) -> Result<bool> {
        Ok(self.path(c, id)?.iter().any(|(i, _)| *i == ancestor))
    }

    /// A name taken in a folder (ignoring case), by anything but `except`.
    pub fn taken(&self, c: &Connection, dir: &OwnedFd, parent: i64, name: &str, except: Option<i64>) -> Result<bool> {
        let in_index: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM node WHERE parent=?1 AND fold=?2 AND trashed_at IS NULL AND missing_since IS NULL AND id != ?3)",
            params![parent, names::fold(name), except.unwrap_or(-1)],
            |r| r.get(0),
        )?;
        // the disk may hold a name the index hasn't seen yet
        let on_disk = except.is_none() && rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).is_ok();
        Ok(in_index || on_disk)
    }

    /// `name`, or "name (2)"… — the first that is free in the folder.
    pub fn free_name(&self, c: &Connection, dir: &OwnedFd, parent: i64, name: &str, folder: bool) -> Result<String> {
        if !self.taken(c, dir, parent, name, None)? {
            return Ok(name.to_string());
        }
        for n in 2..10_000 {
            let cand = names::numbered(name, n, folder);
            if !self.taken(c, dir, parent, &cand, None)? {
                return Ok(cand);
            }
        }
        Err(refuse(409, t("files.err.too_many_items_with_that_name_here", "Too many items with that name here.", &[])))
    }

    /// Adds what the disk has at `name` in `dir` to the index under `parent`.
    pub fn insert_from_disk(&self, c: &Connection, dir: &OwnedFd, parent: i64, name: &str, by: Option<&str>) -> Result<i64> {
        let st = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        let folder = rustix::fs::FileType::from_raw_mode(st.st_mode) == rustix::fs::FileType::Directory;
        c.execute(
            "INSERT INTO node(parent, name, fold, folder, size, mtime, added, inode, mime, added_by, dir_mtime) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                parent,
                name,
                names::fold(name),
                folder,
                if folder { 0 } else { st.st_size },
                mtime_ms(&st),
                now_ms(),
                st.st_ino as i64,
                if folder { None } else { Some(mime_of(name)) },
                by,
                if folder { Some(mtime_ms(&st)) } else { None }
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Records a folder's current disk mtime after Files changed it (so it isn't rescanned for that).
    pub fn touch_folder(&self, c: &Connection, id: i64) {
        if let Ok(fd) = self.open_folder(c, id)
            && let Ok(st) = rustix::fs::fstat(&fd)
        {
            let _ = c.execute("UPDATE node SET dir_mtime=?2 WHERE id=?1", params![id, mtime_ms(&st)]);
        }
    }

    /// Bytes in the drive and in the trash.
    pub fn usage(&self, c: &Connection) -> Result<(i64, i64)> {
        Ok(c.query_row(
            "SELECT COALESCE(SUM(CASE WHEN gone=0 THEN size END),0), COALESCE(SUM(CASE WHEN gone=1 THEN size END),0) FROM node WHERE folder=0 AND missing_since IS NULL",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// Free and total bytes on the disk that holds the drive.
    pub fn disk(&self) -> (u64, u64) {
        match rustix::fs::fstatvfs(&self.uploads) {
            Ok(v) => (v.f_bavail * v.f_frsize, v.f_blocks * v.f_frsize),
            Err(_) => (0, 0),
        }
    }
}

/// `openat2(base, rel, RESOLVE_BENEATH | RESOLVE_NO_MAGICLINKS)`; "" opens the base itself.
pub fn open_beneath(base: &OwnedFd, rel: &str, flags: OFlags) -> std::io::Result<OwnedFd> {
    let rel = if rel.is_empty() { "." } else { rel };
    Ok(rustix::fs::openat2(base.as_fd(), rel, flags | OFlags::CLOEXEC, Mode::empty(), ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS)?)
}

pub fn mtime_ms(st: &rustix::fs::Stat) -> i64 {
    st.st_mtime as i64 * 1000 + st.st_mtime_nsec as i64 / 1_000_000
}

/// A filesystem error as something to tell people.
pub fn io_refusal(e: std::io::Error, what: &str) -> anyhow::Error {
    match e.raw_os_error() {
        Some(libc_enoent) if libc_enoent == rustix::io::Errno::NOENT.raw_os_error() => refuse(404, t("files.err.what_not_here", "{what} isn't here any more.", &[("what", what.into())])),
        Some(x) if x == rustix::io::Errno::XDEV.raw_os_error() || x == rustix::io::Errno::LOOP.raw_os_error() => refuse(403, t("files.err.what_outside_drive", "{what} leads outside your drive.", &[("what", what.into())])),
        Some(x) if x == rustix::io::Errno::ACCESS.raw_os_error() || x == rustix::io::Errno::PERM.raw_os_error() => refuse(403, t("files.err.what_permissions", "{what} can't be opened (permissions on the NAS).", &[("what", what.into())])),
        Some(x) if x == rustix::io::Errno::NOTDIR.raw_os_error() => refuse(409, t("files.err.what_changed", "{what} changed on the server; reload.", &[("what", what.into())])),
        _ => anyhow::Error::new(e).context(format!("{what}")),
    }
}

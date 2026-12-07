//! Where calendars live: plain `.ics` files in `<users>/<owner>/Calendar/<slug>/` (the family's
//! owner is `_family`), each collection's settings in its `.collection.json`, and an index per
//! owner (`<data>/index/<owner>.db`: dates for ranges, revisions for sync tokens, words for search)
//! that follows the files: a file changed on disk is read again the next time its collection is.
//! The server's own `calendar.db` keeps what no file holds: people, grants, who hid what, settings,
//! invitations.
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::Digest;

use crate::ical;
use crate::model;
use crate::nofollow;

pub const FAMILY: &str = "_family";
/// The folder in a person's own where their calendars and lists are.
const HOME: &str = "Calendar";

/// A refusal the API words for people (status, message id, English).
#[derive(Debug)]
pub struct Refusal(pub u16, pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.0, self.1)
    }
}
impl std::error::Error for Refusal {}

pub fn refuse(code: u16, msg: String) -> anyhow::Error {
    anyhow::Error::new(Refusal(code, msg))
}

/// Who is asking: from a session (the web, the phone) or an app password (DAV).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Who {
    pub sub: String,
    pub username: String,
    pub name: String,
    /// may have calendars of their own (scope `calendar`, `reminders`, or an app password's)
    pub own: bool,
    /// may change things (a read-only app password can't)
    pub write: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Editor,
    Owner,
}

/// A collection's settings (`.collection.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Meta {
    pub name: String,
    pub color: String,
    /// `events` or `reminders`
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// `local` or `subscription`
    #[serde(default = "local")]
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    /// a subscription's last fetch (ms)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched: Option<i64>,
}

fn local() -> String {
    "local".into()
}

/// A collection someone can see, and what they may do with it.
#[derive(Clone, Debug)]
pub struct Coll {
    pub owner: String,
    pub slug: String,
    pub meta: Meta,
    pub role: Role,
    pub rev: i64,
    pub count: i64,
}

impl Coll {
    pub fn id(&self) -> String {
        format!("{}/{}", self.owner, self.slug)
    }
    pub fn writable(&self) -> bool {
        self.role >= Role::Editor && self.meta.source == "local"
    }
    pub fn family(&self) -> bool {
        self.owner == FAMILY
    }
    pub fn components(&self) -> Vec<String> {
        vec![if self.meta.kind == "reminders" { "VTODO" } else { "VEVENT" }.to_string()]
    }
}

/// One object's row in the index.
#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub etag: String,
    pub comp: String,
}

/// A safe slug or object name: `[A-Za-z0-9._@+=-]`, not starting with a dot.
pub fn safe_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 200 && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._@+=-".contains(&b))
}

pub fn safe_user(s: &str) -> bool {
    s == FAMILY || (!s.is_empty() && s.len() <= 64 && !s.starts_with(['.', '_']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
}

pub fn random_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random bytes");
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]).to_ascii_uppercase()
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn etag_of(data: &[u8]) -> String {
    let h = sha2::Sha256::digest(data);
    format!("\"{}\"", h.iter().take(10).map(|b| format!("{b:02x}")).collect::<String>())
}

const SERVER_SCHEMA: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS person(sub TEXT PRIMARY KEY, username TEXT NOT NULL, name TEXT NOT NULL, seen_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS grants(owner TEXT NOT NULL, slug TEXT NOT NULL, kind TEXT NOT NULL, sub TEXT NOT NULL, role TEXT NOT NULL, PRIMARY KEY(owner, slug, kind, sub));
CREATE TABLE IF NOT EXISTS hidden(sub TEXT NOT NULL, owner TEXT NOT NULL, slug TEXT NOT NULL, PRIMARY KEY(sub, owner, slug));
CREATE TABLE IF NOT EXISTS settings(sub TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS invite(owner TEXT NOT NULL, slug TEXT NOT NULL, name TEXT NOT NULL, sub TEXT NOT NULL, status TEXT NOT NULL, PRIMARY KEY(owner, slug, name, sub));
CREATE INDEX IF NOT EXISTS invite_sub ON invite(sub);
";

const INDEX_SCHEMA: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS obj(slug TEXT NOT NULL, name TEXT NOT NULL, etag TEXT NOT NULL, mtime INTEGER NOT NULL, size INTEGER NOT NULL,
  uid TEXT NOT NULL, comp TEXT NOT NULL, summary TEXT NOT NULL, location TEXT NOT NULL, notes TEXT NOT NULL,
  start INTEGER, until INTEGER, rev INTEGER NOT NULL, PRIMARY KEY(slug, name));
CREATE INDEX IF NOT EXISTS obj_uid ON obj(slug, uid);
CREATE TABLE IF NOT EXISTS gone(slug TEXT NOT NULL, name TEXT NOT NULL, rev INTEGER NOT NULL, PRIMARY KEY(slug, name));
CREATE TABLE IF NOT EXISTS coll(slug TEXT PRIMARY KEY, rev INTEGER NOT NULL, min_rev INTEGER NOT NULL DEFAULT 0);
";

pub struct Store {
    pub users: PathBuf,
    pub data: PathBuf,
    db: Mutex<Connection>,
    indexes: Mutex<HashMap<String, Arc<Mutex<Connection>>>>,
    /// (owner, slug, object name; the name empty when the collection itself changed): what the MCP
    /// server's subscriptions are told
    pub changes: tokio::sync::broadcast::Sender<(String, String, String)>,
}

impl Store {
    pub fn open(users: &Path, data: &Path) -> Result<Self> {
        std::fs::create_dir_all(data.join("index")).with_context(|| format!("{}", data.display()))?;
        let c = Connection::open(data.join("calendar.db"))?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(SERVER_SCHEMA)?;
        Ok(Store { users: users.into(), data: data.into(), db: Mutex::new(c), indexes: Mutex::new(HashMap::new()), changes: tokio::sync::broadcast::channel(256).0 })
    }

    pub fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    fn index(&self, owner: &str) -> Result<Arc<Mutex<Connection>>> {
        let mut m = self.indexes.lock().unwrap();
        if let Some(c) = m.get(owner) {
            return Ok(c.clone());
        }
        let c = Connection::open(self.data.join("index").join(format!("{owner}.db")))?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(INDEX_SCHEMA)?;
        let c = Arc::new(Mutex::new(c));
        m.insert(owner.into(), c.clone());
        Ok(c)
    }

    /// `<users>/<owner>`, the person's own folder (made when `create`). It is the stack's, never a
    /// person's to replace; everything below it is reached by handles that never follow a link
    /// (`nofollow`), so a link someone makes in their folder can't lead to another person's files.
    fn owner_dir(&self, owner: &str, create: bool) -> std::io::Result<OwnedFd> {
        let d = self.users.join(owner);
        if create {
            std::fs::create_dir_all(&d)?;
        }
        Ok(std::fs::File::open(d)?.into())
    }

    /// `<users>/<owner>/Calendar`.
    fn home(&self, owner: &str, create: bool) -> std::io::Result<OwnedFd> {
        nofollow::dir_in(self.owner_dir(owner, create)?, HOME, create)
    }

    /// `<users>/<owner>/Calendar/<slug>`.
    fn dir(&self, owner: &str, slug: &str, create: bool) -> std::io::Result<OwnedFd> {
        nofollow::dir_in(self.home(owner, create)?, slug, create)
    }

    fn home_exists(&self, owner: &str) -> bool {
        self.owner_dir(owner, false).is_ok_and(|d| nofollow::exists(d, HOME))
    }

    // ---------- people ----------

    /// Remembers someone who signed in (names on shared things, the people to invite).
    pub fn seen(&self, w: &Who) -> Result<()> {
        self.db().execute(
            "INSERT INTO person(sub, username, name, seen_at) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(sub) DO UPDATE SET username=?2, name=CASE WHEN ?3 = '' THEN name ELSE ?3 END, seen_at=?4",
            params![w.sub, w.username, w.name, now_ms()],
        )?;
        Ok(())
    }

    pub fn people(&self) -> Result<Vec<(String, String, String)>> {
        let db = self.db();
        let mut st = db.prepare("SELECT sub, username, name FROM person ORDER BY name COLLATE NOCASE")?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn person_by_sub(&self, sub: &str) -> Option<(String, String)> {
        self.db().query_row("SELECT username, name FROM person WHERE sub=?1", [sub], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
    }

    pub fn person_by_username(&self, u: &str) -> Option<(String, String)> {
        self.db().query_row("SELECT sub, name FROM person WHERE username=?1", [u], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
    }

    // ---------- collections ----------

    fn read_meta(&self, owner: &str, slug: &str) -> Option<Meta> {
        let t = nofollow::read(self.dir(owner, slug, false).ok()?, ".collection.json").ok()?;
        serde_json::from_slice(&t).ok()
    }

    fn write_meta(&self, owner: &str, slug: &str, m: &Meta) -> Result<()> {
        let d = self.dir(owner, slug, true)?;
        Ok(nofollow::write_atomic(d, ".collection.json", serde_json::to_string_pretty(m)?.as_bytes())?)
    }

    /// The person's own first calendar and list, and the family's, on first use.
    pub fn ensure_defaults(&self, w: &Who) -> Result<()> {
        if w.own && !self.home_exists(&w.username) {
            self.write_meta(&w.username, "calendar", &Meta { name: "Calendar".into(), color: "#0a84ff".into(), kind: "events".into(), source: local(), ..Default::default() })?;
            self.write_meta(&w.username, "reminders", &Meta { name: "Reminders".into(), color: "#ff9f0a".into(), kind: "reminders".into(), icon: Some("list".into()), source: local(), ..Default::default() })?;
        }
        if !self.home_exists(FAMILY) {
            self.write_meta(FAMILY, "family", &Meta { name: "Family".into(), color: "#ff375f".into(), kind: "events".into(), source: local(), ..Default::default() })?;
            self.write_meta(FAMILY, "family-list", &Meta { name: "Family".into(), color: "#bf5af2".into(), kind: "reminders".into(), icon: Some("house".into()), source: local(), ..Default::default() })?;
        }
        Ok(())
    }

    fn slugs(&self, owner: &str) -> Vec<String> {
        let Ok(home) = self.home(owner, false) else { return vec![] };
        let Ok(entries) = nofollow::list(&home) else { return vec![] };
        let mut v: Vec<String> = entries
            .into_iter()
            .filter(|e| e.dir && safe_name(&e.name))
            .filter(|e| nofollow::dir_in(&home, &e.name, false).is_ok_and(|d| nofollow::is_file(d, ".collection.json")))
            .map(|e| e.name)
            .collect();
        v.sort();
        v
    }

    /// What `w` may do with `owner/slug`, if anything.
    pub fn role(&self, w: &Who, owner: &str, slug: &str) -> Option<Role> {
        if owner == w.username && w.own {
            return Some(Role::Owner);
        }
        if owner == FAMILY {
            return Some(if w.own { Role::Editor } else { Role::Viewer });
        }
        let db = self.db();
        let mut st = db.prepare("SELECT role FROM grants WHERE owner=?1 AND slug=?2 AND ((kind='person' AND sub=?3) OR (kind='family' AND ?4))").ok()?;
        let roles: Vec<String> = st.query_map(params![owner, slug, w.sub, w.own], |r| r.get(0)).ok()?.filter_map(|r| r.ok()).collect();
        roles.iter().map(|r| if r == "editor" { Role::Editor } else { Role::Viewer }).max()
    }

    /// One collection `w` can see.
    pub fn coll(&self, w: &Who, owner: &str, slug: &str) -> Result<Coll> {
        let not_here = || refuse(404, crate::lang::t("calendar.err.no_calendar", "That calendar isn't here.", &[]));
        if !safe_user(owner) || !safe_name(slug) {
            return Err(not_here());
        }
        let role = self.role(w, owner, slug).ok_or_else(not_here)?;
        let meta = self.read_meta(owner, slug).ok_or_else(not_here)?;
        let (rev, count) = self.refresh(owner, slug, &meta.kind)?;
        Ok(Coll { owner: owner.into(), slug: slug.into(), meta, role, rev, count })
    }

    /// A collection as its owner sees it: for the server's own writes (an invitation's answer, a
    /// subscription's refresh).
    pub fn coll_as_owner(&self, owner: &str, slug: &str) -> Result<Coll> {
        if !safe_user(owner) || !safe_name(slug) {
            bail!(refuse(404, crate::lang::t("calendar.err.no_calendar", "That calendar isn't here.", &[])));
        }
        let meta = self.read_meta(owner, slug).ok_or_else(|| refuse(404, crate::lang::t("calendar.err.no_calendar", "That calendar isn't here.", &[])))?;
        let (rev, count) = self.refresh(owner, slug, &meta.kind)?;
        Ok(Coll { owner: owner.into(), slug: slug.into(), meta, role: Role::Owner, rev, count })
    }

    /// Every subscription, for the refresh loop.
    pub fn subscriptions(&self) -> Vec<Coll> {
        let Ok(rd) = std::fs::read_dir(&self.users) else { return vec![] };
        let mut out = Vec::new();
        for e in rd.flatten() {
            let Ok(owner) = e.file_name().into_string() else { continue };
            if !safe_user(&owner) {
                continue;
            }
            for s in self.slugs(&owner) {
                if self.read_meta(&owner, &s).is_some_and(|m| m.source == "subscription")
                    && let Ok(c) = self.coll_as_owner(&owner, &s)
                {
                    out.push(c);
                }
            }
        }
        out
    }

    /// Writes an object whatever the collection's role (a subscription's own content).
    pub fn write_as_server(&self, c: &Coll, name: &str, data: &[u8]) -> Result<()> {
        let mut c = c.clone();
        c.meta.source = "local".into();
        c.role = Role::Owner;
        self.write(&c, name, data, None).map(|_| ())
    }

    /// Every collection `w` can see: their own, the family's, those shared with them.
    pub fn colls(&self, w: &Who) -> Result<Vec<Coll>> {
        let mut out = Vec::new();
        let mut owners: Vec<(String, String)> = Vec::new();
        if w.own {
            owners.extend(self.slugs(&w.username).into_iter().map(|s| (w.username.clone(), s)));
        }
        owners.extend(self.slugs(FAMILY).into_iter().map(|s| (FAMILY.to_string(), s)));
        {
            let db = self.db();
            let mut st = db.prepare("SELECT DISTINCT owner, slug FROM grants WHERE (kind='person' AND sub=?1) OR (kind='family' AND ?2)")?;
            let shared: Vec<(String, String)> = st.query_map(params![w.sub, w.own], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            owners.extend(shared.into_iter().filter(|(o, _)| o != &w.username));
        }
        for (o, s) in owners {
            if let Ok(c) = self.coll(w, &o, &s) {
                out.push(c);
            }
        }
        Ok(out)
    }

    pub fn create_coll(&self, w: &Who, family: bool, slug: Option<&str>, meta: Meta) -> Result<Coll> {
        if !w.own || !w.write {
            bail!(refuse(403, crate::lang::t("calendar.err.not_yours", "You can't change this.", &[])));
        }
        let owner = if family { FAMILY.to_string() } else { w.username.clone() };
        let slug = match slug {
            Some(s) => s.to_string(),
            None => slugify(&meta.name, &self.slugs(&owner)),
        };
        if !safe_name(&slug) {
            bail!(refuse(400, crate::lang::t("calendar.err.bad_name", "That name can't be used here.", &[])));
        }
        if self.home(&owner, false).is_ok_and(|h| nofollow::exists(h, &slug)) {
            bail!(refuse(409, crate::lang::t("calendar.err.taken", "A calendar with that name exists already.", &[])));
        }
        self.write_meta(&owner, &slug, &meta)?;
        self.coll(w, &owner, &slug)
    }

    pub fn update_meta(&self, c: &Coll, f: impl FnOnce(&mut Meta)) -> Result<Meta> {
        let mut m = c.meta.clone();
        f(&mut m);
        self.write_meta(&c.owner, &c.slug, &m)?;
        self.bump(&c.owner, &c.slug)?;
        let _ = self.changes.send((c.owner.clone(), c.slug.clone(), String::new()));
        Ok(m)
    }

    /// Deletes a collection and its files (the owner; the family's by any editor).
    pub fn delete_coll(&self, c: &Coll) -> Result<()> {
        nofollow::remove_tree(self.home(&c.owner, false)?, &c.slug).with_context(|| format!("{}/{}", c.owner, c.slug))?;
        let idx = self.index(&c.owner)?;
        let idx = idx.lock().unwrap();
        idx.execute("DELETE FROM obj WHERE slug=?1", [&c.slug])?;
        idx.execute("DELETE FROM gone WHERE slug=?1", [&c.slug])?;
        idx.execute("DELETE FROM coll WHERE slug=?1", [&c.slug])?;
        let db = self.db();
        for t in ["grants", "hidden", "invite"] {
            db.execute(&format!("DELETE FROM {t} WHERE owner=?1 AND slug=?2"), params![c.owner, c.slug])?;
        }
        let _ = self.changes.send((c.owner.clone(), c.slug.clone(), String::new()));
        Ok(())
    }

    pub fn grants(&self, owner: &str, slug: &str) -> Result<Vec<(String, String, String)>> {
        let db = self.db();
        let mut st = db.prepare("SELECT kind, sub, role FROM grants WHERE owner=?1 AND slug=?2 ORDER BY kind, sub")?;
        let v = st.query_map(params![owner, slug], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn set_grants(&self, owner: &str, slug: &str, g: &[(String, String, String)]) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("DELETE FROM grants WHERE owner=?1 AND slug=?2", params![owner, slug])?;
        for (k, s, r) in g {
            tx.execute("INSERT OR REPLACE INTO grants(owner, slug, kind, sub, role) VALUES(?1, ?2, ?3, ?4, ?5)", params![owner, slug, k, s, r])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Someone leaves a calendar shared with them.
    pub fn leave(&self, w: &Who, owner: &str, slug: &str) -> Result<()> {
        self.db().execute("DELETE FROM grants WHERE owner=?1 AND slug=?2 AND kind='person' AND sub=?3", params![owner, slug, w.sub])?;
        self.set_hidden(w, owner, slug, true)
    }

    pub fn hidden(&self, w: &Who) -> Result<Vec<String>> {
        let db = self.db();
        let mut st = db.prepare("SELECT CASE WHEN slug = '' THEN owner ELSE owner || '/' || slug END FROM hidden WHERE sub=?1")?;
        let v = st.query_map([&w.sub], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn set_hidden(&self, w: &Who, owner: &str, slug: &str, hide: bool) -> Result<()> {
        let db = self.db();
        if hide {
            db.execute("INSERT OR IGNORE INTO hidden(sub, owner, slug) VALUES(?1, ?2, ?3)", params![w.sub, owner, slug])?;
        } else {
            db.execute("DELETE FROM hidden WHERE sub=?1 AND owner=?2 AND slug=?3", params![w.sub, owner, slug])?;
        }
        Ok(())
    }

    pub fn settings(&self, sub: &str) -> serde_json::Value {
        let v: Option<String> = self.db().query_row("SELECT json FROM settings WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten();
        let mut s = serde_json::json!({ "holidays": null, "birthdays": true, "weekStart": null });
        if let Some(saved) = v.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            && let (Some(o), Some(n)) = (s.as_object_mut(), saved.as_object())
        {
            for (k, v) in n {
                o.insert(k.clone(), v.clone());
            }
        }
        s
    }

    pub fn save_settings(&self, sub: &str, s: &serde_json::Value) -> Result<()> {
        self.db().execute("INSERT INTO settings(sub, json) VALUES(?1, ?2) ON CONFLICT(sub) DO UPDATE SET json=?2", params![sub, s.to_string()])?;
        Ok(())
    }

    // ---------- the index ----------

    fn bump(&self, owner: &str, slug: &str) -> Result<i64> {
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        bump_rev(&c, slug)
    }

    /// Reads what changed on disk into the index; (revision, count of events or open reminders).
    pub fn refresh(&self, owner: &str, slug: &str, kind: &str) -> Result<(i64, i64)> {
        let dir = self.dir(owner, slug, false).ok();
        let mut on_disk: HashMap<String, (i64, i64)> = HashMap::new();
        for e in dir.as_ref().and_then(|d| nofollow::list(d).ok()).unwrap_or_default() {
            let Some(stem) = e.name.strip_suffix(".ics") else { continue };
            if safe_name(stem) && e.file {
                on_disk.insert(stem.to_string(), (e.mtime, e.size));
            }
        }
        let idx = self.index(owner)?;
        let mut c = idx.lock().unwrap();
        let known: HashMap<String, (i64, i64)> = {
            let mut st = c.prepare("SELECT name, mtime, size FROM obj WHERE slug=?1")?;
            st.query_map([slug], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?.collect::<rusqlite::Result<_>>()?
        };
        let changed: Vec<&String> = on_disk.iter().filter(|(n, v)| known.get(*n) != Some(v)).map(|(n, _)| n).collect();
        let removed: Vec<&String> = known.keys().filter(|n| !on_disk.contains_key(*n)).collect();
        let mut invites: Vec<(String, Vec<(String, String)>)> = Vec::new();
        if !changed.is_empty() || !removed.is_empty() {
            let tx = c.transaction()?;
            let rev = bump_rev(&tx, slug)?;
            for n in changed {
                let Some(Ok(data)) = dir.as_ref().map(|d| nofollow::read(d, &format!("{n}.ics"))) else { continue };
                let (mt, size) = on_disk[n];
                let inv = index_one(&tx, slug, n, &data, mt, size, rev);
                invites.push((n.clone(), inv));
            }
            for n in removed {
                tx.execute("DELETE FROM obj WHERE slug=?1 AND name=?2", params![slug, n])?;
                tx.execute("INSERT OR REPLACE INTO gone(slug, name, rev) VALUES(?1, ?2, ?3)", params![slug, n, rev])?;
                invites.push((n.clone(), vec![]));
            }
            tx.commit()?;
        }
        let rev: i64 = c.query_row("SELECT rev FROM coll WHERE slug=?1", [slug], |r| r.get(0)).optional()?.unwrap_or(0);
        let count: i64 = if kind == "reminders" {
            // open ones: the file says; a quick count from the files is enough for a list
            let names: Vec<String> = c.prepare("SELECT name FROM obj WHERE slug=?1 AND comp='VTODO'")?.query_map([slug], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            names.iter().filter(|n| dir.as_ref().and_then(|d| nofollow::read(d, &format!("{n}.ics")).ok()).is_some_and(|t| !String::from_utf8_lossy(&t).contains("STATUS:COMPLETED"))).count() as i64
        } else {
            c.query_row("SELECT count(*) FROM obj WHERE slug=?1", [slug], |r| r.get(0))?
        };
        drop(c);
        if !invites.is_empty() {
            let db = self.db();
            for (n, subs) in invites {
                let keep: Vec<String> = subs.iter().map(|(s, _)| s.clone()).collect();
                let olds: Vec<String> = db.prepare("SELECT sub FROM invite WHERE owner=?1 AND slug=?2 AND name=?3")?.query_map(params![owner, slug, n], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                for o in olds.iter().filter(|o| !keep.contains(o)) {
                    db.execute("DELETE FROM invite WHERE owner=?1 AND slug=?2 AND name=?3 AND sub=?4", params![owner, slug, n, o])?;
                }
                for (s, st) in subs {
                    db.execute("INSERT INTO invite(owner, slug, name, sub, status) VALUES(?1, ?2, ?3, ?4, ?5) ON CONFLICT DO UPDATE SET status=?5", params![owner, slug, n, s, st])?;
                }
            }
        }
        Ok((rev, count))
    }

    /// The objects of a collection, optionally only those that may overlap [from, to) (ms).
    pub fn rows(&self, owner: &str, slug: &str, range: Option<(i64, i64)>) -> Result<Vec<Row>> {
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        let (from, to) = range.unwrap_or((i64::MIN, i64::MAX));
        let mut st = c.prepare("SELECT name, etag, comp FROM obj WHERE slug=?1 AND (start IS NULL OR start < ?3) AND (until IS NULL OR until > ?2) ORDER BY name")?;
        let v = st.query_map(params![slug, from, to], |r| Ok(Row { name: r.get(0)?, etag: r.get(1)?, comp: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The reminders of a list whose due time is in [from, to) (ms), by file name.
    pub fn due_between(&self, owner: &str, slug: &str, from: i64, to: i64) -> Result<Vec<String>> {
        self.refresh(owner, slug, "reminders")?;
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        let mut st = c.prepare("SELECT name FROM obj WHERE slug=?1 AND comp='VTODO' AND start >= ?2 AND start < ?3 ORDER BY name")?;
        let v = st.query_map(params![slug, from, to], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn search(&self, owner: &str, slug: &str, q: &str, limit: usize) -> Result<Vec<String>> {
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let mut st = c.prepare("SELECT name FROM obj WHERE slug=?1 AND (summary LIKE ?2 ESCAPE '\\' OR location LIKE ?2 ESCAPE '\\' OR notes LIKE ?2 ESCAPE '\\') ORDER BY start DESC LIMIT ?3")?;
        let v = st.query_map(params![slug, like, limit as i64], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn row_by_uid(&self, owner: &str, slug: &str, uid: &str) -> Result<Option<String>> {
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        Ok(c.query_row("SELECT name FROM obj WHERE slug=?1 AND uid=?2", params![slug, uid], |r| r.get(0)).optional()?)
    }

    /// What changed in a collection since a revision: (now, changed, deleted). `None` when the
    /// revision is unknown (from the future, or before the tombstones kept).
    pub fn changes(&self, owner: &str, slug: &str, since: i64) -> Result<Option<(i64, Vec<String>, Vec<String>)>> {
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        let (rev, min): (i64, i64) = c.query_row("SELECT rev, min_rev FROM coll WHERE slug=?1", [slug], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or((0, 0));
        if since > rev || (since > 0 && since < min) {
            return Ok(None);
        }
        let changed = c.prepare("SELECT name FROM obj WHERE slug=?1 AND rev > ?2")?.query_map(params![slug, since], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let deleted = if since == 0 { vec![] } else { c.prepare("SELECT name FROM gone WHERE slug=?1 AND rev > ?2")?.query_map(params![slug, since], |r| r.get(0))?.collect::<rusqlite::Result<_>>()? };
        Ok(Some((rev, changed, deleted)))
    }

    // ---------- objects ----------

    pub fn read(&self, owner: &str, slug: &str, name: &str) -> Result<Option<(Vec<u8>, String)>> {
        if !safe_name(name) {
            return Ok(None);
        }
        match self.dir(owner, slug, false).and_then(|d| nofollow::read(d, &format!("{name}.ics"))) {
            Ok(d) => {
                let e = etag_of(&d);
                Ok(Some((d, e)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Writes an object if `if_match` (an ETag, `Some(None)` = must be new) holds; its new ETag and
    /// whether it is new. The file is the truth; the index follows at once.
    pub fn write(&self, c: &Coll, name: &str, data: &[u8], if_match: Option<Option<&str>>) -> Result<(String, bool)> {
        if !safe_name(name) {
            bail!(refuse(400, crate::lang::t("calendar.err.bad_name", "That name can't be used here.", &[])));
        }
        let idx = self.index(&c.owner)?;
        let _hold = idx.lock().unwrap();
        let (dir, file) = (self.dir(&c.owner, &c.slug, true)?, format!("{name}.ics"));
        let cur = nofollow::read(&dir, &file).ok().map(|d| etag_of(&d));
        if let Some(want) = if_match
            && want != cur.as_deref()
        {
            bail!(refuse(409, crate::lang::t("calendar.err.changed", "This changed since you opened it. Open it again to see the change.", &[])));
        }
        nofollow::write_atomic(&dir, &file, data)?;
        drop(_hold);
        self.refresh(&c.owner, &c.slug, &c.meta.kind)?;
        let _ = self.changes.send((c.owner.clone(), c.slug.clone(), name.to_string()));
        Ok((etag_of(data), cur.is_none()))
    }

    pub fn remove(&self, c: &Coll, name: &str, if_match: Option<&str>) -> Result<bool> {
        if !safe_name(name) {
            return Ok(false);
        }
        let file = format!("{name}.ics");
        {
            let idx = self.index(&c.owner)?;
            let _hold = idx.lock().unwrap();
            let Ok(dir) = self.dir(&c.owner, &c.slug, false) else { return Ok(false) };
            let Ok(d) = nofollow::read(&dir, &file) else { return Ok(false) };
            if let Some(m) = if_match
                && m != etag_of(&d)
            {
                bail!(refuse(409, crate::lang::t("calendar.err.changed", "This changed since you opened it. Open it again to see the change.", &[])));
            }
            nofollow::remove(&dir, &file)?;
        }
        self.refresh(&c.owner, &c.slug, &c.meta.kind)?;
        let _ = self.changes.send((c.owner.clone(), c.slug.clone(), name.to_string()));
        Ok(true)
    }

    // ---------- one person's whole share (OwnWing's service calls) ----------

    /// The collections `username` owns (slug, settings), of a kind or all.
    pub fn owned(&self, username: &str, kind: Option<&str>) -> Vec<(String, Meta)> {
        if !safe_user(username) || username == FAMILY {
            return vec![];
        }
        self.slugs(username).into_iter().filter_map(|s| self.read_meta(username, &s).map(|m| (s, m))).filter(|(_, m)| kind.is_none_or(|k| m.kind == k)).collect()
    }

    /// What a collection's files take and how many objects it holds.
    pub fn stats(&self, owner: &str, slug: &str, kind: &str) -> Result<(i64, i64)> {
        self.refresh(owner, slug, kind)?;
        let idx = self.index(owner)?;
        let c = idx.lock().unwrap();
        Ok(c.query_row("SELECT COALESCE(SUM(size),0), COUNT(*) FROM obj WHERE slug=?1", [slug], |r| Ok((r.get(0)?, r.get(1)?)))?)
    }

    /// Everything of `sub`'s that is theirs alone: their collections and index, the grants that name
    /// them, what they hid, their settings, invitations and place in the directory. The family's
    /// collections and other people's are never touched (items others hold that name them stay).
    pub fn erase_person(&self, sub: &str, username: &str) -> Result<()> {
        if safe_user(username) && username != FAMILY {
            if let Ok(d) = self.owner_dir(username, false) {
                nofollow::remove_tree(d, HOME).with_context(|| format!("{username}/{HOME}"))?;
            }
            self.indexes.lock().unwrap().remove(username);
            for ext in ["db", "db-wal", "db-shm"] {
                let _ = std::fs::remove_file(self.data.join("index").join(format!("{username}.{ext}")));
            }
        }
        let db = self.db();
        for (t, col) in [("grants", "sub"), ("hidden", "sub"), ("invite", "sub"), ("settings", "sub"), ("person", "sub")] {
            let extra = if t == "grants" { " AND kind='person'" } else { "" };
            db.execute(&format!("DELETE FROM {t} WHERE {col}=?1{extra}"), [sub])?;
        }
        db.execute("DELETE FROM grants WHERE owner=?1", [username])?;
        db.execute("DELETE FROM hidden WHERE owner=?1", [username])?;
        db.execute("DELETE FROM invite WHERE owner=?1", [username])?;
        Ok(())
    }

    /// The people invited to events: (owner, slug, name, status) for one person.
    pub fn invites_of(&self, sub: &str) -> Result<Vec<(String, String, String, String)>> {
        let db = self.db();
        let mut st = db.prepare("SELECT owner, slug, name, status FROM invite WHERE sub=?1")?;
        let v = st.query_map([sub], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
}

fn bump_rev(c: &Connection, slug: &str) -> Result<i64> {
    c.execute("INSERT INTO coll(slug, rev) VALUES(?1, 1) ON CONFLICT(slug) DO UPDATE SET rev = rev + 1", [slug])?;
    // tombstones older than 5000 revisions go; a client that old starts over (valid-sync-token)
    let rev: i64 = c.query_row("SELECT rev FROM coll WHERE slug=?1", [slug], |r| r.get(0))?;
    if rev % 500 == 0 {
        let min = rev - 5000;
        if min > 0 {
            c.execute("DELETE FROM gone WHERE slug=?1 AND rev < ?2", params![slug, min])?;
            c.execute("UPDATE coll SET min_rev=?2 WHERE slug=?1", params![slug, min])?;
        }
    }
    Ok(rev)
}

/// Indexes one file; the household people it invites (sub, status).
#[allow(clippy::too_many_arguments)]
fn index_one(c: &Connection, slug: &str, name: &str, data: &[u8], mtime: i64, size: i64, rev: i64) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(data);
    let cal = ical::parse(&text).unwrap_or_default();
    let p = model::parts(&cal);
    let first = p.master.or(p.overrides.first().copied());
    let get = |n: &str| first.and_then(|f| f.text(n)).unwrap_or_default();
    let comp = first.map(|f| f.name.clone()).unwrap_or_default();
    let uid = model::uid_of(&cal).unwrap_or_default();
    let (start, until) = if comp == "VEVENT" { (model::file_start(&cal), model::file_until(&cal)) } else { (first.and_then(|f| f.prop("DUE")).and_then(ical::when_of).map(|w| w.utc().timestamp_millis()), None) };
    let _ = c.execute(
        "INSERT OR REPLACE INTO obj(slug, name, etag, mtime, size, uid, comp, summary, location, notes, start, until, rev) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        params![slug, name, etag_of(data), mtime, size, uid, comp, get("SUMMARY"), get("LOCATION"), get("DESCRIPTION"), start, until, rev],
    );
    let _ = c.execute("DELETE FROM gone WHERE slug=?1 AND name=?2", params![slug, name]);
    if comp != "VEVENT" {
        return vec![];
    }
    first.map(|f| f.props_named("ATTENDEE").filter_map(|a| model::sub_of(a).map(|s| (s, model::status_of(a).to_string()))).collect()).unwrap_or_default()
}

/// A folder name from a calendar's name: `Work things` → `work-things` (`-2` when taken).
pub fn slugify(name: &str, taken: &[String]) -> String {
    let mut s: String = name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let mut s = s.trim_matches('-').chars().take(40).collect::<String>();
    if s.is_empty() {
        s = "calendar".into();
    }
    let base = s.clone();
    let mut n = 2;
    while taken.contains(&s) {
        s = format!("{base}-{n}");
        n += 1;
    }
    s
}

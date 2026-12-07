//! Sharing (P2, `tools/agent/design/drive.md` § 2 and § 7): grants to people and the family, Shared with
//! me and its shortcuts, the family space, and the narrow `View` every shared access goes through.
//!
//! A grant is the suite's sharing shape (`tools/agent/design/workspace.md` § 3.4):
//! `{"grantee":{"kind":"person"|"family","sub":"…"},"role":"viewer"|"editor"}`, a row in `files.db`
//! naming the owner's item by its id in the owner's own index. It never opens anything by itself:
//! a request for a shared item builds a [`View`], the owner's `Space` rooted at the shared item
//! with the role, and every read goes through a directory handle on that item (`openat2` with
//! `RESOLVE_BENEATH`), so nothing outside it can be reached whatever a name or a link on disk says.
//! The grant is checked on every request: a revoked one answers 404 at once.
//!
//! People come from OwnWing: everyone who has signed in to Files (`person`, kept by
//! `session.rs`) and the kind of account their token named (`share_member`); the family is every
//! account that isn't a guest. The family space is `<users>/_family/Files` (`Space::open_family`),
//! which everyone in the family sees and changes.
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use futures_util::StreamExt;
use futures_util::stream::BoxStream;
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::OFlags;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::activity;
use crate::api::{ApiError, App, Me, R, blocking, node_id, signed_in};
use crate::lang::t;
use crate::session::Person;
use crate::space::{FAMILY, NODE_COLS, Node, ROOT, Space, node_of, not_found, now_ms, refuse};
use crate::{ops, scan, serve, upload};

/// The key of the family space wherever a grant id would be (`/api/shared/family/…`).
pub const FAMILY_KEY: &str = "family";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Editor,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Editor => "editor",
        }
    }
    fn parse(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "editor" => Some(Role::Editor),
            _ => None,
        }
    }
}

/// Who a grant is for: one person, or everyone in the family.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grantee {
    /// person | family
    pub kind: String,
    /// the person's sub; `_family` for the family
    #[serde(default)]
    pub sub: String,
}

#[derive(Clone, Debug)]
pub struct Grant {
    pub id: String,
    pub owner: String,
    pub node: i64,
    pub grantee: Grantee,
    pub role: Role,
    pub created_at: i64,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS share_member(sub TEXT PRIMARY KEY, kind TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS share_grant(
  id TEXT PRIMARY KEY,
  owner TEXT NOT NULL,        -- the owner's sub
  node INTEGER NOT NULL,      -- the item, by its id in the owner's index (it follows renames and moves)
  kind TEXT NOT NULL,         -- person | family
  grantee TEXT NOT NULL,      -- the person's sub, or _family
  role TEXT NOT NULL,         -- viewer | editor
  by TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE(owner, node, kind, grantee)
);
CREATE INDEX IF NOT EXISTS share_grant_to ON share_grant(grantee);
CREATE TABLE IF NOT EXISTS share_shortcut(sub TEXT NOT NULL, grant_id TEXT NOT NULL, created_at INTEGER NOT NULL, PRIMARY KEY(sub, grant_id)) WITHOUT ROWID;
";

/// The sharing store (`files.db`, beside the sessions) and the notices that tell a person's open
/// pages that what is shared with them changed.
pub struct Shares {
    db: Mutex<Connection>,
    notices: Mutex<HashMap<String, broadcast::Sender<String>>>,
    family: Mutex<Option<Arc<Space>>>,
}

fn grant_of(r: &rusqlite::Row) -> rusqlite::Result<Grant> {
    let role: String = r.get(5)?;
    Ok(Grant {
        id: r.get(0)?,
        owner: r.get(1)?,
        node: r.get(2)?,
        grantee: Grantee { kind: r.get(3)?, sub: r.get(4)? },
        role: Role::parse(&role).unwrap_or(Role::Viewer),
        created_at: r.get(6)?,
    })
}

const GRANT_COLS: &str = "id, owner, node, kind, grantee, role, created_at";

/// A person as sharing shows them.
#[derive(Serialize, Clone, Debug)]
pub struct Someone {
    pub sub: String,
    pub username: String,
    pub name: String,
    /// in the family (an account that isn't a guest)
    pub family: bool,
}

impl Shares {
    pub fn open(path: &std::path::Path) -> Result<Shares> {
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(SCHEMA)?;
        c.execute_batch(crate::links::SCHEMA)?;
        Ok(Shares { db: Mutex::new(c), notices: Default::default(), family: Default::default() })
    }

    pub fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    /// The kind of account OwnWing's token named (admin, member, child, guest), at each sign-in.
    pub fn saw(&self, sub: &str, kind: Option<&str>) {
        if let Some(k) = kind.filter(|k| matches!(*k, "admin" | "member" | "child" | "guest")) {
            let _ = self.db().execute("INSERT INTO share_member(sub, kind) VALUES(?1, ?2) ON CONFLICT(sub) DO UPDATE SET kind=excluded.kind", params![sub, k]);
        }
    }

    /// Everyone in the family: an account that isn't a guest (an account Files hasn't seen sign in
    /// since sharing came is not, until it does).
    pub fn in_family(&self, sub: &str) -> bool {
        self.db().query_row("SELECT kind FROM share_member WHERE sub=?1", [sub], |r| r.get::<_, String>(0)).optional().ok().flatten().is_some_and(|k| k != "guest")
    }

    /// A person Files has seen sign in.
    pub fn someone(&self, sub: &str) -> Option<Someone> {
        let c = self.db();
        c.query_row(
            "SELECT p.sub, p.username, p.name, COALESCE(m.kind, '') FROM person p LEFT JOIN share_member m ON m.sub = p.sub WHERE p.sub=?1",
            [sub],
            |r| Ok(Someone { sub: r.get(0)?, username: r.get(1)?, name: r.get(2)?, family: !matches!(r.get::<_, String>(3)?.as_str(), "" | "guest") }),
        )
        .optional()
        .ok()
        .flatten()
    }

    /// Everyone one can share with: the people Files knows, but `me`.
    pub fn people(&self, me: &str) -> Result<Vec<Someone>> {
        let c = self.db();
        let mut q = c.prepare("SELECT p.sub, p.username, p.name, COALESCE(m.kind, '') FROM person p LEFT JOIN share_member m ON m.sub = p.sub WHERE p.sub != ?1 ORDER BY p.name COLLATE NOCASE")?;
        let rows = q
            .query_map([me], |r| Ok(Someone { sub: r.get(0)?, username: r.get(1)?, name: r.get(2)?, family: !matches!(r.get::<_, String>(3)?.as_str(), "" | "guest") }))?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub(crate) fn family_subs(&self) -> Vec<String> {
        let c = self.db();
        let Ok(mut q) = c.prepare("SELECT sub FROM share_member WHERE kind != 'guest'") else { return vec![] };
        q.query_map([], |r| r.get(0)).map(|rows| rows.filter_map(Result::ok).collect()).unwrap_or_default()
    }

    // ---------- grants ----------

    pub fn grants_on(&self, owner: &str, node: i64) -> Result<Vec<Grant>> {
        let c = self.db();
        let mut q = c.prepare(&format!("SELECT {GRANT_COLS} FROM share_grant WHERE owner=?1 AND node=?2 ORDER BY kind DESC, created_at"))?;
        let rows = q.query_map(params![owner, node], grant_of)?.filter_map(Result::ok).collect();
        Ok(rows)
    }

    pub fn grant(&self, id: &str) -> Option<Grant> {
        self.db().query_row(&format!("SELECT {GRANT_COLS} FROM share_grant WHERE id=?1"), [id], grant_of).optional().ok().flatten()
    }

    /// The grant `id`, when it is for `sub` (themselves, or the family they are in).
    pub fn grant_for(&self, id: &str, sub: &str) -> Option<Grant> {
        let g = self.grant(id)?;
        let mine = match g.grantee.kind.as_str() {
            "person" => g.grantee.sub == sub,
            "family" => g.owner != sub && self.in_family(sub),
            _ => false,
        };
        mine.then_some(g)
    }

    /// Everything shared with `sub`, the newest first.
    pub fn to(&self, sub: &str) -> Result<Vec<Grant>> {
        let family = self.in_family(sub);
        let c = self.db();
        let mut q = c.prepare(&format!(
            "SELECT {GRANT_COLS} FROM share_grant WHERE (kind='person' AND grantee=?1) OR (kind='family' AND ?2 AND owner != ?1) ORDER BY created_at DESC"
        ))?;
        let rows = q.query_map(params![sub, family], grant_of)?.filter_map(Result::ok).collect();
        Ok(rows)
    }

    /// Gives (or changes) a grant; returns it.
    pub fn put(&self, owner: &str, node: i64, who: &Grantee, role: Role, by: &str) -> Result<Grant> {
        {
            let c = self.db();
            c.execute(
                "INSERT INTO share_grant(id, owner, node, kind, grantee, role, by, created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                 ON CONFLICT(owner, node, kind, grantee) DO UPDATE SET role=excluded.role",
                params![crate::session::random_token(12), owner, node, who.kind, who.sub, role.as_str(), by, now_ms()],
            )?;
        }
        let g = self
            .db()
            .query_row(&format!("SELECT {GRANT_COLS} FROM share_grant WHERE owner=?1 AND node=?2 AND kind=?3 AND grantee=?4"), params![owner, node, who.kind, who.sub], grant_of)?;
        self.tell(&g.grantee);
        Ok(g)
    }

    pub fn set_role(&self, id: &str, role: Role) -> Result<()> {
        self.db().execute("UPDATE share_grant SET role=?2 WHERE id=?1", params![id, role.as_str()])?;
        Ok(())
    }

    pub fn remove(&self, g: &Grant) -> Result<()> {
        {
            let c = self.db();
            c.execute("DELETE FROM share_grant WHERE id=?1", [&g.id])?;
            c.execute("DELETE FROM share_shortcut WHERE grant_id=?1", [&g.id])?;
        }
        self.tell(&g.grantee);
        Ok(())
    }

    // ---------- shortcuts ----------

    pub fn shortcuts(&self, sub: &str) -> Result<std::collections::HashSet<String>> {
        let c = self.db();
        let mut q = c.prepare("SELECT grant_id FROM share_shortcut WHERE sub=?1")?;
        let rows = q.query_map([sub], |r| r.get(0))?.filter_map(Result::ok).collect();
        Ok(rows)
    }

    pub fn set_shortcut(&self, sub: &str, grant: &str, on: bool) -> Result<()> {
        let c = self.db();
        if on {
            c.execute("INSERT OR IGNORE INTO share_shortcut(sub, grant_id, created_at) VALUES(?1,?2,?3)", params![sub, grant, now_ms()])?;
        } else {
            c.execute("DELETE FROM share_shortcut WHERE sub=?1 AND grant_id=?2", params![sub, grant])?;
        }
        Ok(())
    }

    // ---------- notices ----------

    fn sender(&self, sub: &str) -> broadcast::Sender<String> {
        let mut m = self.notices.lock().unwrap();
        m.retain(|_, tx| tx.receiver_count() > 0);
        m.entry(sub.to_string()).or_insert_with(|| broadcast::channel(16).0).clone()
    }

    /// The notices for `sub`'s open pages.
    pub fn subscribe(&self, sub: &str) -> broadcast::Receiver<String> {
        self.sender(sub).subscribe()
    }

    /// Tells whoever a grant is for that what is shared with them changed.
    pub fn tell(&self, who: &Grantee) {
        let subs = if who.kind == "family" { self.family_subs() } else { vec![who.sub.clone()] };
        let msg = json!({ "type": "shared" }).to_string();
        let m = self.notices.lock().unwrap();
        for s in subs {
            if let Some(tx) = m.get(&s) {
                let _ = tx.send(msg.clone());
            }
        }
    }
}

// ---------- spaces ----------

impl App {
    /// The family space, opened (and its first scan started) on first use.
    pub fn family(self: &Arc<Self>) -> Result<Arc<Space>> {
        let mut f = self.shares.family.lock().unwrap();
        if let Some(s) = f.as_ref() {
            return Ok(s.clone());
        }
        let s = Arc::new(Space::open_family(&self.cfg)?);
        tracing::info!("the family space opened");
        *f = Some(s.clone());
        // the housekeeping's rescans and trash cover it like a person's
        self.spaces.lock().unwrap().insert(FAMILY.to_string(), s.clone());
        let bg = s.clone();
        tokio::task::spawn_blocking(move || match scan::full(&bg) {
            Ok(ch) if !ch.is_empty() => bg.changed(&ch),
            Ok(_) => {}
            Err(e) => tracing::warn!("scan of the family space: {e:#}"),
        });
        Ok(s)
    }

    /// The space a grant or a link names: a person's (by their sub) or the family's.
    pub fn space_of(self: &Arc<Self>, owner: &str) -> Result<Arc<Space>> {
        if owner == FAMILY {
            return self.family();
        }
        let p = self.shares.someone(owner).ok_or_else(not_found)?;
        self.space(&Person { sub: p.sub, username: p.username, name: p.name, scopes: vec![] })
    }
}

// ---------- the view: a space rooted at a shared item ----------

/// A shared item as one person (or a link) may reach it: the owner's space, rooted at the item,
/// with a role. Every id is checked to be the root or inside it, and files are opened beneath a
/// handle on the root, never from the owner's own root.
pub struct View {
    pub space: Arc<Space>,
    pub root: i64,
    pub role: Role,
    /// downloads allowed (a link may turn them off: previews only)
    pub downloads: bool,
    /// the grant id, `family`, or the link id
    pub key: String,
    /// whose it is, as people see them ("Family" for the family space)
    pub owner: Value,
    /// the root's name in breadcrumbs
    pub title: String,
}

impl View {
    /// `root` (the shared item) or an id in it.
    pub fn id(&self, s: &str) -> R<i64> {
        if s == "root" { Ok(self.root) } else { node_id(s) }
    }

    /// Refuses an id that isn't the shared item or inside it, or that is in the trash.
    pub fn within(&self, c: &Connection, id: i64) -> Result<()> {
        if self.space.is_gone(c, id)? {
            return Err(not_found());
        }
        if id == self.root || self.space.is_within(c, id, self.root)? { Ok(()) } else { Err(not_found()) }
    }

    pub fn editor(&self) -> Result<()> {
        if self.role != Role::Editor {
            return Err(refuse(403, t("files.err.shared_view_only", "You can view this but not change it.", &[])));
        }
        Ok(())
    }

    /// The folders from the shared item down to `id`.
    pub fn path(&self, c: &Connection, id: i64) -> Result<Vec<(i64, String)>> {
        let full = self.space.path(c, id)?;
        let at = full.iter().position(|(i, _)| *i == self.root).ok_or_else(not_found)?;
        Ok(full[at..].iter().enumerate().map(|(k, (i, n))| (*i, if k == 0 { self.title.clone() } else { n.clone() })).collect())
    }

    /// `id`'s path below the shared item ("" for the item itself).
    fn rel(&self, c: &Connection, id: i64) -> Result<String> {
        let p = self.path(c, id)?;
        Ok(p.iter().skip(1).map(|(_, n)| n.as_str()).collect::<Vec<_>>().join("/"))
    }

    /// A handle on the shared folder: every read below goes beneath it.
    fn root_dir(&self, c: &Connection) -> Result<OwnedFd> {
        self.space.open_folder(c, self.root)
    }

    /// A node as this view shows it: read-only for a viewer, without the owner's own star.
    pub fn show(&self, mut n: Node) -> Node {
        if n.id == self.root {
            n.parent = None;
            if self.root == ROOT {
                n.name = self.title.clone();
            }
        }
        if self.role == Role::Viewer {
            n.readonly = true;
        }
        if self.space.sub != FAMILY {
            n.starred = false;
        }
        n
    }

    pub fn node(&self, c: &Connection, id: i64) -> Result<Node> {
        self.within(c, id)?;
        Ok(self.show(self.space.node(c, id)?))
    }

    /// Opens a file in the shared item to read, beneath the item's own handle.
    pub fn open_file(&self, c: &Connection, id: i64) -> Result<std::fs::File> {
        self.within(c, id)?;
        let n = self.space.node(c, id)?;
        if n.folder {
            return Err(refuse(400, t("files.err.that_isn_t_a_file", "That isn't a file.", &[])));
        }
        if id == self.root {
            // a shared file: only that one file
            return self.space.open_file(c, id);
        }
        let dir = self.root_dir(c)?;
        let rel = self.rel(c, id)?;
        let fd = crate::space::open_beneath(&dir, &rel, OFlags::RDONLY | OFlags::NOFOLLOW).map_err(|e| crate::space::io_refusal(e, "That file"))?;
        let st = rustix::fs::fstat(&fd)?;
        if rustix::fs::FileType::from_raw_mode(st.st_mode) != rustix::fs::FileType::RegularFile {
            return Err(refuse(400, t("files.err.that_isn_t_a_file", "That isn't a file.", &[])));
        }
        Ok(std::fs::File::from(fd))
    }

    /// A folder's items, as `GET /api/nodes/{id}/children` answers.
    pub fn children(&self, c: &Connection, id: i64) -> Result<Value> {
        self.within(c, id)?;
        let folder = self.space.live_folder(c, id)?;
        if scan::refresh(&self.space, c, id)? {
            self.space.changed(&[id]);
        }
        let mut q = c.prepare(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL ORDER BY folder DESC, fold, id LIMIT 5000"))?;
        let mut items: Vec<Node> = q.query_map([id], node_of)?.filter_map(Result::ok).collect();
        self.space.tag_all(c, &mut items);
        // the owner's Vault is never shown in a view, wherever it sits
        let items: Vec<Node> = items.into_iter().filter(|n| !n.vault).map(|n| self.show(n)).collect();
        let path: Vec<Value> = self.path(c, id)?.into_iter().map(|(i, n)| json!({ "id": i, "name": n })).collect();
        let mut folder = folder;
        self.space.tag(c, &mut folder);
        Ok(json!({ "folder": self.show(folder), "path": path, "items": items, "total": items.len(), "offset": 0, "role": self.role, "downloads": self.downloads }))
    }

    /// The pieces of a ZIP of these items (each the shared item or inside it).
    pub fn zip_items(&self, c: &Connection, ids: &[i64]) -> Result<(Vec<(OwnedFd, String, String)>, String)> {
        let mut items = vec![];
        let mut first = String::new();
        for &id in ids {
            self.within(c, id)?;
            let n = self.space.node(c, id)?;
            let shown = self.show(n.clone());
            if first.is_empty() {
                first = shown.name.clone();
            }
            if id == self.root {
                if self.root == ROOT {
                    return Err(refuse(400, t("files.err.zip_choose_items", "Choose the items to download.", &[])));
                }
                let parent = n.parent.ok_or_else(not_found)?;
                items.push((self.space.open_folder(c, parent)?, n.name.clone(), n.name));
                continue;
            }
            let dir = self.root_dir(c)?;
            let rel = self.rel(c, n.parent.ok_or_else(not_found)?)?;
            let d = crate::space::open_beneath(&dir, &rel, OFlags::PATH | OFlags::DIRECTORY).map_err(|e| crate::space::io_refusal(e, "That folder"))?;
            items.push((d, n.name.clone(), n.name));
        }
        Ok((items, first))
    }
}

/// The view `key` names for `p`: a grant to them, or the family space.
pub fn view_for(app: &Arc<App>, p: &Person, key: &str) -> Result<View> {
    if !(p.can("shared") || p.can("files")) {
        return Err(refuse(403, t("files.err.no_shared_role", "Your OwnWing role doesn't include shared files.", &[])));
    }
    if key == FAMILY_KEY {
        if !app.shares.in_family(&p.sub) {
            return Err(not_found());
        }
        return Ok(View {
            space: app.family()?,
            root: ROOT,
            role: Role::Editor,
            downloads: true,
            key: FAMILY_KEY.into(),
            owner: json!({ "sub": FAMILY, "name": t("files.family.name", "Family", &[]) }),
            title: t("files.family.name", "Family", &[]),
        });
    }
    let g = app.shares.grant_for(key, &p.sub).ok_or_else(not_found)?;
    let owner = app.shares.someone(&g.owner).ok_or_else(not_found)?;
    let space = app.space_of(&g.owner)?;
    let title = space.db.lock().unwrap().query_row("SELECT name FROM node WHERE id=?1", [g.node], |r| r.get::<_, String>(0)).optional()?.ok_or_else(not_found)?;
    Ok(View { space, root: g.node, role: g.role, downloads: true, key: g.id, owner: json!({ "sub": owner.sub, "name": owner.name }), title })
}

/// The live changes of what is shared with `p` (Files' one event stream, `api.rs` `events`): their
/// notices (`{"type":"shared"}`: something was shared with them or no longer is), and each shared
/// folder's changes as `{"type":"changed","shared":<key>,"folders":[…]}` while the grant holds.
pub async fn streams(app: &Arc<App>, p: &Person) -> Vec<BoxStream<'static, String>> {
    let mut out: Vec<BoxStream<'static, String>> = vec![tokio_stream::wrappers::BroadcastStream::new(app.shares.subscribe(&p.sub)).filter_map(|m| async move { m.ok() }).boxed()];
    if !(p.can("shared") || p.can("files")) {
        return out;
    }
    let (a, who) = (app.clone(), p.clone());
    let views = tokio::task::spawn_blocking(move || {
        let mut keys: Vec<String> = a.shares.to(&who.sub).unwrap_or_default().into_iter().map(|g| g.id).collect();
        keys.push(FAMILY_KEY.into());
        keys.into_iter().filter_map(|k| view_for(&a, &who, &k).ok()).collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    for v in views {
        let v = Arc::new(v);
        let (a, sub) = (app.clone(), p.sub.clone());
        let rx = v.space.events.subscribe();
        out.push(
            tokio_stream::wrappers::BroadcastStream::new(rx)
                .filter_map(move |m| {
                    let (v, a, sub) = (v.clone(), a.clone(), sub.clone());
                    async move {
                        let j: Value = serde_json::from_str(&m.ok()?).ok()?;
                        if j["type"] != "changed" {
                            return None;
                        }
                        let folders: Vec<i64> = j["folders"].as_array()?.iter().filter_map(Value::as_i64).filter(|f| *f > 0).collect();
                        let key = v.key.clone();
                        let kept = tokio::task::spawn_blocking(move || {
                            // a grant revoked since the stream began passes nothing on
                            if v.key != FAMILY_KEY && a.shares.grant_for(&v.key, &sub).is_none() {
                                return vec![];
                            }
                            let c = v.space.db.lock().unwrap();
                            folders.into_iter().filter(|f| v.within(&c, *f).is_ok()).collect::<Vec<_>>()
                        })
                        .await
                        .ok()?;
                        (!kept.is_empty()).then(|| json!({ "type": "changed", "shared": key, "folders": kept }).to_string())
                    }
                })
                .boxed(),
        );
    }
    out
}

// ---------- the API ----------

/// What one reads about an own item (its grants and links, its activity): behind the Vault's
/// layer in `api.rs` `router()`, so a Vault item's details work while it is open.
pub fn own_routes() -> Router<Arc<App>> {
    Router::new().route("/api/nodes/{id}/sharing", get(sharing)).route("/api/nodes/{id}/activity", get(activity_own))
}

/// The rest: outside the Vault's layer, so a request here never has a Vault open (another
/// person's, or the sharer's own) and a Vault item is never shared, listed or reached.
pub fn routes(chunk: usize) -> Router<Arc<App>> {
    Router::new()
        .route("/api/people", get(people))
        .route("/api/nodes/{id}/grants", post(grant_new))
        .route("/api/grants/{id}", patch(grant_change).delete(grant_remove))
        .route("/api/shared", get(shared_with_me))
        .route("/api/shared/{key}/shortcut", put(shortcut_on).delete(shortcut_off))
        .route("/api/shared/{key}/nodes", post(shared_mkdir))
        .route("/api/shared/{key}/nodes/trash", post(shared_trash))
        .route("/api/shared/{key}/nodes/{id}", get(shared_details).patch(shared_rename))
        .route("/api/shared/{key}/nodes/{id}/children", get(shared_children))
        .route("/api/shared/{key}/nodes/{id}/activity", get(shared_activity))
        .route("/api/shared/{key}/nodes/{id}/sharing", get(shared_sharing))
        .route("/api/shared/{key}/files/{id}", get(shared_file))
        .route("/api/shared/{key}/t/{id}/{size}", get(shared_thumb))
        .route("/api/shared/{key}/zip", get(shared_zip))
        .route("/api/shared/{key}/uploads", post(shared_upload_new))
        .route("/api/shared/{key}/uploads/{id}", get(shared_upload_status))
        .route("/api/shared/{key}/uploads/{id}/{n}", put(shared_upload_chunk).layer(DefaultBodyLimit::max(chunk + (1 << 20))))
}

type St = State<Arc<App>>;

fn grant_json(app: &App, g: &Grant) -> Value {
    let name = if g.grantee.kind == "family" { t("files.family.name", "Family", &[]) } else { app.shares.someone(&g.grantee.sub).map(|p| p.name).unwrap_or_default() };
    json!({ "id": g.id, "grantee": { "kind": g.grantee.kind, "sub": g.grantee.sub, "name": name }, "role": g.role, "createdAt": g.created_at })
}

/// GET /api/people: whom one can share with, and whether one is in the family.
async fn people(State(app): St, headers: HeaderMap) -> R<Json<Value>> {
    let p = signed_in(&headers, &app)?;
    let a = app.clone();
    blocking(move || Ok(Json(json!({ "people": a.shares.people(&p.sub)?, "family": a.shares.in_family(&p.sub) })))).await
}

/// GET /api/nodes/{id}/sharing: an own item's grants and links.
async fn sharing(State(app): St, me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    blocking(move || {
        let s = me.space;
        {
            let c = s.db.lock().unwrap();
            s.node(&c, id)?;
        }
        let grants: Vec<Value> = app.shares.grants_on(&s.sub, id)?.iter().map(|g| grant_json(&app, g)).collect();
        let links = crate::links::on(&app, &s, id)?;
        Ok(Json(json!({ "grants": grants, "links": links, "canShare": me.person.can("share"), "canLink": me.person.can("links") })))
    })
    .await
}

#[derive(Deserialize)]
struct NewGrant {
    grantee: Grantee,
    role: String,
}

/// POST /api/nodes/{id}/grants {grantee, role}: shares an own item (or changes the role).
async fn grant_new(State(app): St, me: Me, Path(id): Path<i64>, Json(b): Json<NewGrant>) -> R<Json<Value>> {
    if !me.person.can("share") {
        return Err(ApiError(StatusCode::FORBIDDEN, t("files.err.no_share_role", "Your OwnWing role doesn't include sharing.", &[])));
    }
    let role = Role::parse(&b.role).ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, t("files.err.role_viewer_or_editor", "The role is viewer or editor.", &[])))?;
    blocking(move || {
        let s = me.space;
        let who = match b.grantee.kind.as_str() {
            "family" => Grantee { kind: "family".into(), sub: FAMILY.into() },
            "person" => {
                if b.grantee.sub == me.person.sub {
                    return Err(refuse(400, t("files.err.share_with_yourself", "It's already yours.", &[])));
                }
                app.shares.someone(&b.grantee.sub).ok_or_else(|| refuse(404, t("files.err.no_such_person", "Files doesn't know that person yet: they need to open Files once.", &[])))?;
                Grantee { kind: "person".into(), sub: b.grantee.sub.clone() }
            }
            _ => return Err(refuse(400, t("files.err.grantee_kind", "Share with a person or the family.", &[]))),
        };
        let c = s.db.lock().unwrap();
        if id == ROOT {
            return Err(refuse(400, t("files.err.share_my_drive", "Share folders or files inside My Drive, not all of it.", &[])));
        }
        crate::vault::not_shared(&c, id)?;
        let n = s.node(&c, id)?;
        if s.is_gone(&c, id)? {
            return Err(refuse(409, t("files.err.restore_it_from_the_trash_first", "Restore it from the trash first.", &[])));
        }
        let g = app.shares.put(&s.sub, id, &who, role, &me.person.sub)?;
        let to = if who.kind == "family" { t("files.family.name", "Family", &[]) } else { app.shares.someone(&who.sub).map(|p| p.name).unwrap_or_default() };
        activity::note(&s, &c, n.id, &me.person.sub, &me.person.name, "share", Some(&format!("{to} ({})", role.as_str())));
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        crate::notify::shared(&app, &me.person, &g, &n.name);
        Ok(Json(json!({ "grant": grant_json(&app, &g) })))
    })
    .await
}

/// A grant on one of `me`'s own items.
fn own_grant(app: &App, me: &Me, id: &str) -> Result<Grant> {
    app.shares.grant(id).filter(|g| g.owner == me.space.sub).ok_or_else(not_found)
}

#[derive(Deserialize)]
struct RoleChange {
    role: String,
}

async fn grant_change(State(app): St, me: Me, Path(id): Path<String>, Json(b): Json<RoleChange>) -> R<Json<Value>> {
    let role = Role::parse(&b.role).ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, t("files.err.role_viewer_or_editor", "The role is viewer or editor.", &[])))?;
    blocking(move || {
        let g = own_grant(&app, &me, &id)?;
        app.shares.set_role(&g.id, role)?;
        app.shares.tell(&g.grantee);
        let g = app.shares.grant(&g.id).ok_or_else(not_found)?;
        Ok(Json(json!({ "grant": grant_json(&app, &g) })))
    })
    .await
}

async fn grant_remove(State(app): St, me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    blocking(move || {
        let g = own_grant(&app, &me, &id)?;
        app.shares.remove(&g)?;
        let s = me.space;
        let c = s.db.lock().unwrap();
        let to = if g.grantee.kind == "family" { t("files.family.name", "Family", &[]) } else { app.shares.someone(&g.grantee.sub).map(|p| p.name).unwrap_or_default() };
        activity::note(&s, &c, g.node, &me.person.sub, &me.person.name, "unshare", Some(&to));
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn activity_own(me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    blocking(move || {
        let s = me.space;
        let c = s.db.lock().unwrap();
        s.node(&c, id)?;
        Ok(Json(json!({ "items": activity::of(&c, id)? })))
    })
    .await
}

/// GET /api/shared: Shared with me, and whether the family space is theirs.
async fn shared_with_me(State(app): St, headers: HeaderMap) -> R<Json<Value>> {
    let p = signed_in(&headers, &app)?;
    blocking(move || {
        let shortcuts = app.shares.shortcuts(&p.sub)?;
        let mut items = vec![];
        // an item shared with them twice (to them, and to the family) shows once: the editor's
        // grant first, then their own
        let mut grants = app.shares.to(&p.sub)?;
        grants.sort_by_key(|g| (g.role != Role::Editor, g.grantee.kind != "person"));
        let mut seen = std::collections::HashSet::new();
        grants.retain(|g| seen.insert((g.owner.clone(), g.node)));
        grants.sort_by_key(|g| std::cmp::Reverse(g.created_at));
        for g in grants {
            let Ok(v) = view_for(&app, &p, &g.id) else { continue };
            let c = v.space.db.lock().unwrap();
            let Ok(mut n) = v.node(&c, v.root) else { continue };
            v.space.tag(&c, &mut n);
            let n = v.show(n);
            items.push(json!({ "id": g.id, "role": g.role, "owner": v.owner, "node": n, "sharedAt": g.created_at, "shortcut": shortcuts.contains(&g.id), "viaFamily": g.grantee.kind == "family" }));
        }
        let family = (p.can("shared") || p.can("files")) && app.shares.in_family(&p.sub);
        Ok(Json(json!({ "items": items, "family": family })))
    })
    .await
}

async fn shortcut(app: Arc<App>, headers: HeaderMap, key: String, on: bool) -> R<Json<Value>> {
    let p = signed_in(&headers, &app)?;
    blocking(move || {
        app.shares.grant_for(&key, &p.sub).ok_or_else(not_found)?;
        app.shares.set_shortcut(&p.sub, &key, on)?;
        app.shares.tell(&Grantee { kind: "person".into(), sub: p.sub.clone() });
        Ok(Json(json!({ "ok": true, "shortcut": on })))
    })
    .await
}

async fn shortcut_on(State(app): St, headers: HeaderMap, Path(key): Path<String>) -> R<Json<Value>> {
    shortcut(app, headers, key, true).await
}

async fn shortcut_off(State(app): St, headers: HeaderMap, Path(key): Path<String>) -> R<Json<Value>> {
    shortcut(app, headers, key, false).await
}

/// Runs `f` with the view `key` names for the signed-in person, and the view's index.
async fn in_view<T: Send + 'static>(app: Arc<App>, headers: &HeaderMap, key: String, f: impl FnOnce(&View, &Connection, &Person) -> Result<T> + Send + 'static) -> R<T> {
    let p = signed_in(headers, &app)?;
    blocking(move || {
        let v = view_for(&app, &p, &key)?;
        let c = v.space.db.lock().unwrap();
        f(&v, &c, &p)
    })
    .await
}

async fn shared_children(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, _| {
        let id = v.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        Ok(Json(v.children(c, id)?))
    })
    .await
}

async fn shared_details(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, _| {
        let id = v.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        let mut n = v.node(c, id)?;
        v.space.tag(c, &mut n);
        let n = v.show(n);
        let path: Vec<Value> = if id == v.root { vec![] } else { v.path(c, n.parent.unwrap_or(v.root))?.into_iter().map(|(i, n)| json!({ "id": i, "name": n })).collect() };
        Ok(Json(json!({ "node": n, "path": path, "role": v.role, "owner": v.owner })))
    })
    .await
}

async fn shared_activity(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, _| {
        let id = v.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        v.within(c, id)?;
        Ok(Json(json!({ "items": activity::of(c, id)? })))
    })
    .await
}

/// GET /api/shared/family/nodes/{id}/sharing: the family space's links (the family already sees
/// everything there; a grant's item can only be re-shared by its owner).
async fn shared_sharing(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    in_view(app, &headers, key, move |v, c, p| {
        let id = v.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        v.within(c, id)?;
        let links = if v.key == FAMILY_KEY { crate::links::on_locked(&a, &v.space, c, id)? } else { vec![] };
        Ok(Json(json!({ "grants": [], "links": links, "canShare": false, "canLink": v.key == FAMILY_KEY && p.can("links") })))
    })
    .await
}

#[derive(Deserialize)]
pub struct FileQ {
    #[serde(default)]
    pub download: Option<String>,
}

async fn shared_file(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, i64)>, Query(q): Query<FileQ>) -> R<Response> {
    let h = headers.clone();
    in_view(app, &headers, key, move |v, c, _| {
        let n = v.node(c, id)?;
        let f = v.open_file(c, id)?;
        serve::file(&n, f, &h, q.download.is_some())
    })
    .await
}

/// A thumbnail of an item in a view (Photos' sizes; `serve::thumbnail`).
pub async fn view_thumb(v: View, id: i64, size: String, headers: &HeaderMap) -> R<Response> {
    if serve::thumb_px(&size).is_none() {
        return Err(ApiError(StatusCode::NOT_FOUND, t("files.err.no_such_size", "No such size.", &[])));
    }
    let v = Arc::new(v);
    let w = v.clone();
    let (n, f) = blocking(move || {
        let c = w.space.db.lock().unwrap();
        let n = w.node(&c, id)?;
        if !n.thumb {
            return Err(refuse(404, t("files.err.no_thumbnail_for_this_kind", "No thumbnail for this kind of file.", &[])));
        }
        Ok((n, w.open_file(&c, id)?))
    })
    .await?;
    let etag = format!("\"{}-{size}\"", n.ver);
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    let Some(path) = serve::thumbnail(v.space.thumbs.clone(), n, f, &size).await else {
        return Err(ApiError(StatusCode::NOT_FOUND, t("files.err.no_thumbnail", "No thumbnail.", &[])));
    };
    let bytes = tokio::fs::read(&path).await.map_err(|e| ApiError::from(anyhow::Error::from(e)))?;
    let mut r = Response::new(Body::from(bytes));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/webp"));
    h.insert(header::ETAG, HeaderValue::from_str(&etag).map_err(|e| ApiError::from(anyhow::Error::from(e)))?);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    Ok(r)
}

async fn shared_thumb(State(app): St, headers: HeaderMap, Path((key, id, size)): Path<(String, i64, String)>) -> R<Response> {
    let p = signed_in(&headers, &app)?;
    let v = blocking(move || view_for(&app, &p, &key)).await?;
    view_thumb(v, id, size, &headers).await
}

#[derive(Deserialize)]
pub struct ZipQ {
    pub ids: String,
}

/// A ZIP of items in a view.
pub fn view_zip(app: &App, v: &View, c: &Connection, ids: &str) -> Result<Response> {
    let mut seen = std::collections::HashSet::new();
    let ids: Vec<i64> = ids.split(',').filter_map(|x| v.id(x.trim()).ok()).filter(|id| seen.insert(*id)).take(10_000).collect();
    if ids.is_empty() {
        return Err(refuse(400, t("files.err.choose_between_1_and_10", "Choose between 1 and 10,000 items.", &[])));
    }
    let (items, first) = v.zip_items(c, &ids)?;
    // the owner's Vault, should it sit beneath the shared item, is never in it
    let set = serve::ZipSet::new(&v.space, c, items)?;
    let lim = app.cfg.zip;
    let Some(_) = serve::measure(&set, lim)? else {
        return Err(refuse(413, t("files.err.zip_too_big_short", "That's too much for one ZIP. Download its folders one at a time.", &[])));
    };
    let filename = if ids.len() == 1 { format!("{first}.zip") } else { "Files.zip".to_string() };
    Ok(serve::zip(set, &filename, lim))
}

async fn shared_zip(State(app): St, headers: HeaderMap, Path(key): Path<String>, Query(q): Query<ZipQ>) -> R<Response> {
    let a = app.clone();
    in_view(app, &headers, key, move |v, c, _| view_zip(&a, v, c, &q.ids)).await
}

#[derive(Deserialize)]
struct NewFolder {
    parent: Option<String>,
    name: String,
    #[serde(default)]
    keep: bool,
}

async fn shared_mkdir(State(app): St, headers: HeaderMap, Path(key): Path<String>, Json(b): Json<NewFolder>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, p| {
        v.editor()?;
        let parent = v.id(b.parent.as_deref().unwrap_or("root")).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        v.within(c, parent)?;
        let n = ops::mkdir(&v.space, c, parent, &b.name, b.keep, &p.sub)?;
        activity::note(&v.space, c, n.id, &p.sub, &p.name, "folder", None);
        v.space.changed(&[parent]);
        Ok(Json(json!({ "node": v.show(n) })))
    })
    .await
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn shared_rename(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>, Json(b): Json<Rename>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, p| {
        v.editor()?;
        let id = v.id(&id).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        v.within(c, id)?;
        if id == v.root {
            return Err(refuse(403, t("files.err.shared_root_kept", "Only its owner can rename or move the shared item itself.", &[])));
        }
        let before = v.space.node(c, id)?.name;
        let n = ops::rename(&v.space, c, id, &b.name)?;
        if n.name != before {
            activity::note(&v.space, c, id, &p.sub, &p.name, "rename", Some(&before));
        }
        v.space.changed(&[n.parent.unwrap_or(ROOT)]);
        Ok(Json(json!({ "node": v.show(n) })))
    })
    .await
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<String>,
}

async fn shared_trash(State(app): St, headers: HeaderMap, Path(key): Path<String>, Json(b): Json<Ids>) -> R<Json<Value>> {
    in_view(app, &headers, key, move |v, c, p| {
        v.editor()?;
        if b.ids.is_empty() || b.ids.len() > 10_000 {
            return Err(refuse(400, t("files.err.choose_between_1_and_10", "Choose between 1 and 10,000 items.", &[])));
        }
        let mut ids = vec![];
        for x in &b.ids {
            let id = v.id(x).map_err(|e| refuse(e.0.as_u16(), e.1))?;
            v.within(c, id)?;
            if id == v.root {
                return Err(refuse(403, t("files.err.shared_root_kept", "Only its owner can rename or move the shared item itself.", &[])));
            }
            ids.push(id);
        }
        activity::note_all(&v.space, c, &ids, &p.sub, &p.name, "trash");
        let folders = ops::trash(&v.space, c, &ids)?;
        v.space.changed(&folders);
        v.space.changed(&[0]);
        Ok(Json(json!({ "ok": true, "ids": ids })))
    })
    .await
}

#[derive(Deserialize)]
struct SharedUpload {
    parent: Option<String>,
    #[serde(default)]
    dirs: Vec<String>,
    name: String,
    size: i64,
    #[serde(default)]
    mtime: Option<i64>,
    #[serde(default)]
    conflict: Option<String>,
}

async fn shared_upload_new(State(app): St, headers: HeaderMap, Path(key): Path<String>, Json(b): Json<SharedUpload>) -> R<Json<upload::Status>> {
    let (chunk, quota) = (app.cfg.chunk as i64, app.cfg.quota);
    in_view(app, &headers, key, move |v, c, _| {
        v.editor()?;
        let parent = v.id(b.parent.as_deref().unwrap_or("root")).map_err(|e| refuse(e.0.as_u16(), e.1))?;
        v.within(c, parent)?;
        let nu = upload::NewUpload { parent, dirs: b.dirs, name: b.name, size: b.size, mtime: b.mtime, conflict: b.conflict };
        // the family space has no one's quota; a person's folder counts against its owner's
        Ok(Json(upload::create(&v.space, c, &nu, chunk, if v.space.sub == FAMILY { None } else { quota })?))
    })
    .await
}

/// An upload started in this view (its folder is the shared item or inside it).
pub fn upload_in(v: &View, c: &Connection, id: &str) -> Result<()> {
    let parent: i64 = c.query_row("SELECT parent FROM upload WHERE id=?1", [id], |r| r.get(0)).optional()?.ok_or_else(|| {
        refuse(404, t("files.err.that_upload_isn_t_here_any_more_start", "That upload isn't here any more; start it again.", &[]))
    })?;
    v.within(c, parent)
}

async fn shared_upload_status(State(app): St, headers: HeaderMap, Path((key, id)): Path<(String, String)>) -> R<Json<upload::Status>> {
    in_view(app, &headers, key, move |v, c, _| {
        upload_in(v, c, &id)?;
        Ok(Json(upload::status(&v.space, c, &id)?))
    })
    .await
}

/// Writes a chunk of an upload in a view; when it is the last, places the file and notes it.
pub async fn view_chunk(v: View, id: String, n: i64, headers: &HeaderMap, body: Bytes, by: String, name: String, what: &'static str) -> R<Json<Value>> {
    if !upload::digest_ok(headers.get("content-digest").and_then(|v| v.to_str().ok()), &body) {
        return Err(ApiError(StatusCode::BAD_REQUEST, t("files.err.this_chunk_arrived_damaged_send", "This chunk arrived damaged; send it again.", &[])));
    }
    let _permit = upload::WRITES.acquire().await.map_err(|e| ApiError::from(anyhow::anyhow!("{e}")))?;
    blocking(move || {
        {
            let c = v.space.db.lock().unwrap();
            upload_in(&v, &c, &id)?;
        }
        upload::write_chunk(&v.space, &id, n, &body)?;
        let c = v.space.db.lock().unwrap();
        match upload::finish(&v.space, &c, &id, &by)? {
            Some((node, folders)) => {
                if !folders.is_empty() {
                    activity::note(&v.space, &c, node.id, &by, &name, what, None);
                }
                v.space.changed(&folders);
                Ok(Json(json!({ "done": true, "node": v.show(node) })))
            }
            None => Ok(Json(json!({ "done": false }))),
        }
    })
    .await
}

async fn shared_upload_chunk(State(app): St, headers: HeaderMap, Path((key, id, n)): Path<(String, String, i64)>, body: Bytes) -> R<Json<Value>> {
    let p = signed_in(&headers, &app)?;
    let who = p.clone();
    let v = blocking(move || {
        let v = view_for(&app, &who, &key)?;
        v.editor()?;
        Ok(v)
    })
    .await?;
    view_chunk(v, id, n, &headers, body, p.sub, p.name, "upload").await
}

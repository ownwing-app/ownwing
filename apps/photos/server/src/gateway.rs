//! Photos for several people (ADR 0006): `photos gateway` is what Photos' address (`PHOTOS_PUBLIC_URL`) reaches. It signs
//! people in through OwnWing (signin.rs, the same flow a library on its own uses), keeps their
//! sessions (`gateway.db`), and passes every request to that person's own library: one `photos
//! serve` process each, started on first use, reachable only on a Unix socket in the gateway's
//! private folder. A library never sees another person's files, catalogue, thumbnails or sessions;
//! isolation is the process and its paths, not a filter.
//!
//! - The owner's library is today's (`PHOTOS_LIBRARY`, `PHOTOS_DATA`, `PHOTOS_APPDATA`).
//! - Anyone else's: `<PHOTOS_USERS_ROOT>/<username>/Photos` (its `Camera Uploads/` is the inbox for
//!   their phone's backup), data in `<PHOTOS_PEOPLE_DATA>/<sub>`, trash and originals in
//!   `<PHOTOS_PEOPLE_APPDATA>/<sub>`. Made on their first sign-in.
//! - Public links (`/api/public/<token>`) go to the library their token names (`<sub>~…`; plain
//!   tokens are the owner's, as before). A person's library is started for a link only when the
//!   link exists: `gateway.db` keeps every link's token (written as the link is made, filled from
//!   the catalogues at start).
//! - Signed out, a browser gets the app shell and its files and nothing else (`shell_path`).
//! - OwnWing's events (`POST /auth/events`): `revoke` ends a person's sessions, `logout` the ones
//!   started from one OwnWing session (`sid`), `prefs` changes their light or dark (kept per
//!   person, served by `/api/session`), anything else is ignored. A session lives 24 h (OwnWing
//!   vouches for it at sign-in only), then the web and the phone sign in again silently.
//! - OwnWing's service calls about one person (`/api/usage`, `/api/export`, `/api/erase`,
//!   service.rs) are answered here: the gateway knows everyone's folders.
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use tracing::{info, warn};

use crate::auth;
use crate::ownwing_id::{self, OwnWingEvent, OwnWingId};
use crate::page::{self, Problem, Symbol};
use crate::signin::{self, json_err};

/// How long a session lives: OwnWing vouches for a person at sign-in, and again a day later
/// (packages/contracts/auth § Events). The cookie's Max-Age says the same.
pub const SESSION_SECS: i64 = 86_400;

fn now() -> i64 {
    crate::db::now()
}

fn var(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string())
}

/// Where everyone's things are.
pub struct Paths {
    /// the gateway's own folder: gateway.db and the libraries' sockets
    pub home: PathBuf,
    pub users_root: PathBuf,
    pub people_data: PathBuf,
    pub people_appdata: PathBuf,
    /// people's data folders as photos-ml sees them under its /data
    pub people_data_ml: String,
    /// how Settings names the people's folders on the server (`PHOTOS_USERS_LABEL`, else the root)
    pub users_label: String,
    /// the owner's library, data, app data and catalogue (`PHOTOS_LIBRARY`, `PHOTOS_DATA`,
    /// `PHOTOS_APPDATA`, `PHOTOS_CATALOG`), for their storage and export
    pub owner: Owned,
}

/// The owner's folders, as their library process uses them.
pub struct Owned {
    pub library: PathBuf,
    pub data: PathBuf,
    pub appdata: PathBuf,
    pub catalog: PathBuf,
}

impl Paths {
    pub fn from_env() -> Self {
        let users_root = var("PHOTOS_USERS_ROOT", "/users");
        Paths {
            home: PathBuf::from(var("PHOTOS_GATEWAY_HOME", "/data/gateway")),
            // what Settings shows for the folder: the host's name for it when the deploy gives one
            users_label: var("PHOTOS_USERS_LABEL", &users_root),
            users_root: PathBuf::from(users_root),
            people_data: PathBuf::from(var("PHOTOS_PEOPLE_DATA", "/data/libraries")),
            people_appdata: PathBuf::from(var("PHOTOS_PEOPLE_APPDATA", "/appdata/libraries")),
            people_data_ml: var("PHOTOS_PEOPLE_DATA_ML", "libraries"),
            owner: Owned {
                library: PathBuf::from(var("PHOTOS_LIBRARY", "/photos")),
                appdata: PathBuf::from(var("PHOTOS_APPDATA", "/appdata")),
                catalog: PathBuf::from(var("PHOTOS_CATALOG", &format!("{}/catalog.db", var("PHOTOS_DATA", "/data")))),
                data: PathBuf::from(var("PHOTOS_DATA", "/data")),
            },
        }
    }
}

/// The usernames a person's folder may be named by (OwnWing's: lowercase letters, digits, `-`).
pub fn valid_username(u: &str) -> bool {
    !u.is_empty() && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A signed-in person, as their session says.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub sub: String,
    pub username: String,
    pub scopes: Vec<String>,
    pub checked_at: i64,
}

impl Person {
    pub fn can(&self, s: &str) -> bool {
        self.scopes.iter().any(|x| x == s)
    }
}

/// The gateway's database: sessions (one row per signed-in device of a person), who people are,
/// the OwnWing token ids already spent, and every public link's token with whose library it is.
pub struct Sessions {
    pub(crate) db: Mutex<rusqlite::Connection>,
}

fn hash(t: &str) -> String {
    blake3::hash(t.as_bytes()).to_hex().to_string()
}

impl Sessions {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let c = rusqlite::Connection::open(path)?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS session(token_hash TEXT PRIMARY KEY, sub TEXT NOT NULL, username TEXT NOT NULL,
               scopes TEXT NOT NULL, created_at INTEGER NOT NULL, last_seen INTEGER NOT NULL, expires_at INTEGER NOT NULL,
               checked_at INTEGER NOT NULL, user_agent TEXT);
             CREATE INDEX IF NOT EXISTS session_sub ON session(sub);
             CREATE TABLE IF NOT EXISTS person(sub TEXT PRIMARY KEY, name TEXT, username TEXT,
               theme TEXT NOT NULL DEFAULT 'system', updated_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS spent_token(jti TEXT PRIMARY KEY, exp INTEGER NOT NULL) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS link(token TEXT PRIMARY KEY, sub TEXT NOT NULL) WITHOUT ROWID;",
        )?;
        // the person's language arrived later (a database from before has no such column), and so
        // did each session's OwnWing session (`sid`, for the `logout` event)
        let _ = c.execute("ALTER TABLE person ADD COLUMN locale TEXT", []);
        crate::spaces::init(&c)?;
        let _ = c.execute("ALTER TABLE session ADD COLUMN sid TEXT", []);
        let s = Sessions { db: Mutex::new(c) };
        s.prune();
        Ok(s)
    }

    /// Who a person is and their light or dark, from the OwnWing token they just signed in with.
    pub fn remember(&self, sub: &str, name: Option<&str>, username: Option<&str>, theme: &str, locale: Option<&str>) {
        let _ = self.db.lock().unwrap().execute(
            "INSERT INTO person(sub, name, username, theme, locale, updated_at) VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(sub) DO UPDATE SET name=COALESCE(excluded.name, name), username=COALESCE(excluded.username, username), theme=excluded.theme, locale=excluded.locale, updated_at=excluded.updated_at",
            params![sub, name, username, theme, locale, now()],
        );
    }

    /// OwnWing's `prefs` event: the person's new light or dark and language, for every session
    /// of theirs. `locale`: None keeps theirs (the event didn't say), Some(None) is automatic.
    pub fn set_prefs(&self, sub: &str, theme: &str, locale: Option<Option<&str>>) {
        let db = self.db.lock().unwrap();
        let _ = db.execute(
            "INSERT INTO person(sub, theme, updated_at) VALUES(?1,?2,?3) ON CONFLICT(sub) DO UPDATE SET theme=excluded.theme, updated_at=excluded.updated_at",
            params![sub, theme, now()],
        );
        if let Some(l) = locale {
            let _ = db.execute("UPDATE person SET locale=?2 WHERE sub=?1", params![sub, l]);
        }
    }

    /// A person's name, username, light or dark and language, as `/api/session` gives them to the page.
    pub fn profile(&self, sub: &str) -> (Option<String>, Option<String>, String, Option<String>) {
        self.db
            .lock()
            .unwrap()
            .query_row("SELECT name, username, theme, locale FROM person WHERE sub=?1", [sub], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .optional()
            .ok()
            .flatten()
            .unwrap_or((None, None, "system".into(), None))
    }

    /// A new session; `sid` is the OwnWing session the sign-in came from (its `logout` event ends it).
    pub fn create(&self, p: &Person, ua: Option<&str>, sid: Option<&str>) -> Result<String> {
        let t = auth::random_token(32);
        let n = now();
        self.db.lock().unwrap().execute(
            "INSERT INTO session(token_hash, sub, username, scopes, created_at, last_seen, expires_at, checked_at, user_agent, sid) VALUES(?1,?2,?3,?4,?5,?5,?6,?5,?7,?8)",
            params![hash(&t), p.sub, p.username, p.scopes.join(" "), n, n + SESSION_SECS, ua, sid],
        )?;
        self.prune();
        Ok(t)
    }

    /// Forgets the sessions past their day and the spent token ids whose tokens have expired
    /// (at start, at each sign-in and hourly).
    /// A live session with this token, for tests.
    #[cfg(test)]
    pub(crate) fn create_for_test(&self, sub: &str, usr: &str, token: &str) {
        let c = self.db.lock().unwrap();
        let _ = c.execute(
            "INSERT OR REPLACE INTO session(token_hash, sub, username, scopes, created_at, last_seen, expires_at, checked_at) VALUES(?1,?2,?3,'library shared',?4,?4,?5,?4)",
            params![hash(token), sub, usr, now(), now() + 3600],
        );
    }

    pub fn prune(&self) {
        let n = now();
        let c = self.db.lock().unwrap();
        let _ = c.execute("DELETE FROM session WHERE expires_at <= ?1 OR checked_at <= ?1 - ?2", params![n, SESSION_SECS]);
        let _ = c.execute("DELETE FROM spent_token WHERE exp <= ?1", [n]);
    }

    /// The person a session belongs to, while it lives.
    pub fn person(&self, token: &str) -> Option<Person> {
        let c = self.db.lock().unwrap();
        let n = now();
        let p = c
            .query_row(
                "SELECT sub, username, scopes, checked_at FROM session WHERE token_hash=?1 AND expires_at > ?2 AND checked_at > ?2 - ?3",
                params![hash(token), n, SESSION_SECS],
                |r| Ok(Person { sub: r.get(0)?, username: r.get(1)?, scopes: r.get::<_, String>(2)?.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect(), checked_at: r.get(3)? }),
            )
            .optional()
            .ok()
            .flatten()?;
        let _ = c.execute("UPDATE session SET last_seen=?2 WHERE token_hash=?1 AND last_seen < ?2 - 3600", params![hash(token), n]);
        Some(p)
    }

    pub fn delete(&self, token: &str) {
        let _ = self.db.lock().unwrap().execute("DELETE FROM session WHERE token_hash=?1", [hash(token)]);
    }

    /// Every session of a person (OwnWing revoked them); returns how many.
    pub fn revoke(&self, sub: &str) -> usize {
        self.db.lock().unwrap().execute("DELETE FROM session WHERE sub=?1", [sub]).unwrap_or(0)
    }

    /// A person's sessions started from one OwnWing session (its `logout` event); returns how many.
    pub fn logout(&self, sub: &str, sid: &str) -> usize {
        self.db.lock().unwrap().execute("DELETE FROM session WHERE sub=?1 AND sid=?2", params![sub, sid]).unwrap_or(0)
    }

    /// Everything gateway.db keeps of a person (they are erased): sessions, public links, profile,
    /// the shared albums' grants to them and their leaving. What lives in the shared spaces stays:
    /// the family's photos, the albums they made and the copies they added belong to the others too
    /// (tools/agent/design/multi-user.md § Family and shared albums).
    pub fn forget(&self, sub: &str) -> Result<()> {
        let c = self.db.lock().unwrap();
        c.execute("DELETE FROM session WHERE sub=?1", [sub])?;
        c.execute("DELETE FROM link WHERE sub=?1", [sub])?;
        c.execute("DELETE FROM person WHERE sub=?1", [sub])?;
        c.execute("DELETE FROM shared_grant WHERE kind='person' AND sub=?1", [sub])?;
        c.execute("DELETE FROM shared_left WHERE sub=?1", [sub])?;
        Ok(())
    }

    /// A person's username as gateway.db knows it (their sessions, else their profile).
    fn username(&self, sub: &str) -> Option<String> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT username FROM session WHERE sub=?1 LIMIT 1", [sub], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
            .or_else(|| c.query_row("SELECT username FROM person WHERE sub=?1", [sub], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten())
    }

    /// A public link was made in `sub`'s library.
    pub fn add_link(&self, token: &str, sub: &str) {
        let _ = self.db.lock().unwrap().execute("INSERT INTO link(token, sub) VALUES(?1,?2) ON CONFLICT(token) DO UPDATE SET sub=excluded.sub", params![token, sub]);
    }

    /// Whose library a public link is in, if the link exists.
    pub fn link_sub(&self, token: &str) -> Option<String> {
        self.db.lock().unwrap().query_row("SELECT sub FROM link WHERE token=?1", [token], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn drop_link(&self, token: &str) {
        let _ = self.db.lock().unwrap().execute("DELETE FROM link WHERE token=?1", [token]);
    }
}

/// Spent OwnWing token ids live in gateway.db: a restart never makes a captured token good again.
impl ownwing_id::Spent for Sessions {
    fn spend(&self, jti: &str, exp: i64) -> bool {
        self.db.lock().unwrap().execute("INSERT OR IGNORE INTO spent_token(jti, exp) VALUES(?1,?2)", params![jti, exp]).map(|n| n == 1).unwrap_or(false)
    }
    fn prune(&self, now: i64) {
        let _ = self.db.lock().unwrap().execute("DELETE FROM spent_token WHERE exp <= ?1", [now]);
    }
}

/// One person's library process.
struct Library {
    proc: tokio::process::Child,
    sock: PathBuf,
}

pub struct Gateway {
    pub ownwing_id: OwnWingId,
    pub sessions: Arc<Sessions>,
    pub paths: Paths,
    /// given to every library process: proof a request came through here
    secret: String,
    secure_cookies: bool,
    libraries: tokio::sync::Mutex<HashMap<String, Library>>,
    /// tests: libraries are already listening at these sockets (no process to start)
    fixed: HashMap<String, PathBuf>,
    /// the proxy in front, the only peer whose X-Real-IP is believed (`OWNWING_PROXY_HOST`)
    proxy: Arc<stack::Proxy>,
    /// the key the stack's services (Contacts) send to `/internal/` (`/run/service/photos`)
    internal_key: stack::ServiceKey,
    /// OwnWing's notifications: what Photos posts, and its own Notifications page (notify.rs)
    pub(crate) notifier: stack::Notifier,
    /// when each person was last told their backup is stuck (notify.rs)
    pub(crate) told: Mutex<HashMap<String, std::time::Instant>>,
}

/// A person's library folders, made if missing: (library, data, appdata).
pub fn person_dirs(paths: &Paths, sub: &str, username: &str) -> Result<(PathBuf, PathBuf, PathBuf)> {
    anyhow::ensure!(crate::ownwing_id::valid_sub(sub) && sub != "owner", "not a person's id");
    anyhow::ensure!(valid_username(username), "not a username");
    let lib = paths.users_root.join(username).join("Photos");
    let data = paths.people_data.join(sub);
    let appdata = paths.people_appdata.join(sub);
    std::fs::create_dir_all(lib.join("Camera Uploads")).with_context(|| format!("make {}", lib.display()))?;
    std::fs::create_dir_all(&data)?;
    std::fs::create_dir_all(&appdata)?;
    Ok((lib, data, appdata))
}

impl Gateway {
    pub fn new(paths: Paths, ownwing_id: OwnWingId) -> Result<Self> {
        std::fs::create_dir_all(paths.home.join("run"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(paths.home.join("run"), std::fs::Permissions::from_mode(0o700))?;
        }
        let sessions = Arc::new(Sessions::open(&paths.home.join("gateway.db"))?);
        Ok(Gateway {
            ownwing_id: ownwing_id.for_people().with_spent(sessions.clone()),
            sessions,
            secret: auth::random_token(32),
            secure_cookies: std::env::var("PHOTOS_INSECURE_COOKIES").is_err(),
            libraries: Default::default(),
            fixed: Default::default(),
            proxy: stack::Proxy::from_env(),
            internal_key: stack::ServiceKey::load("photos"),
            notifier: stack::Notifier::from_env(),
            told: Default::default(),
            paths,
        })
    }

    /// Every person's existing public links, read from their catalogues (links made before the
    /// gateway kept them, or while it was down). Returns how many it knows.
    pub fn backfill_links(&self) -> usize {
        let Ok(rd) = std::fs::read_dir(&self.paths.people_data) else { return 0 };
        let mut n = 0;
        for e in rd.flatten() {
            let Some(sub) = e.file_name().to_str().map(str::to_string) else { continue };
            if !ownwing_id::valid_sub(&sub) || sub == "owner" {
                continue;
            }
            let db = e.path().join("catalog.db");
            if !db.is_file() {
                continue;
            }
            let tokens = (|| -> Result<Vec<String>> {
                let c = rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
                let mut q = c.prepare("SELECT token FROM share")?;
                let v = q.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
                Ok(v)
            })();
            match tokens {
                Ok(v) => {
                    for t in v.iter().filter(|t| t.strip_prefix(sub.as_str()).is_some_and(|r| r.starts_with('~'))) {
                        self.sessions.add_link(t, &sub);
                        n += 1;
                    }
                }
                Err(e) => warn!("links of {sub}: {e:#}"),
            }
        }
        n
    }

    /// The socket of a person's library, its process started (or restarted) when needed.
    pub(crate) async fn library(&self, sub: &str, username: &str) -> Result<PathBuf> {
        if let Some(p) = self.fixed.get(sub) {
            return Ok(p.clone());
        }
        let mut libs = self.libraries.lock().await;
        if let Some(l) = libs.get_mut(sub) {
            match l.proc.try_wait() {
                Ok(None) => return Ok(l.sock.clone()),
                Ok(Some(st)) => warn!("library of {sub} stopped ({st}); starting it again"),
                Err(e) => warn!("library of {sub}: {e}"),
            }
            libs.remove(sub);
        }
        let sock = self.paths.home.join("run").join(format!("{sub}.sock"));
        let _ = std::fs::remove_file(&sock);
        let mut cmd = tokio::process::Command::new(std::env::current_exe()?);
        cmd.arg("serve")
            .env("PHOTOS_BIND", format!("unix:{}", sock.display()))
            .env("PHOTOS_GATEWAY_SECRET", &self.secret)
            .env("PHOTOS_LIBRARY_ID", sub)
            .kill_on_drop(true);
        if crate::spaces::is_space(sub) {
            // the family library and the shared albums' store: no one's own
            let (lib, data, appdata) = crate::spaces::space_dirs(&self.paths, sub)?;
            let label = if sub == crate::spaces::FAMILY { "_family/Photos" } else { "_family/Shared Albums" };
            cmd.env("PHOTOS_LIBRARY", lib)
                .env("PHOTOS_DATA", &data)
                .env("PHOTOS_APPDATA", appdata)
                .env_remove("PHOTOS_CATALOG")
                .env("PHOTOS_ML_PREFIX", format!("{}/{sub}", self.paths.people_data_ml.trim_matches('/')))
                .env("PHOTOS_LIBRARY_LABEL", format!("{}/{label}", self.paths.users_label.trim_end_matches('/')));
        } else if sub != "owner" {
            let (lib, data, appdata) = person_dirs(&self.paths, sub, username)?;
            cmd.env("PHOTOS_LIBRARY", lib)
                .env("PHOTOS_DATA", &data)
                .env("PHOTOS_APPDATA", appdata)
                .env_remove("PHOTOS_CATALOG")
                .env("PHOTOS_ML_PREFIX", format!("{}/{sub}", self.paths.people_data_ml.trim_matches('/')))
                .env("PHOTOS_LIBRARY_LABEL", format!("{}/{username}/Photos", self.paths.users_label.trim_end_matches('/')));
        }
        let proc = cmd.spawn().context("start a library")?;
        info!("library of {sub} starting");
        // ready when its socket answers (startup loads the catalogue and the search index)
        for _ in 0..300 {
            if tokio::net::UnixStream::connect(&sock).await.is_ok() {
                libs.insert(sub.to_string(), Library { proc, sock: sock.clone() });
                return Ok(sock);
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        anyhow::bail!("the library of {sub} didn't start")
    }
}

// ---------- the routes ----------

type St = State<Arc<Gateway>>;

/// Sign-in (signin.rs) with the sessions in gateway.db.
impl signin::Store for Gateway {
    fn ownwing_id(&self) -> &OwnWingId {
        &self.ownwing_id
    }
    fn secure_cookies(&self) -> bool {
        self.secure_cookies
    }
    fn session_secs(&self) -> i64 {
        SESSION_SECS
    }
    /// A session for a person; their library folders are made on their first sign-in. Who they
    /// are and their light or dark (the token's `theme`) are kept for `/api/session`.
    fn start(&self, c: &ownwing_id::Claims, device: Option<&str>) -> Result<String> {
        let p = person_of(c);
        if p.sub != "owner" && p.can("library") {
            let (_, data, _) = person_dirs(&self.paths, &p.sub, &p.username)?;
            let _ = std::fs::write(data.join("username"), &p.username);
        }
        self.sessions.remember(&c.sub, c.name.as_deref(), c.usr.as_deref(), ownwing_id::theme_of(c.theme.as_deref()), ownwing_id::locale_of(c.locale.as_deref()).as_deref());
        self.sessions.create(&p, device, c.sid.as_deref())
    }
    fn end(&self, token: &str) {
        self.sessions.delete(token);
    }
    fn event(&self, e: OwnWingEvent) {
        match e {
            OwnWingEvent::Revoke { sub } => {
                let n = self.sessions.revoke(&sub);
                info!("OwnWing: {n} sessions of {sub} revoked");
            }
            OwnWingEvent::Logout { sub, sid } => {
                let n = self.sessions.logout(&sub, &sid);
                info!("OwnWing: {n} sessions of {sub} signed out");
            }
            OwnWingEvent::Prefs { sub, theme, locale } => {
                self.sessions.set_prefs(&sub, theme, locale.as_ref().map(|l| l.as_deref()));
                info!("OwnWing: {sub} now uses {theme}");
            }
            // a newer OwnWing may say more; Photos ignores what it doesn't know (never a revoke)
            OwnWingEvent::Other { evt } => info!("OwnWing event {evt:?} ignored"),
        }
    }
}

/// A person from a verified OwnWing token: their id, username and Photos scopes.
pub(crate) fn person_of(c: &ownwing_id::Claims) -> Person {
    let username = if c.sub == "owner" { "owner".to_string() } else { c.usr.clone().unwrap_or_default() };
    Person { sub: c.sub.clone(), username, scopes: ownwing_id::scopes_of(c), checked_at: now() }
}

pub fn router(gw: Arc<Gateway>) -> Router {
    Router::new()
        .merge(signin::routes(gw.clone()))
        .merge(crate::mcp::routes(gw.clone()))
        .fallback(handle)
        .layer(axum::middleware::from_fn_with_state(gw.clone(), same_app))
        // outermost: X-Real-IP is the client's address from here on (believed only from the proxy)
        .layer(axum::middleware::from_fn_with_state(gw.proxy.clone(), stack::proxy::layer))
        .with_state(gw)
}

/// A browser's write comes from Photos' own pages, whatever it reaches: sign-out, a library, the
/// family library, a shared album (auth.rs `cross_site`).
async fn same_app(State(gw): St, req: Request, next: axum::middleware::Next) -> Response {
    match auth::cross_site(req.method(), req.uri().path(), req.headers(), &gw.ownwing_id.public_url, !gw.secure_cookies) {
        // only another site's page ever gets this: plain English, like the sign-in's own refusals
        Some(why) => json_err(StatusCode::FORBIDDEN, why),
        None => next.run(req).await,
    }
}

/// What a signed-out browser may load: the app shell's own files (from the owner's library, the
/// same for everyone). Every other page a signed-out browser opens gets the shell itself.
fn shell_path(path: &str) -> bool {
    let file = matches!(path, "/" | "/index.html" | "/manifest.webmanifest" | "/sw.js" | "/favicon.ico") || path.starts_with("/assets/") || path.starts_with("/icons/") || path.starts_with("/flock/");
    file && !path.split('/').any(|s| s == ".." || s == ".")
}

/// Paths the server answers itself (not pages of the app): signed out, they get 401.
fn server_path(path: &str) -> bool {
    ["/api/", "/t/", "/map/", "/auth/"].iter().any(|p| path.starts_with(p)) || path == "/api"
}

/// The client's address, as `stack::proxy::layer` (in front of every route) found it: the proxy's
/// `X-Real-IP` (Caddy's, or the install's own proxy's, `OWNWING_PROXY_HOST`), else the connection's.
fn client_addr(req: &Request) -> String {
    req.extensions().get::<stack::Client>().and_then(|c| c.ip).map(|ip| ip.to_string()).unwrap_or_else(|| "unknown".into())
}

/// A page load (a person in a browser, not the app's own calls) that the gateway can't serve gets
/// OwnWing's page instead of the JSON (`page.rs`): a library that isn't answering.
async fn handle(st: St, req: Request) -> Response {
    let html = matches!(*req.method(), Method::GET | Method::HEAD) && !server_path(req.uri().path()) && page::wants_html(req.headers());
    let again = signin::safe_next(req.uri().path_and_query().map(|p| p.as_str())).to_string();
    let hdrs = req.headers().clone();
    let locale = auth::cookie_token(&hdrs).and_then(|t| st.sessions.person(&t)).and_then(|p| st.sessions.profile(&p.sub).3);
    let res = crate::lang::scoped(crate::lang::pick(&hdrs, locale.as_deref()), answer(st, req)).await;
    let from_gateway = res.headers().get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json"));
    if html && res.status() == StatusCode::BAD_GATEWAY && from_gateway {
        // a person's own language when their session is known, else the browser's
        let tr = page::translator(&hdrs, locale.as_deref());
        let p = Problem {
            symbol: Symbol::Offline,
            title: tr.t("photos.page.offline.title", "Photos isn't answering", &[]),
            text: tr.t("photos.page.offline.text", "Your library is starting, or stopped for a moment. Try again shortly.", &[]),
            action: tr.t("photos.error.try_again", "Try again", &[]),
            href: &again,
        };
        return page::problem(StatusCode::BAD_GATEWAY, &p, &tr);
    }
    res
}

/// An error the gateway itself answers with (JSON), in the language `handle` scoped for this request.
pub(crate) fn gw_err(status: StatusCode, id: &str, english: &str) -> Response {
    json_err(status, &crate::lang::t(id, english, &[]))
}

async fn answer(State(gw): St, mut req: Request) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    // OwnWing's service calls about one person (service.rs): answered here, never by a library
    if let Some((evt, want)) = service_route(&path) {
        if method != want {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        return service_call(&gw, evt, req.headers()).await;
    }
    let client = client_addr(&req);
    // the gateway's own calls to its libraries (spaces.rs); never a client's
    if path == "/api/internal" || path.starts_with("/api/internal/") {
        return gw_err(StatusCode::NOT_FOUND, "photos.api.not_found", "not found");
    }
    // a public link: to the library its token names, without anyone's identity
    if let Some(rest) = path.strip_prefix("/api/public/") {
        let token = rest.split('/').next().unwrap_or("").to_string();
        let sub = token.split_once('~').map(|(s, _)| s).unwrap_or("owner").to_string();
        if !ownwing_id::valid_sub(&sub) {
            return gw_err(StatusCode::NOT_FOUND, "photos.api.no_such_link", "no such link");
        }
        // a person's library starts only for a link it really has (the owner's always runs)
        if sub != "owner" && gw.sessions.link_sub(&token).as_deref() != Some(sub.as_str()) {
            return gw_err(StatusCode::NOT_FOUND, "photos.api.no_such_link", "no such link");
        }
        // a person's library is known once they signed in; their username is in their sessions
        let username = if sub == "owner" { Some("owner".to_string()) } else { gw.username_of(&sub) };
        let Some(username) = username else { return gw_err(StatusCode::NOT_FOUND, "photos.api.no_such_link", "no such link") };
        let sock = match gw.library(&sub, &username).await {
            Ok(sock) => sock,
            Err(e) => {
                warn!("public link: {e:#}");
                return gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering");
            }
        };
        let res = proxy(&gw, &sock, req, None, &client).await;
        // a link deleted in its library: forget it here too
        if sub != "owner" && rest == token && res.status() == StatusCode::NOT_FOUND {
            gw.sessions.drop_link(&token);
        }
        return res;
    }
    // the stack's own services (Contacts): a short list of reads as a person, with Photos' internal key
    if let Some(rest) = path.strip_prefix("/internal/") {
        return internal(&gw, req, rest, &method).await;
    }
    let token = auth::cookie_token(req.headers());
    let who = token.as_deref().and_then(|t| gw.sessions.person(t));
    if path == "/api/session" && method == Method::GET {
        let mut v = json!({"signed_in": who.as_ref().is_some_and(|p| p.can("library"))});
        if let Some(p) = &who {
            // the person's light or dark (OwnWing's, per person) and who they are, for the page
            let (name, username, theme, locale) = gw.sessions.profile(&p.sub);
            v["theme"] = json!(theme);
            v["locale"] = json!(locale);
            v["user"] = json!({ "name": name, "username": username, "sub": p.sub });
            // what living together this person takes part in (spaces.rs)
            v["sharing"] = json!(p.can("shared"));
            v["family"] = json!(crate::spaces::in_family(p));
        }
        return axum::Json(v).into_response();
    }
    let Some(who) = who else {
        // signed out: only the app shell, from the owner's library (it signs in through /auth/login)
        let shell = matches!(method, Method::GET | Method::HEAD) && !server_path(&path);
        if !shell {
            return gw_err(StatusCode::UNAUTHORIZED, "photos.api.sign_in_first", "sign in first");
        }
        if !shell_path(&path) {
            // a page of the app (/library, /s/<token>, …): the shell, which routes on its own
            *req.uri_mut() = axum::http::Uri::from_static("/");
        }
        return match gw.library("owner", "owner").await {
            Ok(sock) => proxy(&gw, &sock, req, None, &client).await,
            Err(e) => {
                warn!("{e:#}");
                gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering")
            }
        };
    };
    // Photos' own Notifications page: OwnWing's list for this person and this app only (notify.rs)
    if path.starts_with("/api/notifications") {
        return crate::notify::relay(&gw, &who, req).await;
    }
    serve_person(&gw, &who, req, &client).await
}

/// One signed-in person's request, wherever it came from (a browser's session, or a coding agent's
/// call through the MCP server, mcp.rs): their own library, the family library and shared albums.
pub(crate) async fn serve_person(gw: &Arc<Gateway>, who: &Person, req: Request, client: &str) -> Response {
    let (path, method) = (req.uri().path().to_string(), req.method().clone());
    // the family library and shared albums (spaces.rs); the rest is the person's own library
    let mut req = match crate::spaces::route(gw, who, req, client).await {
        Ok(res) => return res,
        Err(req) => req,
    };
    if !who.can("library") {
        // a guest: only shared albums (above)
        if matches!(method, Method::GET | Method::HEAD) && !server_path(&path) && page::wants_html(req.headers()) {
            let tr = page::translator(req.headers(), gw.sessions.profile(&who.sub).3.as_deref());
            let p = Problem {
                symbol: Symbol::Locked,
                title: tr.t("photos.page.guest.title", "Nothing here for you yet", &[]),
                text: tr.t("photos.page.guest.text", "Nothing in Photos is shared with you yet. Ask whoever runs OwnWing if you should have a library of your own.", &[]),
                action: tr.t("photos.error.back_to_ownwing", "Back to OwnWing", &[]),
                href: "/auth/apps",
            };
            return page::problem(StatusCode::FORBIDDEN, &p, &tr);
        }
        return gw_err(StatusCode::FORBIDDEN, "photos.api.nothing_shared", "Nothing in Photos is shared with you yet.");
    }
    let sock = match gw.library(&who.sub, &who.username).await {
        Ok(s) => s,
        Err(e) => {
            warn!("{e:#}");
            return gw_err(StatusCode::BAD_GATEWAY, "photos.api.library_down", "Your library isn't answering. Try again in a moment.");
        }
    };
    // a new public link: noted here, so the link can start this library later
    let new_link = method == Method::POST && path == "/api/shares";
    if new_link {
        // a plain answer to read (never compressed)
        req.headers_mut().remove(header::ACCEPT_ENCODING);
    }
    let res = proxy(gw, &sock, req, Some(who), client).await;
    if method == Method::POST && path == "/api/backup/assets" && res.status() == StatusCode::INSUFFICIENT_STORAGE {
        crate::notify::backup_failed(gw, &who.sub);
    }
    if new_link && res.status() == StatusCode::OK {
        let (parts, body) = res.into_parts();
        let Ok(bytes) = axum::body::to_bytes(body, 64 << 10).await else { return gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering") };
        let token = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v.get("token").and_then(Value::as_str).map(str::to_string));
        match token {
            Some(t) if t.split_once('~').map(|(s, _)| s).unwrap_or("owner") == who.sub => gw.sessions.add_link(&t, &who.sub),
            other => warn!("a new link of {} not noted: {other:?}", who.sub),
        }
        return Response::from_parts(parts, Body::from(bytes));
    }
    res
}

/// The routes of OwnWing's service calls: the token's `evt` each takes, and its method.
fn service_route(path: &str) -> Option<(&'static str, Method)> {
    match path {
        "/api/usage" => Some(("usage", Method::GET)),
        "/api/export" => Some(("export", Method::POST)),
        "/api/erase" => Some(("erase", Method::POST)),
        _ => None,
    }
}

/// Storage, export or erase of the person a valid service token names (packages/contracts/workspace).
async fn service_call(gw: &Arc<Gateway>, evt: &'static str, h: &axum::http::HeaderMap) -> Response {
    let sub = match crate::service::caller(&gw.ownwing_id, h, evt) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let client = gw.ownwing_id.client.clone();
    let internal = || gw_err(StatusCode::INTERNAL_SERVER_ERROR, "photos.api.internal", "Something went wrong on the server. Try again in a moment.");
    match evt {
        "usage" => {
            let g = gw.clone();
            match tokio::task::spawn_blocking(move || g.usage(&sub)).await {
                Ok((bytes, items)) => crate::service::usage(&client, bytes, items),
                Err(e) => {
                    warn!("usage: {e}");
                    internal()
                }
            }
        }
        "export" => match gw.library_folder(&sub) {
            Some(root) => crate::service::export(root, "Photos").await,
            None => StatusCode::NO_CONTENT.into_response(),
        },
        _ if sub == "owner" => crate::service::owner_refused(),
        _ => match gw.erase(&sub).await {
            Ok(()) => crate::service::erased(&client),
            Err(e) => {
                warn!("erase of {sub}: {e:#}");
                internal()
            }
        },
    }
}

/// What another service of the stack may do in a person's library: `/internal/<sub>/<api path>`.
/// The people and their faces, and naming a person (Contacts links its contacts to Photos' people).
/// Only with the key to Photos' internal routes (`X-OwnWing-Internal-Key`, `/run/service/photos`:
/// Contacts holds it, no extension does); else 403.
fn internal_allowed(method: &Method, api: &str) -> bool {
    let id = |rest: &str| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    match (method, api) {
        (&Method::GET, "/api/people") => true,
        (&Method::GET | &Method::PATCH, p) if p.starts_with("/api/people/") => id(&p["/api/people/".len()..]),
        (&Method::GET, p) if p.starts_with("/api/face/") => id(&p["/api/face/".len()..]),
        _ => false,
    }
}

async fn internal(gw: &Gateway, req: Request, rest: &str, method: &Method) -> Response {
    let nope = || gw_err(StatusCode::NOT_FOUND, "photos.api.not_found", "not found");
    if !gw.internal_key.accepts(req.headers()) {
        return json_err(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some((sub, api)) = rest.split_once('/') else { return nope() };
    let api = format!("/{api}");
    if !ownwing_id::valid_sub(sub) || !internal_allowed(method, &api) {
        return nope();
    }
    let username = if sub == "owner" { Some("owner".to_string()) } else { gw.username_of(sub) };
    let Some(username) = username else { return nope() };
    let sock = match gw.library(sub, &username).await {
        Ok(s) => s,
        Err(e) => {
            warn!("internal: {e:#}");
            return gw_err(StatusCode::BAD_GATEWAY, "photos.api.library_down", "Your library isn't answering. Try again in a moment.");
        }
    };
    let query = req.uri().query().map(|q| format!("?{q}")).unwrap_or_default();
    let mut req = req;
    let Ok(uri) = format!("{api}{query}").parse() else { return nope() };
    *req.uri_mut() = uri;
    let person = Person { sub: sub.to_string(), username, scopes: vec!["library".to_string()], checked_at: now() };
    proxy(gw, &sock, req, Some(&person), "internal").await
}

impl Gateway {
    /// The libraries running now (and, in tests, the fixed ones).
    pub(crate) async fn running(&self) -> Vec<String> {
        let mut v: Vec<String> = self.libraries.lock().await.keys().cloned().collect();
        v.extend(self.fixed.keys().filter(|k| !v.contains(k)).cloned().collect::<Vec<_>>());
        v
    }

    /// A person's Photos folder (the owner's library, or `<users>/<username>/Photos`); None for a
    /// person Photos never knew.
    fn library_folder(&self, sub: &str) -> Option<PathBuf> {
        if sub == "owner" {
            return Some(self.paths.owner.library.clone());
        }
        if !ownwing_id::valid_sub(sub) {
            return None;
        }
        self.username_of(sub).filter(|u| valid_username(u)).map(|u| self.paths.users_root.join(u).join("Photos"))
    }

    /// What a person's Photos takes (their library, its catalogue, thumbnails, trash and originals)
    /// and how many photos and videos it holds. Blocking. A person never seen: (0, 0).
    fn usage(&self, sub: &str) -> (u64, u64) {
        let p = &self.paths;
        if sub == "owner" {
            // the owner's data and app data folders hold everyone else's, and the gateway's own
            let others = [p.people_data.clone(), p.people_appdata.clone(), p.home.clone(), p.users_root.clone()];
            let roots = [p.owner.library.clone(), p.owner.data.clone(), p.owner.appdata.clone()];
            let mut bytes = crate::service::folders_bytes(&roots, &others);
            if !roots.iter().any(|r| p.owner.catalog.starts_with(r)) {
                bytes = bytes.saturating_add(crate::service::catalog_bytes(&p.owner.catalog));
            }
            return (bytes, crate::service::items_of(&p.owner.catalog));
        }
        if !ownwing_id::valid_sub(sub) {
            return (0, 0);
        }
        let data = p.people_data.join(sub);
        let mut roots = vec![data.clone(), p.people_appdata.join(sub)];
        roots.extend(self.library_folder(sub));
        (crate::service::folders_bytes(&roots, &[]), crate::service::items_of(&data.join("catalog.db")))
    }

    /// Erases a person from Photos for good (OwnWing removes them): their sessions, public links
    /// and profile first (nobody reaches their library any more), then their library process, then
    /// their library folder, data and app data. Nothing there is fine (idempotent). Never the owner.
    async fn erase(&self, sub: &str) -> Result<()> {
        anyhow::ensure!(ownwing_id::valid_sub(sub) && sub != "owner", "not a person's id");
        // read before their data (which names them) goes
        let library = self.library_folder(sub);
        self.sessions.forget(sub)?;
        if let Some(mut l) = self.libraries.lock().await.remove(sub) {
            let _ = l.proc.kill().await;
        }
        let mut dirs = vec![self.paths.people_data.join(sub), self.paths.people_appdata.join(sub)];
        dirs.extend(library);
        let sock = self.paths.home.join("run").join(format!("{sub}.sock"));
        let who = sub.to_string();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let _ = std::fs::remove_file(sock);
            for d in dirs {
                match std::fs::remove_dir_all(&d) {
                    Ok(()) => info!("erased {} of {who}", d.display()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e).with_context(|| format!("erase {}", d.display())),
                }
            }
            Ok(())
        })
        .await??;
        Ok(())
    }

    pub(crate) fn username_of(&self, sub: &str) -> Option<String> {
        self.sessions.username(sub).or_else(|| {
            // nobody signed in right now: the library folder still names them
            std::fs::read_to_string(self.paths.people_data.join(sub).join("username")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        })
    }
}

/// Passes a request to a library over its socket, with who is asking (or nobody) and from where,
/// and streams the answer back (video, events).
async fn proxy(gw: &Gateway, sock: &Path, req: Request, who: Option<&Person>, client: &str) -> Response {
    proxy_with(gw, sock, req, who, client, false).await
}

/// `proxy`, and for the gateway's own calls (`spaces::internal`) the header that marks them.
pub(crate) async fn proxy_with(gw: &Gateway, sock: &Path, mut req: Request, who: Option<&Person>, client: &str, internal: bool) -> Response {
    let h = req.headers_mut();
    for name in [auth::GATEWAY_SECRET_HEADER, auth::GATEWAY_SUB_HEADER, auth::GATEWAY_SCOPES_HEADER, auth::GATEWAY_CLIENT_HEADER, auth::GATEWAY_LOCALE_HEADER, auth::GATEWAY_ACTOR_HEADER, crate::family::INTERNAL_HEADER] {
        h.remove(name);
    }
    // a coding agent acting for the person (mcp.rs): named for the library's history
    if let Ok(actor) = crate::mcp::ACTOR.try_with(|a| a.clone())
        && let Ok(v) = HeaderValue::from_str(&actor)
    {
        h.insert(auth::GATEWAY_ACTOR_HEADER, v);
    }
    if internal {
        h.insert(crate::family::INTERNAL_HEADER, HeaderValue::from_static("1"));
    }
    // the secret vouches for what the gateway adds: the client's address always, the person when signed in
    h.insert(auth::GATEWAY_SECRET_HEADER, HeaderValue::from_str(&gw.secret).expect("secret"));
    if let Ok(v) = HeaderValue::from_str(client) {
        h.insert(auth::GATEWAY_CLIENT_HEADER, v);
    }
    if let Some(p) = who {
        h.insert(auth::GATEWAY_SUB_HEADER, HeaderValue::from_str(&p.sub).expect("sub"));
        if let Some(l) = gw.sessions.profile(&p.sub).3.and_then(|l| HeaderValue::from_str(&l).ok()) {
            h.insert(auth::GATEWAY_LOCALE_HEADER, l);
        }
        h.insert(auth::GATEWAY_SCOPES_HEADER, HeaderValue::from_str(&p.scopes.join(" ")).unwrap_or(HeaderValue::from_static("")));
    }
    let pq = req.uri().path_and_query().map(|x| x.as_str().to_string()).unwrap_or_else(|| "/".into());
    *req.uri_mut() = pq.parse().unwrap_or_default();
    let stream = match tokio::net::UnixStream::connect(sock).await {
        Ok(s) => s,
        Err(e) => {
            warn!("library socket: {e}");
            return gw_err(StatusCode::BAD_GATEWAY, "photos.api.library_down", "Your library isn't answering. Try again in a moment.");
        }
    };
    let (mut sender, conn) = match hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream)).await {
        Ok(x) => x,
        Err(e) => {
            warn!("library handshake: {e}");
            return gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering");
        }
    };
    tokio::spawn(async move {
        let _ = conn.await;
    });
    match sender.send_request(req).await {
        Ok(res) => res.map(Body::new),
        Err(e) => {
            warn!("library request: {e}");
            gw_err(StatusCode::BAD_GATEWAY, "photos.page.offline.title", "Photos isn't answering")
        }
    }
}

/// `photos gateway`: Photos for everyone. The owner's library starts at once.
pub fn run() -> Result<()> {
    let bind = var("PHOTOS_GATEWAY_BIND", "0.0.0.0:8080");
    let gw = Arc::new(Gateway::new(Paths::from_env(), OwnWingId::from_env())?);
    info!("{} public links of people's libraries known", gw.backfill_links());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build()?;
    rt.block_on(async move {
        let g = gw.clone();
        tokio::spawn(async move {
            if let Err(e) = g.library("owner", "owner").await {
                warn!("{e:#}");
            }
        });
        // the phone's backup, sent to the family library by each person's rules (spaces.rs)
        let g = gw.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let n = crate::spaces::sweep(&g).await;
                if n > 0 {
                    info!("{n} photos sent to the family library by their owners' rules");
                }
            }
        });
        // sessions past their day and expired token ids leave the database
        let g = gw.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                g.sessions.prune();
            }
        });
        let listener = tokio::net::TcpListener::bind(&bind).await?;
        info!("Photos gateway listening on {bind}");
        axum::serve(listener, router(gw.clone()).into_make_service_with_connect_info::<SocketAddr>())
            .with_graceful_shutdown(async {
                let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
                tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
                info!("shutting down");
            })
            .await?;
        // the libraries stop with the gateway (kill_on_drop)
        gw.libraries.lock().await.clear();
        Ok::<_, anyhow::Error>(())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::http::HeaderMap;
    use axum::routing::{get, post};

    pub(crate) fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("photos-gw-{name}-{}", auth::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub(crate) fn paths(root: &Path) -> Paths {
        Paths {
            home: root.join("gateway"),
            users_root: root.join("users"),
            people_data: root.join("data/libraries"),
            people_appdata: root.join("appdata/libraries"),
            people_data_ml: "libraries".into(),
            users_label: "/users".into(),
            owner: Owned { library: root.join("photos"), data: root.join("data"), appdata: root.join("appdata"), catalog: root.join("data/catalog.db") },
        }
    }

    /// A stand-in library on a socket: answers who it is and who the gateway said is asking.
    async fn fake_library(sock: PathBuf, name: &'static str) {
        let app = Router::new()
            .route("/api/whoami", get(move |h: HeaderMap| async move {
                let v = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
                axum::Json(json!({ "library": name, "sub": v(auth::GATEWAY_SUB_HEADER), "scopes": v(auth::GATEWAY_SCOPES_HEADER), "client": v(auth::GATEWAY_CLIENT_HEADER) }))
            }))
            .route("/api/settings", get(|| async { axum::Json(json!({ "trash_days": 30 })) }))
            .route("/api/people", get(move |h: HeaderMap| async move {
                axum::Json(json!([{ "id": 1, "name": name, "sub": h.get(auth::GATEWAY_SUB_HEADER).and_then(|v| v.to_str().ok()) }]))
            }))
            // a new link: the person's library names its tokens `<sub>~…`
            .route("/api/shares", post(move || async move { axum::Json(json!({ "id": 1, "token": if name == "owner" { "plainOwnerToken".to_string() } else { "u_abcdefgh23~abc".to_string() } })) }))
            .route("/api/public/{token}", get(move |axum::extract::Path(t): axum::extract::Path<String>| async move {
                if t.ends_with("gone") { (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "not found" }))).into_response() } else { axum::Json(json!({ "library": name })).into_response() }
            }))
            .fallback(move |uri: axum::http::Uri| async move { format!("shell from {name}: {}", uri.path()) });
        let l = tokio::net::UnixListener::bind(&sock).unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    }

    /// A GET for a person's library, by a session made for the occasion (what the web does).
    pub(crate) async fn get_bytes(gw: &Arc<Gateway>, sub: &str, usr: &str, path: &str) -> Vec<u8> {
        let token = format!("test-{sub}");
        gw.sessions.create_for_test(sub, usr, &token);
        bytes(gw, path, &format!("photos_session={token}")).await.1
    }

    pub(crate) async fn call(gw: &Arc<Gateway>, method: &str, path: &str, cookie: Option<&str>, body: Option<Value>) -> (StatusCode, Value, Vec<String>) {
        use tower::ServiceExt;
        let mut r = Request::builder().method(method).uri(path).header("x-photos-sub", "owner").header("x-photos-gateway", "forged").header("x-photos-client", "6.6.6.6");
        if let Some(c) = cookie {
            r = r.header(header::COOKIE, c);
        }
        let req = match body {
            Some(b) => r.header(header::CONTENT_TYPE, "application/json").body(Body::from(b.to_string())).unwrap(),
            None => r.body(Body::empty()).unwrap(),
        };
        let res = router(gw.clone()).oneshot(req).await.unwrap();
        let status = res.status();
        let set = res.headers().get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_string()).collect();
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into())), set)
    }

    pub(crate) fn signed(key: &ed25519_dalek::SigningKey, claims: &Value) -> String {
        use base64::Engine;
        use ed25519_dalek::Signer;
        let e = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
        let h = e(br#"{"alg":"EdDSA","typ":"JWT","kid":"t"}"#);
        let p = e(claims.to_string().as_bytes());
        let sig = key.sign(format!("{h}.{p}").as_bytes());
        format!("{h}.{p}.{}", e(&sig.to_bytes()))
    }

    fn device_token(key: &ed25519_dalek::SigningKey, sub: &str, usr: &str, scope: Option<&str>) -> String {
        let n = now();
        let mut c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": sub, "usr": usr, "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "auth_time": n - 10, "amr": ["device"] });
        if let Some(s) = scope {
            c["scope"] = json!(s);
        }
        signed(key, &c)
    }

    const INTERNAL_KEY: &str = "test-internal-key-0123456789abcdef0123456789abcdef";

    /// A call to `/internal/…` as another service of the stack makes it, with `key` or none.
    async fn internal_call(gw: &Arc<Gateway>, method: &str, path: &str, key: Option<&str>) -> (StatusCode, Value) {
        use tower::ServiceExt;
        let mut r = Request::builder().method(method).uri(path);
        if let Some(k) = key {
            r = r.header(stack::service::HEADER, k);
        }
        let res = router(gw.clone()).oneshot(r.body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    /// X-Real-IP is believed from the proxy only: the address a library hears about.
    #[tokio::test]
    async fn the_client_address_is_the_proxys_word_only() {
        use tower::ServiceExt;
        let root = tmp("proxy");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.proxy = Arc::new(stack::Proxy::new("172.18.0.2"));
        let o = root.join("owner.sock");
        fake_library(o.clone(), "owner").await;
        gw.fixed.insert("owner".into(), o);
        let gw = Arc::new(gw);
        gw.sessions.create_for_test("owner", "alex", "test-owner");
        let from = |peer: &str| {
            let mut r = Request::builder().uri("/api/whoami").header(header::COOKIE, "photos_session=test-owner").header("x-real-ip", "192.168.1.20").body(Body::empty()).unwrap();
            r.extensions_mut().insert(axum::extract::ConnectInfo(SocketAddr::new(peer.parse().unwrap(), 40000)));
            r
        };
        for (peer, client) in [("172.18.0.2", "192.168.1.20"), ("172.18.0.9", "172.18.0.9"), ("203.0.113.9", "203.0.113.9")] {
            let res = router(gw.clone()).oneshot(from(peer)).await.unwrap();
            let v: Value = serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap()).unwrap();
            assert_eq!(v["client"], json!(client), "from {peer}");
        }
    }

    /// A library with no room answers a backup upload with 507: the gateway tells the person, once.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_backup_refused_for_room_posts_backup_failed() {
        let (url, seen) = crate::notify::fake::start().await;
        let root = tmp("full");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        gw.notifier = stack::Notifier::new(&url, stack::ServiceKey::new(crate::notify::fake::KEY));
        let s = root.join("sara.sock");
        let app = Router::new().route("/api/backup/assets", post(|| async { (StatusCode::INSUFFICIENT_STORAGE, axum::Json(json!({ "error": "your backup space is full" }))) }));
        let l = tokio::net::UnixListener::bind(&s).unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        gw.fixed.insert("u_abcdefgh23".into(), s);
        let gw = Arc::new(gw);
        let sara = sign_in(&gw, &key, "u_abcdefgh23", "sara", "library shared").await;
        for _ in 0..2 {
            let (code, _, _) = call(&gw, "POST", "/api/backup/assets", Some(&sara), Some(json!({}))).await;
            assert_eq!(code, StatusCode::INSUFFICIENT_STORAGE);
        }
        let got = crate::notify::fake::posted(&seen, 1).await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        assert_eq!(crate::notify::fake::posted(&seen, 1).await.len(), 1, "{got:?}");
        assert_eq!((got[0].1["sub"].as_str(), got[0].1["kind"].as_str()), (Some("u_abcdefgh23"), Some("backup.failed")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn each_person_reaches_only_their_library() {
        let root = tmp("people");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        gw.internal_key = stack::ServiceKey::new(INTERNAL_KEY);
        let (o, s) = (root.join("owner.sock"), root.join("sara.sock"));
        fake_library(o.clone(), "owner").await;
        fake_library(s.clone(), "sara").await;
        gw.fixed.insert("owner".into(), o);
        gw.fixed.insert("u_abcdefgh23".into(), s);
        let gw = Arc::new(gw);

        // signed out: no API, but the app shell (from the owner's library, the same for everyone)
        assert_eq!(call(&gw, "GET", "/api/whoami", None, None).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(&gw, "GET", "/", None, None).await.1, json!("shell from owner: /"));

        // Sara's phone signs in: her library folders are made, her session reaches her library only
        let (code, v, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": device_token(&key, "u_abcdefgh23", "sara", Some("library shared")) }))).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let sara = set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string();
        // the cookie lives as long as the session really does
        assert!(set.iter().any(|c| c.starts_with("photos_session=") && c.ends_with(&format!("Max-Age={SESSION_SECS}"))), "{set:?}");
        assert!(root.join("users/sara/Photos/Camera Uploads").is_dir());
        assert!(root.join("data/libraries/u_abcdefgh23").is_dir() && root.join("appdata/libraries/u_abcdefgh23").is_dir());
        let (_, v, _) = call(&gw, "GET", "/api/whoami", Some(&sara), None).await;
        // the forged headers the request came with were replaced by the gateway's
        assert_eq!(v, json!({ "library": "sara", "sub": "u_abcdefgh23", "scopes": "library shared", "client": "unknown" }));
        // the owner reaches theirs
        let (_, _, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": device_token(&key, "owner", "alex", Some("library purge links shared")) }))).await;
        let owner = set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string();
        let (_, v, _) = call(&gw, "GET", "/api/whoami", Some(&owner), None).await;
        assert_eq!((v["library"].as_str(), v["scopes"].as_str()), (Some("owner"), Some("library purge links shared")));

        // the stack's own services (Contacts) read a person's people, only those routes, with Photos' internal key
        let (code, v) = internal_call(&gw, "GET", "/internal/u_abcdefgh23/api/people", Some(INTERNAL_KEY)).await;
        assert_eq!((code, v[0]["name"].as_str(), v[0]["sub"].as_str()), (StatusCode::OK, Some("sara"), Some("u_abcdefgh23")));
        assert_eq!(internal_call(&gw, "GET", "/internal/u_abcdefgh23/api/settings", Some(INTERNAL_KEY)).await.0, StatusCode::NOT_FOUND);
        assert_eq!(internal_call(&gw, "POST", "/internal/u_abcdefgh23/api/people", Some(INTERNAL_KEY)).await.0, StatusCode::NOT_FOUND);
        assert_eq!(internal_call(&gw, "GET", "/internal/u_zzzzzzzzzz/api/people", Some(INTERNAL_KEY)).await.0, StatusCode::NOT_FOUND);
        // without the key (an extension on the stack's network), or with another: refused, even a route it may use
        for key in [None, Some("another-key-0123456789abcdef0123456789abcdef"), Some(&INTERNAL_KEY[1..])] {
            assert_eq!(internal_call(&gw, "GET", "/internal/u_abcdefgh23/api/people", key).await, (StatusCode::FORBIDDEN, json!({ "error": "forbidden" })), "{key:?}");
        }
        assert!(internal_allowed(&Method::PATCH, "/api/people/7") && internal_allowed(&Method::GET, "/api/face/12") && !internal_allowed(&Method::GET, "/api/face/12/x") && !internal_allowed(&Method::DELETE, "/api/people/7"));

        // Settings comes from the person's library; signed-in devices live in OwnWing only
        let (_, v, _) = call(&gw, "GET", "/api/settings", Some(&sara), None).await;
        assert_eq!(v["trash_days"], 30);

        // light or dark: from the token at sign-in (none = system), then from OwnWing's prefs event
        let (_, v, _) = call(&gw, "GET", "/api/session", Some(&sara), None).await;
        assert_eq!((v["signed_in"].as_bool(), v["theme"].as_str(), v["user"]["username"].as_str()), (Some(true), Some("system"), Some("sara")));
        let n = now();
        let prefs = |theme: &str| signed(&key, &json!({ "iss": "https://ownwing.ownwing.localhost", "sub": "u_abcdefgh23", "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "evt": "prefs", "theme": theme }));
        assert_eq!(call(&gw, "POST", "/auth/events", None, Some(json!({ "token": prefs("dark") }))).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", "/api/session", Some(&sara), None).await.1["theme"], "dark");
        assert_eq!(call(&gw, "GET", "/api/session", Some(&owner), None).await.1["theme"], "system", "only hers");
        // a second phone of hers signs in with a themed token: every session of hers follows it
        let mut c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": "u_abcdefgh23", "usr": "sara", "name": "Sara", "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "auth_time": n - 10, "amr": ["device"], "scope": "library shared", "theme": "light" });
        let (_, _, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": signed(&key, &c) }))).await;
        let sara2 = set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string();
        for s in [&sara, &sara2] {
            let v = call(&gw, "GET", "/api/session", Some(s), None).await.1;
            assert_eq!((v["theme"].as_str(), v["user"]["name"].as_str()), (Some("light"), Some("Sara")));
        }
        call(&gw, "POST", "/api/logout", Some(&sara2), None).await;
        // an event Photos doesn't know is accepted and ignored: never a revoke
        c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": "u_abcdefgh23", "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "evt": "hello" });
        assert_eq!(call(&gw, "POST", "/auth/events", None, Some(json!({ "token": signed(&key, &c) }))).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&sara), None).await.0, StatusCode::OK);

        // public links go to the library their token names; plain tokens are the owner's. A
        // person's library is reached only for a link it has: unknown tokens never start it
        assert_eq!(call(&gw, "GET", "/api/public/u_abcdefgh23~abc", None, None).await.0, StatusCode::NOT_FOUND);
        let (code, v, _) = call(&gw, "POST", "/api/shares", Some(&sara), Some(json!({ "ids": [1] }))).await;
        assert_eq!((code, v["token"].as_str()), (StatusCode::OK, Some("u_abcdefgh23~abc")), "the answer passes through");
        assert_eq!(call(&gw, "GET", "/api/public/u_abcdefgh23~abc", None, None).await.1["library"], "sara");
        assert_eq!(call(&gw, "GET", "/api/public/u_abcdefgh23~abc/timeline", None, None).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", "/api/public/abc", None, None).await.1["library"], "owner");
        assert_eq!(call(&gw, "GET", "/api/public/u_zzzzzzzzzz~abc", None, None).await.0, StatusCode::NOT_FOUND);
        // a link its library no longer has is forgotten
        gw.sessions.add_link("u_abcdefgh23~gone", "u_abcdefgh23");
        assert_eq!(call(&gw, "GET", "/api/public/u_abcdefgh23~gone", None, None).await.0, StatusCode::NOT_FOUND);
        assert_eq!(gw.sessions.link_sub("u_abcdefgh23~gone"), None);

        // a guest has no library yet
        let (_, _, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": device_token(&key, "u_guestguest", "guest", Some("shared")) }))).await;
        let guest = set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string();
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&guest), None).await.0, StatusCode::FORBIDDEN);
        assert!(!root.join("users/guest").exists());
        // in a browser, the page says so (OwnWing's page); its API calls keep the JSON
        {
            use tower::ServiceExt;
            let req = Request::builder().uri("/library").header(header::COOKIE, &guest).header(header::ACCEPT, "text/html,*/*;q=0.8").body(Body::empty()).unwrap();
            let res = router(gw.clone()).oneshot(req).await.unwrap();
            assert_eq!((res.status(), res.headers()[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::FORBIDDEN, "text/html; charset=utf-8"));
            let body = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
            assert!(String::from_utf8_lossy(&body).contains("Nothing here for you yet"));
        }
        assert_eq!(call(&gw, "GET", "/", Some(&guest), None).await.1["error"], "Nothing in Photos is shared with you yet.");

        // OwnWing revokes Sara: a forged event does nothing, a real one ends her sessions
        let n = now();
        let ev = |k: &ed25519_dalek::SigningKey| signed(k, &json!({ "iss": "https://ownwing.ownwing.localhost", "sub": "u_abcdefgh23", "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "evt": "revoke" }));
        assert_eq!(call(&gw, "POST", "/auth/events", None, Some(json!({ "token": ev(&ed25519_dalek::SigningKey::from_bytes(&[9u8; 32])) }))).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&sara), None).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "POST", "/auth/events", None, Some(json!({ "token": ev(&key) }))).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&sara), None).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&owner), None).await.0, StatusCode::OK, "only her");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn stale_sessions_need_ownwing_id_again() {
        let root = tmp("stale");
        let s = Sessions::open(&root.join("g.db")).unwrap();
        let p = Person { sub: "owner".into(), username: "owner".into(), scopes: vec!["library".into()], checked_at: now() };
        let t = s.create(&p, None, None).unwrap();
        assert!(s.person(&t).is_some());
        s.db.lock().unwrap().execute("UPDATE session SET checked_at = checked_at - 90000", []).unwrap();
        assert!(s.person(&t).is_none(), "not vouched for in 24 h");
        // and the stale row leaves the database
        s.prune();
        let rows: i64 = s.db.lock().unwrap().query_row("SELECT count(*) FROM session", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    async fn raw(gw: &Arc<Gateway>, method: &str, path: &str, content_type: &str, body: String) -> (StatusCode, Vec<String>) {
        use tower::ServiceExt;
        let req = Request::builder().method(method).uri(path).header(header::CONTENT_TYPE, content_type).body(Body::from(body)).unwrap();
        let res = router(gw.clone()).oneshot(req).await.unwrap();
        (res.status(), res.headers().get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_string()).collect())
    }

    /// A form on another site can't sign a browser into someone's account, nor post an event.
    #[tokio::test]
    async fn sign_in_and_events_take_json_only() {
        let root = tmp("json");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let gw = Arc::new(Gateway::new(paths(&root), home).unwrap());
        let token = device_token(&key, "owner", "alex", Some("library purge links shared"));
        // the text/plain form trick: {"token":"…","x":"="}
        let form = format!(r#"{{"token":"{token}","x":"="}}"#);
        for ct in ["text/plain", "application/x-www-form-urlencoded", "multipart/form-data; boundary=x"] {
            let (code, set) = raw(&gw, "POST", "/api/auth/phone", ct, form.clone()).await;
            assert_eq!(code, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{ct}");
            assert!(set.is_empty(), "no session for {ct}");
            assert_eq!(raw(&gw, "POST", "/auth/events", ct, form.clone()).await.0, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        }
        // the token was never looked at, so the real (JSON) exchange still takes it
        let (code, set) = raw(&gw, "POST", "/api/auth/phone", "application/json", form).await;
        assert_eq!(code, StatusCode::OK);
        assert!(set.iter().any(|c| c.starts_with("photos_session=") && c.ends_with("; Secure")), "{set:?}");
        // signing out clears the cookie with the same flags it was set with
        let (_, set) = raw(&gw, "POST", "/api/logout", "application/json", "{}".into()).await;
        assert!(set.iter().any(|c| c.starts_with("photos_session=;") && c.contains("Max-Age=0") && c.ends_with("; Secure")), "{set:?}");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A coding agent's token (the MCP gateway's exchange: `act`, `access`) is for /mcp alone: it
    /// never becomes a session, whatever its access.
    #[tokio::test]
    async fn an_agents_token_signs_no_one_in() {
        let root = tmp("agent");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let gw = Arc::new(Gateway::new(paths(&root), home).unwrap());
        for access in ["read", "write"] {
            let n = now();
            let c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": "owner", "usr": "alex", "aud": "photos", "iat": n, "exp": n + 120, "jti": auth::random_token(16), "auth_time": n - 10,
                "amr": ["device"], "scope": "library purge links shared", "act": { "sub": "agent:ag_1", "name": "Claude Code" }, "access": access });
            let (code, set) = raw(&gw, "POST", "/api/auth/phone", "application/json", json!({ "token": signed(&key, &c) }).to_string()).await;
            assert_eq!(code, StatusCode::UNAUTHORIZED, "{access}");
            assert!(set.is_empty(), "no session for an agent's {access} token");
        }
        // a person's own device token still signs the phone in
        let (code, _) = raw(&gw, "POST", "/api/auth/phone", "application/json", json!({ "token": device_token(&key, "owner", "alex", Some("library")) }).to_string()).await;
        assert_eq!(code, StatusCode::OK);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A page of a sibling subdomain is the same site, so SameSite=Lax sends the cookie along: the
    /// gateway takes a browser's write only from Photos' own page with `X-Photos`, whatever it
    /// reaches (a library, sign-out); the phone (a cookie, no `Origin`) and reads pass.
    #[tokio::test]
    async fn writes_come_from_photos_own_pages() {
        use tower::ServiceExt;
        let root = tmp("csrf");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        let o = root.join("owner.sock");
        fake_library(o.clone(), "owner").await;
        gw.fixed.insert("owner".into(), o);
        let gw = Arc::new(gw);
        let (code, set) = raw(&gw, "POST", "/api/auth/phone", "application/json", json!({ "token": device_token(&key, "owner", "alex", Some("library links")) }).to_string()).await;
        assert_eq!(code, StatusCode::OK);
        let cookie = set.iter().find(|c| c.starts_with("photos_session=")).unwrap().split(';').next().unwrap().to_string();
        let send = |method: &'static str, path: &'static str, hs: &[(&'static str, &'static str)]| {
            let mut r = Request::builder().method(method).uri(path).header(header::COOKIE, &cookie).header(header::CONTENT_TYPE, "application/json");
            for (k, v) in hs {
                r = r.header(*k, *v);
            }
            let req = r.body(Body::from("{}")).unwrap();
            let app = router(gw.clone());
            async move { app.oneshot(req).await.unwrap().status() }
        };
        let own = "https://photos.ownwing.localhost";
        let refused: [&[(&'static str, &'static str)]; 5] = [
            &[("origin", "https://notes.ownwing.localhost"), ("sec-fetch-site", "same-site"), ("x-photos", "1")],
            &[("origin", "https://notes.ownwing.localhost"), ("x-photos", "1")],
            &[("sec-fetch-site", "cross-site")],
            &[("origin", own), ("sec-fetch-site", "same-origin")],
            // the dev servers' loopback pages count only with PHOTOS_INSECURE_COOKIES
            &[("origin", "http://127.0.0.1:5178"), ("x-photos", "1")],
        ];
        for hs in refused {
            for path in ["/api/shares", "/api/logout"] {
                assert_eq!(send("POST", path, hs).await, StatusCode::FORBIDDEN, "{path} {hs:?}");
            }
        }
        assert_eq!(send("POST", "/api/shares", &[("origin", own), ("sec-fetch-site", "same-origin"), ("x-photos", "1")]).await, StatusCode::OK);
        assert_eq!(send("POST", "/api/shares", &[]).await, StatusCode::OK, "the phone");
        assert_eq!(send("GET", "/api/whoami", &[("origin", "https://notes.ownwing.localhost"), ("sec-fetch-site", "same-site")]).await, StatusCode::OK, "a read");
        // OwnWing's events carry their own signed token: never refused for want of X-Photos
        assert_ne!(send("POST", "/auth/events", &[("origin", "https://ownwing.ownwing.localhost")]).await, StatusCode::FORBIDDEN);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Used token ids are in gateway.db: a restart doesn't make a captured token good again.
    #[tokio::test]
    async fn spent_tokens_survive_a_restart() {
        let root = tmp("spent");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = || OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let token = device_token(&key, "owner", "alex", Some("library purge links shared"));
        let body = json!({ "token": token }).to_string();
        let gw = Arc::new(Gateway::new(paths(&root), home()).unwrap());
        assert_eq!(raw(&gw, "POST", "/api/auth/phone", "application/json", body.clone()).await.0, StatusCode::OK);
        drop(gw);
        let again = Arc::new(Gateway::new(paths(&root), home()).unwrap());
        let (code, set) = raw(&again, "POST", "/api/auth/phone", "application/json", body).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        assert!(set.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    /// Signed out, the owner's library sees only the app shell's own files.
    #[tokio::test]
    async fn signed_out_gets_the_shell_only() {
        let root = tmp("shell");
        let home = OwnWingId::new(Err("off".into()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        let o = root.join("owner.sock");
        fake_library(o.clone(), "owner").await;
        gw.fixed.insert("owner".into(), o);
        let gw = Arc::new(gw);
        for (path, what) in [("/", "/"), ("/index.html", "/index.html"), ("/assets/app-1.js", "/assets/app-1.js"), ("/icons/192.png", "/icons/192.png"), ("/flock/offline.svg", "/flock/offline.svg"), ("/sw.js", "/sw.js"), ("/manifest.webmanifest", "/manifest.webmanifest")] {
            assert_eq!(call(&gw, "GET", path, None, None).await.1, json!(format!("shell from owner: {what}")), "{path}");
        }
        // any other page gets the shell itself; the library never sees the path
        for path in ["/library", "/s/abc", "/albums/3", "/full/1", "/original/1", "/video/1", "/assets/../api/settings", "/flock/../api/settings", "/robots.txt"] {
            assert_eq!(call(&gw, "GET", path, None, None).await.1, json!("shell from owner: /"), "{path}");
        }
        // the server's own paths, and anything but reading, need a session
        for (m, path) in [("GET", "/api/settings"), ("GET", "/t/0123456789abcdef/s"), ("GET", "/map/x.pbf"), ("GET", "/api"), ("POST", "/"), ("PUT", "/assets/x.js"), ("DELETE", "/library")] {
            assert_eq!(call(&gw, m, path, None, None).await.0, StatusCode::UNAUTHORIZED, "{m} {path}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// Links made before the gateway kept them are read from each person's catalogue at start.
    #[test]
    fn links_are_filled_from_the_catalogues() {
        let root = tmp("links");
        let home = OwnWingId::new(Err("off".into()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let gw = Gateway::new(paths(&root), home).unwrap();
        let dir = root.join("data/libraries/u_bbbbbbbbbb");
        std::fs::create_dir_all(&dir).unwrap();
        let c = rusqlite::Connection::open(dir.join("catalog.db")).unwrap();
        c.execute_batch("CREATE TABLE share(id INTEGER PRIMARY KEY, token TEXT NOT NULL); INSERT INTO share(token) VALUES('u_bbbbbbbbbb~old'), ('u_abcdefgh23~notHers'), ('plain');").unwrap();
        drop(c);
        std::fs::create_dir_all(root.join("data/libraries/u_cccccccccc")).unwrap(); // no catalogue yet
        assert_eq!(gw.backfill_links(), 1);
        assert_eq!(gw.sessions.link_sub("u_bbbbbbbbbb~old").as_deref(), Some("u_bbbbbbbbbb"));
        assert_eq!(gw.sessions.link_sub("u_abcdefgh23~notHers"), None, "a token naming another library is not hers");
        assert_eq!(gw.sessions.link_sub("plain"), None);
        let _ = std::fs::remove_dir_all(root);
    }

    // ---------- living together (spaces.rs, family.rs), with real libraries ----------

    pub(crate) const SECRET: &str = "a-gateway-secret-of-at-least-32-characters";
    const TINY: &[u8] = include_bytes!("../testdata/backup/tiny.jpg");
    pub(crate) const SARA: &str = "u_abcdefgh23";
    pub(crate) const TOM: &str = "u_tomtomtom2";
    const GUEST: &str = "u_guestguest";

    /// A real library (api.rs) on a socket the gateway reaches, its files at `lib`.
    pub(crate) async fn real_library(gw: &mut Gateway, root: &Path, id: &str, lib: PathBuf) -> crate::scan::Ctx {
        let (app, ctx) = crate::api::test_library(&lib, &root.join("state").join(id), SECRET);
        let sock = root.join(format!("{id}.sock"));
        let l = tokio::net::UnixListener::bind(&sock).unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        gw.fixed.insert(id.into(), sock);
        ctx
    }

    /// A photo in a library's folder, in its catalogue.
    pub(crate) fn photo(ctx: &crate::scan::Ctx, rel: &str) -> i64 {
        let p = ctx.library.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, TINY).unwrap();
        crate::family::ingest(ctx, &[p], None).unwrap()[0]
    }

    /// As if the phone had backed it up just now.
    fn backed_up(ctx: &crate::scan::Ctx, id: i64) {
        ctx.db.write(|c| {
            c.execute("INSERT OR IGNORE INTO backup_device(id, install_id, name, folder, created_at, last_seen) VALUES(1, 'i', 'Phone', 'Phone', 0, 0)", [])?;
            c.execute("INSERT INTO backup_asset(device_id, key, fingerprint, state, lib_asset, created_at, updated_at) VALUES(1, ?1, 'f', 'done', ?1, ?2, ?2)", params![id.to_string(), now()])?;
            Ok(())
        })
        .unwrap();
    }

    async fn bytes(gw: &Arc<Gateway>, path: &str, cookie: &str) -> (StatusCode, Vec<u8>) {
        use tower::ServiceExt;
        let req = Request::builder().uri(path).header(header::COOKIE, cookie).body(Body::empty()).unwrap();
        let res = router(gw.clone()).oneshot(req).await.unwrap();
        let s = res.status();
        (s, axum::body::to_bytes(res.into_body(), 1 << 24).await.unwrap().to_vec())
    }

    async fn ids(gw: &Arc<Gateway>, path: &str, cookie: &str) -> Vec<u32> {
        let (s, b) = bytes(gw, path, cookie).await;
        assert_eq!(s, StatusCode::OK, "{path}");
        b.chunks_exact(32).map(|r| u32::from_le_bytes(r[0..4].try_into().unwrap())).collect()
    }

    pub(crate) async fn sign_in(gw: &Arc<Gateway>, key: &ed25519_dalek::SigningKey, sub: &str, usr: &str, scope: &str) -> String {
        let (code, v, set) = call(gw, "POST", "/api/auth/phone", None, Some(json!({ "token": device_token(key, sub, usr, Some(scope)) }))).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string()
    }

    /// A gateway over real libraries (the owner's, Sara's and Tom's, the family's and the shared
    /// albums') for the MCP server's tests (mcp/tests.rs).
    pub(crate) struct Together {
        pub gw: Arc<Gateway>,
        pub key: ed25519_dalek::SigningKey,
        pub sara: crate::scan::Ctx,
        pub tom: crate::scan::Ctx,
    }

    pub(crate) async fn together(name: &str) -> Together {
        together_with(name, None).await
    }

    /// [`together`] with its notifications going somewhere (notify.rs's tests).
    pub(crate) async fn together_with(name: &str, notifier: Option<stack::Notifier>) -> Together {
        let root = tmp(name);
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        gw.secret = SECRET.into();
        if let Some(n) = notifier {
            gw.notifier = n;
        }
        let p = paths(&root);
        real_library(&mut gw, &root, "owner", p.owner.library.clone()).await;
        let sara = real_library(&mut gw, &root, SARA, p.users_root.join("sara/Photos")).await;
        let tom = real_library(&mut gw, &root, TOM, p.users_root.join("tom/Photos")).await;
        real_library(&mut gw, &root, "_family", p.users_root.join("_family/Photos")).await;
        real_library(&mut gw, &root, "_shared", p.users_root.join("_family/Shared Albums")).await;
        // the gateway knows who they are (their usernames name their libraries)
        for (sub, usr) in [(SARA, "sara"), (TOM, "tom")] {
            gw.sessions.remember(sub, Some(usr), Some(usr), "system", None);
            gw.sessions.db.lock().unwrap().execute("INSERT INTO session(token_hash, sub, username, scopes, created_at, last_seen, expires_at, checked_at) VALUES(?1,?2,?3,'library shared',0,0,9999999999,0)", rusqlite::params![format!("t-{sub}"), sub, usr]).unwrap();
        }
        Together { gw: Arc::new(gw), key, sara, tom }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn family_library_shared_albums_and_rules() {
        use crate::spaces::FAMILY_BIT;
        let root = tmp("together");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        gw.secret = SECRET.into();
        let p = paths(&root);
        let owner_ctx = real_library(&mut gw, &root, "owner", p.owner.library.clone()).await;
        let sara_ctx = real_library(&mut gw, &root, SARA, p.users_root.join("sara/Photos")).await;
        let tom_ctx = real_library(&mut gw, &root, TOM, p.users_root.join("tom/Photos")).await;
        real_library(&mut gw, &root, "_family", p.users_root.join("_family/Photos")).await;
        real_library(&mut gw, &root, "_shared", p.users_root.join("_family/Shared Albums")).await;
        let gw = Arc::new(gw);
        let owner = sign_in(&gw, &key, "owner", "alex", "library purge links shared").await;
        let sara = sign_in(&gw, &key, SARA, "sara", "library shared").await;
        let tom = sign_in(&gw, &key, TOM, "tom", "library shared").await;
        let guest = sign_in(&gw, &key, GUEST, "guest", "shared").await;
        let _oa = photo(&owner_ctx, "2024/a.jpg");
        let s1 = photo(&sara_ctx, "2024/s1.jpg") as u32;
        let s2 = photo(&sara_ctx, "2024/s2.jpg") as u32;
        let t1 = photo(&tom_ctx, "2024/t1.jpg") as u32;

        // the session says who takes part in what
        let v = call(&gw, "GET", "/api/session", Some(&tom), None).await.1;
        assert_eq!((v["family"].as_bool(), v["sharing"].as_bool()), (Some(true), Some(true)));
        let v = call(&gw, "GET", "/api/session", Some(&guest), None).await.1;
        assert_eq!((v["family"].as_bool(), v["sharing"].as_bool()), (Some(false), Some(true)));

        // ----- the family library -----
        assert!(ids(&gw, "/api/timeline?space=family", &sara).await.is_empty());
        let (code, v, _) = call(&gw, "POST", "/api/family/move", Some(&sara), Some(json!({ "ids": [s1], "to": "family" }))).await;
        assert_eq!((code, v["moved"].as_i64()), (StatusCode::OK, Some(1)), "{v}");
        assert_eq!(ids(&gw, "/api/timeline", &sara).await, vec![s2], "it left her library");
        assert!(!sara_ctx.library.join("2024/s1.jpg").exists());
        assert!(root.join("users/_family/Photos/sara/s1.jpg").is_file());
        // everyone in the family sees it, with the family bit; nobody else
        let fam = ids(&gw, "/api/timeline?space=family", &tom).await;
        assert_eq!(fam.len(), 1);
        assert!(fam[0] as u64 & FAMILY_BIT != 0);
        assert_eq!(ids(&gw, "/api/timeline?space=family", &owner).await, fam);
        assert_eq!(ids(&gw, "/api/timeline?space=both", &tom).await.len(), 2, "his own and the family's");
        assert_eq!(ids(&gw, "/api/timeline?space=both", &sara).await.len(), 2);
        assert_eq!(ids(&gw, "/api/timeline", &tom).await, vec![t1], "personal: his own only");
        assert_eq!(bytes(&gw, "/api/timeline?space=family", &guest).await.0, StatusCode::FORBIDDEN);
        // a family photo's routes go to the family library, its ids as clients know them
        let (code, v, _) = call(&gw, "GET", &format!("/api/asset/{}", fam[0]), Some(&tom), None).await;
        assert_eq!((code, v["id"].as_u64(), v["family"].as_bool()), (StatusCode::OK, Some(fam[0] as u64), Some(true)), "{v}");
        assert_eq!(bytes(&gw, &format!("/api/original/{}", fam[0]), &tom).await.1, TINY);
        // one action on photos from both: each library gets its own
        let (code, _, _) = call(&gw, "POST", "/api/assets/flags", Some(&tom), Some(json!({ "ids": [fam[0], t1], "favorite": true }))).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(ids(&gw, "/api/timeline?view=favorites&space=both", &tom).await.len(), 2);
        assert_eq!(ids(&gw, "/api/timeline?view=favorites&space=family", &sara).await, fam, "a family favorite is everyone's");
        // and back into Sara's own
        let (code, v, _) = call(&gw, "POST", "/api/family/move", Some(&sara), Some(json!({ "ids": [fam[0]], "to": "personal" }))).await;
        assert_eq!((code, v["moved"].as_i64()), (StatusCode::OK, Some(1)), "{v}");
        assert!(ids(&gw, "/api/timeline?space=family", &tom).await.is_empty());
        assert_eq!(ids(&gw, "/api/timeline", &sara).await.len(), 2);
        assert!(sara_ctx.library.join("Family/s1.jpg").is_file());

        // ----- shared albums -----
        let (code, v, _) = call(&gw, "POST", "/api/shared-albums", Some(&sara), Some(json!({ "name": "Trip", "grants": [{ "grantee": { "kind": "person", "sub": TOM }, "role": "viewer" }] }))).await;
        assert_eq!(code, StatusCode::OK, "{v}");
        let album = v["id"].as_i64().unwrap();
        let base = format!("/api/shared-albums/{album}");
        let v = call(&gw, "GET", "/api/shared-albums", Some(&tom), None).await.1;
        assert_eq!((v["albums"][0]["name"].as_str(), v["albums"][0]["role"].as_str()), (Some("Trip"), Some("viewer")), "{v}");
        assert_eq!(v["albums"][0]["owner"]["sub"], SARA);
        for who in [&guest, &owner] {
            assert_eq!(call(&gw, "GET", "/api/shared-albums", Some(who), None).await.1["albums"], json!([]));
            assert_eq!(call(&gw, "GET", &base, Some(who), None).await.0, StatusCode::NOT_FOUND);
        }
        // a viewer can't add
        let (code, _, _) = call(&gw, "POST", &format!("{base}/items"), Some(&tom), Some(json!({ "ids": [t1] }))).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        // nor change who's in it
        let g = json!({ "grantee": { "kind": "person", "sub": GUEST }, "role": "viewer" });
        assert_eq!(call(&gw, "POST", &format!("{base}/grants"), Some(&tom), Some(g.clone())).await.0, StatusCode::FORBIDDEN);
        assert_eq!(call(&gw, "POST", &format!("{base}/grants"), Some(&sara), Some(g.clone())).await.0, StatusCode::OK);
        // the family as contributors: the owner (family) and Tom (more than his own viewer grant)
        let fg = json!({ "grantee": { "kind": "family", "sub": "_family" }, "role": "editor" });
        let (code, v, _) = call(&gw, "POST", &format!("{base}/grants"), Some(&sara), Some(fg)).await;
        assert_eq!(code, StatusCode::OK);
        assert!(v["grants"].as_array().unwrap().contains(&json!({ "grantee": { "kind": "family", "sub": "_family" }, "role": "editor" })), "{v}");
        assert_eq!(call(&gw, "GET", &base, Some(&tom), None).await.1["role"], "editor");
        assert_eq!(call(&gw, "GET", &base, Some(&guest), None).await.1["role"], "viewer", "a guest isn't family");
        // contributors add from their own library: a copy, theirs stays
        let (code, v, _) = call(&gw, "POST", &format!("{base}/items"), Some(&tom), Some(json!({ "ids": [t1] }))).await;
        assert_eq!((code, v["added"].as_i64()), (StatusCode::OK, Some(1)), "{v}");
        assert_eq!(ids(&gw, "/api/timeline", &tom).await, vec![t1]);
        let (_, v, _) = call(&gw, "POST", &format!("{base}/items"), Some(&sara), Some(json!({ "ids": [s2] }))).await;
        assert_eq!(v["added"].as_i64(), Some(1));
        assert_eq!(call(&gw, "POST", &format!("{base}/items"), Some(&guest), Some(json!({ "ids": [1] }))).await.0, StatusCode::FORBIDDEN);
        // everyone in it sees who added what
        let v = call(&gw, "GET", &base, Some(&guest), None).await.1;
        let items = v["items"].as_array().unwrap().clone();
        assert_eq!(items.len(), 2, "{v}");
        let by = |sub: &str| items.iter().find(|i| i["added_by"] == sub).unwrap()["id"].as_i64().unwrap();
        let (toms, saras) = (by(TOM), by(SARA));
        assert_eq!(v["names"][TOM], "tom");
        let shown = ids(&gw, &format!("{base}/timeline"), &guest).await;
        assert_eq!(shown.len(), 2);
        assert_eq!(bytes(&gw, &format!("{base}/original/{toms}"), &owner).await.1, TINY);
        assert_eq!(bytes(&gw, &format!("{base}/timeline"), &guest).await.0, StatusCode::OK);
        // remove only what you added (the owner anything)
        assert_eq!(call(&gw, "DELETE", &format!("{base}/items"), Some(&tom), Some(json!({ "ids": [saras] }))).await.0, StatusCode::FORBIDDEN);
        let (_, v, _) = call(&gw, "DELETE", &format!("{base}/items"), Some(&tom), Some(json!({ "ids": [toms] }))).await;
        assert_eq!(v["removed"].as_i64(), Some(1));
        assert_eq!(ids(&gw, &format!("{base}/timeline"), &guest).await.len(), 1);
        // leaving: gone from his albums, though the family grant would still let him in
        assert_eq!(call(&gw, "POST", &format!("{base}/leave"), Some(&tom), None).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", "/api/shared-albums", Some(&tom), None).await.1["albums"], json!([]));
        assert_eq!(bytes(&gw, &format!("{base}/timeline"), &tom).await.0, StatusCode::NOT_FOUND);
        assert_eq!(call(&gw, "POST", &format!("{base}/leave"), Some(&sara), None).await.0, StatusCode::BAD_REQUEST, "the owner deletes instead");
        // removing someone
        assert_eq!(call(&gw, "DELETE", &format!("{base}/grants"), Some(&sara), Some(g)).await.0, StatusCode::OK);
        assert_eq!(call(&gw, "GET", &base, Some(&guest), None).await.0, StatusCode::NOT_FOUND);
        // the gateway's own calls are never a client's
        assert_eq!(call(&gw, "POST", "/api/internal/export", Some(&tom), Some(json!({ "ids": [t1], "dest": "/tmp" }))).await.0, StatusCode::NOT_FOUND);

        // ----- added by itself: Sara's phone backup, by her rules -----
        let (code, v, _) = call(&gw, "POST", "/api/family/auto", Some(&sara), Some(json!({ "on": true, "home": { "lat": 45.5, "lon": -73.6, "radius_m": 200.0 }, "people": [] }))).await;
        assert_eq!((code, v["on"].as_bool()), (StatusCode::OK, Some(true)), "{v}");
        let (at_home, away) = (photo(&sara_ctx, "2025/home.jpg"), photo(&sara_ctx, "2025/away.jpg"));
        sara_ctx.db.write(|c| {
            c.execute("UPDATE asset SET lat=45.5005, lon=-73.6 WHERE id=?1", [at_home])?;
            c.execute("UPDATE asset SET lat=40.0, lon=-73.6 WHERE id=?1", [away])?;
            Ok(())
        })
        .unwrap();
        backed_up(&sara_ctx, at_home);
        backed_up(&sara_ctx, away);
        assert_eq!(crate::spaces::sweep(&gw).await, 1);
        assert_eq!(ids(&gw, "/api/timeline?space=family", &tom).await.len(), 1, "taken at home");
        assert!(ids(&gw, "/api/timeline", &sara).await.contains(&(away as u32)));
        // with Tom in it: waits for the faces, then goes
        let tom_face = sara_ctx.db.write(|c| {
            c.execute("INSERT INTO person(name, created_at) VALUES('Tom', 0)", [])?;
            Ok(c.last_insert_rowid())
        })
        .unwrap();
        let (code, _, _) = call(&gw, "POST", "/api/family/auto", Some(&sara), Some(json!({ "on": true, "home": null, "people": [tom_face] }))).await;
        assert_eq!(code, StatusCode::OK);
        let with_tom = photo(&sara_ctx, "2025/tom.jpg");
        backed_up(&sara_ctx, with_tom);
        assert_eq!(crate::spaces::sweep(&gw).await, 0, "faces not read yet");
        sara_ctx.db.write(|c| {
            c.execute("INSERT INTO face(asset_id, person_id, x, y, w, h, score, embedding) VALUES(?1, ?2, 0, 0, 1, 1, 1, x'00')", params![with_tom, tom_face])?;
            c.execute("UPDATE asset SET faces_ok=1 WHERE id=?1", [with_tom])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(crate::spaces::sweep(&gw).await, 1);
        assert_eq!(ids(&gw, "/api/timeline?space=family", &owner).await.len(), 2);
        // Tom's rules are off: his photos stay his
        backed_up(&tom_ctx, t1 as i64);
        assert_eq!(crate::spaces::sweep(&gw).await, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn folders_only_for_real_people() {
        let root = tmp("dirs");
        let p = paths(&root);
        assert!(person_dirs(&p, "owner", "alex").is_err());
        assert!(person_dirs(&p, "u_abcdefgh23", "../evil").is_err());
        assert!(person_dirs(&p, "../x", "sara").is_err());
        assert!(person_dirs(&p, "u_abcdefgh23", "sara").is_ok());
        let _ = std::fs::remove_dir_all(root);
    }

    /// An event token from OwnWing (packages/contracts/auth § Events; a service call's too).
    fn event(key: &ed25519_dalek::SigningKey, sub: &str, evt: &str, extra: Value) -> String {
        let n = now();
        let mut c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": sub, "aud": "photos", "iat": n, "exp": n + 120, "jti": auth::random_token(16), "evt": evt });
        for (k, v) in extra.as_object().unwrap() {
            c[k] = v.clone();
        }
        signed(key, &c)
    }

    /// A service call: (status, content type, body).
    async fn service(gw: &Arc<Gateway>, method: &str, path: &str, token: Option<&str>) -> (StatusCode, String, axum::body::Bytes) {
        use tower::ServiceExt;
        let mut r = Request::builder().method(method).uri(path);
        if let Some(t) = token {
            r = r.header("x-ownwing-service", t);
        }
        let res = router(gw.clone()).oneshot(r.body(Body::empty()).unwrap()).await.unwrap();
        let ct = res.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        (res.status(), ct, axum::body::to_bytes(res.into_body(), 1 << 24).await.unwrap())
    }

    fn json_of(b: &[u8]) -> Value {
        serde_json::from_slice(b).unwrap()
    }

    /// Storage, export and erase (packages/contracts/workspace): only OwnWing, with a fresh token for that
    /// very route, about one person; the owner is never erased; erasing removes everything of theirs.
    #[tokio::test]
    async fn service_calls_take_ownwing_id_only() {
        let root = tmp("service");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        let s = root.join("sara.sock");
        fake_library(s.clone(), "sara").await;
        gw.fixed.insert("u_abcdefgh23".into(), s);
        let gw = Arc::new(gw);
        // Sara signs in (her folders are made), backs up a photo, has a catalogue, trash and a link
        let (_, _, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": device_token(&key, "u_abcdefgh23", "sara", Some("library shared")) }))).await;
        let sara = set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string();
        std::fs::write(root.join("users/sara/Photos/Camera Uploads/IMG_1.jpg"), [1u8; 100]).unwrap();
        std::fs::create_dir_all(root.join("users/sara/Documents")).unwrap();
        std::fs::write(root.join("users/sara/Documents/not-photos.txt"), [2u8; 1000]).unwrap();
        let data = root.join("data/libraries/u_abcdefgh23");
        {
            let c = rusqlite::Connection::open(data.join("catalog.db")).unwrap();
            c.execute_batch("CREATE TABLE asset(id INTEGER PRIMARY KEY, status TEXT NOT NULL, hidden_part INTEGER NOT NULL DEFAULT 0);
                 INSERT INTO asset(status) VALUES('present'), ('present'), ('trashed');").unwrap();
        }
        std::fs::create_dir_all(root.join("appdata/libraries/u_abcdefgh23/trash")).unwrap();
        std::fs::write(root.join("appdata/libraries/u_abcdefgh23/trash/old.jpg"), [3u8; 50]).unwrap();
        gw.sessions.add_link("u_abcdefgh23~abc", "u_abcdefgh23");
        // the owner's library; everyone else's data inside the owner's data folder isn't theirs
        std::fs::create_dir_all(root.join("photos/Camera")).unwrap();
        std::fs::write(root.join("photos/Camera/IMG_0.jpg"), [4u8; 10]).unwrap();
        // what she put in the family library and the shared albums belongs to the others too
        std::fs::create_dir_all(root.join("users/_family/Photos/sara")).unwrap();
        std::fs::write(root.join("users/_family/Photos/sara/IMG_F.jpg"), [5u8; 70]).unwrap();
        std::fs::create_dir_all(root.join("users/_family/Shared Albums/1")).unwrap();
        std::fs::write(root.join("users/_family/Shared Albums/1/IMG_S.jpg"), [6u8; 30]).unwrap();
        std::fs::create_dir_all(root.join("data/libraries/_family")).unwrap();
        {
            let c = gw.sessions.db.lock().unwrap();
            c.execute_batch(
                "INSERT INTO shared_album(id, owner, name, store_album, token, created_at, updated_at) VALUES(1, 'u_abcdefgh23', 'Trip', 1, 't1', 0, 0), (2, 'owner', 'Garden', 2, 't2', 0, 0);
                 INSERT INTO shared_grant(album_id, kind, sub, role) VALUES(1, 'person', 'owner', 'editor'), (2, 'person', 'u_abcdefgh23', 'viewer'), (2, 'family', '_family', 'viewer');
                 INSERT INTO shared_left(album_id, sub) VALUES(1, 'u_bcdefghi23'), (2, 'u_abcdefgh23');
                 INSERT INTO shared_item(album_id, asset_id, added_by, added_at) VALUES(1, 1, 'owner', 0), (1, 2, 'u_abcdefgh23', 0);",
            )
            .unwrap();
        }

        // nobody but OwnWing: no header, a forged key, another route's token, an expired one, a
        // sign-in token, a token used twice
        assert_eq!(service(&gw, "GET", "/api/usage", None).await.0, StatusCode::UNAUTHORIZED);
        let forged = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
        assert_eq!(service(&gw, "GET", "/api/usage", Some(&event(&forged, "u_abcdefgh23", "usage", json!({})))).await.0, StatusCode::UNAUTHORIZED);
        for evt in ["export", "erase", "revoke", "logout"] {
            assert_eq!(service(&gw, "GET", "/api/usage", Some(&event(&key, "u_abcdefgh23", evt, json!({})))).await.0, StatusCode::UNAUTHORIZED, "{evt}");
        }
        let n = now();
        let expired = event(&key, "u_abcdefgh23", "usage", json!({ "iat": n - 400, "exp": n - 100 }));
        assert_eq!(service(&gw, "GET", "/api/usage", Some(&expired)).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(service(&gw, "GET", "/api/usage", Some(&device_token(&key, "u_abcdefgh23", "sara", Some("library")))).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(call(&gw, "GET", "/api/usage", Some(&sara), None).await.0, StatusCode::UNAUTHORIZED, "a person's own session is no service call");
        let tok = event(&key, "u_abcdefgh23", "usage", json!({}));
        let (code, _, body) = service(&gw, "GET", "/api/usage", Some(&tok)).await;
        assert_eq!(code, StatusCode::OK);
        let catalog = std::fs::metadata(data.join("catalog.db")).unwrap().len();
        // her photo, her trash, her catalogue and the username note; not her other folders
        assert_eq!(json_of(&body), json!({ "app": "photos", "bytes": 100 + 50 + catalog + "sara".len() as u64, "items": 2 }));
        assert_eq!(service(&gw, "GET", "/api/usage", Some(&tok)).await.0, StatusCode::UNAUTHORIZED, "single use");
        // a person Photos never saw; the owner (people's folders inside theirs left out)
        let (_, _, body) = service(&gw, "GET", "/api/usage", Some(&event(&key, "u_zzzzzzzzzz", "usage", json!({})))).await;
        assert_eq!(json_of(&body), json!({ "app": "photos", "bytes": 0, "items": 0 }));
        let (_, _, body) = service(&gw, "GET", "/api/usage", Some(&event(&key, "owner", "usage", json!({})))).await;
        assert_eq!(json_of(&body), json!({ "app": "photos", "bytes": 10, "items": 0 }));
        // the wrong method spends nothing
        assert_eq!(service(&gw, "POST", "/api/usage", Some(&event(&key, "u_abcdefgh23", "usage", json!({})))).await.0, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(service(&gw, "GET", "/api/erase", None).await.0, StatusCode::METHOD_NOT_ALLOWED);

        // export: her Photos folder as it is
        assert_eq!(service(&gw, "POST", "/api/export", Some(&event(&key, "u_abcdefgh23", "usage", json!({})))).await.0, StatusCode::UNAUTHORIZED);
        let (code, ct, zip) = service(&gw, "POST", "/api/export", Some(&event(&key, "u_abcdefgh23", "export", json!({})))).await;
        assert_eq!((code, ct.as_str()), (StatusCode::OK, "application/zip"));
        assert!(zip.starts_with(b"PK\x03\x04") && zip[zip.len() - 22..].starts_with(b"PK\x05\x06"));
        let has = |needle: &[u8]| zip.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"Photos/Camera Uploads/IMG_1.jpg") && has(&[1u8; 100]));
        assert!(!has(b"not-photos.txt"), "only her Photos folder");
        assert!(!has(b"IMG_F.jpg") && !has(b"IMG_S.jpg"), "the family's and the shared albums' aren't hers alone");
        assert_eq!(service(&gw, "POST", "/api/export", Some(&event(&key, "u_zzzzzzzzzz", "export", json!({})))).await.0, StatusCode::NO_CONTENT);

        // erase: never the owner; hers removes her folders, sessions and links, and again is fine
        let (code, _, body) = service(&gw, "POST", "/api/erase", Some(&event(&key, "owner", "erase", json!({})))).await;
        assert_eq!(code, StatusCode::FORBIDDEN, "{}", String::from_utf8_lossy(&body));
        assert!(root.join("photos/Camera/IMG_0.jpg").is_file());
        assert_eq!(service(&gw, "POST", "/api/erase", Some(&event(&key, "u_abcdefgh23", "export", json!({})))).await.0, StatusCode::UNAUTHORIZED);
        assert!(root.join("users/sara/Photos").is_dir(), "nothing erased on a refused call");
        let (code, _, body) = service(&gw, "POST", "/api/erase", Some(&event(&key, "u_abcdefgh23", "erase", json!({})))).await;
        assert_eq!((code, json_of(&body)), (StatusCode::OK, json!({ "app": "photos", "erased": true })));
        assert!(!root.join("users/sara/Photos").exists() && !data.exists() && !root.join("appdata/libraries/u_abcdefgh23").exists());
        assert!(root.join("users/sara/Documents/not-photos.txt").is_file(), "her other folders aren't Photos'");
        assert_eq!(call(&gw, "GET", "/api/whoami", Some(&sara), None).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(gw.sessions.link_sub("u_abcdefgh23~abc"), None);
        assert_eq!(gw.sessions.profile("u_abcdefgh23").1, None);
        // the family library and the shared albums keep everything; only what named her goes
        assert!(root.join("users/_family/Photos/sara/IMG_F.jpg").is_file() && root.join("users/_family/Shared Albums/1/IMG_S.jpg").is_file());
        assert!(root.join("data/libraries/_family").is_dir());
        {
            let c = gw.sessions.db.lock().unwrap();
            let count = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
            assert_eq!(count("SELECT count(*) FROM shared_album"), 2, "her album keeps what the others added");
            assert_eq!(count("SELECT count(*) FROM shared_item"), 2);
            assert_eq!(count("SELECT count(*) FROM shared_grant WHERE sub='u_abcdefgh23'"), 0);
            assert_eq!(count("SELECT count(*) FROM shared_grant"), 2);
            assert_eq!(count("SELECT count(*) FROM shared_left WHERE sub='u_abcdefgh23'"), 0);
            assert_eq!(count("SELECT count(*) FROM shared_left"), 1);
        }
        let (code, _, body) = service(&gw, "POST", "/api/erase", Some(&event(&key, "u_abcdefgh23", "erase", json!({})))).await;
        assert_eq!((code, json_of(&body)["erased"].as_bool()), (StatusCode::OK, Some(true)));
        let (_, _, body) = service(&gw, "GET", "/api/usage", Some(&event(&key, "u_abcdefgh23", "usage", json!({})))).await;
        assert_eq!(json_of(&body), json!({ "app": "photos", "bytes": 0, "items": 0 }));
        let _ = std::fs::remove_dir_all(root);
    }

    /// OwnWing's `logout` (one browser or device signed out there) ends only the sessions that
    /// sign-in started; `revoke` still ends them all.
    #[tokio::test]
    async fn logout_ends_one_session_only() {
        let root = tmp("logout");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let home = OwnWingId::new(Ok(key.verifying_key()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "https://photos.ownwing.localhost");
        let mut gw = Gateway::new(paths(&root), home).unwrap();
        gw.secure_cookies = false;
        let gw = Arc::new(gw);
        let n = now();
        let sign_in = async |sub: &str, usr: &str, sid: &str| {
            let c = json!({ "iss": "https://ownwing.ownwing.localhost", "sub": sub, "usr": usr, "aud": "photos", "iat": n, "exp": n + 300, "jti": auth::random_token(16), "auth_time": n - 10, "amr": ["device"], "scope": "library", "sid": sid });
            let (code, _, set) = call(&gw, "POST", "/api/auth/phone", None, Some(json!({ "token": signed(&key, &c) }))).await;
            assert_eq!(code, StatusCode::OK);
            set.iter().find_map(|c| c.split(';').next().filter(|c| c.starts_with("photos_session="))).unwrap().to_string()
        };
        let phone = sign_in("u_abcdefgh23", "sara", "d_phone").await;
        let laptop = sign_in("u_abcdefgh23", "sara", "b_laptop").await;
        let owner = sign_in("owner", "alex", "b_laptop").await;
        let signed_in = async |cookie: &str| call(&gw, "GET", "/api/session", Some(cookie), None).await.1["signed_in"] == true;
        let post = async |t: String| call(&gw, "POST", "/auth/events", None, Some(json!({ "token": t }))).await.0;
        // a logout without its session is ignored (never taken for a revoke)
        assert_eq!(post(event(&key, "u_abcdefgh23", "logout", json!({}))).await, StatusCode::OK);
        assert!(signed_in(&phone).await && signed_in(&laptop).await);
        // her laptop signed out of OwnWing: that one only (not her phone, not someone else's on the same sid)
        assert_eq!(post(event(&key, "u_abcdefgh23", "logout", json!({ "sid": "b_laptop" }))).await, StatusCode::OK);
        assert!(!signed_in(&laptop).await);
        assert!(signed_in(&phone).await && signed_in(&owner).await);
        // revoke: every session of hers
        assert_eq!(post(event(&key, "u_abcdefgh23", "revoke", json!({}))).await, StatusCode::OK);
        assert!(!signed_in(&phone).await && signed_in(&owner).await);
        let _ = std::fs::remove_dir_all(root);
    }
}

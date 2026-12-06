//! Notes' own sessions (`notes_session`), made from an OwnWing ID sign-in, in `notes.db`. A session
//! lasts 24 h, and so does its cookie: then OwnWing ID vouches for the person again (silently while
//! its own session holds; packages/contracts/auth § Events) and the new session replaces the old one, so
//! there is one row per browser or phone, never one more each day. OwnWing ID's revoke events end a
//! person's sessions at once. Each person's light or dark (the suite's, set at OwnWing ID) is kept
//! with them: from the OwnWing token at sign-in, then from OwnWing ID's `prefs` events.
use std::path::Path;
use std::sync::Mutex;

use anyhow::Result;
use axum::http::{HeaderMap, header};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

pub const COOKIE: &str = "notes_session";
/// A sign-in on its way (`ownwing_id::Pending`), only sent to /auth; the name is the suite's
/// (packages/contracts/auth § Web sign-in).
pub const STATE_COOKIE: &str = "ow_state";
/// How long a session (and its cookie) lasts before OwnWing ID must vouch for the person again.
pub const SESSION_SECS: i64 = 86_400;

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Random url-safe text from `n` random bytes.
pub fn random_token(n: usize) -> String {
    use base64::Engine;
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("random bytes");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn hash(t: &str) -> String {
    blake3::hash(t.as_bytes()).to_hex().to_string()
}

/// A signed-in person, as their session says.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Person {
    pub sub: String,
    pub username: String,
    pub name: String,
    pub scopes: Vec<String>,
}

impl Person {
    pub fn can(&self, s: &str) -> bool {
        self.scopes.iter().any(|x| x == s)
    }
}

pub struct Sessions {
    db: Mutex<Connection>,
}

impl Sessions {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS session(token_hash TEXT PRIMARY KEY, sub TEXT NOT NULL, username TEXT NOT NULL, name TEXT NOT NULL,
               scopes TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL,
               -- when OwnWing ID last checked the person (a fresh sign-in, seconds), and until when the
               -- session opens locked notes
               auth_time INTEGER NOT NULL DEFAULT 0, unlocked_until INTEGER NOT NULL DEFAULT 0);
             CREATE INDEX IF NOT EXISTS session_sub ON session(sub);
             -- everyone who has signed in: names on shared notes, the share sheet's people
             CREATE TABLE IF NOT EXISTS person(sub TEXT PRIMARY KEY, username TEXT NOT NULL, name TEXT NOT NULL, seen_at INTEGER NOT NULL, theme TEXT, locale TEXT);",
        )?;
        Ok(Sessions { db: Mutex::new(c) })
    }

    /// A new session for `p`, lasting [`SESSION_SECS`]. `replaces`: the session token the request
    /// came with (a day-old one, or someone else's on this browser), which ends now. `theme`: the
    /// OwnWing token's light or dark (`None` keeps what is kept). `locale`: the token's language claim;
    /// a token without one means automatic, so it replaces what was kept.
    pub fn create(&self, p: &Person, replaces: Option<&str>, theme: Option<&str>, locale: Option<&str>, auth_time: i64) -> Result<String> {
        let t = random_token(32);
        let n = now();
        let c = self.db.lock().unwrap();
        if let Some(old) = replaces {
            c.execute("DELETE FROM session WHERE token_hash=?1", [hash(old)])?;
        }
        c.execute(
            "INSERT INTO session(token_hash, sub, username, name, scopes, created_at, expires_at, auth_time) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![hash(&t), p.sub, p.username, p.name, p.scopes.join(" "), n, n + SESSION_SECS, auth_time],
        )?;
        c.execute(
            "INSERT INTO person(sub, username, name, seen_at, theme, locale) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(sub) DO UPDATE SET username=excluded.username, name=excluded.name, seen_at=excluded.seen_at, theme=COALESCE(excluded.theme, person.theme), locale=excluded.locale",
            params![p.sub, p.username, p.name, n, theme, locale],
        )?;
        c.execute("DELETE FROM session WHERE expires_at <= ?1", [n])?;
        Ok(t)
    }

    /// The session's person, while it lasts.
    pub fn person(&self, token: &str) -> Option<Person> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT sub, username, name, scopes FROM session WHERE token_hash=?1 AND expires_at > ?2", params![hash(token), now()], |r| {
            Ok(Person {
                sub: r.get(0)?,
                username: r.get(1)?,
                name: r.get(2)?,
                scopes: r.get::<_, String>(3)?.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect(),
            })
        })
        .optional()
        .ok()
        .flatten()
    }

    /// When OwnWing ID last checked this session's person (seconds; 0 = unknown).
    pub fn auth_time(&self, token: &str) -> i64 {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT auth_time FROM session WHERE token_hash=?1", [hash(token)], |r| r.get(0)).optional().ok().flatten().unwrap_or(0)
    }

    /// Until when (seconds) this session opens locked notes; 0 = locked.
    pub fn unlocked_until(&self, token: &str) -> i64 {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT unlocked_until FROM session WHERE token_hash=?1", [hash(token)], |r| r.get(0)).optional().ok().flatten().unwrap_or(0)
    }

    /// Opens locked notes on this session until `until` (seconds).
    pub fn unlock(&self, token: &str, until: i64) {
        let _ = self.db.lock().unwrap().execute("UPDATE session SET unlocked_until=?2 WHERE token_hash=?1", params![hash(token), until]);
    }

    /// Everyone who has used Notes: the share sheet's people.
    pub fn people(&self) -> Vec<(String, String, String)> {
        let c = self.db.lock().unwrap();
        let Ok(mut st) = c.prepare("SELECT sub, username, name FROM person ORDER BY name COLLATE NOCASE") else { return vec![] };
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    /// A person's name, as they last signed in.
    pub fn name_of(&self, sub: &str) -> Option<String> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT name FROM person WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn delete(&self, token: &str) {
        let _ = self.db.lock().unwrap().execute("DELETE FROM session WHERE token_hash=?1", [hash(token)]);
    }

    /// Ends every session of a person (OwnWing ID revoked them); returns how many.
    pub fn revoke(&self, sub: &str) -> usize {
        self.db.lock().unwrap().execute("DELETE FROM session WHERE sub=?1", [sub]).unwrap_or(0)
    }

    /// A person erased: their sessions and their name on the share sheets go.
    pub fn forget(&self, sub: &str) {
        let c = self.db.lock().unwrap();
        let _ = c.execute("DELETE FROM session WHERE sub=?1", [sub]);
        let _ = c.execute("DELETE FROM person WHERE sub=?1", [sub]);
    }

    /// OwnWing ID's `prefs` event: the person's new light or dark, for every session of theirs.
    pub fn set_theme(&self, sub: &str, theme: &str) {
        let _ = self.db.lock().unwrap().execute("UPDATE person SET theme=?2 WHERE sub=?1", params![sub, theme]);
    }

    /// OwnWing ID's `prefs` event: the person's language (a BCP 47 tag; none = automatic).
    pub fn set_locale(&self, sub: &str, locale: Option<&str>) {
        let _ = self.db.lock().unwrap().execute("UPDATE person SET locale=?2 WHERE sub=?1", params![sub, locale]);
    }

    /// The person's language, a BCP 47 tag; none = automatic.
    pub fn locale(&self, sub: &str) -> Option<String> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT locale FROM person WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten().flatten()
    }

    /// The person's light or dark: "system", "light" or "dark".
    pub fn theme(&self, sub: &str) -> String {
        let c = self.db.lock().unwrap();
        let t: Option<String> = c.query_row("SELECT theme FROM person WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten().flatten();
        crate::ownwing_id::theme_of(t.as_deref()).to_string()
    }
}

/// The session token a request carries: the cookie (web) or `Authorization: Bearer` (the phone).
pub fn token_of(h: &HeaderMap) -> Option<String> {
    if let Some(b) = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) {
        return Some(b.trim().to_string());
    }
    cookie(h, COOKIE)
}

pub fn cookie(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name).then(|| v.to_string())
    })
}

pub fn session_cookie(token: &str, secure: bool) -> String {
    format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_SECS}{}", if secure { "; Secure" } else { "" })
}

pub fn clear_cookie(secure: bool) -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}", if secure { "; Secure" } else { "" })
}

pub fn state_cookie(value: &str, secure: bool) -> String {
    format!("{STATE_COOKIE}={value}; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=600{}", if secure { "; Secure" } else { "" })
}

pub fn clear_state(secure: bool) -> String {
    format!("{STATE_COOKIE}=; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=0{}", if secure { "; Secure" } else { "" })
}

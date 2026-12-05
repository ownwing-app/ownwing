//! The app's own sessions (`contacts_session`), made from an OwnWing ID sign-in, in `sessions.db`:
//! a day long (then OwnWing ID vouches again, silently), one row per browser or phone, ended at
//! once by OwnWing ID's revoke events. As in Files (`apps/files/server/src/session.rs`). A session
//! belongs to one host's client (`contacts` or `reminders`): the cookie is per host anyway.
use std::path::Path;
use std::sync::Mutex;

use anyhow::Result;
use axum::http::{HeaderMap, header};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::Digest;

pub const COOKIE: &str = "contacts_session";
pub const STATE_COOKIE: &str = "ow_state";
pub const SESSION_SECS: i64 = 86_400;

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn hash(t: &str) -> String {
    sha2::Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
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
               scopes TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS session_sub ON session(sub);
             CREATE TABLE IF NOT EXISTS prefs(sub TEXT PRIMARY KEY, theme TEXT, locale TEXT);",
        )?;
        Ok(Sessions { db: Mutex::new(c) })
    }

    pub fn create(&self, p: &Person, replaces: Option<&str>, theme: Option<&str>, locale: Option<&str>) -> Result<String> {
        let t = ownwing::signin::random_token(32);
        let n = now();
        let c = self.db.lock().unwrap();
        if let Some(old) = replaces {
            c.execute("DELETE FROM session WHERE token_hash=?1", [hash(old)])?;
        }
        c.execute(
            "INSERT INTO session(token_hash, sub, username, name, scopes, created_at, expires_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![hash(&t), p.sub, p.username, p.name, p.scopes.join(" "), n, n + SESSION_SECS],
        )?;
        c.execute(
            "INSERT INTO prefs(sub, theme, locale) VALUES(?1, ?2, ?3) ON CONFLICT(sub) DO UPDATE SET theme=COALESCE(excluded.theme, prefs.theme), locale=excluded.locale",
            params![p.sub, theme, locale],
        )?;
        c.execute("DELETE FROM session WHERE expires_at <= ?1", [n])?;
        Ok(t)
    }

    pub fn person(&self, token: &str) -> Option<Person> {
        let c = self.db.lock().unwrap();
        c.query_row("SELECT sub, username, name, scopes FROM session WHERE token_hash=?1 AND expires_at > ?2", params![hash(token), now()], |r| {
            Ok(Person { sub: r.get(0)?, username: r.get(1)?, name: r.get(2)?, scopes: r.get::<_, String>(3)?.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect() })
        })
        .optional()
        .ok()
        .flatten()
    }

    pub fn delete(&self, token: &str) {
        let _ = self.db.lock().unwrap().execute("DELETE FROM session WHERE token_hash=?1", [hash(token)]);
    }

    pub fn revoke(&self, sub: &str) -> usize {
        self.db.lock().unwrap().execute("DELETE FROM session WHERE sub=?1", [sub]).unwrap_or(0)
    }

    pub fn set_theme(&self, sub: &str, theme: &str) {
        let _ = self.db.lock().unwrap().execute("INSERT INTO prefs(sub, theme) VALUES(?1, ?2) ON CONFLICT(sub) DO UPDATE SET theme=?2", params![sub, theme]);
    }

    pub fn set_locale(&self, sub: &str, locale: Option<&str>) {
        let _ = self.db.lock().unwrap().execute("INSERT INTO prefs(sub, locale) VALUES(?1, ?2) ON CONFLICT(sub) DO UPDATE SET locale=?2", params![sub, locale]);
    }

    pub fn locale(&self, sub: &str) -> Option<String> {
        self.db.lock().unwrap().query_row("SELECT locale FROM prefs WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten().flatten()
    }

    pub fn theme(&self, sub: &str) -> String {
        let t: Option<String> = self.db.lock().unwrap().query_row("SELECT theme FROM prefs WHERE sub=?1", [sub], |r| r.get(0)).optional().ok().flatten().flatten();
        ownwing::token::theme_of(t.as_deref()).to_string()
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

//! The Vault (P3, tools/agent/design/drive.md § 7 "Private folder"): one folder at the top of a person's
//! drive that opens only after a fresh OwnWing ID check, kept open for ten minutes on that browser
//! or phone. It is a gate, not encryption: the files are plain files on the server like the rest
//! (the web and the phone say so). Its contents stay out of Recent, Starred, search and the
//! words index for everyone, the person included.
//!
//! How fresh is "fresh": a web session keeps the ID token's `auth_time` (a sign-in with
//! `prompt=login` is a new one); the phone sends a step-up token (`X-OwnWing-Step-Up`, `acr` bio or
//! passcode, at most 60 s old, the session's own person) to `POST /api/vault/unlock`
//! (packages/contracts/auth § Step-up). Either way the session remembers the moment (`fresh_at`).
//!
//! The gate sits where every item is reached, `Space::node` and `Space::locate`: each request
//! carries whether its session has the Vault open (a task-local, carried onto blocking threads like
//! the language), and an item inside a closed Vault answers 423. Work outside a request (the scans,
//! the words index) runs as `internal`; anything else defaults to closed.
use std::cell::Cell;
use std::sync::Arc;

use anyhow::Result;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::api::{ApiError, App, Me, R, blocking};
use crate::lang::t;
use crate::space::{ROOT, Space, refuse};

/// How long a fresh check keeps the Vault open (seconds).
pub const OPEN_SECS: i64 = 600;
/// How old a step-up token's check may be (packages/contracts/auth § Step-up).
const STEP_UP_SECS: i64 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gate {
    Open,
    Locked,
    /// the server's own work (scans, the index), not a person's request
    Internal,
}

tokio::task_local! {
    static GATE: Gate;
}

thread_local! {
    static BLOCKING: Cell<Option<Gate>> = const { Cell::new(None) };
}

fn current() -> Gate {
    BLOCKING.with(Cell::get).or_else(|| GATE.try_with(|g| *g).ok()).unwrap_or(Gate::Locked)
}

/// Whether this request (or the server's own work) may read the Vault: a bulk walk of the disk (a
/// ZIP) leaves the Vault's folder out otherwise (`serve::ZipSet`).
pub fn readable() -> bool {
    current() != Gate::Locked
}

/// Wraps a closure bound for a blocking thread so it keeps this request's gate there.
pub fn carry<T>(f: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let g = current();
    move || {
        let before = BLOCKING.with(|b| b.replace(Some(g)));
        let out = f();
        BLOCKING.with(|b| b.set(before));
        out
    }
}

/// Runs the server's own work (a scan, the words index), which may read the Vault.
pub fn internal<T>(f: impl FnOnce() -> T) -> T {
    let before = BLOCKING.with(|b| b.replace(Some(Gate::Internal)));
    let out = f();
    BLOCKING.with(|b| b.set(before));
    out
}

/// Whether a session has the Vault open now.
fn open_for(app: &App, h: &HeaderMap) -> Option<i64> {
    let token = crate::session::token_of(h)?;
    let at = app.sessions.fresh_at(&token)?;
    let now = crate::session::now();
    (now - at <= OPEN_SECS && at <= now + 30).then_some(at + OPEN_SECS)
}

/// Every API request knows whether its session has the Vault open.
pub async fn layer(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let gate = if open_for(&app, req.headers()).is_some() { Gate::Open } else { Gate::Locked };
    GATE.scope(gate, next.run(req)).await
}

/// The Vault's folder, when the person has one (and it is still in the drive).
pub fn id(c: &Connection) -> Option<i64> {
    let v: Option<String> = c.query_row("SELECT v FROM kv WHERE k='vault'", [], |r| r.get(0)).optional().ok().flatten();
    let id: i64 = v?.parse().ok()?;
    let live: bool = c.query_row("SELECT gone=0 AND missing_since IS NULL FROM node WHERE id=?1", [id], |r| r.get(0)).optional().ok().flatten()?;
    live.then_some(id)
}

/// Whether `node` is the Vault or inside it.
pub fn inside(c: &Connection, node: i64) -> bool {
    let Some(v) = id(c) else { return false };
    within(c, node, v)
}

fn within(c: &Connection, node: i64, vault: i64) -> bool {
    let mut cur = Some(node);
    for _ in 0..4096 {
        let Some(i) = cur else { return false };
        if i == vault {
            return true;
        }
        if i == ROOT {
            return false;
        }
        cur = c.query_row("SELECT parent FROM node WHERE id=?1", [i], |r| r.get(0)).optional().ok().flatten().flatten();
    }
    false
}

/// The ids among `nodes` that sit in the Vault (lists leave them out).
pub fn hidden(c: &Connection, nodes: impl IntoIterator<Item = i64>) -> std::collections::HashSet<i64> {
    let Some(v) = id(c) else { return Default::default() };
    nodes.into_iter().filter(|n| within(c, *n, v)).collect()
}

/// Refuses an item inside a closed Vault (423: open it first).
pub fn check(c: &Connection, node: i64) -> Result<()> {
    if current() == Gate::Locked && inside(c, node) {
        return Err(refuse(423, t("files.err.vault_locked", "The Vault is locked. Open it with OwnWing ID first.", &[])));
    }
    Ok(())
}

/// Refuses to share or link the Vault or anything in it (P2's grants and links): its contents
/// stay out of Shared with me and links, open or not.
pub fn not_shared(c: &Connection, node: i64) -> Result<()> {
    if inside(c, node) {
        return Err(refuse(403, t("files.err.vault_not_shared", "The Vault and what's in it can't be shared or linked.", &[])));
    }
    Ok(())
}

// ---------- the API (packages/contracts/files/README.md § The Vault) ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/api/vault", get(state).post(create)).route("/api/vault/unlock", post(unlock)).route("/api/vault/lock", post(lock))
}

fn answer(s: &Space, c: &Connection, until: Option<i64>) -> Result<Value> {
    let node = match id(c) {
        Some(v) => Some(crate::vault::internal(|| s.node(c, v))?),
        None => None,
    };
    Ok(json!({ "node": node, "open": until.is_some(), "until": until.map(|u| u * 1000), "openMinutes": OPEN_SECS / 60 }))
}

/// GET /api/vault: the Vault's folder (or null), and whether this session has it open, until when.
async fn state(me: Me, State(app): State<Arc<App>>, h: HeaderMap) -> R<Json<Value>> {
    let until = open_for(&app, &h);
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(answer(&s, &c, until)?))
    })
    .await
}

/// POST /api/vault: makes the Vault (a new folder at the top of My Drive, "Vault").
async fn create(me: Me, State(app): State<Arc<App>>, h: HeaderMap) -> R<Json<Value>> {
    let until = open_for(&app, &h);
    let s = me.space;
    let by = me.person.sub.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        if id(&c).is_some() {
            return Err(refuse(409, t("files.err.vault_exists", "You already have a Vault.", &[])));
        }
        let n = crate::ops::mkdir(&s, &c, ROOT, "Vault", true, &by)?;
        c.execute("INSERT INTO kv(k, v) VALUES('vault', ?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", params![n.id.to_string()])?;
        // what Files indexed of it before (nothing: it is new) never shows; its words are never indexed
        s.changed(&[ROOT]);
        Ok(Json(answer(&s, &c, until)?))
    })
    .await
}

/// POST /api/vault/unlock with `X-OwnWing-Step-Up`: the phone's fresh check (Face ID, or the
/// passcode), which opens the Vault on this session for ten minutes. A browser opens it by signing
/// in again (`/auth/login?prompt=login&next=/vault`).
async fn unlock(me: Me, State(app): State<Arc<App>>, h: HeaderMap) -> R<Json<Value>> {
    let tok = h.get("x-ownwing-step-up").and_then(|v| v.to_str().ok()).ok_or_else(|| ApiError::new(401, t("files.err.vault_needs_check", "Confirm it's you with OwnWing ID to open the Vault.", &[])))?;
    let now = crate::session::now();
    let claims = app.ownwing_id.check(tok, None, now).map_err(|e| ApiError::new(401, e))?;
    let fresh = matches!(claims.acr.as_deref(), Some("bio" | "passcode")) && now - claims.auth_time <= STEP_UP_SECS && claims.auth_time <= now + 30;
    if !fresh || claims.sub != me.person.sub {
        return Err(ApiError::new(403, t("files.err.vault_check_refused", "That check isn't fresh enough to open the Vault; try again.", &[])));
    }
    let session = crate::session::token_of(&h).ok_or_else(|| ApiError::new(401, t("files.err.sign_in_first", "Sign in first.", &[])))?;
    app.sessions.set_fresh(&session, claims.auth_time);
    let s = me.space;
    let until = Some(claims.auth_time + OPEN_SECS);
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(answer(&s, &c, until)?))
    })
    .await
}

/// POST /api/vault/lock: closes it on this session now.
async fn lock(me: Me, State(app): State<Arc<App>>, h: HeaderMap) -> R<Json<Value>> {
    if let Some(session) = crate::session::token_of(&h) {
        app.sessions.set_fresh(&session, 0);
    }
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(answer(&s, &c, None)?))
    })
    .await
}

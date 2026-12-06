//! Sessions and cookies. Everyone signs in through OwnWing ID (ownwing_id.rs, packages/contracts/auth/README.md;
//! the flow is signin.rs). Behind the gateway (ADR 0006) the gateway keeps the sessions and passes
//! who is asking; a library on its own (the test servers) keeps the owner's sessions in its
//! catalogue.
use crate::api::{ApiError, AppState};
use crate::db;
use anyhow::{Result, anyhow};
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderMap, header};
use rusqlite::{OptionalExtension, params};

pub const COOKIE: &str = "photos_session";
/// How long a library on its own keeps a session (its sessions are never checked with OwnWing ID
/// again; the gateway's are, daily: `gateway::SESSION_SECS`).
pub const LIBRARY_SESSION_SECS: i64 = 400 * 86_400;

pub fn random_token(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("os randomness");
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn token_hash(t: &str) -> String {
    blake3::hash(t.as_bytes()).to_hex().to_string()
}

/// A library on its own: a new session for its owner (stale ones are pruned on the way); `sid` is
/// the OwnWing ID session the sign-in came from (its `logout` event ends it).
pub fn create_session(c: &rusqlite::Connection, ua: Option<&str>, sid: Option<&str>) -> Result<String> {
    let t = random_token(32);
    let now = db::now();
    c.execute(
        "INSERT INTO session(token_hash, created_at, last_seen, expires_at, user_agent, sid) VALUES(?1,?2,?2,?3,?4,?5)",
        params![token_hash(&t), now, now + LIBRARY_SESSION_SECS, ua, sid],
    )?;
    c.execute("DELETE FROM session WHERE expires_at < ?1", [now])?;
    Ok(t)
}

/// The session cookie; `max_age` is the session's real lifetime, so the browser drops it when the
/// server would refuse it anyway.
pub fn session_cookie(token: &str, secure: bool, max_age: i64) -> String {
    format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{}", if secure { "; Secure" } else { "" })
}

pub fn clear_cookie(secure: bool) -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}", if secure { "; Secure" } else { "" })
}

pub fn cookie_token(h: &HeaderMap) -> Option<String> {
    cookie(h, COOKIE)
}

/// A cookie's value from the request (the first non-empty one with that name).
pub fn cookie(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name && !v.is_empty()).then(|| v.to_string())
    })
}

/// The OwnWing ID sign-in state cookie (`<state>.<base64url next>`), 10 minutes, only sent to /auth.
pub const STATE_COOKIE: &str = "ow_state";

pub fn state_cookie(value: &str, secure: bool) -> String {
    format!("{STATE_COOKIE}={value}; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=600{}", if secure { "; Secure" } else { "" })
}

pub fn clear_state_cookie(secure: bool) -> String {
    format!("{STATE_COOKIE}=; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=0{}", if secure { "; Secure" } else { "" })
}

/// A library on its own: is this a live session of its owner?
pub fn check_session(c: &rusqlite::Connection, token: &str) -> Result<bool> {
    let exp: Option<i64> = c.query_row("SELECT expires_at FROM session WHERE token_hash=?1", [token_hash(token)], |r| r.get(0)).optional()?;
    Ok(exp.is_some_and(|e| e > db::now()))
}

/// Notes when a session was last used, at most once an hour.
pub fn touch_session(c: &rusqlite::Connection, token: &str) -> Result<()> {
    c.execute("UPDATE session SET last_seen=?2 WHERE token_hash=?1 AND last_seen < ?2 - 3600", params![token_hash(token), db::now()])?;
    Ok(())
}

/// Every session (OwnWing ID revoked the owner of a library on its own). Signed-in devices are
/// listed and signed out in OwnWing ID, not here.
pub fn revoke_all(c: &rusqlite::Connection) -> Result<usize> {
    Ok(c.execute("DELETE FROM session", [])?)
}

/// The sessions started from one OwnWing ID session (its `logout` event); returns how many.
pub fn logout_sid(c: &rusqlite::Connection, sid: &str) -> Result<usize> {
    Ok(c.execute("DELETE FROM session WHERE sid=?1", [sid])?)
}

pub fn delete_session(c: &rusqlite::Connection, token: &str) -> Result<()> {
    c.execute("DELETE FROM session WHERE token_hash=?1", [token_hash(token)])?;
    Ok(())
}

// ---------- cross-site requests ----------
//
// The session cookie is SameSite=Lax, which a sibling subdomain (another app of the same domain)
// gets past: it is the same site. So a state-changing request a browser sends must come from
// Photos' own pages: its origin is Photos' (`Origin`, `Sec-Fetch-Site: same-origin`) and it carries
// `X-Photos: 1` (web/src/api.ts), which a form can't send and a script on another origin can't
// without a CORS preflight Photos never answers. The iPhone and Android apps send neither `Origin`
// nor `Sec-Fetch-Site` (they are no browser, so nothing can make them send a request), nor do
// OwnWing's services: they pass as before.

/// The header Photos' own pages send on every API call.
pub const SAME_APP_HEADER: &str = "x-photos";

/// Paths called server to server with a signed token, never with a browser's cookie: OwnWing ID's
/// events and service calls, the MCP gateway's `/mcp`, the stack's `/internal/` reads.
fn token_only(path: &str) -> bool {
    matches!(path, "/auth/events" | "/api/export" | "/api/erase" | "/mcp") || path.starts_with("/mcp/") || path.starts_with("/internal/")
}

/// `scheme://host[:port]` of an address (`PHOTOS_PUBLIC_URL`), the way a browser's `Origin` says it.
fn origin_of(url: &str) -> &str {
    let rest = url.find("://").map(|i| i + 3).unwrap_or(0);
    match url[rest..].find('/') {
        Some(i) => &url[..rest + i],
        None => url,
    }
}

/// Development servers only (`PHOTOS_INSECURE_COOKIES`): the page's own host (the Host the browser
/// used), or a loopback address (Vite's dev server on :5178 proxies to the test server).
fn dev_origin(origin: &str, h: &HeaderMap) -> bool {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let Some(hostport) = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")) else { return false };
    let name = hostport.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map_or(hostport, |(n, _)| n);
    (!host.is_empty() && hostport == host) || matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

/// Why a request must be refused as cross-site (None: it may go on). `own` is Photos' public
/// address; `dev` a development server's insecure cookies.
pub fn cross_site(method: &axum::http::Method, path: &str, h: &HeaderMap, own: &str, dev: bool) -> Option<&'static str> {
    use axum::http::Method;
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) || token_only(path) {
        return None;
    }
    let text = |n: &str| h.get(n).map(|v| v.to_str().unwrap_or("\u{0}"));
    let (origin, site) = (text(header::ORIGIN.as_str()), text("sec-fetch-site"));
    if origin.is_none() && site.is_none() {
        // not a browser: the phone apps, OwnWing's services, the test scripts
        return None;
    }
    if site.is_some_and(|s| s != "same-origin") {
        return Some("cross-site request refused");
    }
    if let Some(o) = origin
        && o != origin_of(own)
        && !(dev && dev_origin(o, h))
    {
        return Some("cross-site request refused");
    }
    if h.get(SAME_APP_HEADER).and_then(|v| v.to_str().ok()) != Some("1") {
        return Some("missing X-Photos header");
    }
    None
}

/// The same check as a layer, for a library on its own (the gateway runs it in front of its libraries).
pub async fn same_app(axum::extract::State(st): axum::extract::State<AppState>, req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    use axum::response::IntoResponse;
    match cross_site(req.method(), req.uri().path(), req.headers(), &st.ownwing_id.public_url, !st.secure_cookies) {
        // a refusal only another site's page ever gets: plain English, like the sign-in's own
        Some(why) => (axum::http::StatusCode::FORBIDDEN, axum::Json(serde_json::json!({ "error": why }))).into_response(),
        None => next.run(req).await,
    }
}

// ---------- behind the gateway (ADR 0006) ----------
//
// `photos gateway` (gateway.rs) runs one `photos serve` per person's library, reachable only on a
// Unix socket in its private folder, and signs people in itself. It passes who is asking in
// `x-photos-sub` / `x-photos-scopes`, with `x-photos-gateway` = the secret it gave this process
// (`PHOTOS_GATEWAY_SECRET`). Such a process takes no cookie sessions of its own.

pub const GATEWAY_SECRET_HEADER: &str = "x-photos-gateway";
pub const GATEWAY_SUB_HEADER: &str = "x-photos-sub";
pub const GATEWAY_SCOPES_HEADER: &str = "x-photos-scopes";
/// The address the request came from, as the gateway saw it (for per-client throttles); sent
/// with the secret on every request, public links included.
pub const GATEWAY_CLIENT_HEADER: &str = "x-photos-client";
/// The language of the person asking (a BCP 47 tag), when they picked one in OwnWing ID.
pub const GATEWAY_LOCALE_HEADER: &str = "x-photos-locale";

/// The coding agent acting for the person ("Claude Code"), when the call comes from Photos' MCP
/// server (mcp.rs): recorded in the library's history (`agent::record`).
pub const GATEWAY_ACTOR_HEADER: &str = "x-photos-actor";

/// The secret this process was given by the gateway (`PHOTOS_GATEWAY_SECRET`, at least 32 chars);
/// None for a library on its own. `AppState::gateway` holds it for the request checks.
pub fn gateway_secret_from_env() -> Option<String> {
    std::env::var("PHOTOS_GATEWAY_SECRET").ok().filter(|s| s.len() >= 32)
}

/// Whether this process serves one person's library behind the gateway (for what isn't a request
/// check: a public link's token prefix, the sorter's person).
pub fn behind_gateway() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| gateway_secret_from_env().is_some())
}

/// The request carries the gateway's secret (compared in constant time).
pub(crate) fn from_gateway(secret: &str, h: &HeaderMap) -> bool {
    let Some(given) = h.get(GATEWAY_SECRET_HEADER).and_then(|v| v.to_str().ok()) else { return false };
    given.len() == secret.len() && given.bytes().zip(secret.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Who the gateway says is asking, and their Photos scopes; None without the right secret.
pub fn gateway_user(secret: &str, h: &HeaderMap) -> Option<(String, Vec<String>)> {
    if !from_gateway(secret, h) {
        return None;
    }
    let sub = h.get(GATEWAY_SUB_HEADER)?.to_str().ok()?.to_string();
    let scopes = h.get(GATEWAY_SCOPES_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
    Some((sub, scopes))
}

/// The language the gateway says the person asking uses (None without the right secret or a choice).
pub fn gateway_locale(secret: &str, h: &HeaderMap) -> Option<String> {
    if !from_gateway(secret, h) {
        return None;
    }
    h.get(GATEWAY_LOCALE_HEADER).and_then(|v| v.to_str().ok()).map(str::to_string).filter(|l| !l.is_empty())
}

/// The agent the gateway says is acting for the person (None without the right secret).
pub fn gateway_actor(secret: &str, h: &HeaderMap) -> Option<String> {
    if !from_gateway(secret, h) {
        return None;
    }
    h.get(GATEWAY_ACTOR_HEADER).and_then(|v| v.to_str().ok()).map(str::to_string).filter(|a| !a.is_empty())
}

/// The client's address as the gateway passed it (None without the right secret).
pub fn gateway_client(secret: &str, h: &HeaderMap) -> Option<String> {
    if !from_gateway(secret, h) {
        return None;
    }
    h.get(GATEWAY_CLIENT_HEADER).and_then(|v| v.to_str().ok()).map(str::to_string)
}

/// Whether the person asking may `scope` (purge, links, …): always, for the one owner of a
/// library on its own; per their OwnWing role behind the gateway.
pub fn can(st: &AppState, h: &HeaderMap, scope: &str) -> bool {
    match st.gateway.as_deref() {
        None => true,
        Some(secret) => gateway_user(secret, h).is_some_and(|(_, s)| s.iter().any(|x| x == scope)),
    }
}

/// Extractor: the request carries a valid owner session (or, behind the gateway, comes from it).
pub struct Owner;

impl FromRequestParts<AppState> for Owner {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        if let Some(secret) = st.gateway.as_deref() {
            return gateway_user(secret, &parts.headers).map(|_| Owner).ok_or_else(ApiError::unauthorized);
        }
        let Some(t) = cookie_token(&parts.headers) else { return Err(ApiError::unauthorized()) };
        let db = st.ctx.db.clone();
        let ok = tokio::task::spawn_blocking(move || -> Result<bool> {
            let ok = db.read(|c| check_session(c, &t))?;
            if ok {
                db.write(|c| touch_session(c, &t))?;
            }
            Ok(ok)
        })
        .await
        .map_err(|e| ApiError::internal(anyhow!(e)))?
        .map_err(ApiError::internal)?;
        if ok { Ok(Owner) } else { Err(ApiError::unauthorized()) }
    }
}

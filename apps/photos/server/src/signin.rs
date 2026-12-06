//! The OwnWing ID sign-in flow (packages/contracts/auth/README.md), one copy for both places that sign
//! people in; only where the sessions live differs ([`Store`]):
//! - `photos gateway` (gateway.rs): everyone, sessions in `gateway.db`, vouched for daily;
//! - a library on its own (`photos serve` without the gateway: the test, review and backup test
//!   servers): the owner only, sessions in its catalogue ([`LibrarySignin`]). Behind the gateway a
//!   library mounts none of these routes (api.rs).
//!
//! Routes: `GET /auth/login?next=[&prompt&max_age]` and `GET /auth/callback?code&state&iss` (the
//! browser: OpenID Connect, authorization code + PKCE; packages/contracts/auth), `POST /api/auth/phone
//! {token, deviceName?}` (the iPhone's device OwnWing token), `POST /auth/events {token}` (OwnWing ID),
//! `POST /api/logout`, and `GET /auth/account` / `GET /auth/apps` / `GET /auth/logout` (redirects to
//! OwnWing ID's account, its launcher and sign-out, so the web app never hard-codes its address).
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::{info, warn};

use crate::auth;
use crate::db;
use crate::ownwing_id::{Claims, Fresh, OwnWingEvent, OwnWingId, Pending, Redeem};
use crate::i18n::Translator;
use crate::page::{self, Problem, Symbol};

/// Where a sign-in keeps its sessions. `start`, `end` and `event` may block (SQLite): the routes
/// call them off the async threads.
pub trait Store: Send + Sync + 'static {
    fn ownwing_id(&self) -> &OwnWingId;
    fn secure_cookies(&self) -> bool;
    /// How long a new session lives: its cookie's `Max-Age`.
    fn session_secs(&self) -> i64;
    /// A session for a verified OwnWing token; returns the cookie's value.
    fn start(&self, c: &Claims, device: Option<&str>) -> anyhow::Result<String>;
    fn end(&self, token: &str);
    fn event(&self, e: OwnWingEvent);
}

pub fn routes<S: Store, T: Clone + Send + Sync + 'static>(store: Arc<S>) -> Router<T> {
    Router::new()
        .route("/auth/login", get(login::<S>))
        .route("/auth/callback", get(callback::<S>))
        .route("/api/auth/phone", post(exchange::<S>))
        .route("/auth/events", post(events::<S>))
        .route("/api/logout", post(logout::<S>))
        .route("/auth/account", get(account::<S>))
        .route("/auth/apps", get(apps::<S>))
        .route("/auth/logout", get(ownwing_logout::<S>))
        .with_state(store)
}

pub fn json_err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

const NOT_SET_UP: &str = "OwnWing ID sign-in isn't set up on this server.";
const NO_SESSION: &str = "Photos couldn't start your session. Try again in a moment.";

/// A sign-in that can't go on: OwnWing's page for a person in a browser (`page.rs`), the JSON
/// for anything else. The status is the same either way.
fn refuse(html: bool, status: StatusCode, msg: &str, p: Problem, tr: &Translator) -> Response {
    if html { page::problem(status, &p, tr) } else { json_err(status, msg) }
}

/// Starting over: `/auth/login`, back to `next` afterwards.
fn retry(next: &str) -> String {
    format!("/auth/login?next={}", enc(next))
}

fn try_again(tr: &Translator) -> String {
    tr.t("photos.error.try_again", "Try again", &[])
}

fn sign_in_again(tr: &Translator) -> String {
    tr.t("photos.error.sign_in_again", "Sign in again", &[])
}

fn back_to_ownwing(tr: &Translator) -> String {
    tr.t("photos.error.back_to_ownwing", "Back to OwnWing", &[])
}

fn not_set_up<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("photos.signin.not_set_up.title", "Sign-in isn't set up", &[]),
        text: tr.t("photos.signin.not_set_up.text", "This server isn't connected to OwnWing ID yet. Whoever runs it can finish the setup.", &[]),
        action: try_again(tr),
        href: again,
    }
}

fn no_session<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("photos.signin.no_session.title", "Photos couldn't start your session", &[]),
        text: tr.t("photos.signin.no_session.text", "Something went wrong on this server. Try again in a moment.", &[]),
        action: try_again(tr),
        href: again,
    }
}

/// A 302 (the spec's redirects), with any cookies to set.
pub fn found(location: &str, cookies: Vec<String>) -> Response {
    let mut r = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(location) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    for c in cookies {
        if let Ok(v) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    r
}

/// Only same-site paths: starting with "/" but not "//" (nor "/\", which browsers read as "//").
pub fn safe_next(next: Option<&str>) -> &str {
    match next {
        Some(n) if n.starts_with('/') && !n.starts_with("//") && !n.starts_with("/\\") && !n.chars().any(char::is_control) => n,
        _ => "/",
    }
}

fn user_agent(h: &HeaderMap) -> Option<String> {
    h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|s| s.chars().take(200).collect())
}

/// The body is declared JSON. A form on another site can only send `text/plain`, urlencoded or
/// multipart without a preflight, so it can never post a token here: no page elsewhere can sign a
/// browser into someone else's account, nor deliver an event.
pub fn is_json(h: &HeaderMap) -> bool {
    h.get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<mime::Mime>().ok())
        .is_some_and(|m| m.essence_str() == "application/json")
}

fn not_json() -> Response {
    json_err(StatusCode::UNSUPPORTED_MEDIA_TYPE, "send JSON (Content-Type: application/json)")
}

/// Starts a session off the async threads; a failure is logged and answered generically.
async fn start<S: Store>(s: &Arc<S>, c: Claims, device: Option<String>) -> Result<String, Response> {
    let st = s.clone();
    match tokio::task::spawn_blocking(move || st.start(&c, device.as_deref())).await {
        Ok(Ok(t)) => Ok(t),
        Ok(Err(e)) => {
            warn!("sign-in: {e:#}");
            Err(json_err(StatusCode::INTERNAL_SERVER_ERROR, NO_SESSION))
        }
        Err(e) => {
            warn!("sign-in: {e}");
            Err(json_err(StatusCode::INTERNAL_SERVER_ERROR, NO_SESSION))
        }
    }
}

#[derive(Deserialize)]
struct LoginQuery {
    next: Option<String>,
    /// a fresh sign-in, passed to OwnWing ID: `login`, `none` or `consent`
    prompt: Option<String>,
    max_age: Option<String>,
}

/// GET /auth/login?next=[&prompt][&max_age]: a new sign-in (state, nonce, PKCE verifier and where
/// to return, kept in the `ow_state` cookie), then off to OwnWing ID's authorization endpoint.
async fn login<S: Store>(State(s): State<Arc<S>>, headers: HeaderMap, Query(q): Query<LoginQuery>) -> Response {
    if let Err(e) = s.ownwing_id().ready() {
        warn!("{e}");
        let again = retry(safe_next(q.next.as_deref()));
        let tr = page::translator(&headers, None);
        return refuse(page::wants_html(&headers), StatusCode::INTERNAL_SERVER_ERROR, NOT_SET_UP, not_set_up(&tr, &again), &tr);
    }
    let p = Pending::new(safe_next(q.next.as_deref()));
    let fresh = Fresh::of(q.prompt.as_deref(), q.max_age.as_deref());
    found(&s.ownwing_id().authorize_url(&p, &fresh), vec![auth::state_cookie(&p.cookie_value(), s.secure_cookies())])
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

/// The errors OwnWing ID answers a `prompt=none` with when the person has to do something: then
/// they sign in for real.
const INTERACTION: [&str; 4] = ["login_required", "consent_required", "interaction_required", "account_selection_required"];

/// GET /auth/callback?code&state&iss (or ?error&state&iss): OwnWing ID sends the browser back. The
/// state must be this browser's and the issuer OwnWing ID; the code is redeemed server to server
/// with the PKCE verifier, and the ID token it gives (an OwnWing token) must carry this browser's
/// nonce. Then a session, and back to `next`.
async fn callback<S: Store>(State(s): State<Arc<S>>, method: Method, headers: HeaderMap, Query(q): Query<CallbackQuery>) -> Response {
    // a HEAD (a link preview, a prefetch) never spends the one-use code
    if method == Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let clear = auth::clear_state_cookie(s.secure_cookies());
    let with_clear = |mut r: Response| {
        if let Ok(v) = HeaderValue::from_str(&clear) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
        r
    };
    let html = page::wants_html(&headers);
    // no session yet: the browser's language
    let tr = page::translator(&headers, None);
    let fail = |status: StatusCode, msg: &str, p: Problem| with_clear(refuse(html, status, msg, p, &tr));
    let pending = auth::cookie(&headers, auth::STATE_COOKIE).and_then(|c| Pending::from_cookie(&c));
    // where "Try again" starts over (the page this sign-in was for, when it is this browser's)
    let again = retry(pending.as_ref().map_or("/", |p| safe_next(Some(&p.next))));
    let expired = Problem {
        symbol: Symbol::Expired,
        title: tr.t("photos.signin.expired.title", "This sign-in expired", &[]),
        text: tr.t("photos.signin.expired.text", "It took too long, or it was started in another tab or browser. Start again from here.", &[]),
        action: sign_in_again(&tr),
        href: &again,
    };
    let refused = Problem {
        symbol: Symbol::Failed,
        title: tr.t("photos.signin.refused.title", "Sign-in wasn't accepted", &[]),
        text: tr.t("photos.signin.refused.text", "OwnWing ID's answer couldn't be verified, or it was already used. Try again.", &[]),
        action: try_again(&tr),
        href: &again,
    };
    if let Err(e) = s.ownwing_id().ready() {
        warn!("{e}");
        return fail(StatusCode::INTERNAL_SERVER_ERROR, NOT_SET_UP, not_set_up(&tr, &again));
    }
    let Some(p) = pending else {
        return fail(StatusCode::BAD_REQUEST, "this sign-in was not started here, or took too long; try again", expired);
    };
    if q.state.as_deref() != Some(p.state.as_str()) {
        return fail(StatusCode::BAD_REQUEST, "this sign-in was not started here, or took too long; try again", expired);
    }
    // RFC 9207: the answer names who sent it; only OwnWing ID's is taken
    if q.iss.as_deref() != Some(s.ownwing_id().issuer.as_str()) {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("photos.signin.untrusted.title", "This sign-in can't be trusted", &[]),
            text: tr.t("photos.signin.untrusted.text", "Its answer didn't come from your OwnWing ID, so Photos ignored it. Start again from here.", &[]),
            action: sign_in_again(&tr),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "this sign-in's answer did not come from OwnWing ID", p);
    }
    let next = safe_next(Some(&p.next)).to_string();
    if let Some(e) = q.error.as_deref() {
        if INTERACTION.contains(&e) {
            // OwnWing ID needs them: a sign-in for real (Face ID or the passcode), then back here
            return with_clear(found(&format!("/auth/login?next={}", enc(&next)), vec![]));
        }
        let code: String = e.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect();
        warn!("OwnWing ID answered {code}");
        let msg = format!("OwnWing ID didn't sign you in ({code})");
        if code == "access_denied" {
            let p = Problem {
                symbol: Symbol::Locked,
                title: tr.t("photos.signin.denied.title", "No access to Photos", &[]),
                text: tr.t("photos.signin.denied.text", "Your OwnWing account doesn't include Photos, or the sign-in was cancelled. Ask whoever runs OwnWing if you should have it.", &[]),
                action: back_to_ownwing(&tr),
                href: "/auth/apps",
            };
            return fail(StatusCode::FORBIDDEN, &msg, p);
        }
        let text = tr.t("photos.signin.error.text", "It answered \u{201c}{code}\u{201d}. Try again; if it keeps happening, ask whoever runs OwnWing.", &[("code", code.as_str().into())]);
        let title = tr.t("photos.signin.error.title", "OwnWing ID didn't sign you in", &[]);
        return fail(StatusCode::BAD_REQUEST, &msg, Problem { symbol: Symbol::Failed, title, text, action: try_again(&tr), href: &again });
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("photos.signin.no_code.title", "Sign-in didn't finish", &[]),
            text: tr.t("photos.signin.no_code.text", "OwnWing ID's answer was missing its code. Try again.", &[]),
            action: try_again(&tr),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "the sign-in answer is missing its code", p);
    };
    let st = s.clone();
    let verifier = p.verifier.clone();
    let id_token = match tokio::task::spawn_blocking(move || st.ownwing_id().redeem(&code, &verifier)).await {
        Ok(Ok(t)) => t,
        Ok(Err(Redeem::Refused(e))) => {
            warn!("OwnWing ID refused the code: {e}");
            return fail(StatusCode::UNAUTHORIZED, &format!("OwnWing ID sign-in refused: {e}"), refused);
        }
        Ok(Err(Redeem::Unreachable(e))) => {
            warn!("OwnWing ID's token endpoint: {e}");
            let p = Problem {
                symbol: Symbol::Offline,
                title: tr.t("photos.signin.offline.title", "OwnWing ID isn't answering", &[]),
                text: tr.t("photos.signin.offline.text", "Photos couldn't reach it to finish signing you in. Try again in a moment.", &[]),
                action: try_again(&tr),
                href: &again,
            };
            return fail(StatusCode::BAD_GATEWAY, "OwnWing ID isn't answering; try again in a moment", p);
        }
        Err(e) => {
            warn!("sign-in: {e}");
            return fail(StatusCode::INTERNAL_SERVER_ERROR, NO_SESSION, no_session(&tr, &again));
        }
    };
    let claims = match s.ownwing_id().check(&id_token, Some(&p.nonce), db::now()) {
        Ok(c) => c,
        Err(e) => return fail(StatusCode::UNAUTHORIZED, &format!("OwnWing ID sign-in refused: {e}"), refused),
    };
    match start(&s, claims, user_agent(&headers)).await {
        Ok(t) => found(&next, vec![auth::session_cookie(&t, s.secure_cookies(), s.session_secs()), clear.clone()]),
        Err(r) if html => with_clear(page::problem(r.status(), &no_session(&tr, &again), &tr)),
        Err(r) => with_clear(r),
    }
}

/// Percent-encodes a query value (RFC 3986 unreserved characters pass).
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExchangeBody {
    token: String,
    device_name: Option<String>,
}

/// POST /api/auth/phone {token, deviceName?}: the iPhone's exchange of a device-minted OwnWing token
/// (amr device, no nonce) for a session cookie. `deviceName` names the session.
async fn exchange<S: Store>(State(s): State<Arc<S>>, headers: HeaderMap, body: Bytes) -> Response {
    if !is_json(&headers) {
        return not_json();
    }
    let Ok(b) = serde_json::from_slice::<ExchangeBody>(&body) else { return json_err(StatusCode::BAD_REQUEST, "bad request") };
    if let Err(e) = s.ownwing_id().ready() {
        warn!("{e}");
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, NOT_SET_UP);
    }
    let claims = match s.ownwing_id().check(&b.token, None, db::now()) {
        Ok(c) => c,
        Err(e) => return json_err(StatusCode::UNAUTHORIZED, &format!("OwnWing ID sign-in refused: {e}")),
    };
    let name = b.device_name.map(|n| n.trim().chars().take(100).collect::<String>()).filter(|n| !n.is_empty());
    match start(&s, claims, name.or_else(|| user_agent(&headers))).await {
        Ok(t) => ([(header::SET_COOKIE, auth::session_cookie(&t, s.secure_cookies(), s.session_secs()))], Json(json!({"ok": true}))).into_response(),
        Err(r) => r,
    }
}

/// POST /auth/events {token}: OwnWing ID's events (packages/contracts/auth § Events). `revoke` ends the
/// person's sessions, `logout` those started from one OwnWing ID session (`sid`), `prefs` keeps
/// their light or dark, anything else is answered and ignored (never taken for a revoke).
async fn events<S: Store>(State(s): State<Arc<S>>, headers: HeaderMap, body: Bytes) -> Response {
    if !is_json(&headers) {
        return not_json();
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    match s.ownwing_id().check_event(b.get("token").and_then(Value::as_str).unwrap_or(""), db::now()) {
        Ok(e) => {
            let st = s.clone();
            let _ = tokio::task::spawn_blocking(move || st.event(e)).await;
            Json(json!({"ok": true})).into_response()
        }
        Err(e) => {
            warn!("OwnWing ID event refused: {e}");
            json_err(StatusCode::UNAUTHORIZED, "event refused")
        }
    }
}

/// POST /api/logout: ends this session.
async fn logout<S: Store>(State(s): State<Arc<S>>, headers: HeaderMap) -> Response {
    if let Some(t) = auth::cookie_token(&headers) {
        let st = s.clone();
        let _ = tokio::task::spawn_blocking(move || st.end(&t)).await;
    }
    ([(header::SET_COOKIE, auth::clear_cookie(s.secure_cookies()))], Json(json!({"ok": true}))).into_response()
}

/// GET /auth/account: off to the person's OwnWing ID account. The web app links here, so it
/// never needs to know OwnWing ID's address (`OWNWING_ID_URL`).
async fn account<S: Store>(State(s): State<Arc<S>>) -> Response {
    found(&s.ownwing_id().account_url(), vec![])
}

/// GET /auth/apps: off to OwnWing ID's launcher (the avatar menu's All apps), the same way.
async fn apps<S: Store>(State(s): State<Arc<S>>) -> Response {
    found(&s.ownwing_id().apps_url(), vec![])
}

/// GET /auth/logout: after `POST /api/logout`, the browser's OwnWing ID sign-out, which brings it
/// back to Photos' front door.
async fn ownwing_logout<S: Store>(State(s): State<Arc<S>>) -> Response {
    found(&s.ownwing_id().logout_url(), vec![])
}

// ---------- a library on its own ----------

/// The owner's sessions in a library's own catalogue (test servers; `OwnWingId` refuses anyone else).
pub struct LibrarySignin {
    pub db: db::Db,
    pub ownwing_id: Arc<OwnWingId>,
    pub secure: bool,
}

/// Keeps who signed in and their light or dark (the OwnWing token's `theme`; none = system), for
/// `/api/session`.
fn remember_person(c: &rusqlite::Connection, claims: &Claims) -> anyhow::Result<()> {
    db::kv_set(c, "ownwing_theme", crate::ownwing_id::theme_of(claims.theme.as_deref()))?;
    let locale = crate::ownwing_id::locale_of(claims.locale.as_deref());
    db::kv_set(c, "ownwing_locale", locale.as_deref().unwrap_or(""))?;
    crate::lang::set_account(locale.as_deref());
    if let Some(n) = &claims.name {
        db::kv_set(c, "ownwing_name", n)?;
    }
    if let Some(u) = &claims.usr {
        db::kv_set(c, "ownwing_username", u)?;
    }
    Ok(())
}

impl Store for LibrarySignin {
    fn ownwing_id(&self) -> &OwnWingId {
        &self.ownwing_id
    }
    fn secure_cookies(&self) -> bool {
        self.secure
    }
    fn session_secs(&self) -> i64 {
        auth::LIBRARY_SESSION_SECS
    }
    fn start(&self, c: &Claims, device: Option<&str>) -> anyhow::Result<String> {
        self.db.write(|db| {
            remember_person(db, c)?;
            auth::create_session(db, device, c.sid.as_deref())
        })
    }
    fn end(&self, token: &str) {
        if let Err(e) = self.db.write(|c| auth::delete_session(c, token)) {
            warn!("sign out: {e:#}");
        }
    }
    fn event(&self, e: OwnWingEvent) {
        let r = self.db.write(|c| {
            match &e {
                // one library on its own is the owner's alone
                OwnWingEvent::Revoke { sub } if sub == "owner" => {
                    let n = auth::revoke_all(c)?;
                    info!("OwnWing ID: {n} sessions revoked");
                }
                OwnWingEvent::Logout { sub, sid } if sub == "owner" => {
                    let n = auth::logout_sid(c, sid)?;
                    info!("OwnWing ID: {n} sessions of one signed-out session ended");
                }
                OwnWingEvent::Prefs { sub, theme, locale } if sub == "owner" => {
                    db::kv_set(c, "ownwing_theme", theme)?;
                    if let Some(l) = locale {
                        db::kv_set(c, "ownwing_locale", l.as_deref().unwrap_or(""))?;
                        crate::lang::set_account(l.as_deref());
                    }
                }
                other => info!("OwnWing ID event ignored: {other:?}"),
            }
            Ok(())
        });
        if let Err(e) = r {
            warn!("OwnWing ID event: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_json_bodies() {
        let h = |ct: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_str(ct).unwrap());
            h
        };
        assert!(is_json(&h("application/json")));
        assert!(is_json(&h("application/json; charset=utf-8")));
        assert!(!is_json(&h("text/plain")));
        assert!(!is_json(&h("application/x-www-form-urlencoded")));
        assert!(!is_json(&h("multipart/form-data; boundary=x")));
        assert!(!is_json(&HeaderMap::new()));
    }

    #[test]
    fn next_stays_on_this_site() {
        assert_eq!(safe_next(Some("/albums/3")), "/albums/3");
        for bad in ["//evil.example", "/\\evil.example", "https://evil.example", "/x\ny"] {
            assert_eq!(safe_next(Some(bad)), "/", "{bad:?}");
        }
        assert_eq!(safe_next(None), "/");
    }

    // ---------- the browser's sign-in (OpenID Connect, code + PKCE) ----------

    use axum::body::Body;
    use axum::http::Request;
    use base64::Engine;
    use ed25519_dalek::Signer;
    use sha2::Digest;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tower::ServiceExt;

    const ISS: &str = "https://id.ownwing.localhost";
    const REDIRECT: &str = "https://photos.ownwing.localhost/auth/callback";

    /// Sessions in memory: who signed in.
    struct TestStore {
        ownwing_id: OwnWingId,
        started: Mutex<Vec<Claims>>,
    }

    impl Store for TestStore {
        fn ownwing_id(&self) -> &OwnWingId {
            &self.ownwing_id
        }
        fn secure_cookies(&self) -> bool {
            true
        }
        fn session_secs(&self) -> i64 {
            86_400
        }
        fn start(&self, c: &Claims, _: Option<&str>) -> anyhow::Result<String> {
            let mut s = self.started.lock().unwrap();
            s.push(c.clone());
            Ok(format!("session-{}", s.len()))
        }
        fn end(&self, _: &str) {}
        fn event(&self, _: OwnWingEvent) {}
    }

    /// OwnWing ID's token endpoint, faked on a local port: it knows the codes it was told about
    /// (each with its PKCE challenge and the ID token it answers), checks the request like the real
    /// one (packages/contracts/auth) and keeps the forms it got.
    #[derive(Clone, Default)]
    struct FakeTokens {
        codes: Arc<Mutex<HashMap<String, (String, String)>>>,
        forms: Arc<Mutex<Vec<HashMap<String, String>>>>,
    }

    async fn token_endpoint(State(f): State<FakeTokens>, axum::Form(p): axum::Form<HashMap<String, String>>) -> Response {
        f.forms.lock().unwrap().push(p.clone());
        let bad = |d: &str| (StatusCode::BAD_REQUEST, Json(json!({"error": "invalid_grant", "error_description": d}))).into_response();
        if p.get("grant_type").map(String::as_str) != Some("authorization_code") || p.get("client_id").map(String::as_str) != Some("photos") {
            return (StatusCode::BAD_REQUEST, Json(json!({"error": "invalid_request"}))).into_response();
        }
        if p.get("redirect_uri").map(String::as_str) != Some(REDIRECT) {
            return bad("redirect_uri");
        }
        // single use, as OwnWing ID's codes are
        let Some((challenge, id_token)) = p.get("code").and_then(|c| f.codes.lock().unwrap().remove(c)) else { return bad("This code was already used.") };
        let verifier = p.get("code_verifier").cloned().unwrap_or_default();
        if base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes())) != challenge {
            return bad("The PKCE code_verifier doesn't match.");
        }
        Json(json!({"access_token": "hat_x", "token_type": "Bearer", "expires_in": 600, "id_token": id_token, "scope": "openid profile"})).into_response()
    }

    impl FakeTokens {
        async fn start(&self) -> String {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/oauth/token", l.local_addr().unwrap());
            let app = Router::new().route("/oauth/token", post(token_endpoint)).with_state(self.clone());
            tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
            url
        }
        /// OwnWing ID approves a sign-in: a code for this challenge that answers `id_token`.
        fn approve(&self, challenge: &str, id_token: String) -> String {
            let code = format!("hac_{}", auth::random_token(12));
            self.codes.lock().unwrap().insert(code.clone(), (challenge.to_string(), id_token));
            code
        }
    }

    fn key() -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[7u8; 32])
    }

    /// An ID token as OwnWing ID mints it: an OwnWing token for Photos with the request's nonce.
    fn id_token(nonce: &str) -> String {
        let n = db::now();
        let claims = json!({"iss": ISS, "sub": "owner", "aud": "photos", "iat": n, "exp": n + 60, "jti": auth::random_token(16), "auth_time": n - 5, "amr": ["passkey"], "nonce": nonce, "name": "Alex", "usr": "alex", "sid": "b_x", "scope": "library purge links shared"});
        let e = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
        let (h, p) = (e(br#"{"alg":"EdDSA","typ":"JWT","kid":"t"}"#), e(claims.to_string().as_bytes()));
        format!("{h}.{p}.{}", e(&key().sign(format!("{h}.{p}").as_bytes()).to_bytes()))
    }

    fn store(token_url: &str) -> Arc<TestStore> {
        let ownwing_id = OwnWingId::new(Ok(key().verifying_key()), ISS, "https://id.ownwing.localhost/", "https://photos.ownwing.localhost").with_token_url(token_url);
        Arc::new(TestStore { ownwing_id, started: Mutex::new(vec![]) })
    }

    async fn get(s: &Arc<TestStore>, uri: &str, cookie: Option<&str>) -> (StatusCode, String, Vec<String>) {
        let mut b = Request::builder().uri(uri);
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let r = routes::<TestStore, ()>(s.clone()).oneshot(b.body(Body::empty()).unwrap()).await.unwrap();
        let loc = r.headers().get(header::LOCATION).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();
        (r.status(), loc, r.headers().get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_string()).collect())
    }

    fn query(url: &str) -> HashMap<String, String> {
        url.split_once('?').unwrap().1.split('&').map(|kv| kv.split_once('=').unwrap()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// `/auth/login`: the authorize URL OwnWing ID gets, and the sign-in this browser keeps.
    async fn login(s: &Arc<TestStore>, uri: &str) -> (HashMap<String, String>, Pending, String) {
        let (status, loc, set) = get(s, uri, None).await;
        assert_eq!(status, StatusCode::FOUND);
        let cookie = set.iter().find(|c| c.starts_with("ow_state=")).unwrap().clone();
        assert!(cookie.ends_with("; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=600; Secure"), "{cookie}");
        let value = cookie.split(';').next().unwrap().to_string();
        let p = Pending::from_cookie(value.strip_prefix("ow_state=").unwrap()).unwrap();
        (query(&loc), p, value)
    }

    /// The web app's links to OwnWing ID go through the server, which knows its address.
    #[tokio::test]
    async fn account_and_sign_out_lead_to_ownwing_id() {
        let s = store("http://127.0.0.1:9/oauth/token");
        let (status, loc, _) = get(&s, "/auth/account", None).await;
        assert_eq!((status, loc.as_str()), (StatusCode::FOUND, "https://id.ownwing.localhost/account"));
        let (status, loc, _) = get(&s, "/auth/apps", None).await;
        assert_eq!((status, loc.as_str()), (StatusCode::FOUND, "https://id.ownwing.localhost/"));
        let (status, loc, _) = get(&s, "/auth/logout", None).await;
        assert_eq!(status, StatusCode::FOUND);
        assert_eq!(loc, "https://id.ownwing.localhost/oauth/logout?client_id=photos&post_logout_redirect_uri=https%3A%2F%2Fphotos.ownwing.localhost");
    }

    #[tokio::test]
    async fn login_asks_for_a_code_with_pkce() {
        let s = store("http://127.0.0.1:9/oauth/token");
        let (status, loc, _) = get(&s, "/auth/login?next=%2Falbums%2F3", None).await;
        assert_eq!(status, StatusCode::FOUND);
        assert!(loc.starts_with("https://id.ownwing.localhost/oauth/authorize?"), "{loc}");
        let (q, p, _) = login(&s, "/auth/login?next=%2Falbums%2F3").await;
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["client_id"], "photos");
        assert_eq!(q["redirect_uri"], "https%3A%2F%2Fphotos.ownwing.localhost%2Fauth%2Fcallback");
        assert_eq!(q["scope"], "openid%20profile");
        assert_eq!(q["code_challenge_method"], "S256");
        // the state and nonce are the browser's; the challenge is its verifier's SHA-256
        assert_eq!((q["state"].as_str(), q["nonce"].as_str()), (p.state.as_str(), p.nonce.as_str()));
        assert_ne!(p.state, p.nonce);
        assert!((43..=128).contains(&p.verifier.len()));
        assert_eq!(q["code_challenge"], base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(p.verifier.as_bytes())));
        assert_eq!(q["code_challenge"].len(), 43);
        assert!(!q.contains_key("prompt") && !q.contains_key("max_age"));
        assert_eq!(p.next, "/albums/3");
        // a fresh sign-in passes prompt and max_age through; unknown values and other sites don't
        let (q, p, _) = login(&s, "/auth/login?next=%2F%2Fevil.example&prompt=login&max_age=300").await;
        assert_eq!((q["prompt"].as_str(), q["max_age"].as_str(), p.next.as_str()), ("login", "300", "/"));
        let (q, _, _) = login(&s, "/auth/login?prompt=select_account&max_age=soon").await;
        assert!(!q.contains_key("prompt") && !q.contains_key("max_age"));
        // only the code flow
        assert!(loc.contains("/oauth/authorize?"));
    }

    #[tokio::test]
    async fn callback_refuses_what_is_not_this_sign_in() {
        let fake = FakeTokens::default();
        let s = store(&fake.start().await);
        let (q, p, cookie) = login(&s, "/auth/login?next=%2Falbums%2F3").await;
        let state = &q["state"];
        let iss = "https%3A%2F%2Fid.ownwing.localhost";
        let code = fake.approve(&q["code_challenge"], id_token(&p.nonce));
        let cb = |extra: &str| format!("/auth/callback?{extra}");
        // no cookie, a wrong state, a wrong or missing issuer: refused before any code is spent
        for (uri, c) in [
            (cb(&format!("code={code}&state={state}&iss={iss}")), None),
            (cb(&format!("code={code}&state=someone-elses&iss={iss}")), Some(cookie.as_str())),
            (cb(&format!("code={code}&state={state}&iss=https%3A%2F%2Fevil.example")), Some(cookie.as_str())),
            (cb(&format!("code={code}&state={state}")), Some(cookie.as_str())),
            (cb(&format!("code={code}&state={state}&iss={iss}")), Some("ow_state=v2state.Lw")),
        ] {
            let (status, _, set) = get(&s, &uri, c).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{uri} {c:?}");
            assert!(set.iter().any(|c| c.starts_with("ow_state=;") && c.contains("Max-Age=0")), "the state is cleared: {set:?}");
        }
        assert!(fake.forms.lock().unwrap().is_empty(), "no code was sent to OwnWing ID");
        // an error from OwnWing ID: shown, or (login_required and the like) a real sign-in
        let (status, _, _) = get(&s, &cb(&format!("error=access_denied&state={state}&iss={iss}")), Some(&cookie)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _, _) = get(&s, &cb(&format!("error=invalid_request&error_description=x&state={state}&iss={iss}")), Some(&cookie)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        for e in ["login_required", "consent_required", "interaction_required"] {
            let (status, loc, _) = get(&s, &cb(&format!("error={e}&state={state}&iss={iss}")), Some(&cookie)).await;
            assert_eq!((status, loc.as_str()), (StatusCode::FOUND, "/auth/login?next=%2Falbums%2F3"), "{e}");
        }
        // an error with someone else's state is not ours to act on
        let (status, _, _) = get(&s, &cb(&format!("error=login_required&state=other&iss={iss}")), Some(&cookie)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        // an ID token with another nonce (another browser's sign-in) is refused
        let (q, _, cookie) = login(&s, "/auth/login").await;
        let code = fake.approve(&q["code_challenge"], id_token("another-browsers-nonce"));
        let (status, _, set) = get(&s, &cb(&format!("code={code}&state={}&iss={iss}", q["state"])), Some(&cookie)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(!set.iter().any(|c| c.starts_with("photos_session=")));
        // a verifier that isn't the one the challenge was made from: OwnWing ID refuses the code
        let (q, p, _) = login(&s, "/auth/login").await;
        let code = fake.approve(&q["code_challenge"], id_token(&p.nonce));
        let forged = Pending { verifier: "x".repeat(64), ..p };
        let (status, _, _) = get(&s, &cb(&format!("code={code}&state={}&iss={iss}", q["state"])), Some(&format!("ow_state={}", forged.cookie_value()))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(s.started.lock().unwrap().is_empty(), "nobody signed in");
        // OwnWing ID out of reach
        let off = store("http://127.0.0.1:9/oauth/token");
        let (q, _, cookie) = login(&off, "/auth/login").await;
        let (status, _, _) = get(&off, &cb(&format!("code=hac_x&state={}&iss={iss}", q["state"])), Some(&cookie)).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        // a HEAD never spends a code
        let r = routes::<TestStore, ()>(s.clone()).oneshot(Request::builder().method("HEAD").uri(cb("code=x&state=y")).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(r.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    /// A person in a browser who lands on a refused sign-in gets OwnWing's page; anything else
    /// (the iPhone, fetch) the same status with its JSON.
    #[tokio::test]
    async fn a_browser_gets_a_page_and_the_api_its_json() {
        let s = store("http://127.0.0.1:9/oauth/token");
        let ask = |accept: Option<&'static str>| {
            let mut b = Request::builder().uri("/auth/callback?code=x&state=y&iss=https%3A%2F%2Fid.ownwing.localhost");
            if let Some(a) = accept {
                b = b.header(header::ACCEPT, a);
            }
            routes::<TestStore, ()>(s.clone()).oneshot(b.body(Body::empty()).unwrap())
        };
        let r = ask(Some("text/html,application/xhtml+xml,*/*;q=0.8")).await.unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert!(r.headers().get_all(header::SET_COOKIE).iter().any(|c| c.to_str().unwrap().starts_with("ow_state=;")), "the state is still cleared");
        let body = String::from_utf8(axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
        assert!(body.contains("This sign-in expired") && body.contains(r#"href="/auth/login?next=%2F""#), "{body}");
        for accept in [None, Some("*/*"), Some("application/json")] {
            let r = ask(accept).await.unwrap();
            assert_eq!(r.status(), StatusCode::BAD_REQUEST);
            assert!(r.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("application/json"), "{accept:?}");
        }
    }

    #[tokio::test]
    async fn callback_redeems_the_code_and_signs_in() {
        let fake = FakeTokens::default();
        let s = store(&fake.start().await);
        let (q, p, cookie) = login(&s, "/auth/login?next=%2Falbums%2F3%3Fview%3Dgrid").await;
        let code = fake.approve(&q["code_challenge"], id_token(&p.nonce));
        let uri = format!("/auth/callback?code={code}&state={}&iss=https%3A%2F%2Fid.ownwing.localhost", q["state"]);
        let (status, loc, set) = get(&s, &uri, Some(&cookie)).await;
        assert_eq!((status, loc.as_str()), (StatusCode::FOUND, "/albums/3?view=grid"));
        assert!(set.iter().any(|c| c.starts_with("photos_session=session-1;") && c.ends_with("Max-Age=86400; Secure")), "{set:?}");
        assert!(set.iter().any(|c| c.starts_with("ow_state=;") && c.contains("Max-Age=0")), "{set:?}");
        // the code went server to server, with the verifier, as a public client (no secret)
        let form = fake.forms.lock().unwrap()[0].clone();
        assert_eq!(form["grant_type"], "authorization_code");
        assert_eq!(form["code"], code);
        assert_eq!(form["redirect_uri"], REDIRECT);
        assert_eq!(form["code_verifier"], p.verifier);
        assert_eq!(form["client_id"], "photos");
        assert!(!form.contains_key("client_secret"));
        let who = s.started.lock().unwrap()[0].clone();
        assert_eq!((who.sub.as_str(), who.nonce.as_deref(), who.usr.as_deref()), ("owner", Some(p.nonce.as_str()), Some("alex")));
        // the same answer twice: the code is spent at OwnWing ID
        let (status, _, _) = get(&s, &uri, Some(&cookie)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(s.started.lock().unwrap().len(), 1);
    }
}

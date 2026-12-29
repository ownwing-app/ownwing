//! The HTTP API (packages/contracts/files/README.md) and the OwnWing sign-in.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use futures_util::StreamExt;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::Config;
use crate::ownwing_id::{self, OwnWingId};
use crate::i18n::{self, Messages, Translator};
use crate::lang::t;
use crate::page::{self, Problem, Symbol};
use crate::session::{self, Person, Sessions};
use crate::space::{NODE_COLS, ROOT, Refusal, Space, node_of, now_ms, refuse};
use crate::{ops, scan, serve, upload};

pub struct App {
    pub cfg: Config,
    pub ownwing_id: OwnWingId,
    pub sessions: Sessions,
    /// the catalogs of the pages the server words itself (page.rs)
    pub i18n: Arc<Messages>,
    pub(crate) spaces: Mutex<HashMap<String, Arc<Space>>>,
    /// grants, shortcuts, links and the family space (share.rs, links.rs)
    pub shares: crate::share::Shares,
    /// short-lived download links handed to coding agents (mcp/)
    pub downloads: crate::mcp::Downloads,
    /// WebDAV at /OwnWing/ (webdav.rs)
    pub dav: crate::webdav::Mount,
    /// the models and the indexing passes (P4, ai/)
    pub ai: crate::ai::Ai,
    /// the proxy in front: X-Real-IP is believed from it only (`stack::proxy`, in front of every route)
    pub proxy: Arc<stack::Proxy>,
    /// OwnWing's notifications: what Files posts, and its own Notifications page (notify.rs)
    pub notifier: stack::Notifier,
}

impl App {
    pub fn new(cfg: Config, ownwing_id: OwnWingId) -> Result<Arc<Self>> {
        // an app password is checked at OwnWing (with the key to its internal routes), a good answer kept a minute
        let auth = dav::Cached::new(dav::AppPasswords::new(&cfg.app_passwords_url, "files", stack::ServiceKey::load("id")), std::time::Duration::from_secs(60));
        Self::with_dav_auth(cfg, ownwing_id, Box::new(auth))
    }

    /// [`App::new`] with another way to check app passwords (the tests').
    pub fn with_dav_auth(cfg: Config, ownwing_id: OwnWingId, auth: Box<dyn dav::Authenticator>) -> Result<Arc<Self>> {
        Self::with_notifier(cfg, ownwing_id, auth, stack::Notifier::from_env())
    }

    /// [`App::with_dav_auth`] with another way to reach OwnWing's notifications (the tests').
    pub fn with_notifier(cfg: Config, ownwing_id: OwnWingId, auth: Box<dyn dav::Authenticator>, notifier: stack::Notifier) -> Result<Arc<Self>> {
        std::fs::create_dir_all(&cfg.data)?;
        // the sessions first: they make the `person` table sharing reads
        let sessions = Sessions::open(&cfg.data.join("files.db"))?;
        let shares = crate::share::Shares::open(&cfg.data.join("files.db"))?;
        let proxy = Arc::new(stack::Proxy::new(&cfg.proxy));
        Ok(Arc::new(App { sessions, shares, downloads: Default::default(), dav: crate::webdav::Mount::new(auth), ai: crate::ai::Ai::new(cfg.ml.as_deref()), ownwing_id, spaces: Default::default(), i18n: Arc::new(i18n::load_or_empty(&cfg.locales)), proxy, notifier, cfg }))
    }

    /// The language for a page the server words itself: the signed-in person's (their `locale` at
    /// OwnWing, kept with their session), else the browser's `Accept-Language`, else English.
    pub fn translator(&self, h: &HeaderMap) -> Translator<'_> {
        let own = session::token_of(h).and_then(|t| self.sessions.person(&t)).and_then(|p| self.sessions.locale(&p.sub));
        let accept = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).map(i18n::accept_language).unwrap_or_default();
        self.i18n.translator(self.i18n.negotiate(own.as_deref(), &accept))
    }

    /// The person's space, opened (and its first full scan started) on first use.
    pub fn space(self: &Arc<Self>, p: &Person) -> Result<Arc<Space>> {
        let mut m = self.spaces.lock().unwrap();
        if let Some(s) = m.get(&p.sub) {
            return Ok(s.clone());
        }
        let s = Arc::new(Space::open(&self.cfg, &p.sub, &p.username)?);
        tracing::info!("space of {} ({}) opened", s.username, s.sub);
        m.insert(p.sub.clone(), s.clone());
        let bg = s.clone();
        let app = self.clone();
        tokio::task::spawn_blocking(move || {
            crate::vault::internal(|| match scan::full(&bg) {
                Ok(ch) if !ch.is_empty() => bg.changed(&ch),
                Ok(_) => {}
                Err(e) => tracing::warn!("scan of {}: {e:#}", bg.username),
            });
            if let Err(e) = crate::textindex::update(&bg) {
                tracing::warn!("words of {}: {e:#}", bg.username);
            }
            crate::ai::run(&app, &bg);
        });
        Ok(s)
    }

    /// The space of someone erased for good is closed (its handles and index let go).
    pub fn close_space(&self, sub: &str) {
        self.spaces.lock().unwrap().remove(sub);
    }

    pub fn open_spaces(&self) -> Vec<Arc<Space>> {
        self.spaces.lock().unwrap().values().cloned().collect()
    }

    /// Housekeeping, every few minutes: rescans, the trash's auto-empty, stale uploads.
    pub async fn housekeeping(self: Arc<Self>) {
        let mut last_scan = std::time::Instant::now();
        let mut last_storage: Option<std::time::Instant> = None;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            if last_storage.is_none_or(|t| t.elapsed() >= crate::notify::STORAGE_EVERY) {
                last_storage = Some(std::time::Instant::now());
                crate::notify::check_storage(&self);
            }
            let rescan = last_scan.elapsed().as_secs() >= self.cfg.rescan_secs;
            if rescan {
                last_scan = std::time::Instant::now();
            }
            let days = self.cfg.trash_days;
            for s in self.open_spaces() {
                let app = self.clone();
                let _ = tokio::task::spawn_blocking(move || crate::vault::internal(|| {
                    if rescan {
                        match scan::full(&s) {
                            Ok(ch) if !ch.is_empty() => s.changed(&ch),
                            Ok(_) => {}
                            Err(e) => tracing::warn!("rescan of {}: {e:#}", s.username),
                        }
                    }
                    let c = s.db.lock().unwrap();
                    match ops::empty_trash(&s, &c, Some(now_ms() - days * 86_400_000)) {
                        Ok(n) if n > 0 => tracing::info!("trash of {}: {n} item(s) older than {days} days deleted", s.username),
                        Err(e) => tracing::warn!("trash of {}: {e:#}", s.username),
                        _ => {}
                    }
                    let _ = upload::sweep(&s, &c);
                    let _ = crate::versions::prune(&s, &c, None);
                    drop(c);
                    if let Err(e) = crate::textindex::update(&s) {
                        tracing::warn!("words of {}: {e:#}", s.username);
                    }
                    crate::ai::run(&app, &s);
                }))
                .await;
            }
        }
    }
}

pub(crate) type St = State<Arc<App>>;

// ---------- errors ----------

pub struct ApiError(pub StatusCode, pub String);

impl ApiError {
    pub fn new(status: u16, msg: impl Into<String>) -> Self {
        ApiError(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST), msg.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        if let Some(Refusal(code, msg)) = e.downcast_ref::<Refusal>() {
            return ApiError(StatusCode::from_u16(*code).unwrap_or(StatusCode::BAD_REQUEST), msg.clone());
        }
        tracing::error!("{e:#}");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("files.err.something_went_wrong_on_the", "Something went wrong on the server.", &[]))
    }
}

pub(crate) type R<T> = Result<T, ApiError>;

/// Runs blocking work (SQLite, the filesystem) off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    // the request's language and whether its session has the Vault open go along
    tokio::task::spawn_blocking(crate::vault::carry(crate::lang::carry(f))).await.map_err(|e| ApiError::from(anyhow::anyhow!("task: {e}")))?.map_err(ApiError::from)
}

// ---------- who is asking ----------

/// A signed-in person with their own drive (`files`), and their space.
pub struct Me {
    pub person: Person,
    pub space: Arc<Space>,
}

impl FromRequestParts<Arc<App>> for Me {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, Self::Rejection> {
        let person = signed_in(&parts.headers, app)?;
        Me::of(app, person).await?.ok_or_else(|| ApiError(StatusCode::FORBIDDEN, t("files.err.your_ownwing_role_doesn_t", "Your OwnWing role doesn't include a drive of your own.", &[])))
    }
}

impl Me {
    /// A signed-in person with their space, opened on first use; `None` when their role has no
    /// drive (`files`).
    async fn of(app: &Arc<App>, person: Person) -> R<Option<Me>> {
        if !person.can("files") {
            return Ok(None);
        }
        let app = app.clone();
        let p = person.clone();
        let space = blocking(move || app.space(&p)).await?;
        Ok(Some(Me { person, space }))
    }
}

pub(crate) fn signed_in(h: &HeaderMap, app: &App) -> Result<Person, ApiError> {
    session::token_of(h).and_then(|t| app.sessions.person(&t)).ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, t("files.err.sign_in_first", "Sign in first.", &[])))
}

// ---------- the router ----------

pub fn router(app: Arc<App>) -> Router {
    let chunk = app.cfg.chunk as usize;
    let api = Router::new()
        .route("/api/me", get(me))
        .route("/api/events", get(events))
        .route("/api/nodes", post(mkdir))
        .route("/api/nodes/{id}", get(details).patch(change))
        .route("/api/nodes/{id}/children", get(children))
        .route("/api/nodes/{id}/opened", post(opened))
        .route("/api/nodes/move", post(move_items))
        .route("/api/nodes/copy", post(copy_items))
        .route("/api/nodes/trash", post(trash_items))
        .route("/api/recent", get(recent))
        .route("/api/starred", get(starred))
        .route("/api/search", get(search))
        .route("/api/trash", get(trash_list).delete(empty_trash))
        .route("/api/trash/restore", post(restore))
        .route("/api/trash/{id}", delete(purge))
        .route("/api/uploads", post(upload_new))
        .route("/api/uploads/{id}", get(upload_status).delete(upload_cancel))
        .route("/api/uploads/{id}/{n}", put(upload_chunk).layer(DefaultBodyLimit::max(chunk + (1 << 20))))
        .route("/api/files/{id}", get(file))
        .route("/api/zip", get(zip))
        .route("/t/{id}/{size}", get(thumb))
        .route("/api/logout", post(logout))
        .route("/auth/login", get(login))
        .route("/auth/account", get(account))
        .route("/auth/apps", get(apps))
        .route("/auth/logout", get(ownwing_logout))
        .route("/auth/callback", get(callback))
        .route("/api/auth/phone", post(exchange))
        .route("/auth/events", post(ownwing_event))
        // P3: versions, comments, tags, the words index's previews, the Vault
        .merge(crate::versions::routes())
        .merge(crate::snapshots::routes())
        .merge(crate::comments::routes())
        .merge(crate::tags::routes())
        .merge(crate::preview_office::routes())
        .merge(crate::vault::routes())
        // P4: the AI features (ai/)
        .merge(crate::ai::routes())
        .merge(crate::share::own_routes())
        .merge(crate::notify::routes())
        .layer(middleware::from_fn_with_state(app.clone(), crate::vault::layer))
        // sharing (P2): grants, Shared with me, the family space, activity; links and their public side.
        // Merged after the Vault's layer on purpose: these requests reach other people's drives (and
        // the public's), so their gate stays Locked and a Vault item is never shared, listed or linked.
        .merge(crate::share::routes(chunk))
        // coding agents (MCP): /mcp and its download links; its own token check, no cookie session
        .merge(crate::mcp::routes(app.clone()))
        .merge(crate::links::routes(chunk))
        // WebDAV: Basic with an app password, no cookie (webdav.rs)
        .merge(crate::webdav::routes())
        // OwnWing's service calls about one person (service.rs): no session, so the Vault stays Locked
        .route("/api/usage", get(crate::service::usage))
        .route("/api/export", post(crate::service::export))
        .route("/api/erase", post(crate::service::erase))
        .layer(middleware::from_fn_with_state(app.clone(), guard));
    let web = tower_http::services::ServeDir::new(&app.cfg.web)
        .precompressed_gzip()
        .fallback(tower_http::services::ServeFile::new(app.cfg.web.join("index.html")).precompressed_gzip());
    api.fallback_service(web)
        .layer(middleware::from_fn(app_headers))
        .layer(middleware::from_fn_with_state(app.clone(), crate::webdav::root_options))
        .layer(middleware::from_fn_with_state(app.clone(), crate::lang::layer))
        // outermost: X-Real-IP is the client's address from here on (believed only from the proxy)
        .layer(middleware::from_fn_with_state(app.proxy.clone(), stack::proxy::layer))
        .with_state(app)
}

/// State-changing API calls must come from Files' own pages: a custom header a cross-site form
/// can't send, and, when the browser names it, Files' own origin.
async fn guard(State(app): St, req: Request, next: Next) -> Response {
    let m = req.method();
    let p = req.uri().path();
    // OwnWing's own calls carry a signed token, never a cookie (service.rs)
    let exempt = p == "/api/auth/phone" || p == "/auth/events" || p == "/api/export" || p == "/api/erase" || !(p.starts_with("/api/") || p.starts_with("/auth/"));
    if !exempt && !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS) {
        let h = req.headers();
        if h.get("x-files").and_then(|v| v.to_str().ok()) != Some("1") {
            return ApiError(StatusCode::FORBIDDEN, "Missing X-Files header.".into()).into_response();
        }
        if let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok())
            && o != app.cfg.public_url
            && !(app.cfg.insecure_dev() && same_host(o, h))
        {
            return ApiError(StatusCode::FORBIDDEN, "Cross-site request refused.".into()).into_response();
        }
    }
    next.run(req).await
}

/// Development servers only (`FILES_INSECURE_COOKIES`): the origin is the Host the browser used.
fn same_host(origin: &str, h: &HeaderMap) -> bool {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    !host.is_empty() && (origin == format!("http://{host}") || origin == format!("https://{host}"))
}

/// The app's own pages get a strict CSP (people's files carry their own, set in serve.rs).
async fn app_headers(req: Request, next: Next) -> Response {
    let asset = req.uri().path().starts_with("/assets/");
    let mut r = next.run(req).await;
    let ok = r.status().is_success();
    let h = r.headers_mut();
    if !h.contains_key("content-security-policy") {
        h.insert(
            "content-security-policy",
            HeaderValue::from_static(
                "default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; connect-src 'self'; font-src 'self' data:; object-src 'none'; frame-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'",
            ),
        );
        h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
        h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    }
    if asset && ok {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    }
    r
}

// ---------- sign-in (packages/contracts/auth § Web sign-in) ----------

fn found(location: &str, cookies: &[String]) -> Response {
    let mut r = StatusCode::FOUND.into_response();
    if let Ok(v) = HeaderValue::from_str(location) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    for c in cookies {
        if let Ok(v) = HeaderValue::from_str(c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    r
}

pub fn safe_next(n: Option<&str>) -> &str {
    match n {
        Some(n) if n.starts_with('/') && !n.starts_with("//") && !n.starts_with("/\\") && !n.chars().any(char::is_control) => n,
        _ => "/",
    }
}

#[derive(Deserialize)]
struct LoginQ {
    next: Option<String>,
    /// a fresh sign-in, passed to OwnWing: `login`, `none` or `consent`
    prompt: Option<String>,
    max_age: Option<String>,
}

/// GET /auth/login?next=[&prompt][&max_age]: a new sign-in (state, nonce, PKCE verifier and where
/// to return, kept in the `ow_state` cookie), then off to OwnWing's authorization endpoint.
async fn login(State(app): St, headers: HeaderMap, Query(q): Query<LoginQ>) -> Response {
    if let Err(e) = app.ownwing_id.ready() {
        let again = retry(safe_next(q.next.as_deref()));
        let tr = app.translator(&headers);
        return turn_away(page::wants_html(&headers), StatusCode::INTERNAL_SERVER_ERROR, e, not_set_up(&tr, &again), &tr);
    }
    let p = ownwing_id::Pending::new(safe_next(q.next.as_deref()));
    let fresh = ownwing_id::Fresh::of(q.prompt.as_deref(), q.max_age.as_deref());
    found(&app.ownwing_id.authorize_url(&p, &fresh), &[session::state_cookie(&p.cookie_value(), app.cfg.secure_cookies)])
}

/// GET /auth/account: off to the person's OwnWing account. The web app links here, so it never
/// needs to know OwnWing's address (`OWNWING_ID_URL`).
async fn account(State(app): St) -> Response {
    found(&app.ownwing_id.account_url(), &[])
}

/// GET /auth/apps: off to OwnWing's launcher (the avatar menu's All apps), the same way.
async fn apps(State(app): St) -> Response {
    found(&app.ownwing_id.apps_url(), &[])
}

/// GET /auth/logout: after `POST /api/logout`, the browser's OwnWing sign-out, which brings it
/// back on Files' signed-out card.
async fn ownwing_logout(State(app): St) -> Response {
    found(&app.ownwing_id.logout_url(), &[])
}

#[derive(Deserialize)]
struct CallbackQ {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

/// A sign-in that can't go on: OwnWing's page for a person in a browser (`page.rs`), the JSON
/// for anything else. The status is the same either way.
fn turn_away(html: bool, status: StatusCode, msg: &str, p: Problem, tr: &Translator) -> Response {
    if html { page::problem(status, &p, tr) } else { ApiError(status, msg.into()).into_response() }
}

/// Starting over: `/auth/login`, back to `next` afterwards.
fn retry(next: &str) -> String {
    format!("/auth/login?next={}", crate::names::pct_encode(next))
}

fn not_set_up<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("files.page.not_set_up.title", "Sign-in isn't set up", &[]),
        text: tr.t("files.page.not_set_up.text", "This server isn't connected to OwnWing yet. Whoever runs it can finish the setup.", &[]),
        action: tr.t("files.page.try_again", "Try again", &[]),
        href: again,
    }
}

fn server_failed<'a>(tr: &Translator, again: &'a str) -> Problem<'a> {
    Problem {
        symbol: Symbol::Failed,
        title: tr.t("files.page.server_failed.title", "Files couldn't sign you in", &[]),
        text: tr.t("files.page.server_failed.text", "Something went wrong on this server. Try again in a moment.", &[]),
        action: tr.t("files.page.try_again", "Try again", &[]),
        href: again,
    }
}

/// A person from a verified OwnWing token.
pub(crate) fn person_of(c: &ownwing_id::Claims) -> Result<Person, ApiError> {
    let username = c.usr.clone().filter(|u| crate::names::valid_username(u)).ok_or_else(|| ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("files.err.ownwing_id_didn_t_say", "OwnWing didn't say whose drive this is (no username).", &[])))?;
    Ok(Person { sub: c.sub.clone(), name: c.name.clone().unwrap_or_else(|| username.clone()), username, scopes: ownwing_id::scopes_of(c) })
}

/// The errors OwnWing answers a `prompt=none` with when the person has to do something: then
/// they sign in for real.
const INTERACTION: [&str; 4] = ["login_required", "consent_required", "interaction_required", "account_selection_required"];

/// GET /auth/callback?code&state&iss (or ?error&state&iss): OwnWing sends the browser back. The
/// state must be this browser's and the issuer OwnWing; the code is redeemed server to server
/// with the PKCE verifier, and the ID token it gives (an OwnWing token) must carry this browser's
/// nonce. Then a session, and back to `next`. Every answer clears the state cookie.
async fn callback(State(app): St, method: Method, headers: HeaderMap, Query(q): Query<CallbackQ>) -> Response {
    // a HEAD (a link preview, a prefetch) never spends the one-use code
    if method == Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let secure = app.cfg.secure_cookies;
    let clear = |mut r: Response| {
        if let Ok(v) = HeaderValue::from_str(&session::clear_state(secure)) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
        r
    };
    let html = page::wants_html(&headers);
    let tr = app.translator(&headers);
    let fail = |status: StatusCode, msg: &str, p: Problem| clear(turn_away(html, status, msg, p, &tr));
    let pending = session::cookie(&headers, session::STATE_COOKIE).and_then(|c| ownwing_id::Pending::from_cookie(&c));
    // where "Try again" starts over (the page this sign-in was for, when it is this browser's)
    let again = retry(pending.as_ref().map_or("/", |p| safe_next(Some(&p.next))));
    let try_again = || tr.t("files.page.try_again", "Try again", &[]);
    let sign_in_again = || tr.t("files.page.sign_in_again", "Sign in again", &[]);
    let expired = || Problem {
        symbol: Symbol::Expired,
        title: tr.t("files.page.expired.title", "This sign-in expired", &[]),
        text: tr.t("files.page.expired.text", "It took too long, or it was started in another tab or browser. Start again from here.", &[]),
        action: sign_in_again(),
        href: &again,
    };
    let refused = Problem {
        symbol: Symbol::Failed,
        title: tr.t("files.page.refused.title", "Sign-in wasn't accepted", &[]),
        text: tr.t("files.page.refused.text", "OwnWing's answer couldn't be verified, or it was already used. Try again.", &[]),
        action: try_again(),
        href: &again,
    };
    let Some(p) = pending else {
        return fail(StatusCode::BAD_REQUEST, "This sign-in expired; try again.", expired());
    };
    if q.state.as_deref() != Some(p.state.as_str()) {
        return fail(StatusCode::BAD_REQUEST, "This sign-in doesn't match; try again.", expired());
    }
    // RFC 9207: the answer names who sent it; only OwnWing's is taken
    if q.iss.as_deref() != Some(app.ownwing_id.issuer.as_str()) {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("files.page.untrusted.title", "This sign-in can't be trusted", &[]),
            text: tr.t("files.page.untrusted.text", "Its answer didn't come from your OwnWing server, so Files ignored it. Start again from here.", &[]),
            action: sign_in_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "This sign-in's answer didn't come from OwnWing.", p);
    }
    let next = safe_next(Some(&p.next)).to_string();
    if let Some(e) = q.error.as_deref() {
        if INTERACTION.contains(&e) {
            // OwnWing needs them: a sign-in for real (Face ID or the passcode), then back here
            return clear(found(&format!("/auth/login?next={}", crate::names::pct_encode(&next)), &[]));
        }
        let code: String = e.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(64).collect();
        tracing::warn!("OwnWing answered {code}");
        if code == "access_denied" {
            let p = Problem {
                symbol: Symbol::Locked,
                title: tr.t("files.page.denied.title", "No access to Files", &[]),
                text: tr.t("files.page.denied.text", "Your OwnWing account doesn't include Files, or the sign-in was cancelled. Ask whoever runs OwnWing if you should have it.", &[]),
                action: tr.t("files.page.denied.action", "Back to OwnWing", &[]),
                href: "/auth/apps",
            };
            return fail(StatusCode::FORBIDDEN, "OwnWing didn't let you into Files.", p);
        }
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("files.page.answered.title", "OwnWing didn't sign you in", &[]),
            text: tr.t("files.page.answered.text", "It answered \u{201c}{code}\u{201d}. Try again; if it keeps happening, ask whoever runs OwnWing.", &[("code", code.as_str().into())]),
            action: try_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, &format!("OwnWing didn't sign you in ({code})."), p);
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else {
        let p = Problem {
            symbol: Symbol::Failed,
            title: tr.t("files.page.no_code.title", "Sign-in didn't finish", &[]),
            text: tr.t("files.page.no_code.text", "OwnWing's answer was missing its code. Try again.", &[]),
            action: try_again(),
            href: &again,
        };
        return fail(StatusCode::BAD_REQUEST, "No code.", p);
    };
    if let Err(e) = app.ownwing_id.ready() {
        return fail(StatusCode::INTERNAL_SERVER_ERROR, e, not_set_up(&tr, &again));
    }
    let a = app.clone();
    let verifier = p.verifier.clone();
    let id_token = match tokio::task::spawn_blocking(move || a.ownwing_id.redeem(&code, &verifier)).await {
        Ok(Ok(t)) => t,
        Ok(Err(ownwing_id::Redeem::Refused(e))) => {
            tracing::warn!("OwnWing refused the code: {e}");
            return fail(StatusCode::UNAUTHORIZED, "OwnWing's answer was refused.", refused);
        }
        Ok(Err(ownwing_id::Redeem::Unreachable(e))) => {
            tracing::warn!("OwnWing's token endpoint: {e}");
            let p = Problem {
                symbol: Symbol::Offline,
                title: tr.t("files.page.offline.title", "OwnWing isn't answering", &[]),
                text: tr.t("files.page.offline.text", "Files couldn't reach it to finish signing you in. Try again in a moment.", &[]),
                action: try_again(),
                href: &again,
            };
            return fail(StatusCode::BAD_GATEWAY, "OwnWing isn't answering; try again in a moment.", p);
        }
        Err(e) => {
            tracing::warn!("sign-in: {e}");
            return fail(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.", server_failed(&tr, &again));
        }
    };
    let claims = match app.ownwing_id.check(&id_token, Some(&p.nonce), session::now()) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("sign-in refused: {e}");
            return fail(StatusCode::UNAUTHORIZED, "OwnWing's answer was refused.", refused);
        }
    };
    let person = match person_of(&claims) {
        Ok(p) => p,
        Err(e) => return fail(e.0, &e.1, server_failed(&tr, &again)),
    };
    // the kind of account (sharing's family: every account that isn't a guest)
    app.shares.saw(&person.sub, claims.kind.as_deref());
    // the session this browser had (a day old, or someone else's) ends: one per browser
    let old = session::token_of(&headers);
    match app.sessions.create(&person, old.as_deref(), Some(ownwing_id::theme_of(claims.theme.as_deref())), ownwing_id::locale_of(claims.locale.as_deref()), claims.sid.as_deref()) {
        Ok(t) => {
            // when they last proved who they are: the Vault opens for ten minutes after a fresh one
            app.sessions.set_fresh(&t, claims.auth_time);
            tracing::info!("{} signed in", person.username);
            found(&next, &[session::session_cookie(&t, secure), session::clear_state(secure)])
        }
        Err(e) => {
            let e = ApiError::from(e);
            fail(e.0, &e.1, server_failed(&tr, &again))
        }
    }
}

/// The phone: a device OwnWing token for a session token (`Authorization: Bearer`). The session it
/// sends, if any (a day old), is replaced.
async fn exchange(State(app): St, headers: HeaderMap, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into()))?;
    let c = app.ownwing_id.check(tok, None, session::now()).map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))?;
    let p = person_of(&c)?;
    app.shares.saw(&p.sub, c.kind.as_deref());
    let old = session::token_of(&headers);
    let t = app.sessions.create(&p, old.as_deref(), Some(ownwing_id::theme_of(c.theme.as_deref())), ownwing_id::locale_of(c.locale.as_deref()), c.sid.as_deref())?;
    Ok(Json(json!({ "token": t, "person": p })))
}

/// OwnWing's events (packages/contracts/auth § Events): `revoke` ends a person's sessions, `prefs` keeps
/// their new light or dark; any other kind is ignored (and never taken for a revoke).
async fn ownwing_event(State(app): St, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into()))?;
    match app.ownwing_id.check_event(tok, session::now()).map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e))? {
        ownwing_id::OwnWingEvent::Revoke(sub) => {
            let n = app.sessions.revoke(&sub);
            tracing::info!("OwnWing revoked {sub}: {n} session(s) ended");
        }
        ownwing_id::OwnWingEvent::Prefs { sub, theme, locale } => {
            app.sessions.set_theme(&sub, theme);
            // the language too, when the event says (`""` = automatic)
            if let Some(l) = locale {
                app.sessions.set_locale(&sub, ownwing_id::locale_of(Some(&l)));
            }
            tracing::info!("OwnWing: {sub} chose {theme}");
        }
        ownwing_id::OwnWingEvent::Logout { sub, sid } => {
            let n = app.sessions.logout(&sub, &sid);
            tracing::info!("OwnWing signed {sub} out of one session: {n} Files session(s) ended");
        }
        ownwing_id::OwnWingEvent::Other(evt) => tracing::info!("OwnWing event {evt:?} ignored"),
    }
    Ok(Json(json!({ "ok": true })))
}

async fn logout(State(app): St, headers: HeaderMap) -> Response {
    if let Some(t) = session::token_of(&headers) {
        app.sessions.delete(&t);
    }
    ([(header::SET_COOKIE, session::clear_cookie(app.cfg.secure_cookies))], Json(json!({ "ok": true }))).into_response()
}

// ---------- me and live changes ----------

async fn me(State(app): St, headers: HeaderMap) -> R<Json<Value>> {
    let p = signed_in(&headers, &app)?;
    let theme = app.sessions.theme(&p.sub);
    let locale = app.sessions.locale(&p.sub);
    let Some(me) = Me::of(&app, p.clone()).await? else {
        return Ok(Json(json!({ "person": p, "scopes": p.scopes, "drive": false, "theme": theme, "locale": locale })));
    };
    let s = me.space;
    let (used, trash, free, total, label) = blocking(move || {
        let c = s.db.lock().unwrap();
        let (u, t) = s.usage(&c)?;
        let (free, total) = s.disk();
        Ok((u, t, free, total, s.label.clone()))
    })
    .await?;
    Ok(Json(json!({
        "person": p, "scopes": p.scopes, "drive": true,
        "storage": { "used": used, "trash": trash, "quota": app.cfg.quota, "diskFree": free, "diskTotal": total },
        "location": label, "trashDays": app.cfg.trash_days, "chunk": app.cfg.chunk,
        "theme": theme, "locale": locale,
    })))
}

/// The person's live changes: their own drive's, and what is shared with them (share.rs `streams`).
async fn events(State(app): St, headers: HeaderMap) -> R<Sse<impl futures_util::Stream<Item = Result<Event, std::convert::Infallible>>>> {
    let p = signed_in(&headers, &app)?;
    let mut streams = crate::share::streams(&app, &p).await;
    if let Some(me) = Me::of(&app, p).await? {
        streams.insert(0, tokio_stream::wrappers::BroadcastStream::new(me.space.events.subscribe()).filter_map(|m| async move { m.ok() }).boxed());
    }
    let stream = futures_util::stream::select_all(streams).map(|d| Ok(Event::default().data(d)));
    let hello = futures_util::stream::once(async { Ok(Event::default().data(json!({ "type": "hello" }).to_string())) });
    Ok(Sse::new(hello.chain(stream)).keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(25))))
}

// ---------- browsing ----------

#[derive(Deserialize)]
struct ListQ {
    sort: Option<String>,
    dir: Option<String>,
    offset: Option<i64>,
    limit: Option<i64>,
}

fn order(sort: Option<&str>, dir: Option<&str>) -> String {
    let d = if dir == Some("desc") { "DESC" } else { "ASC" };
    let by = match sort {
        Some("mtime") => format!("mtime {d}, fold ASC"),
        Some("size") => format!("size {d}, fold ASC"),
        Some("kind") => format!("COALESCE(mime,'') {d}, fold ASC"),
        _ => format!("fold {d}"),
    };
    format!("folder DESC, {by}, id")
}

async fn children(me: Me, Path(id): Path<String>, Query(q): Query<ListQ>, headers: HeaderMap) -> R<Response> {
    let id = node_id(&id)?;
    let s = me.space;
    let inm = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).map(str::to_string);
    blocking(move || {
        let c = s.db.lock().unwrap();
        let folder = s.live_folder(&c, id)?;
        if scan::refresh(&s, &c, id)? {
            s.changed(&[id]);
        }
        // the folder's version: its children's state (cheap, indexed)
        let (count, sig): (i64, i64) = c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(id * 7 + mtime % 100000 + size % 100000 + starred * 3 + length(name) + COALESCE(length(color),0) + COALESCE(length(emoji),0) + COALESCE((SELECT SUM(length(t.fold) + 1) FROM tag t WHERE t.node = node.id), 0)), 0) FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let sort = order(q.sort.as_deref(), q.dir.as_deref());
        let (off, lim) = (q.offset.unwrap_or(0).max(0), q.limit.unwrap_or(2000).clamp(1, 5000));
        let etag = format!("\"{count:x}-{sig:x}-{off}-{lim}-{}\"", blake3::hash(sort.as_bytes()).to_hex().get(..8).unwrap_or(""));
        if inm.as_deref() == Some(etag.as_str()) {
            return Ok(StatusCode::NOT_MODIFIED.into_response());
        }
        let mut stmt = c.prepare(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL ORDER BY {sort} LIMIT ?2 OFFSET ?3"))?;
        let mut items: Vec<_> = stmt.query_map(params![id, lim, off], node_of)?.filter_map(Result::ok).collect();
        s.tag_all(&c, &mut items);
        let path: Vec<Value> = s.path(&c, id)?.into_iter().map(|(i, n)| json!({ "id": i, "name": n })).collect();
        let mut r = Json(json!({ "folder": folder, "path": path, "items": items, "total": count, "offset": off })).into_response();
        r.headers_mut().insert(header::ETAG, HeaderValue::from_str(&etag)?);
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
        Ok(r)
    })
    .await
}

pub(crate) fn node_id(s: &str) -> R<i64> {
    if s == "root" {
        return Ok(ROOT);
    }
    s.parse().map_err(|_| ApiError(StatusCode::NOT_FOUND, t("files.err.no_such_item", "No such item.", &[])))
}

async fn details(me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        let path: Vec<Value> = s.path(&c, n.parent.unwrap_or(ROOT))?.into_iter().map(|(i, n)| json!({ "id": i, "name": n })).collect();
        let (base, rel) = s.locate(&c, id)?;
        let mut v = json!({ "node": n, "path": if n.parent.is_none() { json!([]) } else { json!(path) },
            "where": if base == crate::space::Base::Files { format!("{}/{}", s.label, rel).trim_end_matches('/').to_string() } else { "Trash".to_string() } });
        if n.folder {
            let (files, folders, bytes): (i64, i64, i64) = c.query_row(
                "WITH RECURSIVE sub(id) AS (SELECT id FROM node WHERE parent=?1 AND missing_since IS NULL UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id WHERE n.missing_since IS NULL)
                 SELECT COALESCE(SUM(folder=0),0), COALESCE(SUM(folder=1),0), COALESCE(SUM(size),0) FROM node WHERE id IN (SELECT id FROM sub)",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            v["contents"] = json!({ "files": files, "folders": folders, "bytes": bytes });
        }
        Ok(Json(v))
    })
    .await
}

#[derive(Deserialize)]
struct NewFolder {
    parent: Option<i64>,
    #[serde(default)]
    name: String,
    /// "keep both": take "name (2)" when the name is used
    #[serde(default)]
    keep: bool,
    /// instead of `name`: folders to make (or reuse) one inside the other, as a folder upload does
    #[serde(default)]
    dirs: Vec<String>,
}

async fn mkdir(me: Me, Json(b): Json<NewFolder>) -> R<Json<Value>> {
    let s = me.space;
    let by = me.person.sub.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        let parent = b.parent.unwrap_or(ROOT);
        if !b.dirs.is_empty() {
            if b.dirs.len() > 64 {
                return Err(refuse(400, t("files.err.folders_nest_too_deep", "Folders nest too deep.", &[])));
            }
            s.live_folder(&c, parent)?;
            let id = ops::ensure_dirs(&s, &c, parent, &b.dirs, &by)?;
            s.changed(&[parent]);
            return Ok(Json(json!({ "node": s.node(&c, id)? })));
        }
        let n = ops::mkdir(&s, &c, parent, &b.name, b.keep, &by)?;
        crate::activity::note(&s, &c, n.id, &by, &me.person.name, "folder", None);
        s.changed(&[parent]);
        Ok(Json(json!({ "node": n })))
    })
    .await
}

#[derive(Deserialize)]
struct Change {
    name: Option<String>,
    starred: Option<bool>,
    #[serde(default, deserialize_with = "some")]
    color: Option<Option<String>>,
    #[serde(default, deserialize_with = "some")]
    emoji: Option<Option<String>>,
}

/// `"color": null` clears it; no `color` key leaves it.
fn some<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

async fn change(me: Me, Path(id): Path<i64>, Json(b): Json<Change>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let mut n = s.node(&c, id)?;
        if let Some(name) = &b.name {
            let before = n.name.clone();
            n = ops::rename(&s, &c, id, name)?;
            if n.name != before {
                crate::activity::note(&s, &c, id, &me.person.sub, &me.person.name, "rename", Some(&before));
            }
        }
        if b.starred.is_some() || b.color.is_some() || b.emoji.is_some() {
            n = ops::mark(&s, &c, id, b.starred, b.color, b.emoji)?;
        }
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        Ok(Json(json!({ "node": n })))
    })
    .await
}

async fn opened(me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        ops::opened(&s, &c, id)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

#[derive(Deserialize)]
struct Items {
    ids: Vec<i64>,
    parent: Option<i64>,
}

fn few(ids: &[i64]) -> R<()> {
    if ids.is_empty() || ids.len() > 10_000 {
        return Err(ApiError(StatusCode::BAD_REQUEST, t("files.err.choose_between_1_and_10", "Choose between 1 and 10,000 items.", &[])));
    }
    Ok(())
}

async fn move_items(me: Me, Json(b): Json<Items>) -> R<Json<Value>> {
    few(&b.ids)?;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let to = b.parent.ok_or_else(|| refuse(400, t("files.err.choose_a_folder", "Choose a folder.", &[])))?;
        let (moved, folders) = ops::move_to(&s, &c, &b.ids, to)?;
        crate::activity::note_all(&s, &c, &moved.iter().map(|n| n.id).collect::<Vec<_>>(), &me.person.sub, &me.person.name, "move");
        s.changed(&folders);
        Ok(Json(json!({ "items": moved })))
    })
    .await
}

async fn copy_items(me: Me, Json(b): Json<Items>) -> R<Json<Value>> {
    few(&b.ids)?;
    let s = me.space;
    let by = me.person.sub.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        let to = b.parent.ok_or_else(|| refuse(400, t("files.err.choose_a_folder", "Choose a folder.", &[])))?;
        let items = ops::copy_to(&s, &c, &b.ids, to, &by)?;
        s.changed(&[to]);
        Ok(Json(json!({ "items": items })))
    })
    .await
}

async fn trash_items(me: Me, Json(b): Json<Items>) -> R<Json<Value>> {
    few(&b.ids)?;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let folders = ops::trash(&s, &c, &b.ids)?;
        crate::activity::note_all(&s, &c, &b.ids, &me.person.sub, &me.person.name, "trash");
        s.changed(&folders);
        s.changed(&[0]);
        Ok(Json(json!({ "ok": true, "ids": b.ids })))
    })
    .await
}

async fn restore(me: Me, Json(b): Json<Items>) -> R<Json<Value>> {
    few(&b.ids)?;
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let (items, folders) = ops::restore(&s, &c, &b.ids)?;
        crate::activity::note_all(&s, &c, &items.iter().map(|n| n.id).collect::<Vec<_>>(), &me.person.sub, &me.person.name, "restore");
        s.changed(&folders);
        s.changed(&[0]);
        Ok(Json(json!({ "items": items })))
    })
    .await
}

async fn purge(me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        ops::purge(&s, &c, id)?;
        s.changed(&[0]);
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn empty_trash(me: Me) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = ops::empty_trash(&s, &c, None)?;
        s.changed(&[0]);
        Ok(Json(json!({ "deleted": n })))
    })
    .await
}

/// Lists of nodes (Recent, Starred, Trash, search), each with its folder's name for context.
pub(crate) fn listing(s: &Space, c: &rusqlite::Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Value>> {
    let mut q = c.prepare(sql)?;
    let mut rows: Vec<crate::space::Node> = q.query_map(args, node_of)?.filter_map(Result::ok).collect();
    // the Vault's items are in no list but the trash (P3)
    let hidden = crate::vault::hidden(c, rows.iter().filter(|n| n.trashed_at.is_none()).map(|n| n.id));
    rows.retain(|n| !hidden.contains(&n.id));
    s.tag_all(c, &mut rows);
    let mut names: HashMap<i64, String> = HashMap::new();
    Ok(rows
        .into_iter()
        .map(|n| {
            // a trashed item says the folder it was in, unless that one is gone too or is in the Vault
            let pid = n.parent.filter(|p| n.trashed_at.is_none() || !s.is_gone(c, *p).unwrap_or(true) && !crate::vault::inside(c, *p));
            let folder = pid.map(|p| {
                names
                    .entry(p)
                    .or_insert_with(|| if p == ROOT { "My Drive".into() } else { c.query_row("SELECT name FROM node WHERE id=?1", [p], |r| r.get(0)).unwrap_or_default() })
                    .clone()
            });
            let mut v = json!(n);
            v["folderName"] = json!(folder);
            v
        })
        .collect())
}

async fn recent(me: Me) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let items = listing(
            &s,
            &c,
            &format!("SELECT {NODE_COLS} FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL ORDER BY MAX(mtime, COALESCE(opened_at,0), added) DESC LIMIT 300"),
            &[],
        )?;
        // what people make, not what apps keep: no hidden files, nothing an app manages for itself
        // (Calendar's and Contacts' folders: their .ics and .vcf files are the apps' storage)
        let items: Vec<Value> = items.into_iter().filter(|n| n["readonly"] != true && !n["name"].as_str().unwrap_or("").starts_with('.')).collect();
        Ok(Json(json!({ "items": items })))
    })
    .await
}

async fn starred(me: Me) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let items = listing(&s, &c, &format!("SELECT {NODE_COLS} FROM node WHERE starred=1 AND gone=0 AND missing_since IS NULL ORDER BY folder DESC, fold"), &[])?;
        Ok(Json(json!({ "items": items })))
    })
    .await
}

async fn trash_list(me: Me) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let items = listing(&s, &c, &format!("SELECT {NODE_COLS} FROM node WHERE trashed_at IS NOT NULL ORDER BY trashed_at DESC"), &[])?;
        Ok(Json(json!({ "items": items })))
    })
    .await
}

#[derive(Deserialize, Clone, Default)]
pub(crate) struct SearchQ {
    pub(crate) q: Option<String>,
    /// folder | image | video | audio | pdf | doc | sheet | slides | text | code | archive | other
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    /// modified after / before (ms)
    pub(crate) after: Option<i64>,
    pub(crate) before: Option<i64>,
    /// within this folder (and its subfolders)
    #[serde(rename = "in")]
    pub(crate) within: Option<i64>,
    #[serde(rename = "minSize")]
    pub(crate) min_size: Option<i64>,
    pub(crate) starred: Option<bool>,
    /// carrying this tag (P3)
    pub(crate) tag: Option<String>,
    /// the search across the apps (packages/contracts/workspace § Search): its shape, at most this many
    pub(crate) limit: Option<usize>,
    /// P4: `false` searches the words only (the meaning search is on when the models are there)
    pub(crate) meaning: Option<bool>,
    /// P4: only this document type (invoice, receipt, contract, id, payslip, tax, statement, letter, manual, screenshot, photo)
    pub(crate) doctype: Option<String>,
    /// P4: only files the sensitive-file guard flagged
    pub(crate) sensitive: Option<bool>,
    /// only these ids (the meaning search's candidates, filtered like the rest)
    #[serde(skip)]
    pub(crate) only: Option<Vec<i64>>,
}

async fn search(me: Me, State(app): St, Query(q): Query<SearchQ>) -> R<Json<Value>> {
    let s = me.space;
    let across = q.limit.map(|l| l.clamp(1, 50));
    let client = app.ownwing_id.client.clone();
    blocking(move || {
        let mut items = crate::ai::search(&app, &s, &q)?;
        if let Some(limit) = across {
            // the search across the apps: hits in its shape, none for an empty query
            items.truncate(limit);
            let empty = q.q.as_deref().map(str::trim).unwrap_or("").is_empty();
            let hits: Vec<Value> = if empty { vec![] } else { items.iter().map(hit).collect() };
            return Ok(Json(json!({ "app": client, "items": hits })));
        }
        Ok(Json(json!({ "items": items })))
    })
    .await
}

/// What a search finds by words (at most 500, the newest first): the words half of `ai::search`,
/// the one search the web's `/api/search`, the cross-app search and the MCP server's `search` run.
pub(crate) fn search_items(s: &Space, c: &rusqlite::Connection, q: &SearchQ) -> Result<Vec<Value>> {
    {
        let mut w = vec!["n.gone=0".to_string(), "n.missing_since IS NULL".to_string(), "n.id != 1".to_string()];
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![];
        let text = q.q.as_deref().map(str::trim).unwrap_or("");
        // the name matches every word, or (P3) the words inside the file do
        let at_names = w.len();
        for word in text.split_whitespace().take(8) {
            let word = crate::names::fold(word);
            if word.chars().count() >= 3 {
                // trigram index: any part of the name, in any case
                args.push(Box::new(format!("\"{}\"", word.replace('"', "\"\""))));
                w.push(format!("n.id IN (SELECT rowid FROM node_name WHERE node_name MATCH ?{})", args.len()));
            } else {
                args.push(Box::new(format!("%{}%", word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))));
                w.push(format!("n.fold LIKE ?{} ESCAPE '\\'", args.len()));
            }
        }
        let words = crate::textindex::query(text);
        if let Some(fts) = &words {
            let names: Vec<String> = w.drain(at_names..).collect();
            args.push(Box::new(fts.clone()));
            let inside = format!("n.id IN (SELECT rowid FROM doc_text WHERE doc_text MATCH ?{})", args.len());
            w.push(if names.is_empty() { inside } else { format!("(({}) OR {inside})", names.join(" AND ")) });
        }
        if let Some(tag) = q.tag.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            args.push(Box::new(crate::names::fold(tag)));
            w.push(format!("n.id IN (SELECT node FROM tag WHERE fold=?{})", args.len()));
        }
        if let Some(a) = q.after {
            args.push(Box::new(a));
            w.push(format!("n.mtime >= ?{}", args.len()));
        }
        if let Some(b) = q.before {
            args.push(Box::new(b));
            w.push(format!("n.mtime < ?{}", args.len()));
        }
        if let Some(m) = q.min_size {
            args.push(Box::new(m));
            w.push(format!("n.size >= ?{}", args.len()));
        }
        if q.starred == Some(true) {
            w.push("n.starred=1".into());
        }
        crate::ai::filters(q, &mut w, &mut args);
        if let Some(f) = q.within {
            args.push(Box::new(f));
            w.push(format!("n.id IN (WITH RECURSIVE sub(id) AS (SELECT id FROM node WHERE parent=?{0} UNION ALL SELECT x.id FROM node x JOIN sub ON x.parent=sub.id) SELECT id FROM sub)", args.len()));
        }
        let sql = format!("SELECT {} FROM node n WHERE {} ORDER BY n.folder DESC, n.mtime DESC LIMIT 1000", NODE_COLS.split(", ").map(|c| format!("n.{c}")).collect::<Vec<_>>().join(", "), w.join(" AND "));
        let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let mut items = listing(s, c, &sql, &refs)?;
        if let Some(k) = q.kind.as_deref().filter(|k| !k.is_empty()) {
            items.retain(|v| v["kind"] == k);
        }
        items.truncate(500);
        if let Some(fts) = &words {
            crate::textindex::snippets(c, fts, &mut items);
        }
        Ok(items)
    }
}

/// A node as a hit in the search across the apps: `url` opens it in Files' web (a folder's page, or
/// its folder with the file open), `thumb` its small preview, both paths on Files' own address.
fn hit(n: &Value) -> Value {
    let id = n["id"].as_i64().unwrap_or_default();
    let folder = n["folder"].as_bool().unwrap_or(false);
    let url = match (folder, n["parent"].as_i64()) {
        (true, _) => format!("/drive/{id}"),
        (false, Some(p)) if n["trashed_at"].is_null() => format!("/drive/{p}?open={id}"),
        _ => "/trash".to_string(),
    };
    let mut v = json!({ "id": id.to_string(), "title": n["name"], "kind": n["kind"], "url": url, "date": n["mtime"] });
    if let Some(f) = n["folderName"].as_str() {
        v["subtitle"] = json!(f);
    }
    if n["thumb"].as_bool() == Some(true) {
        v["thumb"] = json!(format!("/t/{id}/s?v={}", n["ver"].as_str().unwrap_or("")));
    }
    v
}

// ---------- uploads ----------

async fn upload_new(me: Me, State(app): St, Json(b): Json<upload::NewUpload>) -> R<Json<upload::Status>> {
    let s = me.space;
    let (chunk, quota) = (app.cfg.chunk as i64, app.cfg.quota);
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(upload::create(&s, &c, &b, chunk, quota)?))
    })
    .await
}

async fn upload_status(me: Me, Path(id): Path<String>) -> R<Json<upload::Status>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(upload::status(&s, &c, &id)?))
    })
    .await
}

async fn upload_cancel(me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        upload::cancel(&s, &c, &id)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn upload_chunk(me: Me, State(app): St, Path((id, n)): Path<(String, i64)>, headers: HeaderMap, body: Bytes) -> R<Json<Value>> {
    if !upload::digest_ok(headers.get("content-digest").and_then(|v| v.to_str().ok()), &body) {
        return Err(ApiError(StatusCode::BAD_REQUEST, t("files.err.this_chunk_arrived_damaged_send", "This chunk arrived damaged; send it again.", &[])));
    }
    let _permit = upload::WRITES.acquire().await.map_err(|e| ApiError::from(anyhow::anyhow!("{e}")))?;
    let s = me.space;
    let sp = s.clone();
    let by = me.person.sub.clone();
    let out = blocking(move || {
        upload::write_chunk(&s, &id, n, &body)?;
        let c = s.db.lock().unwrap();
        match upload::finish(&s, &c, &id, &by)? {
            Some((node, folders)) => {
                if !folders.is_empty() {
                    crate::activity::note(&s, &c, node.id, &by, &me.person.name, "upload", None);
                }
                s.changed(&folders);
                Ok(Json(json!({ "done": true, "node": node })))
            }
            None => Ok(Json(json!({ "done": false }))),
        }
    })
    .await?;
    // a file that landed is read by the AI pass at once (P4)
    if out.0["done"] == true {
        crate::ai::kick(&app, &sp);
    }
    Ok(out)
}

// ---------- files ----------

#[derive(Deserialize)]
struct FileQ {
    #[serde(default)]
    download: Option<String>,
}

async fn file(me: Me, Path(id): Path<i64>, Query(q): Query<FileQ>, headers: HeaderMap) -> R<Response> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        if n.folder {
            return Err(refuse(400, t("files.err.that_s_a_folder_download", "That's a folder; download it as a ZIP.", &[])));
        }
        let f = s.open_file(&c, id)?;
        drop(c);
        serve::file(&n, f, &headers, q.download.is_some())
    })
    .await
}

#[derive(Deserialize)]
struct ZipQ {
    ids: String,
    /// `check=1`: only measure it, `{items, bytes}` or the 413 a download would get
    #[serde(default)]
    check: Option<String>,
}

/// The sentence a ZIP over the limits gets.
fn too_big(lim: serve::ZipLimits) -> anyhow::Error {
    refuse(
        413,
        t("files.err.zip_too_big", "That's too much for one ZIP: at most {items} files and folders and {gb} GB. Download its folders one at a time.", &[
            ("items", group(lim.items).into()),
            ("gb", (lim.bytes / 1_000_000_000).into()),
        ]),
    )
}

/// 100000 → "100,000"
fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

async fn zip(State(app): St, me: Me, Query(q): Query<ZipQ>) -> R<Response> {
    // each item once; My Drive (all of it) only on its own
    let mut seen = std::collections::HashSet::new();
    let ids: Vec<i64> = q.ids.split(',').filter_map(|x| node_id(x.trim()).ok()).filter(|id| seen.insert(*id)).collect();
    few(&ids)?;
    if ids.len() > 1 && ids.contains(&ROOT) {
        return Err(ApiError(StatusCode::BAD_REQUEST, t("files.err.download_my_drive_on_its", "Download My Drive on its own, or choose items inside it.", &[])));
    }
    let lim = app.cfg.zip;
    let check = q.check.is_some();
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let mut items = vec![];
        let mut first = String::new();
        for id in &ids {
            let n = s.node(&c, *id)?;
            let (b, rel) = s.locate(&c, *id)?;
            let (dir_rel, name) = match rel.rsplit_once('/') {
                Some((d, n)) => (d.to_string(), n.to_string()),
                None if rel.is_empty() => {
                    // My Drive itself: everything in it
                    let dir = s.open_at(b, "", rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::DIRECTORY).map_err(|e| crate::space::io_refusal(e, "My Drive"))?;
                    let mut kids = vec![];
                    let mut d = rustix::fs::Dir::read_from(&dir)?;
                    while let Some(e) = d.next() {
                        let e = e?;
                        if let Ok(k) = e.file_name().to_str()
                            && k != "."
                            && k != ".."
                            && !crate::names::hidden_at_top(k)
                        {
                            kids.push(k.to_string());
                        }
                    }
                    for k in kids {
                        let dup = rustix::io::dup(&dir)?;
                        items.push((dup, k.clone(), k));
                    }
                    first = "My Drive".into();
                    continue;
                }
                None => (String::new(), rel.clone()),
            };
            let dir = s.open_at(b, &dir_rel, rustix::fs::OFlags::PATH | rustix::fs::OFlags::DIRECTORY).map_err(|e| crate::space::io_refusal(e, "That folder"))?;
            if first.is_empty() {
                first = n.name.clone();
            }
            items.push((dir, name, n.name));
        }
        // the Vault stays out of a ZIP of what holds it (My Drive) unless this session has it open
        let set = serve::ZipSet::new(&s, &c, items)?;
        drop(c);
        // measured on disk before anything is sent, so the answer can still be a 413
        let Some((count, bytes)) = serve::measure(&set, lim)? else { return Err(too_big(lim)) };
        if check {
            return Ok(Json(json!({ "items": count, "bytes": bytes })).into_response());
        }
        let filename = if ids.len() == 1 { format!("{first}.zip") } else { format!("Files {}.zip", chrono_day()) };
        Ok(serve::zip(set, &filename, lim))
    })
    .await
}

fn chrono_day() -> String {
    let days = (now_ms() / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

async fn thumb(me: Me, Path((id, size)): Path<(i64, String)>, headers: HeaderMap) -> R<Response> {
    if serve::thumb_px(&size).is_none() {
        return Err(ApiError(StatusCode::NOT_FOUND, t("files.err.no_such_size", "No such size.", &[])));
    }
    let s = me.space.clone();
    let (n, f) = blocking(move || {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        if !n.thumb {
            return Err(refuse(404, t("files.err.no_thumbnail_for_this_kind", "No thumbnail for this kind of file.", &[])));
        }
        Ok((n.clone(), s.open_file(&c, id)?))
    })
    .await?;
    let etag = format!("\"{}-{size}\"", n.ver);
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    let Some(path) = serve::thumbnail(me.space.thumbs.clone(), n, f, &size).await else {
        return Err(ApiError(StatusCode::NOT_FOUND, t("files.err.no_thumbnail", "No thumbnail.", &[])));
    };
    let bytes = tokio::fs::read(&path).await.map_err(|e| ApiError::from(anyhow::Error::from(e)))?;
    let mut r = Response::new(Body::from(bytes));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/webp"));
    h.insert(header::ETAG, HeaderValue::from_str(&etag).map_err(|e| ApiError::from(anyhow::Error::from(e)))?);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=31536000, immutable"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    Ok(r)
}

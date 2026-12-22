//! The routes (packages/contracts/contacts/README.md): sign-in like Files, the JSON API for the web and the
//! phones, and CardDAV at `/dav` for the phones' and computers' own apps (`packages/crates/dav`).
use std::sync::Arc;

use anyhow::{Result, anyhow};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use ownwing::i18n::{self, Messages};
use ownwing::signin::{self, Fresh, Pending, SignIn};
use ownwing::token::{MemorySpent, OwnWingEvent};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::Config;
use crate::davstore::DavStore;
use crate::lang::t;
use crate::model;
use crate::photos::Photos;
use crate::session::{self, Person, Sessions};
use crate::store::{self, Coll, FAMILY, Refusal, Role, Store, Who, refuse};
use crate::vcard::{self, Card};

pub struct App {
    pub cfg: Config,
    pub store: Arc<Store>,
    pub sessions: Sessions,
    pub i18n: Arc<Messages>,
    signin: SignIn,
    spent: Arc<MemorySpent>,
    pub dav: dav::Dav<DavStore>,
    pub dav_auth: Box<dyn dav::Authenticator>,
    pub photos: Photos,
    /// what the MCP server's agents watch (resources/subscribe)
    pub subs: Arc<ownwing::mcp::Subscriptions>,
    /// the proxy in front: X-Real-IP is believed from it only (`stack::proxy`, in front of every route)
    pub proxy: Arc<stack::Proxy>,
    /// OwnWing's notifications: posted into, and relayed to the Notifications page (`notify.rs`)
    pub notifier: stack::Notifier,
}

impl App {
    pub fn new(cfg: Config, dav_auth: Box<dyn dav::Authenticator>) -> Result<Arc<Self>> {
        Self::with_vars(cfg, dav_auth, |k| std::env::var(k).ok())
    }

    /// As [`App::new`], reading OwnWing's variables (`OWNWING_ID_PUBLIC_KEY`, …) from `var`.
    pub fn with_vars(cfg: Config, dav_auth: Box<dyn dav::Authenticator>, var: impl Fn(&str) -> Option<String>) -> Result<Arc<Self>> {
        Self::build(cfg, dav_auth, var, stack::Notifier::from_env())
    }

    /// As [`App::with_vars`], posting notifications through `notifier`.
    pub fn build(cfg: Config, dav_auth: Box<dyn dav::Authenticator>, var: impl Fn(&str) -> Option<String>, notifier: stack::Notifier) -> Result<Arc<Self>> {
        let store = Arc::new(Store::open(&cfg.users_root, &cfg.data)?);
        let sessions = Sessions::open(&cfg.data.join("sessions.db"))?;
        let spent = Arc::new(MemorySpent::default());
        let signin = SignIn::new(signin::Config::from_vars("contacts", &cfg.contacts_url, &var)).with_spent(spent.clone());
        let i18n = Arc::new(i18n::load_or_empty(&cfg.locales));
        let proxy = Arc::new(stack::Proxy::new(&var(stack::proxy::ENV).unwrap_or_default()));
        let dav = dav::Dav::new(DavStore(store.clone()), "/dav", dav::Flavor::CardDav);
        let photos = Photos::new(&cfg.photos_url, cfg.photos_key.clone());
        Ok(Arc::new(App { cfg, store, sessions, i18n, signin, spent, dav, dav_auth, photos, subs: Default::default(), proxy, notifier }))
    }

    fn signin(&self) -> &SignIn {
        &self.signin
    }

    /// The person a service call from OwnWing is about (packages/contracts/workspace § A service call): an
    /// event token whose `evt` is `evt`, in the `X-OwnWing-Service` header.
    pub fn service_caller(&self, h: &HeaderMap, evt: &str) -> R<String> {
        let refused = || ApiError(StatusCode::UNAUTHORIZED, t("contacts.err.service_only", "Only OwnWing can ask this.", &[]));
        let token = h.get(crate::service::HEADER).and_then(|v| v.to_str().ok()).map(str::trim).filter(|t| !t.is_empty()).ok_or_else(refused)?;
        let s = self.signin();
        let k = s.key().ok_or_else(refused)?;
        match ownwing::verify_event(k, &s.config.issuer, &s.config.client_id, token, session::now(), self.spent.as_ref()) {
            Ok(e) if e.evt == evt => Ok(e.sub),
            Ok(e) => {
                tracing::warn!("OwnWing service call refused: a token for {:?}, not {evt:?}", e.evt);
                Err(refused())
            }
            Err(_) => Err(refused()),
        }
    }

    /// An agent's token (the gateway's exchange: `aud` contacts, `act`, `access`).
    pub fn agent_caller(&self, token: &str, now: i64) -> Result<ownwing::agent::AgentContext, &'static str> {
        let s = self.signin();
        let k = s.key().ok_or("OwnWing is not configured")?;
        ownwing::agent::verify_agent_token(k, &s.config.issuer, &s.config.client_id, token, now)
    }

    pub fn language(&self, h: &HeaderMap) -> &'static str {
        let own = session::token_of(h).and_then(|t| self.sessions.person(&t)).and_then(|p| self.sessions.locale(&p.sub));
        let accept = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).map(i18n::accept_language).unwrap_or_default();
        self.i18n.negotiate(own.as_deref(), &accept)
    }
}

// ---------- errors ----------

pub struct ApiError(pub StatusCode, pub String);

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
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("contacts.err.server", "Something went wrong on the server.", &[]))
    }
}

impl From<Refusal> for ApiError {
    fn from(r: Refusal) -> Self {
        ApiError(StatusCode::from_u16(r.0).unwrap_or(StatusCode::BAD_REQUEST), r.1)
    }
}

pub type R<T> = Result<T, ApiError>;
pub type St = State<Arc<App>>;

pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(crate::lang::carry(f)).await.map_err(|e| ApiError::from(anyhow!("task: {e}")))?.map_err(ApiError::from)
}

fn bad(field: &str) -> anyhow::Error {
    refuse(400, t("contacts.err.bad_field", "This can't be saved: check {field}.", &[("field", field.into())]))
}

fn not_yours() -> anyhow::Error {
    refuse(403, t("contacts.err.not_yours", "You can't change this.", &[]))
}

fn not_found() -> anyhow::Error {
    refuse(404, t("contacts.err.not_found", "That contact isn't here any more.", &[]))
}

// ---------- who is asking ----------

pub struct Me(pub Who);

impl FromRequestParts<Arc<App>> for Me {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, Self::Rejection> {
        let p = session::token_of(&parts.headers)
            .and_then(|t| app.sessions.person(&t))
            .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, t("contacts.err.sign_in", "Sign in first.", &[])))?;
        let w = who_of(&p);
        if !w.own && !p.can("shared") {
            return Err(ApiError(StatusCode::FORBIDDEN, t("contacts.err.no_role", "Your OwnWing role doesn't include contacts.", &[])));
        }
        let (store, w2) = (app.store.clone(), w.clone());
        blocking(move || {
            store.seen(&w2)?;
            store.ensure_defaults(&w2)
        })
        .await?;
        Ok(Me(w))
    }
}

fn who_of(p: &Person) -> Who {
    Who { sub: p.sub.clone(), username: p.username.clone(), name: p.name.clone(), own: p.can("contacts"), write: true }
}

// ---------- the router ----------

pub fn router(app: Arc<App>) -> Router {
    let api = Router::new()
        .route("/api/me", get(me))
        .route("/api/people", get(people))
        .route("/api/settings", get(settings).put(save_settings))
        .route("/api/books", get(books).post(new_book))
        .route("/api/books/{owner}/{slug}", axum::routing::patch(change_book).delete(delete_book))
        .route("/api/books/{owner}/{slug}/grants", put(set_grants))
        .route("/api/books/{owner}/{slug}/export", get(export_book))
        .route("/api/books/{owner}/{slug}/import", post(import).layer(DefaultBodyLimit::max(50 << 20)))
        .route("/api/contacts", get(contacts).post(new_contact))
        .route("/api/contacts/export", get(export_all))
        .route("/api/contacts/{owner}/{slug}/{name}", get(contact).patch(change_contact).delete(delete_contact))
        .route("/api/contacts/{owner}/{slug}/{name}/photo", get(get_photo).put(put_photo).delete(delete_photo).layer(DefaultBodyLimit::max(9 << 20)))
        .route("/api/contacts/{owner}/{slug}/{name}/export", get(export_one))
        .route("/api/contacts/{owner}/{slug}/{name}/photos-link", post(photos_link))
        .route("/api/photos/people", get(photos_people))
        .route("/api/photos/faces/{id}", get(photos_face))
        .route("/api/groups", get(groups))
        .route("/api/groups/rename", post(rename_group))
        .route("/api/groups/delete", post(delete_group))
        .route("/api/groups/members", put(group_members))
        .route("/api/duplicates", get(duplicates))
        .route("/api/duplicates/merge", post(merge))
        .route("/api/search", get(search))
        .route("/api/usage", get(crate::service::usage))
        .route("/api/export", post(crate::service::export))
        .route("/api/erase", post(crate::service::erase))
        .route("/api/notifications", get(crate::notify::list))
        .route("/api/notifications/read", post(crate::notify::read))
        .route("/api/notifications/clear", post(crate::notify::clear))
        .route("/api/logout", post(logout))
        .route("/api/auth/phone", post(exchange))
        .route("/auth/login", get(login))
        .route("/auth/callback", get(callback))
        .route("/auth/logout", get(ownwing_logout))
        .route("/auth/account", get(account))
        .route("/auth/apps", get(apps))
        .route("/auth/events", post(ownwing_event))
        .route("/internal/birthdays", get(birthdays))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .layer(middleware::from_fn_with_state(app.clone(), crate::lang::layer));
    let web = tower_http::services::ServeDir::new(&app.cfg.web)
        .precompressed_gzip()
        .fallback(tower_http::services::ServeFile::new(app.cfg.web.join("index.html")).precompressed_gzip());
    let dav = Router::new().route("/dav", axum::routing::any(dav)).route("/dav/", axum::routing::any(dav)).route("/dav/{*rest}", axum::routing::any(dav)).route("/.well-known/{kind}", axum::routing::any(well_known));
    // Contacts' own MCP server, for the gateway only (the proxy refuses /mcp on every host): its own
    // sign-in, an agent's exchanged token (crate::mcp)
    let mcp = Router::new().route_service("/mcp", crate::mcp::service(app.clone())).route_layer(middleware::from_fn_with_state(app.clone(), crate::mcp::guard));
    api.merge(dav)
        .merge(mcp)
        .fallback_service(web)
        .layer(middleware::from_fn(app_headers))
        // outermost: X-Real-IP is the client's address from here on (believed only from the proxy)
        .layer(middleware::from_fn_with_state(app.proxy.clone(), stack::proxy::layer))
        .with_state(app)
}

/// Writes must come from the app's own pages (a header a cross-site form can't send, and the
/// app's own Origin), like Files' `X-Files`. `/internal/` is for the stack's own services that hold
/// the key to it (`X-OwnWing-Internal-Key`, `/run/service/contacts`: Calendar, never an extension);
/// anyone else gets 403.
async fn guard(State(app): St, req: Request, next: Next) -> Response {
    let m = req.method();
    let p = req.uri().path();
    if p.starts_with("/internal/") {
        if !app.cfg.internal_key.accepts(req.headers()) {
            return (StatusCode::FORBIDDEN, axum::Json(serde_json::json!({ "error": "forbidden" }))).into_response();
        }
        return next.run(req).await;
    }
    let exempt = p == "/api/auth/phone" || p == "/auth/events" || p == "/api/export" || p == "/api/erase" || p == "/mcp" || !(p.starts_with("/api/") || p.starts_with("/auth/"));
    if !exempt && !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS) {
        let h = req.headers();
        if h.get("x-contacts").and_then(|v| v.to_str().ok()) != Some("1") {
            return ApiError(StatusCode::FORBIDDEN, "Missing X-Contacts header.".into()).into_response();
        }
        if let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            let ok = o == app.cfg.contacts_url || (app.cfg.insecure_dev() && h.get(header::HOST).and_then(|v| v.to_str().ok()).is_some_and(|host| o == format!("http://{host}")));
            if !ok {
                return ApiError(StatusCode::FORBIDDEN, "Cross-site request refused.".into()).into_response();
            }
        }
    }
    next.run(req).await
}

async fn app_headers(req: Request, next: Next) -> Response {
    let asset = req.uri().path().starts_with("/assets/");
    let dav = req.uri().path().starts_with("/dav");
    let mut r = next.run(req).await;
    let ok = r.status().is_success();
    let h = r.headers_mut();
    // an answer that set its own policy (a photo's sandbox) keeps it
    if !dav && !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        h.insert(
            "content-security-policy",
            HeaderValue::from_static("default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; font-src 'self' data:; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'"),
        );
        h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    }
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    if asset && ok {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    }
    r
}

// ---------- CardDAV ----------

async fn well_known(Path(kind): Path<String>) -> Response {
    let to = dav::well_known(&format!("/.well-known/{kind}"), "/dav").map(|r| r.map(Body::from));
    to.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

async fn dav(State(app): St, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    if parts.method == Method::OPTIONS {
        return app.dav.options().map(Body::from);
    }
    // the client's address, as stack::proxy::layer found it: OwnWing's brakes count misses per client
    let addr = parts.extensions.get::<stack::Client>().and_then(|c| c.ip).map(|i| i.to_string());
    let Ok(body) = axum::body::to_bytes(body, 20 << 20).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
    let a = app.clone();
    let out = tokio::task::spawn_blocking(move || {
        let p = match dav::authenticate_from(a.dav_auth.as_ref(), &parts.headers, "OwnWing Contacts", addr.as_deref()) {
            Ok(p) => p,
            Err(r) => return r,
        };
        let w = crate::davstore::who_of(&p);
        let _ = a.store.seen(&w);
        a.dav.handle(&p, parts.method.as_str(), parts.uri.path(), &parts.headers, &body)
    })
    .await;
    match out {
        Ok(r) => r.map(Body::from),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

// ---------- sign-in (packages/contracts/auth § Web sign-in), as Files does it ----------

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

#[derive(Deserialize)]
struct LoginQ {
    next: Option<String>,
    prompt: Option<String>,
    max_age: Option<String>,
}

async fn login(State(app): St, Query(q): Query<LoginQ>) -> Response {
    let s = app.signin();
    if s.key().is_none() {
        return ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("contacts.err.not_set_up", "This server isn't connected to OwnWing yet. Whoever runs it can finish the setup.", &[])).into_response();
    }
    let p = Pending::new(signin::safe_next(q.next.as_deref()));
    let fresh = Fresh::of(q.prompt.as_deref(), q.max_age.as_deref());
    found(&s.authorize_url(&p, &fresh), &[session::state_cookie(&p.cookie_value(), app.cfg.secure_cookies)])
}

async fn account(State(app): St) -> Response {
    found(&format!("{}/account", app.signin.config.url), &[])
}

async fn apps(State(app): St) -> Response {
    found(&format!("{}/", app.signin.config.url), &[])
}

async fn ownwing_logout(State(app): St, headers: HeaderMap) -> Response {
    let _ = &headers;
    let s = app.signin();
    let back = format!("{}/", app.cfg.contacts_url);
    found(&format!("{}/oauth/logout?client_id={}&post_logout_redirect_uri={}&state=signedout", s.config.url, enc(&s.config.client_id), enc(&back)), &[])
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
struct CallbackQ {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

const INTERACTION: [&str; 4] = ["login_required", "consent_required", "interaction_required", "account_selection_required"];

fn person_of(c: &ownwing::Claims) -> Result<Person, ApiError> {
    let username = c.usr.clone().filter(|u| store::safe_user(u) && u != FAMILY).ok_or_else(|| ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("contacts.err.no_username", "OwnWing didn't say who you are (no username).", &[])))?;
    Ok(Person { sub: c.sub.clone(), name: c.name.clone().unwrap_or_else(|| username.clone()), username, scopes: c.scopes().iter().map(|s| s.to_string()).collect() })
}

async fn callback(State(app): St, method: Method, headers: HeaderMap, Query(q): Query<CallbackQ>) -> Response {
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
    let fail = |status: StatusCode, msg: String| clear(ApiError(status, msg).into_response());
    let s = app.signin();
    let Some(p) = session::cookie(&headers, session::STATE_COOKIE).and_then(|c| Pending::from_cookie(&c)) else {
        return fail(StatusCode::BAD_REQUEST, t("contacts.err.expired", "This sign-in expired: start again.", &[]));
    };
    if !p.same_state(q.state.as_deref()) {
        return fail(StatusCode::BAD_REQUEST, t("contacts.err.expired", "This sign-in expired: start again.", &[]));
    }
    if q.iss.as_deref() != Some(s.config.issuer.as_str()) {
        return fail(StatusCode::BAD_REQUEST, t("contacts.err.untrusted", "This sign-in's answer didn't come from your OwnWing server.", &[]));
    }
    let next = signin::safe_next(Some(&p.next)).to_string();
    if let Some(e) = q.error.as_deref() {
        if INTERACTION.contains(&e) {
            return clear(found(&format!("/auth/login?next={}", enc(&next)), &[]));
        }
        return fail(StatusCode::FORBIDDEN, t("contacts.err.denied", "OwnWing didn't sign you in. Ask whoever runs your server if you should have this app.", &[]));
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else { return fail(StatusCode::BAD_REQUEST, t("contacts.err.expired", "This sign-in expired: start again.", &[])) };
    let a = app.clone();
    let claims = match tokio::task::spawn_blocking(move || a.signin().finish(&code, &p, session::now())).await {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            tracing::warn!("sign-in refused: {e:?}");
            return fail(StatusCode::UNAUTHORIZED, t("contacts.err.refused", "OwnWing's answer couldn't be verified. Try again.", &[]));
        }
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, t("contacts.err.server", "Something went wrong on the server.", &[])),
    };
    let person = match person_of(&claims) {
        Ok(p) => p,
        Err(e) => return fail(e.0, e.1),
    };
    let old = session::token_of(&headers);
    match app.sessions.create(&person, old.as_deref(), Some(ownwing::token::theme_of(claims.theme.as_deref())), locale_of(claims.locale.as_deref())) {
        Ok(tok) => found(&next, &[session::session_cookie(&tok, secure), session::clear_state(secure)]),
        Err(e) => {
            let e = ApiError::from(e);
            fail(e.0, e.1)
        }
    }
}

fn locale_of(l: Option<&str>) -> Option<&'static str> {
    l.and_then(i18n::match_locale).map(|code| i18n::locale(code).bcp47)
}

/// The phone: the app's OwnWing token (OwnWing's token exchange) for a session.
async fn exchange(State(app): St, headers: HeaderMap, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into()))?;
    let s = app.signin();
    let key = s.key().ok_or_else(|| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "not set up".into()))?;
    let c = ownwing::verify_token(key, &s.config.issuer, &s.config.client_id, tok, None, session::now(), app.spent.as_ref()).map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e.into()))?;
    // an agent's token (the MCP gateway's exchange, with `act`) is for /mcp alone: it never signs a
    // browser or a phone in (as Files and Notes)
    if c.act.is_some() {
        return Err(ApiError(StatusCode::UNAUTHORIZED, "an agent's token can't sign in".into()));
    }
    let p = person_of(&c)?;
    let old = session::token_of(&headers);
    let t = app.sessions.create(&p, old.as_deref(), Some(ownwing::token::theme_of(c.theme.as_deref())), locale_of(c.locale.as_deref()))?;
    Ok(Json(json!({ "token": t, "person": p })))
}

/// OwnWing's events: revoke ends the person's sessions, prefs keeps their
/// light or dark and language.
async fn ownwing_event(State(app): St, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into()))?;
    let now = session::now();
    let s = app.signin();
    let ev = match s.key() {
        Some(k) => ownwing::verify_event(k, &s.config.issuer, &s.config.client_id, tok, now, app.spent.as_ref()),
        None => Err("not set up"),
    };
    match ev.map_err(|e| ApiError(StatusCode::UNAUTHORIZED, e.into()))?.action() {
        OwnWingEvent::Revoke { sub } => {
            app.sessions.revoke(&sub);
            app.subs.revoked(&sub);
        }
        OwnWingEvent::Prefs { sub, theme, locale } => {
            app.sessions.set_theme(&sub, theme);
            if let Some(l) = locale {
                app.sessions.set_locale(&sub, locale_of(Some(&l)));
            }
        }
        _ => {}
    }
    Ok(Json(json!({ "ok": true })))
}

async fn logout(State(app): St, headers: HeaderMap) -> Response {
    if let Some(t) = session::token_of(&headers) {
        app.sessions.delete(&t);
    }
    ([(header::SET_COOKIE, session::clear_cookie(app.cfg.secure_cookies))], Json(json!({ "ok": true }))).into_response()
}
// ---------- me, people, settings ----------

async fn me(State(app): St, headers: HeaderMap, Me(w): Me) -> R<Json<Value>> {
    let theme = app.sessions.theme(&w.sub);
    let locale = app.sessions.locale(&w.sub);
    let p = session::token_of(&headers).and_then(|t| app.sessions.person(&t)).ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "".into()))?;
    Ok(Json(json!({
        "person": p, "scopes": p.scopes, "app": "contacts", "theme": theme, "locale": locale,
        "dav": { "url": format!("{}/dav/", app.cfg.contacts_url), "username": w.username },
        "settings": app.store.settings(&w.sub),
    })))
}

async fn people(State(app): St, _m: Me) -> R<Json<Value>> {
    let ps = app.store.people()?;
    Ok(Json(json!({ "people": ps.into_iter().map(|(sub, username, name)| json!({ "sub": sub, "username": username, "name": name })).collect::<Vec<_>>() })))
}

async fn settings(State(app): St, Me(w): Me) -> Json<Value> {
    Json(app.store.settings(&w.sub))
}

async fn save_settings(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let mut s = app.store.settings(&w.sub);
    for k in ["sortBy", "displayOrder"] {
        if let Some(v) = b.get(k) {
            match v.as_str() {
                Some(x @ ("given" | "family")) => s[k] = json!(x),
                _ => return Err(bad(k).into()),
            }
        }
    }
    app.store.save_settings(&w.sub, &s)?;
    Ok(Json(s))
}

// ---------- books ----------

fn owner_json(app: &App, owner: &str) -> Value {
    if owner == FAMILY {
        return json!({ "sub": "", "username": FAMILY, "name": t("contacts.family", "Family", &[]) });
    }
    let (sub, name) = app.store.person_by_username(owner).unwrap_or_default();
    json!({ "sub": sub, "username": owner, "name": if name.is_empty() { owner.to_string() } else { name } })
}

fn book_json(app: &App, c: &Coll) -> Value {
    let grants = if c.role == Role::Owner {
        app.store.grants(&c.owner, &c.slug).unwrap_or_default().into_iter().map(|(k, s, r)| json!({ "grantee": { "kind": k, "sub": s }, "role": r })).collect()
    } else {
        vec![]
    };
    json!({
        "id": c.id(), "owner": owner_json(app, &c.owner), "slug": c.slug, "name": c.meta.name, "color": c.meta.color,
        "role": c.role.name(), "readonly": !c.writable(), "family": c.family(), "grants": grants, "ctag": c.rev.to_string(), "count": c.count,
    })
}

fn color_ok(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

async fn books(State(app): St, Me(w): Me) -> R<Json<Value>> {
    let a = app.clone();
    let v = blocking(move || {
        let hidden = a.store.hidden(&w)?;
        Ok(a.store.colls(&w)?.iter().filter(|c| c.owner == w.username || !hidden.contains(&c.id())).map(|c| book_json(&a, c)).collect::<Vec<_>>())
    })
    .await?;
    Ok(Json(json!({ "books": v })))
}

async fn new_book(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let name = b["name"].as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= 80).ok_or_else(|| bad("name"))?.to_string();
        let color = b["color"].as_str().filter(|c| color_ok(c)).unwrap_or("#34c759").to_ascii_lowercase();
        let c = a.store.create_coll(&w, b["family"].as_bool().unwrap_or(false), None, store::Meta { name, color, ..Default::default() })?;
        Ok(Json(book_json(&a, &c)))
    })
    .await
}

async fn change_book(State(app): St, Me(w): Me, Path((owner, slug)): Path<(String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        if c.role < Role::Editor {
            return Err(not_yours());
        }
        let name = b.get("name").map(|n| n.as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= 80).map(str::to_string).ok_or_else(|| bad("name"))).transpose()?;
        let color = b.get("color").map(|c| c.as_str().filter(|c| color_ok(c)).map(|c| c.to_ascii_lowercase()).ok_or_else(|| bad("color"))).transpose()?;
        a.store.update_meta(&c, |m| {
            if let Some(n) = name {
                m.name = n;
            }
            if let Some(c) = color {
                m.color = c;
            }
        })?;
        Ok(Json(book_json(&a, &a.store.coll(&w, &owner, &slug)?)))
    })
    .await
}

async fn delete_book(State(app): St, Me(w): Me, Path((owner, slug)): Path<(String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        match c.role {
            Role::Owner => a.store.delete_coll(&c)?,
            _ if c.family() => return Err(not_yours()),
            _ => a.store.leave(&w, &owner, &slug)?,
        }
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn set_grants(State(app): St, Me(w): Me, Path((owner, slug)): Path<(String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        if c.role != Role::Owner || c.family() {
            return Err(not_yours());
        }
        let mut g = Vec::new();
        for x in b["grants"].as_array().ok_or_else(|| bad("grants"))? {
            let kind = x["grantee"]["kind"].as_str().filter(|k| *k == "person" || *k == "family").ok_or_else(|| bad("grants"))?;
            let sub = if kind == "family" { String::new() } else { x["grantee"]["sub"].as_str().filter(|s| a.store.person_by_sub(s).is_some() && *s != w.sub).ok_or_else(|| bad("grants"))?.to_string() };
            let role = x["role"].as_str().filter(|r| *r == "viewer" || *r == "editor").ok_or_else(|| bad("grants"))?;
            g.push((kind.to_string(), sub, role.to_string()));
        }
        a.store.set_grants(&owner, &slug, &g)?;
        Ok(Json(book_json(&a, &a.store.coll(&w, &owner, &slug)?)))
    })
    .await
}

// ---------- contacts ----------

/// A card in the index as the API shows it.
fn shape(a: &App, c: &Coll, row: &store::Row, family_first: bool) -> Value {
    let mut v: Value = serde_json::from_str(&row.json).unwrap_or_else(|_| json!({}));
    finish(a, &mut v, c, &row.name, &row.etag, row.mtime / 1_000_000, family_first);
    v
}

fn finish(_a: &App, v: &mut Value, c: &Coll, name: &str, etag: &str, updated_ms: i64, family_first: bool) {
    let dn = model::display_name(v, family_first);
    v["displayName"] = json!(dn);
    v["id"] = json!(format!("{}/{name}", c.id()));
    v["book"] = json!(c.id());
    v["role"] = json!(c.role.name());
    v["readonly"] = json!(!c.writable());
    v["etag"] = json!(etag);
    v["updated"] = json!(updated_ms);
}

fn family_first(a: &App, w: &Who) -> bool {
    a.store.settings(&w.sub)["displayOrder"] == "family"
}

fn by_family(a: &App, w: &Who) -> bool {
    a.store.settings(&w.sub)["sortBy"] != "given"
}

/// Every contact `w` can see, sorted, optionally in one book / one group / favourites / matching `q`.
pub(crate) fn visible(a: &App, w: &Who, book: Option<&str>, group: Option<&str>, favorites: bool, q: Option<&str>) -> Result<Vec<Value>> {
    let ff = family_first(a, w);
    let bf = by_family(a, w);
    let hidden = a.store.hidden(w)?;
    let mut out: Vec<(String, Value)> = Vec::new();
    for c in a.store.colls(w)? {
        if book.is_some_and(|b| b != c.id()) || (c.owner != w.username && hidden.contains(&c.id())) {
            continue;
        }
        let names: Option<Vec<String>> = match q.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => Some(a.store.search(&c.owner, &c.slug, q)?),
            None => None,
        };
        for r in a.store.rows(&c.owner, &c.slug)? {
            if names.as_ref().is_some_and(|n| !n.contains(&r.name)) {
                continue;
            }
            let v = shape(a, &c, &r, ff);
            if favorites && v["favorite"] != json!(true) {
                continue;
            }
            if group.is_some_and(|g| !v["groups"].as_array().is_some_and(|gs| gs.iter().any(|x| x.as_str() == Some(g)))) {
                continue;
            }
            out.push((model::sort_key(&v, bf), v));
        }
    }
    out.sort_by(|x, y| x.0.cmp(&y.0));
    Ok(out.into_iter().map(|(_, v)| v).collect())
}

#[derive(Deserialize)]
struct ListQ {
    book: Option<String>,
    group: Option<String>,
    favorites: Option<String>,
    q: Option<String>,
}

async fn contacts(State(app): St, Me(w): Me, Query(q): Query<ListQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let v = visible(&a, &w, q.book.as_deref(), q.group.as_deref(), q.favorites.as_deref().is_some_and(|f| f == "1" || f == "true"), q.q.as_deref())?;
        Ok(Json(json!({ "contacts": v })))
    })
    .await
}

pub(crate) struct Loaded {
    pub coll: Coll,
    pub card: Card,
    pub etag: String,
}

pub(crate) fn load(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<Loaded> {
    let coll = a.store.coll(w, owner, slug)?;
    let (data, etag) = a.store.read(owner, slug, name)?.ok_or_else(not_found)?;
    let card = vcard::parse(&String::from_utf8_lossy(&data)).map_err(|_| not_found())?;
    Ok(Loaded { coll, card, etag })
}

pub(crate) fn shape_loaded(a: &App, w: &Who, l: &Loaded, name: &str) -> Value {
    let mut v = model::to_json(&l.card);
    let mt = a.store.row(&l.coll.owner, &l.coll.slug, name).ok().flatten().map(|r| r.mtime / 1_000_000).unwrap_or(0);
    finish(a, &mut v, &l.coll, name, &l.etag, mt, family_first(a, w));
    v
}

async fn contact(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let l = load(&a, &w, &owner, &slug, &name)?;
        Ok(Json(shape_loaded(&a, &w, &l, &name)))
    })
    .await
}

fn writable(a: &App, w: &Who, id: &str) -> Result<Coll> {
    let (o, s) = id.split_once('/').ok_or_else(|| bad("book"))?;
    let c = a.store.coll(w, o, s)?;
    if !c.writable() || !w.write {
        return Err(not_yours());
    }
    Ok(c)
}

/// Fields a client may send.
const FIELDS: &[&str] = &["name", "kind", "company", "department", "title", "phones", "emails", "addresses", "urls", "social", "birthday", "dates", "relations", "notes", "groups", "favorite", "photosPerson"];

fn editable(b: &Value) -> Result<Value> {
    let o = b.as_object().ok_or_else(|| bad("body"))?;
    let mut out = serde_json::Map::new();
    for k in FIELDS {
        if let Some(v) = o.get(*k) {
            let ok = match *k {
                "name" | "photosPerson" => v.is_object() || v.is_null(),
                "kind" => matches!(v.as_str(), Some("person" | "company")),
                "company" | "department" | "title" | "notes" => v.is_string(),
                "birthday" => v.is_null() || v.as_str().is_some_and(|d| d.is_empty() || model::norm_date(d, false).is_some()),
                "favorite" => v.is_boolean(),
                _ => v.is_array(),
            };
            if !ok {
                return Err(bad(k));
            }
            out.insert((*k).to_string(), v.clone());
        }
    }
    // a photosPerson is only ever set by the link endpoint
    out.remove("photosPerson");
    if let Some(s) = out.get("notes").and_then(Value::as_str)
        && s.len() > 200_000
    {
        return Err(bad("notes"));
    }
    Ok(Value::Object(out))
}

pub(crate) fn new_contact_op(a: &App, w: &Who, b: &Value, actor: Option<&str>) -> Result<Value> {
    let c = writable(a, w, b["book"].as_str().ok_or_else(|| bad("book"))?)?;
    let mut card = model::new_card(&editable(b)?);
    model::set_actor(&mut card, actor);
    if c.family() {
        model::set_creator(&mut card, &w.sub);
    }
    let uid = card.uid().unwrap_or_else(store::random_id);
    if card.uid().is_none() {
        card.lines.push(vcard::Line::new("UID", uid.clone()));
    }
    a.store.write(&c, &uid, vcard::write(&card).as_bytes(), Some(None))?;
    let l = load(a, w, &c.owner, &c.slug, &uid)?;
    let made = shape_loaded(a, w, &l, &uid);
    crate::notify::duplicates_found(a, w, made["id"].as_str());
    Ok(made)
}

async fn new_contact(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(new_contact_op(&a, &w, &b, None)?))).await
}

pub(crate) fn change_contact_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str, b: &Value, actor: Option<&str>) -> Result<Value> {
    let mut l = load(a, w, owner, slug, name)?;
    if !l.coll.writable() || !w.write {
        return Err(not_yours());
    }
    if let Some(e) = b["etag"].as_str()
        && e != l.etag
    {
        return Err(refuse(409, t("contacts.err.changed", "This changed since you opened it. Open it again to see the change.", &[])));
    }
    model::apply(&mut l.card, &editable(b)?);
    model::set_actor(&mut l.card, actor);
    let data = vcard::write(&l.card);
    let (to_owner, to_slug) = match b["book"].as_str() {
        Some(id) if id != l.coll.id() => {
            let c = writable(a, w, id)?;
            a.store.write(&c, name, data.as_bytes(), Some(None))?;
            a.store.remove(&l.coll, name, None)?;
            (c.owner, c.slug)
        }
        _ => {
            a.store.write(&l.coll, name, data.as_bytes(), Some(Some(&l.etag)))?;
            (owner.to_string(), slug.to_string())
        }
    };
    let l = load(a, w, &to_owner, &to_slug, name)?;
    Ok(shape_loaded(a, w, &l, name))
}

async fn change_contact(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(change_contact_op(&a, &w, &owner, &slug, &name, &b, None)?))).await
}

pub(crate) fn delete_contact_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<()> {
    let c = a.store.coll(w, owner, slug)?;
    if !c.writable() || !w.write {
        return Err(not_yours());
    }
    if !a.store.remove(&c, name, None)? {
        return Err(not_found());
    }
    Ok(())
}

async fn delete_contact(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        delete_contact_op(&a, &w, &owner, &slug, &name)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

// ---------- photos ----------

async fn get_photo(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Response> {
    let a = app.clone();
    let (mime, bytes) = blocking(move || {
        let l = load(&a, &w, &owner, &slug, &name)?;
        model::photo_of(&l.card).ok_or_else(not_found)
    })
    .await?;
    let mut r = Response::new(Body::from(bytes));
    photo_headers(&mut r, &mime);
    Ok(r)
}

/// On every photo answer: the bytes come from a card anyone with write access (or a phone, over
/// CardDAV) can fill, and they are served on Contacts' origin. Only a sniffed image type goes out as
/// itself (`model::image_type`); anything else is a download. No type sniffing, and if one is ever
/// opened as a page, a sandbox with nothing allowed (as Photos' `media_headers`).
fn photo_headers(r: &mut Response, mime: &str) {
    let h = r.headers_mut();
    let image = mime.starts_with("image/");
    h.insert(header::CONTENT_TYPE, if image { HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream")) } else { HeaderValue::from_static("application/octet-stream") });
    if !image {
        h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"photo\""));
    }
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
}

fn set_photo_of(a: &App, w: &Who, owner: &str, slug: &str, name: &str, photo: Option<(&str, &[u8])>) -> Result<Value> {
    let mut l = load(a, w, owner, slug, name)?;
    if !l.coll.writable() {
        return Err(not_yours());
    }
    match photo {
        Some((m, b)) => model::set_photo(&mut l.card, m, b),
        None => model::remove_photo(&mut l.card),
    }
    model::set_actor(&mut l.card, None);
    a.store.write(&l.coll, name, vcard::write(&l.card).as_bytes(), Some(Some(&l.etag)))?;
    let l = load(a, w, owner, slug, name)?;
    Ok(shape_loaded(a, w, &l, name))
}

async fn put_photo(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>, body: Bytes) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let mime = model::image_type(&body).ok_or_else(|| bad("photo"))?;
        Ok(Json(set_photo_of(&a, &w, &owner, &slug, &name, Some((mime, &body)))?))
    })
    .await
}

async fn delete_photo(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(set_photo_of(&a, &w, &owner, &slug, &name, None)?))).await
}

fn photos_down() -> anyhow::Error {
    refuse(502, t("contacts.err.photos_down", "Photos isn't answering. Try again in a moment.", &[]))
}

async fn photos_people(State(app): St, Me(w): Me) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        if !a.photos.configured() {
            return Ok(Json(json!({ "available": false, "people": [] })));
        }
        match a.photos.people(&w.sub) {
            Ok(p) => Ok(Json(json!({ "available": true, "people": p, "url": a.cfg.photos_public_url }))),
            Err(e) => {
                tracing::debug!("photos: {e:#}");
                Ok(Json(json!({ "available": false, "people": [] })))
            }
        }
    })
    .await
}

async fn photos_face(State(app): St, Me(w): Me, Path(id): Path<i64>) -> R<Response> {
    let a = app.clone();
    let bytes = blocking(move || a.photos.face(&w.sub, id).map_err(|e| {
        tracing::debug!("photos: {e:#}");
        photos_down()
    }))
    .await?;
    let mime = model::image_type(&bytes).unwrap_or("application/octet-stream");
    let mut r = Response::new(Body::from(bytes));
    photo_headers(&mut r, mime);
    Ok(r)
}

/// Links a contact to a Photos person: their face becomes the contact's photo, and a Photos person
/// with no name gets the contact's.
async fn photos_link(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let mut l = load(&a, &w, &owner, &slug, &name)?;
        if !l.coll.writable() {
            return Err(not_yours());
        }
        match b["personId"].as_i64() {
            None => model::apply(&mut l.card, &json!({ "photosPerson": null })),
            Some(id) => {
                let person = a.photos.person(&w.sub, id).map_err(|e| {
                    tracing::debug!("photos: {e:#}");
                    photos_down()
                })?;
                let person = person.ok_or_else(|| refuse(404, t("contacts.err.no_person", "That person isn't in Photos.", &[])))?;
                let mut shown = person["name"].as_str().map(str::to_string);
                if b["usePhoto"].as_bool() != Some(false)
                    && let Some(face) = person["face"].as_i64()
                {
                    let jpeg = a.photos.face(&w.sub, face).map_err(|e| {
                        tracing::debug!("photos: {e:#}");
                        photos_down()
                    })?;
                    model::set_photo(&mut l.card, "image/jpeg", &jpeg);
                }
                if shown.as_deref().is_none_or(str::is_empty) {
                    let dn = model::display_name(&model::to_json(&l.card), false);
                    if !dn.is_empty() && a.photos.name(&w.sub, id, &dn).is_ok() {
                        shown = Some(dn);
                    }
                }
                model::apply(&mut l.card, &json!({ "photosPerson": { "id": id, "name": shown.unwrap_or_default() } }));
            }
        }
        model::set_actor(&mut l.card, None);
        a.store.write(&l.coll, &name, vcard::write(&l.card).as_bytes(), Some(Some(&l.etag)))?;
        let l = load(&a, &w, &owner, &slug, &name)?;
        Ok(Json(shape_loaded(&a, &w, &l, &name)))
    })
    .await
}

// ---------- groups ----------

pub(crate) fn groups_op(a: &App, w: &Who) -> Result<Value> {
    let mut m: std::collections::BTreeMap<String, usize> = Default::default();
    for v in visible(a, w, None, None, false, None)? {
        for g in v["groups"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            *m.entry(g.to_string()).or_default() += 1;
        }
    }
    Ok(json!({ "groups": m.into_iter().map(|(name, count)| json!({ "name": name, "count": count })).collect::<Vec<_>>() }))
}

async fn groups(State(app): St, Me(w): Me) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(groups_op(&a, &w)?))).await
}

/// Changes the groups of the cards that pass `pick`, on every book `w` can write; how many changed.
pub(crate) fn regroup(a: &App, w: &Who, actor: Option<&str>, pick: impl Fn(&Coll, &str, &Value) -> Option<Vec<String>>) -> Result<usize> {
    let mut n = 0;
    for c in a.store.colls(w)?.into_iter().filter(Coll::writable).filter(|_| w.write) {
        for r in a.store.rows(&c.owner, &c.slug)? {
            let v: Value = serde_json::from_str(&r.json).unwrap_or_default();
            let Some(groups) = pick(&c, &r.name, &v) else { continue };
            let Some((data, etag)) = a.store.read(&c.owner, &c.slug, &r.name)? else { continue };
            let Ok(mut card) = vcard::parse(&String::from_utf8_lossy(&data)) else { continue };
            model::apply(&mut card, &json!({ "groups": groups }));
            model::set_actor(&mut card, actor);
            a.store.write(&c, &r.name, vcard::write(&card).as_bytes(), Some(Some(&etag)))?;
            n += 1;
        }
    }
    Ok(n)
}

pub(crate) fn groups_of(v: &Value) -> Vec<String> {
    v["groups"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

async fn rename_group(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let (from, to) = (b["from"].as_str().ok_or_else(|| bad("from"))?.to_string(), b["to"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| bad("to"))?.to_string());
        let n = regroup(&a, &w, None, |_, _, v| {
            let g = groups_of(v);
            g.contains(&from).then(|| {
                let mut out: Vec<String> = g.into_iter().map(|x| if x == from { to.clone() } else { x }).collect();
                out.dedup();
                out
            })
        })?;
        Ok(Json(json!({ "ok": true, "changed": n })))
    })
    .await
}

async fn delete_group(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let name = b["name"].as_str().ok_or_else(|| bad("name"))?.to_string();
        let n = regroup(&a, &w, None, |_, _, v| {
            let g = groups_of(v);
            g.contains(&name).then(|| g.into_iter().filter(|x| *x != name).collect())
        })?;
        Ok(Json(json!({ "ok": true, "changed": n })))
    })
    .await
}

async fn group_members(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let name = b["name"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| bad("name"))?.to_string();
        let ids = |k: &str| b[k].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
        let (add, remove) = (ids("add"), ids("remove"));
        let n = regroup(&a, &w, None, |c, row, v| {
            let id = format!("{}/{row}", c.id());
            let g = groups_of(v);
            if add.contains(&id) && !g.contains(&name) {
                let mut g = g;
                g.push(name.clone());
                Some(g)
            } else if remove.contains(&id) && g.contains(&name) {
                Some(g.into_iter().filter(|x| *x != name).collect())
            } else {
                None
            }
        })?;
        Ok(Json(json!({ "ok": true, "changed": n })))
    })
    .await
}

// ---------- duplicates ----------

fn norm_name(v: &Value) -> String {
    let n = &v["name"];
    let s = |k: &str| n[k].as_str().unwrap_or("").trim().to_lowercase();
    let (g, f) = (s("given"), s("family"));
    if g.is_empty() || f.is_empty() { String::new() } else { format!("{g} {f}") }
}

/// Clusters of contacts that look like one person: the same name, an e-mail or a phone number.
fn clusters(all: &[Value]) -> Vec<(&'static str, Vec<usize>)> {
    let mut parent: Vec<usize> = (0..all.len()).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        if p[i] != i {
            let r = find(p, p[i]);
            p[i] = r;
        }
        p[i]
    }
    let mut reason: std::collections::HashMap<usize, &'static str> = Default::default();
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for (kind, keys) in [
        ("name", all.iter().map(|v| vec![norm_name(v)]).collect::<Vec<_>>()),
        ("email", all.iter().map(|v| v["emails"].as_array().into_iter().flatten().map(|e| e["value"].as_str().unwrap_or("").trim().to_lowercase()).collect()).collect()),
        ("phone", all.iter().map(|v| v["phones"].as_array().into_iter().flatten().map(|p| p["value"].as_str().unwrap_or("").chars().filter(char::is_ascii_digit).collect::<String>()).filter(|d| d.len() >= 7).map(|d| d[d.len() - 9.min(d.len())..].to_string()).collect()).collect()),
    ] {
        seen.clear();
        for (i, ks) in keys.iter().enumerate() {
            for k in ks.iter().filter(|k| !k.is_empty()) {
                match seen.get(&format!("{kind}:{k}")) {
                    Some(&j) => {
                        let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                        if ri != rj {
                            parent[ri] = rj;
                            reason.entry(rj).or_insert(kind);
                        }
                    }
                    None => {
                        seen.insert(format!("{kind}:{k}"), i);
                    }
                }
            }
        }
    }
    let mut by: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..all.len() {
        let r = find(&mut parent, i);
        by.entry(r).or_default().push(i);
    }
    by.into_iter().filter(|(_, m)| m.len() > 1).map(|(r, m)| (reason.get(&r).copied().unwrap_or("name"), m)).collect()
}

pub(crate) fn duplicates_op(a: &App, w: &Who) -> Result<Value> {
    let all = visible(a, w, None, None, false, None)?;
    let g: Vec<Value> = clusters(&all).into_iter().map(|(reason, m)| json!({ "reason": reason, "contacts": m.into_iter().map(|i| all[i].clone()).collect::<Vec<_>>() })).collect();
    Ok(json!({ "groups": g }))
}

async fn duplicates(State(app): St, Me(w): Me) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(duplicates_op(&a, &w)?))).await
}

async fn merge(State(app): St, Me(w): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(merge_op(&a, &w, &b, None)?))).await
}

pub(crate) fn merge_op(a: &App, w: &Who, b: &Value, actor: Option<&str>) -> Result<Value> {
    {
        if !w.write {
            return Err(not_yours());
        }
        let ids: Vec<String> = b["ids"].as_array().ok_or_else(|| bad("ids"))?.iter().filter_map(Value::as_str).map(str::to_string).collect();
        if ids.len() < 2 {
            return Err(bad("ids"));
        }
        let keep = b["keep"].as_str().map(str::to_string).unwrap_or_else(|| ids[0].clone());
        if !ids.contains(&keep) {
            return Err(bad("keep"));
        }
        let split = |id: &str| -> Result<(String, String, String)> {
            let mut it = id.splitn(3, '/');
            match (it.next(), it.next(), it.next()) {
                (Some(o), Some(s), Some(n)) => Ok((o.into(), s.into(), n.into())),
                _ => Err(bad("ids")),
            }
        };
        let (ko, ks, kn) = split(&keep)?;
        let base = load(&a, &w, &ko, &ks, &kn)?;
        if !base.coll.writable() {
            return Err(not_yours());
        }
        let mut others = Vec::new();
        let mut gone = Vec::new();
        for id in ids.iter().filter(|i| **i != keep) {
            let (o, s, n) = split(id)?;
            let l = load(&a, &w, &o, &s, &n)?;
            if !l.coll.writable() {
                return Err(not_yours());
            }
            others.push(model::to_json(&l.card));
            // a photo the kept card lacks comes along
            gone.push((l, n));
        }
        let mut card = base.card.clone();
        let merged = model::merge(&model::to_json(&card), &others);
        model::apply(&mut card, &merged_patch(&merged));
        if card.get("PHOTO").is_none()
            && let Some((l, _)) = gone.iter().find(|(l, _)| l.card.get("PHOTO").is_some())
            && let Some((m, bytes)) = model::photo_of(&l.card)
        {
            model::set_photo(&mut card, &m, &bytes);
        }
        model::set_actor(&mut card, actor);
        a.store.write(&base.coll, &kn, vcard::write(&card).as_bytes(), Some(Some(&base.etag)))?;
        for (l, n) in gone {
            a.store.remove(&l.coll, &n, None)?;
        }
        let l = load(a, w, &ko, &ks, &kn)?;
        Ok(shape_loaded(a, w, &l, &kn))
    }
}

/// The fields of a merged contact that `apply` takes.
fn merged_patch(v: &Value) -> Value {
    let mut o = serde_json::Map::new();
    for k in FIELDS {
        if let Some(x) = v.get(*k) {
            o.insert((*k).to_string(), x.clone());
        }
    }
    Value::Object(o)
}

// ---------- import and export ----------

fn download(body: String, mime: &str, name: &str) -> Response {
    let mut r = Response::new(Body::from(body));
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("text/plain")));
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let ext = if mime.starts_with("text/vcard") { "vcf" } else { "csv" };
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{safe}.{ext}\"")) {
        r.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    r
}

#[derive(Deserialize)]
struct FormatQ {
    format: Option<String>,
    book: Option<String>,
}

/// The cards as one vCard file's text (photos included).
pub(crate) fn vcard_text(a: &App, items: &[(Coll, String)]) -> Result<String> {
    let mut out = String::new();
    for (c, n) in items {
        if let Some((d, _)) = a.store.read(&c.owner, &c.slug, n)? {
            let card = vcard::parse(&String::from_utf8_lossy(&d)).unwrap_or_default();
            out.push_str(&vcard::write(&card));
        }
    }
    Ok(out)
}

/// The cards as a file: whole vCards (with photos) or Google's CSV.
fn export_cards(a: &App, w: &Who, items: &[(Coll, String)], format: &str, filename: &str) -> Result<Response> {
    match format {
        "csv" => {
            let mut v = Vec::new();
            for (c, n) in items {
                let l = load(a, w, &c.owner, &c.slug, n)?;
                v.push(model::to_json(&l.card));
            }
            Ok(download(crate::csv::export(&v), "text/csv; charset=utf-8", filename))
        }
        "vcard" | "vcf" => Ok(download(vcard_text(a, items)?, "text/vcard; charset=utf-8", filename)),
        _ => Err(bad("format")),
    }
}

async fn export_book(State(app): St, Me(w): Me, Path((owner, slug)): Path<(String, String)>, Query(q): Query<FormatQ>) -> R<Response> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        let items: Vec<(Coll, String)> = a.store.rows(&owner, &slug)?.into_iter().map(|r| (c.clone(), r.name)).collect();
        export_cards(&a, &w, &items, q.format.as_deref().unwrap_or("vcard"), &c.meta.name)
    })
    .await
}

async fn export_all(State(app): St, Me(w): Me, Query(q): Query<FormatQ>) -> R<Response> {
    let a = app.clone();
    blocking(move || {
        let mut items = Vec::new();
        for c in a.store.colls(&w)? {
            if q.book.as_deref().is_some_and(|b| b != c.id()) {
                continue;
            }
            for r in a.store.rows(&c.owner, &c.slug)? {
                items.push((c.clone(), r.name));
            }
        }
        export_cards(&a, &w, &items, q.format.as_deref().unwrap_or("vcard"), "contacts")
    })
    .await
}

async fn export_one(State(app): St, Me(w): Me, Path((owner, slug, name)): Path<(String, String, String)>, Query(q): Query<FormatQ>) -> R<Response> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        let l = load(&a, &w, &owner, &slug, &name)?;
        let dn = model::display_name(&model::to_json(&l.card), false);
        export_cards(&a, &w, &[(c, name)], q.format.as_deref().unwrap_or("vcard"), if dn.is_empty() { "contact" } else { &dn })
    })
    .await
}

async fn import(State(app): St, Me(w): Me, Path((owner, slug)): Path<(String, String)>, Query(q): Query<FormatQ>, body: Bytes) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(import_op(&a, &w, &owner, &slug, q.format.as_deref().unwrap_or("auto"), &String::from_utf8_lossy(&body), None)?))).await
}

/// Reads vCards (or Google's or Outlook's CSV) into a book: how many were new, replaced (the same
/// UID) or skipped.
pub(crate) fn import_op(a: &App, w: &Who, owner: &str, slug: &str, format: &str, text: &str, actor: Option<&str>) -> Result<Value> {
    {
        let c = a.store.coll(w, owner, slug)?;
        if !c.writable() || !w.write {
            return Err(not_yours());
        }
        let is_vcard = match format {
            "vcard" | "vcf" => true,
            "google" | "outlook" => false,
            _ => text.trim_start_matches('\u{feff}').trim_start().to_ascii_uppercase().starts_with("BEGIN:VCARD"),
        };
        let (mut imported, mut merged, mut skipped) = (0, 0, 0);
        let mut cards: Vec<Card> = Vec::new();
        if is_vcard {
            let all = vcard::parse_all(&text);
            skipped += text.to_ascii_uppercase().matches("BEGIN:VCARD").count().saturating_sub(all.len());
            cards = all;
        } else {
            let want = match format {
                "google" => Some(crate::csv::Format::Google),
                "outlook" => Some(crate::csv::Format::Outlook),
                _ => None,
            };
            let rows = crate::csv::import(&text, want).ok_or_else(|| bad("file"))?;
            for r in rows {
                cards.push(model::new_card(&r));
            }
        }
        for mut card in cards {
            if card.lines.is_empty() {
                skipped += 1;
                continue;
            }
            model::finish(&mut card);
            model::set_actor(&mut card, actor);
            if c.family() {
                model::set_creator(&mut card, &w.sub);
            }
            let uid = card.uid().unwrap_or_else(store::random_id);
            // the same UID in this book: replaced (counted as merged), else a new file
            let name = match a.store.row_by_uid(&c.owner, &c.slug, &uid)? {
                Some(n) => {
                    merged += 1;
                    n
                }
                None => {
                    imported += 1;
                    if store::safe_name(&uid) { uid.clone() } else { store::random_id() }
                }
            };
            if card.get("PHOTO").is_some_and(|p| p.value.len() > 12 << 20) {
                card.remove(&["PHOTO"]);
            }
            a.store.write(&c, &name, vcard::write(&card).as_bytes(), None)?;
        }
        crate::notify::duplicates_found(a, w, None);
        Ok(json!({ "imported": imported, "merged": merged, "skipped": skipped }))
    }
}

// ---------- search across the apps ----------

#[derive(Deserialize)]
struct SearchQ {
    q: Option<String>,
    limit: Option<usize>,
}

pub(crate) fn search_op(a: &App, w: &Who, text: &str, limit: usize) -> Result<Value> {
    let text = text.trim();
    let limit = limit.clamp(1, 100);
    let mut items = Vec::new();
    if text.chars().count() >= 2 {
        for v in visible(a, w, None, None, false, Some(text))?.into_iter().take(limit) {
            let id = v["id"].as_str().unwrap_or("").to_string();
            let sub = [v["company"].as_str().unwrap_or(""), v["emails"][0]["value"].as_str().unwrap_or(""), v["phones"][0]["value"].as_str().unwrap_or("")].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
            items.push(json!({ "id": id, "title": v["displayName"], "subtitle": sub, "kind": "contact", "url": format!("/contact/{id}") }));
        }
    }
    Ok(json!({ "app": "contacts", "items": items }))
}

async fn search(State(app): St, Me(w): Me, Query(q): Query<SearchQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || Ok(Json(search_op(&a, &w, q.q.as_deref().unwrap_or(""), q.limit.unwrap_or(20))?))).await
}

// ---------- for the stack's other apps ----------

#[derive(Deserialize)]
struct BirthdayQ {
    sub: String,
    username: String,
}

/// Calendar asks for a person's contacts' birthdays (the service network only; `guard`).
async fn birthdays(State(app): St, Query(q): Query<BirthdayQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        if !store::safe_user(&q.username) || q.username == FAMILY {
            return Err(bad("username"));
        }
        let w = Who { sub: q.sub, username: q.username, name: String::new(), own: true, write: false };
        let mut out = Vec::new();
        for c in a.store.colls(&w)? {
            for r in a.store.rows(&c.owner, &c.slug)? {
                let v: Value = serde_json::from_str(&r.json).unwrap_or_default();
                let Some(d) = v["birthday"].as_str() else { continue };
                let name = model::display_name(&v, false);
                if !name.is_empty() {
                    out.push(json!({ "uid": v["uid"], "name": name, "date": d }));
                }
            }
        }
        Ok(Json(json!({ "birthdays": out })))
    })
    .await
}

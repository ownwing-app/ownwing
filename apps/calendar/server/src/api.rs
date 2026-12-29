//! The routes (packages/contracts/calendar/README.md): sign-in like Files, the JSON API for the web and the
//! phones, and CalDAV at `/dav` for the phones' and computers' own apps (`packages/crates/dav`).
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
use chrono::{Datelike, Duration, NaiveDate, Utc};
use ownwing::i18n::{self, Messages};
use ownwing::signin::{self, Fresh, Pending, SignIn};
use ownwing::token::{MemorySpent, OwnWingEvent};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::config::{Config, authority};
use crate::davstore::DavStore;
use crate::ical::{self, Comp, When};
use crate::lang::t;
use crate::model::{self, Ids};
use crate::session::{self, Person, Sessions};
use crate::store::{self, Coll, FAMILY, Refusal, Role, Store, Who, refuse};

/// Birthdays come from Contacts (`tools/agent/design/workspace.md` § 5; `contacts.rs`): anything that
/// can name people's birthdays for someone.
pub trait Birthdays: Send + Sync {
    /// (name, birth date; the year 1604 when it isn't known, as iOS writes it)
    fn birthdays(&self, who: &Who) -> Vec<(String, NaiveDate)>;
}

/// No Contacts: no birthdays (the tests).
pub struct NoBirthdays;
impl Birthdays for NoBirthdays {
    fn birthdays(&self, _: &Who) -> Vec<(String, NaiveDate)> {
        vec![]
    }
}

/// Which of the two apps a request is for (by its host).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Calendar,
    Reminders,
}

impl Which {
    pub fn id(self) -> &'static str {
        match self {
            Which::Calendar => "calendar",
            Which::Reminders => "reminders",
        }
    }
}

pub struct App {
    pub cfg: Config,
    pub store: Arc<Store>,
    pub sessions: Sessions,
    pub i18n: Arc<Messages>,
    calendar: SignIn,
    reminders: SignIn,
    spent: Arc<MemorySpent>,
    pub dav: dav::Dav<DavStore>,
    pub dav_auth: Box<dyn dav::Authenticator>,
    pub birthdays: Box<dyn Birthdays>,
    /// what the MCP server's agents watch (resources/subscribe)
    pub subs: Arc<ownwing::mcp::Subscriptions>,
    /// the proxy in front: X-Real-IP is believed from it only (`stack::proxy`, in front of every route)
    pub proxy: Arc<stack::Proxy>,
    /// OwnWing's notifications: posted into, and relayed to the Notifications page (`notify.rs`)
    pub notifier: stack::Notifier,
}

impl App {
    pub fn new(cfg: Config, dav_auth: Box<dyn dav::Authenticator>, birthdays: Box<dyn Birthdays>) -> Result<Arc<Self>> {
        Self::with_vars(cfg, dav_auth, birthdays, |k| std::env::var(k).ok())
    }

    /// As [`App::new`], reading OwnWing's variables (`OWNWING_ID_PUBLIC_KEY`, …) from `var`.
    pub fn with_vars(cfg: Config, dav_auth: Box<dyn dav::Authenticator>, birthdays: Box<dyn Birthdays>, var: impl Fn(&str) -> Option<String>) -> Result<Arc<Self>> {
        Self::build(cfg, dav_auth, birthdays, var, stack::Notifier::from_env())
    }

    /// As [`App::with_vars`], posting notifications through `notifier`.
    pub fn build(cfg: Config, dav_auth: Box<dyn dav::Authenticator>, birthdays: Box<dyn Birthdays>, var: impl Fn(&str) -> Option<String>, notifier: stack::Notifier) -> Result<Arc<Self>> {
        let store = Arc::new(Store::open(&cfg.users_root, &cfg.data)?);
        let sessions = Sessions::open(&cfg.data.join("sessions.db"))?;
        let spent = Arc::new(MemorySpent::default());
        let calendar = SignIn::new(signin::Config::from_vars("calendar", &cfg.calendar_url, &var)).with_spent(spent.clone());
        let reminders = SignIn::new(signin::Config::from_vars("reminders", &cfg.reminders_url, &var)).with_spent(spent.clone());
        let i18n = Arc::new(i18n::load_or_empty(&cfg.locales));
        let proxy = Arc::new(stack::Proxy::new(&var(stack::proxy::ENV).unwrap_or_default()));
        let dav = dav::Dav::new(DavStore(store.clone()), "/dav", dav::Flavor::CalDav);
        Ok(Arc::new(App { cfg, store, sessions, i18n, calendar, reminders, spent, dav, dav_auth, birthdays, subs: Default::default(), proxy, notifier }))
    }

    pub fn which(&self, h: &HeaderMap) -> Which {
        let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
        if host.eq_ignore_ascii_case(authority(&self.cfg.reminders_url)) || host.starts_with("reminders.") { Which::Reminders } else { Which::Calendar }
    }

    fn signin(&self, w: Which) -> &SignIn {
        match w {
            Which::Calendar => &self.calendar,
            Which::Reminders => &self.reminders,
        }
    }

    fn public_url(&self, w: Which) -> &str {
        match w {
            Which::Calendar => &self.cfg.calendar_url,
            Which::Reminders => &self.cfg.reminders_url,
        }
    }

    /// The person a service call from OwnWing is about, and which app it names (packages/contracts/workspace
    /// § A service call): an event token whose `evt` is `evt`, in the `X-OwnWing-Service` header.
    pub fn service_caller(&self, h: &HeaderMap, evt: &str) -> R<(String, Which)> {
        let refused = || ApiError(StatusCode::UNAUTHORIZED, t("calendar.err.service_only", "Only OwnWing can ask this.", &[]));
        let token = h.get(crate::service::HEADER).and_then(|v| v.to_str().ok()).map(str::trim).filter(|t| !t.is_empty()).ok_or_else(refused)?;
        let now = session::now();
        for (s, which) in [(&self.calendar, Which::Calendar), (&self.reminders, Which::Reminders)] {
            let Some(k) = s.key() else { continue };
            if let Ok(e) = ownwing::verify_event(k, &s.config.issuer, &s.config.client_id, token, now, self.spent.as_ref()) {
                if e.evt != evt {
                    tracing::warn!("OwnWing service call refused: a token for {:?}, not {evt:?}", e.evt);
                    return Err(refused());
                }
                return Ok((e.sub, which));
            }
        }
        Err(refused())
    }

    /// An agent's token (the gateway's exchange: `aud` calendar or reminders, `act`, `access`): the
    /// context, and which of the two apps it is for.
    pub fn agent_caller(&self, token: &str, now: i64) -> Result<(ownwing::agent::AgentContext, Which), &'static str> {
        let mut last = "OwnWing is not configured";
        for (s, which) in [(&self.calendar, Which::Calendar), (&self.reminders, Which::Reminders)] {
            let Some(k) = s.key() else { continue };
            match ownwing::agent::verify_agent_token(k, &s.config.issuer, &s.config.client_id, token, now) {
                Ok(c) => return Ok((c, which)),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn language(&self, h: &HeaderMap) -> &'static str {
        let own = session::token_of(h).and_then(|t| self.sessions.person(&t)).and_then(|p| self.sessions.locale(&p.sub));
        let accept = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).map(i18n::accept_language).unwrap_or_default();
        self.i18n.negotiate(own.as_deref(), &accept)
    }

    /// Subscriptions fetched again every `CALENDAR_SUBSCRIPTION_MINUTES`.
    pub async fn housekeeping(self: Arc<Self>) {
        let every = std::time::Duration::from_secs(self.cfg.subscription_minutes * 60);
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            let app = self.clone();
            let _ = tokio::task::spawn_blocking(move || crate::subs::refresh_due(&app.store, every)).await;
        }
    }
}

// ---------- errors ----------

pub struct ApiError(StatusCode, String);

impl ApiError {
    pub fn new(status: StatusCode, msg: String) -> Self {
        ApiError(status, msg)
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
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("calendar.err.server", "Something went wrong on the server.", &[]))
    }
}

pub(crate) type R<T> = Result<T, ApiError>;
pub(crate) type St = State<Arc<App>>;

pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(crate::lang::carry(f)).await.map_err(|e| ApiError::from(anyhow!("task: {e}")))?.map_err(ApiError::from)
}

pub(crate) fn bad(field: &str) -> anyhow::Error {
    refuse(400, t("calendar.err.bad_field", "This can't be saved: check {field}.", &[("field", field.into())]))
}

pub(crate) fn not_yours() -> anyhow::Error {
    refuse(403, t("calendar.err.not_yours", "You can't change this.", &[]))
}

pub(crate) fn not_found() -> anyhow::Error {
    refuse(404, t("calendar.err.not_found", "That isn't here any more.", &[]))
}

// ---------- who is asking ----------

pub struct Me(pub Who, pub Which);

impl FromRequestParts<Arc<App>> for Me {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> Result<Self, Self::Rejection> {
        let p = session::token_of(&parts.headers)
            .and_then(|t| app.sessions.person(&t))
            .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, t("calendar.err.sign_in", "Sign in first.", &[])))?;
        let w = who_of(&p);
        if !w.own && !p.can("shared") {
            return Err(ApiError(StatusCode::FORBIDDEN, t("calendar.err.no_role", "Your OwnWing role doesn't include calendars.", &[])));
        }
        let which = app.which(&parts.headers);
        let (store, w2) = (app.store.clone(), w.clone());
        blocking(move || {
            store.seen(&w2)?;
            store.ensure_defaults(&w2)
        })
        .await?;
        Ok(Me(w, which))
    }
}

fn who_of(p: &Person) -> Who {
    Who { sub: p.sub.clone(), username: p.username.clone(), name: p.name.clone(), own: p.can("calendar") || p.can("reminders"), write: true }
}

// ---------- the router ----------

pub fn router(app: Arc<App>) -> Router {
    let api = Router::new()
        .route("/api/me", get(me))
        .route("/api/people", get(people))
        .route("/api/settings", get(settings).put(save_settings))
        .route("/api/calendars", get(calendars).post(new_calendar))
        .route("/api/calendars/{id}", axum::routing::patch(change_virtual))
        .route("/api/calendars/{owner}/{slug}", axum::routing::patch(change_calendar).delete(delete_calendar))
        .route("/api/calendars/{owner}/{slug}/grants", put(set_grants))
        .route("/api/calendars/{owner}/{slug}/export", get(export))
        .route("/api/calendars/{owner}/{slug}/import", post(import).layer(DefaultBodyLimit::max(50 << 20)))
        .route("/api/calendars/{owner}/{slug}/refresh", post(refresh))
        .route("/api/subscriptions", post(subscribe))
        .route("/api/events", get(events).post(new_event))
        .route("/api/events/{owner}/{slug}/{name}", get(event).patch(change_event).delete(delete_event))
        .route("/api/invitations", get(invitations))
        .route("/api/invitations/{owner}/{slug}/{name}", post(answer))
        .route("/api/freebusy", get(freebusy))
        .route("/api/holidays", get(holidays))
        .route("/api/countries", get(countries))
        .route("/api/reminders", get(reminders).post(new_reminder))
        .route("/api/reminders/counts", get(counts))
        .route("/api/reminders/reorder", post(reorder_reminders))
        .route("/api/reminders/{owner}/{slug}/{name}", axum::routing::patch(change_reminder).delete(delete_reminder))
        .route("/api/search", get(search))
        .route("/api/today", get(today))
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
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .layer(middleware::from_fn_with_state(app.clone(), crate::lang::layer));
    let web = tower_http::services::ServeDir::new(&app.cfg.web)
        .precompressed_gzip()
        .fallback(tower_http::services::ServeFile::new(app.cfg.web.join("index.html")).precompressed_gzip());
    let dav = Router::new().route("/dav", axum::routing::any(dav)).route("/dav/", axum::routing::any(dav)).route("/dav/{*rest}", axum::routing::any(dav)).route("/.well-known/{kind}", axum::routing::any(well_known));
    // Calendar's and Reminders' own MCP server, for the gateway only (the proxy refuses /mcp on every
    // host): its own sign-in, an agent's exchanged token (crate::mcp)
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
/// app's own Origin), like Files' `X-Files`.
async fn guard(State(app): St, req: Request, next: Next) -> Response {
    let m = req.method();
    let p = req.uri().path();
    let exempt = p == "/api/auth/phone" || p == "/auth/events" || p == "/api/export" || p == "/api/erase" || p == "/mcp" || !(p.starts_with("/api/") || p.starts_with("/auth/"));
    if !exempt && !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS) {
        let h = req.headers();
        if h.get("x-calendar").and_then(|v| v.to_str().ok()) != Some("1") {
            return ApiError(StatusCode::FORBIDDEN, "Missing X-Calendar header.".into()).into_response();
        }
        if let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
            let ok = o == app.cfg.calendar_url || o == app.cfg.reminders_url || (app.cfg.insecure_dev() && h.get(header::HOST).and_then(|v| v.to_str().ok()).is_some_and(|host| o == format!("http://{host}")));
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
    if !dav {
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

// ---------- CalDAV ----------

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
    let Ok(body) = axum::body::to_bytes(body, 10 << 20).await else { return StatusCode::PAYLOAD_TOO_LARGE.into_response() };
    let a = app.clone();
    let out = tokio::task::spawn_blocking(move || {
        let realm = if a.which(&parts.headers) == Which::Reminders { "OwnWing Reminders" } else { "OwnWing Calendar" };
        let p = match dav::authenticate_from(a.dav_auth.as_ref(), &parts.headers, realm, addr.as_deref()) {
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

async fn login(State(app): St, headers: HeaderMap, Query(q): Query<LoginQ>) -> Response {
    let s = app.signin(app.which(&headers));
    if s.key().is_none() {
        return ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("calendar.err.not_set_up", "This server isn't connected to OwnWing yet. Whoever runs it can finish the setup.", &[])).into_response();
    }
    let p = Pending::new(signin::safe_next(q.next.as_deref()));
    let fresh = Fresh::of(q.prompt.as_deref(), q.max_age.as_deref());
    found(&s.authorize_url(&p, &fresh), &[session::state_cookie(&p.cookie_value(), app.cfg.secure_cookies)])
}

async fn account(State(app): St) -> Response {
    found(&format!("{}/account", app.calendar.config.url), &[])
}

async fn apps(State(app): St) -> Response {
    found(&format!("{}/", app.calendar.config.url), &[])
}

async fn ownwing_logout(State(app): St, headers: HeaderMap) -> Response {
    let w = app.which(&headers);
    let s = app.signin(w);
    let back = format!("{}/", app.public_url(w));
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
    let username = c.usr.clone().filter(|u| store::safe_user(u) && u != FAMILY).ok_or_else(|| ApiError(StatusCode::INTERNAL_SERVER_ERROR, t("calendar.err.no_username", "OwnWing didn't say who you are (no username).", &[])))?;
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
    let which = app.which(&headers);
    let s = app.signin(which);
    let Some(p) = session::cookie(&headers, session::STATE_COOKIE).and_then(|c| Pending::from_cookie(&c)) else {
        return fail(StatusCode::BAD_REQUEST, t("calendar.err.expired", "This sign-in expired: start again.", &[]));
    };
    if !p.same_state(q.state.as_deref()) {
        return fail(StatusCode::BAD_REQUEST, t("calendar.err.expired", "This sign-in expired: start again.", &[]));
    }
    if q.iss.as_deref() != Some(s.config.issuer.as_str()) {
        return fail(StatusCode::BAD_REQUEST, t("calendar.err.untrusted", "This sign-in's answer didn't come from your OwnWing server.", &[]));
    }
    let next = signin::safe_next(Some(&p.next)).to_string();
    if let Some(e) = q.error.as_deref() {
        if INTERACTION.contains(&e) {
            return clear(found(&format!("/auth/login?next={}", enc(&next)), &[]));
        }
        return fail(StatusCode::FORBIDDEN, t("calendar.err.denied", "OwnWing didn't sign you in. Ask whoever runs your server if you should have this app.", &[]));
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else { return fail(StatusCode::BAD_REQUEST, t("calendar.err.expired", "This sign-in expired: start again.", &[])) };
    let a = app.clone();
    let claims = match tokio::task::spawn_blocking(move || a.signin(which).finish(&code, &p, session::now())).await {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            tracing::warn!("sign-in refused: {e:?}");
            return fail(StatusCode::UNAUTHORIZED, t("calendar.err.refused", "OwnWing's answer couldn't be verified. Try again.", &[]));
        }
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, t("calendar.err.server", "Something went wrong on the server.", &[])),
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
    let s = app.signin(app.which(&headers));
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

/// OwnWing's events for either client: revoke ends the person's sessions, prefs keeps their
/// light or dark and language.
async fn ownwing_event(State(app): St, Json(b): Json<Value>) -> R<Json<Value>> {
    let tok = b["token"].as_str().ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "token".into()))?;
    let now = session::now();
    let mut ev = Err("not set up");
    for s in [&app.calendar, &app.reminders] {
        if let Some(k) = s.key() {
            ev = ownwing::verify_event(k, &s.config.issuer, &s.config.client_id, tok, now, app.spent.as_ref());
            if ev.is_ok() {
                break;
            }
        }
    }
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

async fn me(State(app): St, headers: HeaderMap, Me(w, which): Me) -> R<Json<Value>> {
    let theme = app.sessions.theme(&w.sub);
    let locale = app.sessions.locale(&w.sub);
    let p = session::token_of(&headers).and_then(|t| app.sessions.person(&t)).ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "".into()))?;
    let settings = app.store.settings(&w.sub);
    Ok(Json(json!({
        "person": p, "scopes": p.scopes, "app": which.id(), "theme": theme, "locale": locale,
        "dav": { "url": format!("{}/dav/", app.public_url(which)), "username": w.username },
        "settings": settings,
    })))
}

async fn people(State(app): St, _m: Me) -> R<Json<Value>> {
    let ps = app.store.people()?;
    Ok(Json(json!({ "people": ps.into_iter().map(|(sub, username, name)| json!({ "sub": sub, "username": username, "name": name })).collect::<Vec<_>>() })))
}

async fn settings(State(app): St, Me(w, _): Me) -> Json<Value> {
    Json(app.store.settings(&w.sub))
}

async fn save_settings(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let mut s = app.store.settings(&w.sub);
    if let Some(h) = b.get("holidays") {
        match h {
            Value::Null => s["holidays"] = Value::Null,
            Value::String(c) if crate::holidays::COUNTRIES.contains(&c.as_str()) => s["holidays"] = json!(c),
            _ => return Err(bad("holidays").into()),
        }
    }
    if let Some(v) = b.get("birthdays") {
        s["birthdays"] = json!(v.as_bool().ok_or_else(|| ApiError::from(bad("birthdays")))?);
    }
    if let Some(v) = b.get("weekStart") {
        match v {
            Value::Null => s["weekStart"] = Value::Null,
            v if v.as_u64().is_some_and(|n| n <= 6) => s["weekStart"] = v.clone(),
            _ => return Err(bad("weekStart").into()),
        }
    }
    app.store.save_settings(&w.sub, &s)?;
    Ok(Json(s))
}

// ---------- calendars ----------

fn owner_json(app: &App, owner: &str) -> Value {
    if owner == FAMILY {
        return json!({ "sub": "", "username": FAMILY, "name": t("calendar.family", "Family", &[]) });
    }
    let (sub, name) = app.store.person_by_username(owner).unwrap_or_default();
    json!({ "sub": sub, "username": owner, "name": if name.is_empty() { owner.to_string() } else { name } })
}

fn coll_json(app: &App, w: &Who, c: &Coll, hidden: &[String]) -> Value {
    let grants = if c.role == Role::Owner {
        app.store.grants(&c.owner, &c.slug).unwrap_or_default().into_iter().map(|(k, s, r)| json!({ "grantee": { "kind": k, "sub": s }, "role": r })).collect()
    } else {
        vec![]
    };
    let source = if c.meta.source == "subscription" { "subscription" } else if c.family() { "family" } else { "local" };
    let _ = w;
    json!({
        "id": c.id(), "owner": owner_json(app, &c.owner), "slug": c.slug, "name": c.meta.name, "color": c.meta.color,
        "kind": c.meta.kind, "icon": c.meta.icon, "source": source,
        "role": match c.role { Role::Owner => "owner", Role::Editor => "editor", Role::Viewer => "viewer" },
        "readonly": !c.writable(), "hidden": hidden.contains(&c.id()), "family": c.family(), "url": c.meta.url,
        "grants": grants, "ctag": c.rev.to_string(), "count": c.count,
    })
}

fn virtual_calendars(app: &App, w: &Who, hidden: &[String]) -> Vec<Value> {
    let s = app.store.settings(&w.sub);
    let me = json!({ "sub": w.sub, "username": w.username, "name": w.name });
    let mut v = Vec::new();
    if let Some(cc) = s["holidays"].as_str() {
        v.push(json!({ "id": "_holidays", "owner": me, "slug": "_holidays", "name": t("calendar.holidays_in", "Holidays in {country}", &[("country", crate::holidays::country_name(cc).into())]),
            "color": "#8fa9cc", "kind": "events", "icon": null, "source": "holidays", "role": "viewer", "readonly": true, "hidden": hidden.iter().any(|h| h == "_holidays"),
            "family": false, "url": null, "grants": [], "ctag": cc, "count": 0 }));
    }
    if s["birthdays"].as_bool().unwrap_or(true) {
        v.push(json!({ "id": "_birthdays", "owner": me, "slug": "_birthdays", "name": t("calendar.birthdays", "Birthdays", &[]), "color": "#ff7fa8", "kind": "events", "icon": null,
            "source": "birthdays", "role": "viewer", "readonly": true, "hidden": hidden.iter().any(|h| h == "_birthdays"), "family": false, "url": null, "grants": [], "ctag": "0", "count": 0 }));
    }
    v
}

async fn calendars(State(app): St, Me(w, _): Me) -> R<Json<Value>> {
    let a = app.clone();
    let v = blocking(move || calendars_op(&a, &w))
    .await?;
    Ok(Json(json!({ "calendars": v })))
}

fn color_ok(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

async fn new_calendar(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let name = b["name"].as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= 100).ok_or_else(|| bad("name"))?;
        let color = b["color"].as_str().filter(|c| color_ok(c)).unwrap_or("#ff6152").to_ascii_lowercase();
        let kind = match b["kind"].as_str().unwrap_or("events") {
            k @ ("events" | "reminders") => k,
            _ => return Err(bad("kind")),
        };
        let meta = store::Meta { name: name.into(), color, kind: kind.into(), icon: b["icon"].as_str().map(str::to_string), source: "local".into(), ..Default::default() };
        let c = a.store.create_coll(&w, b["family"].as_bool().unwrap_or(false), None, meta)?;
        Ok(Json(coll_json(&a, &w, &c, &[])))
    })
    .await
}

async fn change_calendar(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        if let Some(h) = b["hidden"].as_bool() {
            a.store.set_hidden(&w, &owner, &slug, h)?;
        }
        let edits = b.get("name").is_some() || b.get("color").is_some() || b.get("icon").is_some();
        if edits {
            if c.role < Role::Editor || !w.own {
                return Err(not_yours());
            }
            let name = match b.get("name") {
                Some(n) => Some(n.as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= 100).ok_or_else(|| bad("name"))?.to_string()),
                None => None,
            };
            let color = match b.get("color") {
                Some(c) => Some(c.as_str().filter(|c| color_ok(c)).ok_or_else(|| bad("color"))?.to_ascii_lowercase()),
                None => None,
            };
            a.store.update_meta(&c, |m| {
                if let Some(n) = name {
                    m.name = n;
                }
                if let Some(c) = color {
                    m.color = c;
                }
                if let Some(i) = b.get("icon") {
                    m.icon = i.as_str().map(str::to_string);
                }
            })?;
        }
        let c = a.store.coll(&w, &owner, &slug)?;
        let hidden = a.store.hidden(&w)?;
        Ok(Json(coll_json(&a, &w, &c, &hidden)))
    })
    .await
}

/// Holidays and Birthdays (made on the fly): only shown or hidden.
async fn change_virtual(State(app): St, Me(w, _): Me, Path(id): Path<String>, Json(b): Json<Value>) -> R<Json<Value>> {
    if id != "_holidays" && id != "_birthdays" {
        return Err(not_found().into());
    }
    let a = app.clone();
    blocking(move || {
        if let Some(h) = b["hidden"].as_bool() {
            a.store.set_hidden(&w, &id, "", h)?;
        }
        let hidden = a.store.hidden(&w)?;
        virtual_calendars(&a, &w, &hidden).into_iter().find(|c| c["id"] == id.as_str()).map(Json).ok_or_else(not_found)
    })
    .await
}

async fn delete_calendar(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        match c.role {
            Role::Owner => a.store.delete_coll(&c)?,
            Role::Editor if c.family() && w.own => a.store.delete_coll(&c)?,
            _ => a.store.leave(&w, &owner, &slug)?,
        }
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

async fn set_grants(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || set_grants_op(&a, &w, &owner, &slug, &b))
    .await
}

async fn export(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>) -> R<Response> {
    let a = app.clone();
    let (name, body) = blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        Ok((c.meta.name.clone(), crate::service::collection_ics(&a, &c)?))
    })
    .await?;
    let file: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    Ok((
        [(header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}.ics\"", file.trim()))],
        body,
    )
        .into_response())
}

async fn import(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>, body: Bytes) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || import_op(&a, &w, &owner, &slug, &body))
    .await
}

async fn subscribe(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || subscribe_op(&a, &w, &b))
    .await
}

async fn refresh(State(app): St, Me(w, _): Me, Path((owner, slug)): Path<(String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let c = a.store.coll(&w, &owner, &slug)?;
        if c.meta.source != "subscription" || c.role != Role::Owner {
            return Err(not_yours());
        }
        crate::subs::refresh_one(&a.store, &c).map_err(|e| {
            tracing::warn!("subscription {}/{}: {e:#}", c.owner, c.slug);
            match e.downcast_ref::<crate::subs::FetchError>() {
                Some(f) => refuse(502, t("calendar.err.fetch", "That calendar couldn't be read: {why}", &[("why", f.reason().into())])),
                None => refuse(502, t("calendar.err.not_ics", "That file isn't a calendar (.ics).", &[])),
            }
        })?;
        let c = a.store.coll(&w, &owner, &slug)?;
        Ok(Json(coll_json(&a, &w, &c, &a.store.hidden(&w)?)))
    })
    .await
}

// ---------- events ----------

#[derive(Deserialize)]
pub(crate) struct RangeQ {
    pub from: Option<String>,
    pub to: Option<String>,
    pub calendars: Option<String>,
}

fn ids<'a>(cal: &'a str, name: &'a str, etag: &'a str, readonly: bool, me: &'a str) -> Ids<'a> {
    Ids { calendar: cal, name, etag, readonly, me }
}

/// The occurrences of one collection's events in a range.
fn coll_events(a: &App, w: &Who, c: &Coll, from: chrono::DateTime<Utc>, to: chrono::DateTime<Utc>, out: &mut Vec<Value>) -> Result<()> {
    let id = c.id();
    for r in a.store.rows(&c.owner, &c.slug, Some((from.timestamp_millis(), to.timestamp_millis())))? {
        if r.comp != "VEVENT" {
            continue;
        }
        let Some((data, etag)) = a.store.read(&c.owner, &c.slug, &r.name)? else { continue };
        let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
        let master = model::parts(&cal).master;
        for o in model::occurrences(&cal, from, to) {
            out.push(model::event_json(&ids(&id, &r.name, &etag, !c.writable(), &w.sub), &o, master));
        }
    }
    Ok(())
}

fn holiday_events(w: &Who, settings: &Value, from: chrono::DateTime<Utc>, to: chrono::DateTime<Utc>, out: &mut Vec<Value>) {
    let Some(cc) = settings["holidays"].as_str() else { return };
    for y in from.year()..=to.year() {
        for (d, name) in crate::holidays::holidays(cc, y) {
            let s = When::Date(d);
            if s.utc() >= to || s.utc() + Duration::days(1) <= from {
                continue;
            }
            let key = d.format("%Y-%m-%d").to_string();
            out.push(json!({
                "id": format!("_holidays/{key}"), "uid": format!("{}-{key}", cc.to_ascii_lowercase()), "calendar": "_holidays", "title": name,
                "start": key, "end": (d + Duration::days(1)).format("%Y-%m-%d").to_string(), "allDay": true, "timeZone": null,
                "location": "", "notes": "", "url": "", "repeat": null, "rrule": null, "occurrence": null, "exdates": [], "alerts": [], "organizer": null,
                "attendees": [], "myStatus": null, "busy": false, "readonly": true, "etag": format!("\"{cc}\""), "created": null, "updated": null,
            }));
        }
    }
    let _ = w;
}

fn birthday_events(a: &App, w: &Who, settings: &Value, from: chrono::DateTime<Utc>, to: chrono::DateTime<Utc>, out: &mut Vec<Value>) {
    if !settings["birthdays"].as_bool().unwrap_or(true) {
        return;
    }
    for (i, (name, born)) in a.birthdays.birthdays(w).into_iter().enumerate() {
        for y in from.year()..=to.year() {
            let Some(d) = NaiveDate::from_ymd_opt(y, born.month(), born.day()).or_else(|| NaiveDate::from_ymd_opt(y, 3, 1)) else { continue };
            let s = When::Date(d);
            if s.utc() >= to || s.utc() + Duration::days(1) <= from {
                continue;
            }
            let key = d.format("%Y-%m-%d").to_string();
            let title = if born.year() > 1604 && y > born.year() {
                t("calendar.birthday_age", "{name}'s birthday ({age})", &[("name", name.as_str().into()), ("age", (y - born.year()).into())])
            } else {
                t("calendar.birthday", "{name}'s birthday", &[("name", name.as_str().into())])
            };
            out.push(json!({
                "id": format!("_birthdays/{i}-{key}"), "uid": format!("birthday-{i}"), "calendar": "_birthdays", "title": title,
                "start": key, "end": (d + Duration::days(1)).format("%Y-%m-%d").to_string(), "allDay": true, "timeZone": null,
                "location": "", "notes": "", "url": "", "repeat": null, "rrule": "FREQ=YEARLY", "occurrence": key, "exdates": [], "alerts": [], "organizer": null,
                "attendees": [], "myStatus": null, "busy": false, "readonly": true, "etag": "\"0\"", "created": null, "updated": null,
            }));
        }
    }
}

pub(crate) fn range_of(q: &RangeQ) -> Result<(chrono::DateTime<Utc>, chrono::DateTime<Utc>)> {
    let from = q.from.as_deref().map(|s| model::api_instant(s).ok_or_else(|| bad("from"))).transpose()?.unwrap_or_else(|| Utc::now() - Duration::days(7));
    let to = q.to.as_deref().map(|s| model::api_instant(s).ok_or_else(|| bad("to"))).transpose()?.unwrap_or(from + Duration::days(42));
    if to <= from || to - from > Duration::days(400 * 3) {
        return Err(bad("to"));
    }
    Ok((from, to))
}

async fn events(State(app): St, Me(w, _): Me, Query(q): Query<RangeQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || events_op(&a, &w, q))
    .await
}

/// A collection and one of its files, parsed.
pub(crate) fn load(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<(Coll, Vec<Comp>, String)> {
    let c = a.store.coll(w, owner, slug)?;
    let (data, etag) = a.store.read(owner, slug, name)?.ok_or_else(not_found)?;
    let cal = ical::parse(&String::from_utf8_lossy(&data)).map_err(|_| not_found())?;
    Ok((c, cal, etag))
}

fn series_json(c: &Coll, w: &Who, name: &str, etag: &str, cal: &[Comp]) -> Result<Value> {
    let m = model::parts(cal).master.ok_or_else(not_found)?;
    let (s, e) = model::span(m).ok_or_else(not_found)?;
    let o = model::Occ { comp: m, recurrence: None, start: s, end: e };
    Ok(model::event_json(&ids(&c.id(), name, etag, !c.writable(), &w.sub), &o, None))
}

async fn event(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || event_op(&a, &w, &owner, &slug, &name))
    .await
}

pub(crate) fn people_fn(a: &App) -> impl Fn(&str) -> Option<String> + '_ {
    |s: &str| a.store.person_by_sub(s).map(|(u, n)| if n.is_empty() { u } else { n })
}

fn writable(a: &App, w: &Who, id: &str, kind: &str) -> Result<Coll> {
    let (o, s) = id.split_once('/').ok_or_else(|| bad("calendar"))?;
    let c = a.store.coll(w, o, s)?;
    if !c.writable() || c.meta.kind != kind {
        return Err(not_yours());
    }
    Ok(c)
}

async fn new_event(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || new_event_op(&a, &w, &b, None))
    .await
}

/// The occurrence an API time names, in the series' own form (a date, or a time in its zone).
fn occurrence_of(master: &Comp, s: &str) -> Result<When> {
    let start = master.prop("DTSTART").and_then(ical::when_of).ok_or_else(not_found)?;
    let o = ical::parse_api(s, start.tz()).ok_or_else(|| bad("occurrence"))?;
    Ok(match (start, o) {
        (When::Date(_), w) => When::Date(w.utc().date_naive()),
        (When::At(_, tz), When::At(t, _)) => When::At(t, tz),
        (_, w) => w,
    })
}

async fn change_event(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || change_event_op(&a, &w, &owner, &slug, &name, &b, None))
    .await
}

#[derive(Deserialize)]
pub(crate) struct DeleteQ {
    pub occurrence: Option<String>,
    pub scope: Option<String>,
}

async fn delete_event(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>, Query(q): Query<DeleteQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || delete_event_op(&a, &w, &owner, &slug, &name, q))
    .await
}

// ---------- invitations and free/busy ----------

async fn invitations(State(app): St, Me(w, _): Me) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || invitations_op(&a, &w))
    .await
}

/// Answers an invitation: the PARTSTAT in the organizer's file (the server writes it for them).
async fn answer(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || answer_op(&a, &w, &owner, &slug, &name, &b))
    .await
}

#[derive(Deserialize)]
pub(crate) struct FreeBusyQ {
    pub from: Option<String>,
    pub to: Option<String>,
    pub people: Option<String>,
}

/// When people in the household are busy: their own calendars and the family's, without titles.
async fn freebusy(State(app): St, _m: Me, Query(q): Query<FreeBusyQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || freebusy_op(&a, q))
    .await
}

#[derive(Deserialize)]
struct HolidayQ {
    country: String,
    year: Option<i32>,
}

async fn holidays(_m: Me, Query(q): Query<HolidayQ>) -> R<Json<Value>> {
    let year = q.year.unwrap_or_else(|| Utc::now().year());
    if !crate::holidays::COUNTRIES.contains(&q.country.as_str()) || !(1900..=2200).contains(&year) {
        return Err(bad("country").into());
    }
    let v: Vec<Value> = crate::holidays::holidays(&q.country, year).into_iter().map(|(d, n)| json!({ "date": d.format("%Y-%m-%d").to_string(), "name": n })).collect();
    Ok(Json(json!({ "country": q.country, "year": year, "holidays": v })))
}

async fn countries(_m: Me) -> Json<Value> {
    Json(json!({ "countries": crate::holidays::COUNTRIES.iter().map(|c| json!({ "code": c, "name": crate::holidays::country_name(c) })).collect::<Vec<_>>() }))
}

// ---------- reminders ----------

#[derive(Deserialize)]
pub(crate) struct RemindersQ {
    pub list: Option<String>,
    pub smart: Option<String>,
    pub tz: Option<String>,
}

/// Every reminder `w` can see (or one list's), with its JSON.
pub(crate) fn all_reminders(a: &App, w: &Who, list: Option<&str>) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    let colls = match list {
        Some(id) => {
            let (o, s) = id.split_once('/').ok_or_else(|| bad("list"))?;
            vec![a.store.coll(w, o, s)?]
        }
        None => a.store.colls(w)?.into_iter().filter(|c| c.meta.kind == "reminders").collect(),
    };
    for c in colls {
        let id = c.id();
        for r in a.store.rows(&c.owner, &c.slug, None)? {
            if r.comp != "VTODO" {
                continue;
            }
            let Some((data, etag)) = a.store.read(&c.owner, &c.slug, &r.name)? else { continue };
            let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
            if let Some(m) = model::parts(&cal).master {
                out.push(model::reminder_json(&ids(&id, &r.name, &etag, !c.writable(), &w.sub), m));
            }
        }
    }
    Ok(out)
}

/// Midnight after today, in the client's zone (or the server's).
fn end_of_today(tz: Option<&str>, fallback: chrono_tz::Tz) -> chrono::DateTime<Utc> {
    let z: chrono_tz::Tz = tz.and_then(|t| t.parse().ok()).unwrap_or(fallback);
    let today = Utc::now().with_timezone(&z).date_naive();
    model::day_start(today + Duration::days(1), z)
}

fn due_before(r: &Value, end: chrono::DateTime<Utc>) -> bool {
    r["due"].as_str().and_then(model::api_instant).is_some_and(|d| d < end)
}

fn smart(r: &Value, which: &str, end: chrono::DateTime<Utc>) -> bool {
    let open = r["completed"] == false;
    match which {
        "today" => open && due_before(r, end),
        "scheduled" => open && !r["due"].is_null(),
        "flagged" => open && r["flagged"] == true,
        "completed" => !open,
        _ => open,
    }
}

async fn reminders(State(app): St, Me(w, _): Me, Query(q): Query<RemindersQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || reminders_op(&a, &w, q))
    .await
}

async fn counts(State(app): St, Me(w, _): Me, Query(q): Query<RemindersQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || {
        let v = all_reminders(&a, &w, None)?;
        let end = end_of_today(q.tz.as_deref(), a.cfg.tz);
        let n = |s: &str| v.iter().filter(|r| smart(r, s, end)).count();
        let mut lists = serde_json::Map::new();
        for r in v.iter().filter(|r| r["completed"] == false) {
            let id = r["list"].as_str().unwrap_or("").to_string();
            let e = lists.entry(id).or_insert(json!(0));
            *e = json!(e.as_u64().unwrap_or(0) + 1);
        }
        Ok(Json(json!({ "today": n("today"), "scheduled": n("scheduled"), "flagged": n("flagged"), "completed": n("completed"), "all": n("all"), "lists": lists })))
    })
    .await
}

async fn new_reminder(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || new_reminder_op(&a, &w, &b, None))
    .await
}

async fn change_reminder(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || change_reminder_op(&a, &w, &owner, &slug, &name, &b, None))
    .await
}

async fn reorder_reminders(State(app): St, Me(w, _): Me, Json(b): Json<Value>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || reorder_reminders_op(&a, &w, &b, None))
    .await
}

async fn delete_reminder(State(app): St, Me(w, _): Me, Path((owner, slug, name)): Path<(String, String, String)>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || delete_reminder_op(&a, &w, &owner, &slug, &name))
    .await
}

// ---------- search across the apps ----------

#[derive(Deserialize)]
pub(crate) struct SearchQ {
    pub q: Option<String>,
    pub limit: Option<usize>,
}

async fn search(State(app): St, Me(w, which): Me, Query(q): Query<SearchQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || search_op(&a, &w, which, q))
    .await
}

impl From<Refusal> for ApiError {
    fn from(r: Refusal) -> Self {
        ApiError(StatusCode::from_u16(r.0).unwrap_or(StatusCode::BAD_REQUEST), r.1)
    }
}

// ---------- today ----------

#[derive(Deserialize)]
struct TodayQ {
    days: Option<i64>,
    tz: Option<String>,
}

/// The hub's Today card (packages/contracts/workspace/README.md § Today): Calendar answers the events from
/// now to the end of `days` days, Reminders the open reminders due by then (overdue ones too).
async fn today(State(app): St, Me(w, which): Me, Query(q): Query<TodayQ>) -> R<Json<Value>> {
    let a = app.clone();
    blocking(move || today_op(&a, &w, which, q.days.unwrap_or(1), q.tz.as_deref())).await
}

pub(crate) fn today_op(a: &App, w: &Who, which: Which, days: i64, tz: Option<&str>) -> Result<Json<Value>> {
    if !(1..=7).contains(&days) {
        return Err(bad("days"));
    }
    let z: chrono_tz::Tz = tz.and_then(|t| t.parse().ok()).unwrap_or(a.cfg.tz);
    let now = Utc::now();
    let day = now.with_timezone(&z).date_naive();
    let end = model::day_start(day + Duration::days(days), z);
    let colls: std::collections::HashMap<String, (String, String)> = a.store.colls(w)?.into_iter().map(|c| (c.id(), (c.meta.color, c.meta.name))).collect();
    let color = |id: &str| colls.get(id).map(|c| c.0.clone());
    let mut items: Vec<(i64, Value)> = Vec::new();
    if which == Which::Calendar {
        let q = RangeQ { from: Some(model::day_start(day, z).format("%Y-%m-%dT%H:%M:%SZ").to_string()), to: Some(end.format("%Y-%m-%dT%H:%M:%SZ").to_string()), calendars: None };
        for e in events_op(a, w, q)?.0["events"].as_array().cloned().unwrap_or_default() {
            let (Some(s), Some(en)) = (e["start"].as_str().and_then(model::api_instant), e["end"].as_str().and_then(model::api_instant)) else { continue };
            let all_day = e["allDay"] == true;
            if !all_day && en <= now {
                continue;
            }
            let id = e["id"].as_str().unwrap_or_default();
            let cal = e["calendar"].as_str().unwrap_or_default();
            let sub = e["location"].as_str().filter(|l| !l.is_empty()).map(str::to_string);
            let mut item = json!({ "id": id, "title": e["title"], "kind": "event", "url": format!("/event/{id}"), "start": s.timestamp_millis(), "end": en.timestamp_millis(), "allDay": all_day });
            if let Some(sub) = sub {
                item["subtitle"] = json!(sub);
            }
            if let Some(c) = color(cal) {
                item["color"] = json!(c);
            }
            items.push((if all_day { model::day_start(day, z).timestamp_millis() - 1 } else { s.timestamp_millis() }, item));
        }
    } else {
        for r in all_reminders(a, w, None)? {
            if r["completed"] != false {
                continue;
            }
            let Some(said) = r["due"].as_str() else { continue };
            // a day without a time is the person's own day, from its start
            let all_day = r["allDay"] == true;
            let Some(due) = (if all_day { said.parse::<NaiveDate>().ok().map(|d| model::day_start(d, z)) } else { model::api_instant(said) }) else { continue };
            if due >= end {
                continue;
            }
            let id = r["id"].as_str().unwrap_or_default();
            let list = r["list"].as_str().unwrap_or_default();
            let mut item = json!({ "id": id, "title": r["title"], "kind": "reminder", "url": format!("/reminder/{id}") });
            item["due"] = json!(due.timestamp_millis());
            if all_day {
                item["allDay"] = json!(true);
            }
            if let Some(c) = color(list) {
                item["color"] = json!(c);
            }
            if let Some((_, name)) = colls.get(list) {
                item["subtitle"] = json!(name);
            }
            items.push((due.timestamp_millis(), item));
        }
    }
    items.sort_by_key(|(t, _)| *t);
    Ok(Json(json!({ "app": which.id(), "items": items.into_iter().map(|(_, i)| i).collect::<Vec<_>>() })))
}

// ---------- the operations (the JSON API and the MCP server both call them) ----------

pub(crate) fn calendars_op(a: &App, w: &Who, ) -> Result<Vec<Value>> {
    let hidden = a.store.hidden(&w)?;
    let mut v: Vec<Value> = a.store.colls(&w)?.iter().map(|c| coll_json(&a, &w, c, &hidden)).collect();
    v.extend(virtual_calendars(&a, &w, &hidden));
    Ok(v)
}

pub(crate) fn set_grants_op(a: &App, w: &Who, owner: &str, slug: &str, b: &Value) -> Result<Json<Value>> {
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
    let c = a.store.coll(&w, &owner, &slug)?;
    Ok(Json(coll_json(&a, &w, &c, &a.store.hidden(&w)?)))
}

pub(crate) fn import_op(a: &App, w: &Who, owner: &str, slug: &str, body: &[u8]) -> Result<Json<Value>> {
    let c = a.store.coll(&w, &owner, &slug)?;
    if !c.writable() {
        return Err(not_yours());
    }
    let text = String::from_utf8_lossy(&body);
    let groups = crate::subs::split(&text).map_err(|_| refuse(400, t("calendar.err.not_ics", "That file isn't a calendar (.ics).", &[])))?;
    let want = if c.meta.kind == "reminders" { "VTODO" } else { "VEVENT" };
    let (mut imported, mut skipped) = (0, 0);
    for (uid, cal) in groups {
        if !model::items(&cal).any(|i| i.name == want) {
            skipped += 1;
            continue;
        }
        let name = a.store.row_by_uid(&c.owner, &c.slug, &uid)?.unwrap_or_else(|| crate::subs::name_for(&uid));
        a.store.write(&c, &name, ical::write(&cal).as_bytes(), None)?;
        imported += 1;
    }
    Ok(Json(json!({ "imported": imported, "skipped": skipped })))
}

pub(crate) fn subscribe_op(a: &App, w: &Who, b: &Value) -> Result<Json<Value>> {
    let url = b["url"].as_str().map(str::trim).ok_or_else(|| bad("url"))?;
    let url = if let Some(r) = url.strip_prefix("webcal://") { format!("https://{r}") } else { url.to_string() };
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 2000 {
        return Err(bad("url"));
    }
    let text = crate::subs::fetch(&url).map_err(|e| {
        tracing::info!("subscribing to an address: {e}");
        refuse(400, t("calendar.err.fetch", "That calendar couldn't be read: {why}", &[("why", e.reason().into())]))
    })?;
    let groups = crate::subs::split(&text).map_err(|_| refuse(400, t("calendar.err.not_ics", "That file isn't a calendar (.ics).", &[])))?;
    let fallback = crate::subs::cal_name(&text).unwrap_or_else(|| t("calendar.subscription", "Subscription", &[]));
    let name = b["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or(fallback);
    let color = b["color"].as_str().filter(|c| color_ok(c)).unwrap_or("#ffc83d").to_ascii_lowercase();
    let meta = store::Meta { name, color, kind: "events".into(), source: "subscription".into(), url: Some(url), fetched: Some(store::now_ms()), ..Default::default() };
    let c = a.store.create_coll(&w, false, None, meta)?;
    crate::subs::replace(&a.store, &c, groups)?;
    let c = a.store.coll(&w, &c.owner, &c.slug)?;
    Ok(Json(coll_json(&a, &w, &c, &[])))
}

pub(crate) fn events_op(a: &App, w: &Who, q: RangeQ) -> Result<Json<Value>> {
    let (from, to) = range_of(&q)?;
    let only: Option<Vec<String>> = q.calendars.as_deref().map(|c| c.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect());
    let hidden = a.store.hidden(&w)?;
    let wanted = |id: &str| match &only {
        Some(o) => o.iter().any(|x| x == id),
        None => !hidden.iter().any(|h| h == id),
    };
    let mut out = Vec::new();
    let colls = a.store.colls(&w)?;
    for c in colls.iter().filter(|c| c.meta.kind == "events" && wanted(&c.id())) {
        coll_events(&a, &w, c, from, to, &mut out)?;
    }
    // events others invited this person to, in calendars they can't see
    for (owner, slug, name, status) in a.store.invites_of(&w.sub)? {
        if status == "declined" || colls.iter().any(|c| c.owner == owner && c.slug == slug) || !wanted("_invitations") && only.is_some() {
            continue;
        }
        let Some((data, etag)) = a.store.read(&owner, &slug, &name)? else { continue };
        let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
        let id = format!("{owner}/{slug}");
        let master = model::parts(&cal).master;
        for o in model::occurrences(&cal, from, to) {
            out.push(model::event_json(&ids(&id, &name, &etag, true, &w.sub), &o, master));
        }
    }
    let s = a.store.settings(&w.sub);
    if wanted("_holidays") {
        holiday_events(&w, &s, from, to, &mut out);
    }
    if wanted("_birthdays") {
        birthday_events(&a, &w, &s, from, to, &mut out);
    }
    out.sort_by(|x, y| x["start"].as_str().cmp(&y["start"].as_str()));
    Ok(Json(json!({ "from": from.format("%Y-%m-%dT%H:%M:%SZ").to_string(), "to": to.format("%Y-%m-%dT%H:%M:%SZ").to_string(), "events": out })))
}

pub(crate) fn reminder_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<Json<Value>> {
    let (c, cal, etag) = load(a, w, owner, slug, name)?;
    let m = cal.iter().flat_map(|x| x.comps.iter()).find(|k| k.name == "VTODO" && k.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?;
    Ok(Json(model::reminder_json(&ids(&c.id(), name, &etag, !c.writable(), &w.sub), m)))
}

pub(crate) fn event_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<Json<Value>> {
    let (c, cal, etag) = load(&a, &w, &owner, &slug, &name)?;
    Ok(Json(series_json(&c, &w, &name, &etag, &cal)?))
}

pub(crate) fn new_event_op(a: &App, w: &Who, b: &Value, actor: Option<&str>) -> Result<Json<Value>> {
    let c = writable(&a, &w, b["calendar"].as_str().ok_or_else(|| bad("calendar"))?, "events")?;
    if b["start"].as_str().is_none() {
        return Err(bad("start"));
    }
    let uid = store::random_id();
    let mut item = model::new_item("VEVENT", &uid);
    model::apply_event(&mut item, &b, &people_fn(&a), (&w.sub, &w.name)).map_err(bad)?;
    model::set_actor(&mut item, actor);
    if c.family() {
        item.props.push(ical::Prop::new("X-OWNWING-CREATED-BY", &w.sub));
    }
    if item.prop("DTEND").is_none() && item.prop("DURATION").is_none() {
        return Err(bad("end"));
    }
    let cal = model::wrap(item);
    let (etag, _) = a.store.write(&c, &uid, ical::write(&cal).as_bytes(), Some(None))?;
    crate::notify::invited(a, &w, &c.id(), &uid, &cal, &[]);
    Ok(Json(series_json(&c, &w, &uid, &etag, &cal)?))
}

pub(crate) fn change_event_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str, b: &Value, actor: Option<&str>) -> Result<Json<Value>> {
    let (c, mut cal, etag) = load(&a, &w, &owner, &slug, &name)?;
    if !c.writable() {
        return Err(not_yours());
    }
    if let Some(e) = b["etag"].as_str()
        && e != etag
    {
        return Err(refuse(409, t("calendar.err.changed", "This changed since you opened it. Open it again to see the change.", &[])));
    }
    let people = people_fn(&a);
    let before = crate::notify::attendees(&cal);
    let me = (w.sub.as_str(), w.name.as_str());
    let this_only = b["scope"].as_str() == Some("this") && b["occurrence"].as_str().is_some();
    let vcal = cal.iter_mut().find(|x| x.name == "VCALENDAR").ok_or_else(not_found)?;
    if this_only {
        let master = vcal.comps.iter().find(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?.clone();
        let rid = occurrence_of(&master, b["occurrence"].as_str().unwrap())?;
        let at = vcal.comps.iter().position(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").and_then(ical::when_of).is_some_and(|r| r.utc() == rid.utc()));
        let idx = match at {
            Some(i) => i,
            None => {
                let mut o = master.clone();
                for p in ["RRULE", "RDATE", "EXDATE"] {
                    o.remove(p);
                }
                let d = model::span(&master).map(|(s, e)| model::dur(&s, &e)).unwrap_or(0);
                o.set(Some(rid.prop("DTSTART")), "DTSTART");
                o.remove("DURATION");
                o.set(Some(model::shift(&rid, d).prop("DTEND")), "DTEND");
                o.set(Some(rid.prop("RECURRENCE-ID")), "RECURRENCE-ID");
                vcal.comps.push(o);
                vcal.comps.len() - 1
            }
        };
        let mut fields = b.clone();
        if let Some(o) = fields.as_object_mut() {
            o.remove("rrule");
        }
        model::apply_event(&mut vcal.comps[idx], &fields, &people, me).map_err(bad)?;
        model::set_actor(&mut vcal.comps[idx], actor);
    } else {
        let master = vcal.comps.iter_mut().find(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?;
        model::apply_event(master, &b, &people, me).map_err(bad)?;
        model::set_actor(master, actor);
    }
    // moved to another calendar: written there, then gone from here
    if let Some(to) = b["calendar"].as_str().filter(|to| *to != c.id()) {
        let dest = writable(&a, &w, to, "events")?;
        let (etag, _) = a.store.write(&dest, &name, ical::write(&cal).as_bytes(), Some(None))?;
        a.store.remove(&c, &name, None)?;
        crate::notify::invited(a, &w, &dest.id(), name, &cal, &before);
        return Ok(Json(series_json(&dest, &w, &name, &etag, &cal)?));
    }
    let (etag2, _) = a.store.write(&c, &name, ical::write(&cal).as_bytes(), Some(Some(&etag)))?;
    crate::notify::invited(a, &w, &c.id(), name, &cal, &before);
    Ok(Json(series_json(&c, &w, &name, &etag2, &cal)?))
}

pub(crate) fn delete_event_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str, q: DeleteQ) -> Result<Json<Value>> {
    let (c, mut cal, etag) = load(&a, &w, &owner, &slug, &name)?;
    if !c.writable() {
        return Err(not_yours());
    }
    match (q.scope.as_deref(), q.occurrence.as_deref()) {
        (Some("this"), Some(occ)) => {
            let vcal = cal.iter_mut().find(|x| x.name == "VCALENDAR").ok_or_else(not_found)?;
            let mi = vcal.comps.iter().position(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?;
            let rid = occurrence_of(&vcal.comps[mi], occ)?;
            vcal.comps.retain(|x| !x.prop("RECURRENCE-ID").and_then(ical::when_of).is_some_and(|r| r.utc() == rid.utc()));
            let mi = vcal.comps.iter().position(|x| x.name == "VEVENT" && x.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?;
            let m = &mut vcal.comps[mi];
            m.props.push(rid.prop("EXDATE"));
            model::touch(m);
            a.store.write(&c, &name, ical::write(&cal).as_bytes(), Some(Some(&etag)))?;
        }
        _ => {
            a.store.remove(&c, &name, None)?;
        }
    }
    Ok(Json(json!({ "ok": true })))
}

pub(crate) fn answer_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str, b: &Value) -> Result<Json<Value>> {
    let status = match b["status"].as_str() {
        Some("accepted") => "ACCEPTED",
        Some("declined") => "DECLINED",
        Some("tentative") => "TENTATIVE",
        _ => return Err(bad("status")),
    };
    if !a.store.invites_of(&w.sub)?.iter().any(|(o, s, n, _)| *o == owner && *s == slug && *n == name) {
        return Err(not_found());
    }
    let c = a.store.coll_as_owner(&owner, &slug)?;
    let (data, etag) = a.store.read(&owner, &slug, &name)?.ok_or_else(not_found)?;
    let mut cal = ical::parse(&String::from_utf8_lossy(&data)).map_err(|_| not_found())?;
    for k in cal.iter_mut().flat_map(|x| x.comps.iter_mut()).filter(|k| k.name == "VEVENT") {
        for p in k.props.iter_mut().filter(|p| p.name == "ATTENDEE" && model::sub_of(p).as_deref() == Some(w.sub.as_str())) {
            *p = p.clone().with_param("PARTSTAT", status);
        }
    }
    let (etag2, _) = a.store.write(&c, &name, ical::write(&cal).as_bytes(), Some(Some(&etag)))?;
    let m = model::parts(&cal).master.ok_or_else(not_found)?;
    let (s, e) = model::span(m).ok_or_else(not_found)?;
    let id = format!("{owner}/{slug}");
    Ok(Json(model::event_json(&ids(&id, &name, &etag2, true, &w.sub), &model::Occ { comp: m, recurrence: None, start: s, end: e }, None)))
}

pub(crate) fn freebusy_op(a: &App, q: FreeBusyQ) -> Result<Json<Value>> {
    let (from, to) = range_of(&RangeQ { from: q.from, to: q.to, calendars: None })?;
    let mut out = Vec::new();
    for sub in q.people.as_deref().unwrap_or("").split(',').filter(|s| !s.is_empty()).take(20) {
        let Some((username, name)) = a.store.person_by_sub(sub) else { continue };
        let them = Who { sub: sub.into(), username, name: name.clone(), own: true, write: false };
        let mut busy = Vec::new();
        for c in a.store.colls(&them)?.iter().filter(|c| c.meta.kind == "events" && (c.owner == them.username || c.family())) {
            let mut ev = Vec::new();
            coll_events(&a, &them, c, from, to, &mut ev)?;
            for e in ev {
                let mine = c.owner == them.username || e["attendees"].as_array().is_some_and(|v| v.iter().any(|x| x["sub"] == sub && x["status"] != "declined"));
                if e["busy"] == true && e["allDay"] == false && mine {
                    busy.push(json!({ "start": e["start"], "end": e["end"] }));
                }
            }
        }
        // events others invited them to, in calendars of someone else's (declined ones aren't busy)
        for (owner, slug, name, status) in a.store.invites_of(sub)? {
            if status == "declined" || owner == them.username || owner == FAMILY {
                continue;
            }
            let Some((data, _)) = a.store.read(&owner, &slug, &name)? else { continue };
            let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
            let master = model::parts(&cal).master;
            let id = format!("{owner}/{slug}");
            for o in model::occurrences(&cal, from, to) {
                let e = model::event_json(&ids(&id, &name, "", true, sub), &o, master);
                if e["busy"] == true && e["allDay"] == false {
                    busy.push(json!({ "start": e["start"], "end": e["end"] }));
                }
            }
        }
        busy.sort_by(|x, y| x["start"].as_str().cmp(&y["start"].as_str()));
        out.push(json!({ "sub": sub, "name": name, "busy": busy }));
    }
    Ok(Json(json!({ "people": out })))
}

pub(crate) fn reminders_op(a: &App, w: &Who, q: RemindersQ) -> Result<Json<Value>> {
    let mut v = all_reminders(&a, &w, q.list.as_deref())?;
    if let Some(s) = q.smart.as_deref() {
        if !["today", "scheduled", "flagged", "completed", "all"].contains(&s) {
            return Err(bad("smart"));
        }
        let end = end_of_today(q.tz.as_deref(), a.cfg.tz);
        v.retain(|r| smart(r, s, end));
    }
    v.sort_by(|x, y| {
        // a hand-made order (drag to reorder) comes first; reminders never placed follow, by due date
        let k = |r: &Value| (r["completed"].as_bool().unwrap_or(false), r["order"].as_i64().unwrap_or(i64::MAX), r["due"].as_str().map(str::to_string).unwrap_or_else(|| "~".into()), r["created"].as_i64().unwrap_or(0));
        k(x).cmp(&k(y))
    });
    Ok(Json(json!({ "reminders": v })))
}

pub(crate) fn new_reminder_op(a: &App, w: &Who, b: &Value, actor: Option<&str>) -> Result<Json<Value>> {
    let c = writable(&a, &w, b["list"].as_str().ok_or_else(|| bad("list"))?, "reminders")?;
    if b["title"].as_str().is_none_or(|t| t.trim().is_empty()) {
        return Err(bad("title"));
    }
    let uid = store::random_id();
    let mut item = model::new_item("VTODO", &uid);
    model::apply_reminder(&mut item, &b, &people_fn(&a)).map_err(bad)?;
    model::set_actor(&mut item, actor);
    if c.family() {
        item.props.push(ical::Prop::new("X-OWNWING-CREATED-BY", &w.sub));
    }
    let cal = model::wrap(item);
    let (etag, _) = a.store.write(&c, &uid, ical::write(&cal).as_bytes(), Some(None))?;
    Ok(Json(model::reminder_json(&ids(&c.id(), &uid, &etag, false, &w.sub), &cal[0].comps[0])))
}

pub(crate) fn change_reminder_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str, b: &Value, actor: Option<&str>) -> Result<Json<Value>> {
    let (c, mut cal, etag) = load(&a, &w, &owner, &slug, &name)?;
    if !c.writable() {
        return Err(not_yours());
    }
    if let Some(e) = b["etag"].as_str()
        && e != etag
    {
        return Err(refuse(409, t("calendar.err.changed", "This changed since you opened it. Open it again to see the change.", &[])));
    }
    let item = cal.iter_mut().flat_map(|x| x.comps.iter_mut()).find(|k| k.name == "VTODO" && k.prop("RECURRENCE-ID").is_none()).ok_or_else(not_found)?;
    model::apply_reminder(item, &b, &people_fn(&a)).map_err(bad)?;
    model::set_actor(item, actor);
    let item = item.clone();
    if let Some(to) = b["list"].as_str().filter(|to| *to != c.id()) {
        let dest = writable(&a, &w, to, "reminders")?;
        let (etag, _) = a.store.write(&dest, &name, ical::write(&cal).as_bytes(), Some(None))?;
        a.store.remove(&c, &name, None)?;
        return Ok(Json(model::reminder_json(&ids(&dest.id(), &name, &etag, false, &w.sub), &item)));
    }
    let (etag2, _) = a.store.write(&c, &name, ical::write(&cal).as_bytes(), Some(Some(&etag)))?;
    Ok(Json(model::reminder_json(&ids(&c.id(), &name, &etag2, false, &w.sub), &item)))
}

/// Puts a list's reminders in the order of `ids` (`{ids: ["<owner>/<list>/<name>", …]}`, all of
/// one list, the ones moved or not): each gets its place 1, 2, 3… (`order`); only the files whose
/// place changed are written.
pub(crate) fn reorder_reminders_op(a: &App, w: &Who, b: &Value, actor: Option<&str>) -> Result<Json<Value>> {
    let want: Vec<&str> = b["ids"].as_array().ok_or_else(|| bad("ids"))?.iter().map(|v| v.as_str().ok_or_else(|| bad("ids"))).collect::<Result<_>>()?;
    let list = match want.first() {
        Some(first) => first.rsplit_once('/').ok_or_else(|| bad("ids"))?.0,
        None => return Ok(Json(json!({ "ok": true, "changed": 0 }))),
    };
    if want.iter().any(|id| id.rsplit_once('/').map(|x| x.0) != Some(list)) {
        return Err(bad("ids"));
    }
    let have: std::collections::HashMap<String, Option<i64>> = all_reminders(a, w, Some(list))?.into_iter().map(|r| (r["id"].as_str().unwrap_or_default().to_string(), r["order"].as_i64())).collect();
    let mut changed = 0;
    for (i, id) in want.iter().enumerate() {
        let place = i as i64 + 1;
        match have.get(*id) {
            None => return Err(not_found()),
            Some(Some(p)) if *p == place => continue,
            _ => {}
        }
        let mut parts = id.splitn(3, '/');
        let (Some(o), Some(s), Some(n)) = (parts.next(), parts.next(), parts.next()) else { return Err(bad("ids")) };
        let _ = change_reminder_op(a, w, o, s, n, &json!({ "order": place }), actor)?;
        changed += 1;
    }
    Ok(Json(json!({ "ok": true, "changed": changed })))
}

pub(crate) fn delete_reminder_op(a: &App, w: &Who, owner: &str, slug: &str, name: &str) -> Result<Json<Value>> {
    let (c, cal, _) = load(&a, &w, &owner, &slug, &name)?;
    if !c.writable() {
        return Err(not_yours());
    }
    let uid = model::uid_of(&cal).unwrap_or_default();
    // its subtasks go with it
    for r in a.store.rows(&c.owner, &c.slug, None)? {
        if let Some((data, _)) = a.store.read(&c.owner, &c.slug, &r.name)?
            && let Ok(k) = ical::parse(&String::from_utf8_lossy(&data))
            && model::items(&k).any(|i| i.props_named("RELATED-TO").any(|p| ical::unescape(&p.value) == uid))
        {
            a.store.remove(&c, &r.name, None)?;
        }
    }
    a.store.remove(&c, &name, None)?;
    Ok(Json(json!({ "ok": true })))
}

pub(crate) fn search_op(a: &App, w: &Who, which: Which, q: SearchQ) -> Result<Json<Value>> {
    let text = q.q.unwrap_or_default();
    let text = text.trim();
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let mut items = Vec::new();
    if text.chars().count() >= 2 {
        let kind = if which == Which::Reminders { "reminders" } else { "events" };
        for c in a.store.colls(&w)?.into_iter().filter(|c| c.meta.kind == kind) {
            for name in a.store.search(&c.owner, &c.slug, text, limit)? {
                let Some((data, _)) = a.store.read(&c.owner, &c.slug, &name)? else { continue };
                let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
                let Some(m) = model::parts(&cal).master else { continue };
                let id = format!("{}/{name}", c.id());
                let title = m.text("SUMMARY").unwrap_or_default();
                if which == Which::Reminders {
                    let due = m.prop("DUE").and_then(ical::when_of).map(|d| d.utc().timestamp_millis());
                    items.push(json!({ "id": id, "title": title, "subtitle": c.meta.name, "kind": "reminder", "url": format!("/reminder/{id}"), "date": due }));
                } else {
                    let start = m.prop("DTSTART").and_then(ical::when_of).map(|d| d.utc().timestamp_millis());
                    let sub = m.text("LOCATION").filter(|l| !l.is_empty()).unwrap_or_else(|| c.meta.name.clone());
                    items.push(json!({ "id": id, "title": title, "subtitle": sub, "kind": "event", "url": format!("/event/{id}"), "date": start }));
                }
            }
        }
    }
    // the latest first (packages/contracts/workspace § Search: `date` in ms); undated last
    items.sort_by(|x, y| y["date"].as_i64().cmp(&x["date"].as_i64()));
    items.truncate(limit);
    Ok(Json(json!({ "app": which.id(), "items": items })))
}

pub(crate) fn invitations_op(a: &App, w: &Who) -> Result<Json<Value>> {
    let mut out = Vec::new();
    for (owner, slug, name, status) in a.store.invites_of(&w.sub)? {
        if status != "needs-action" {
            continue;
        }
        let Some((data, etag)) = a.store.read(&owner, &slug, &name)? else { continue };
        let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
        let Some(m) = model::parts(&cal).master else { continue };
        // an invitation to something already over isn't one any more
        if model::file_until(&cal).is_some_and(|u| u < store::now_ms()) {
            continue;
        }
        let Some((s, e)) = model::span(m) else { continue };
        let o = model::Occ { comp: m, recurrence: None, start: s, end: e };
        let id = format!("{owner}/{slug}");
        out.push(model::event_json(&ids(&id, &name, &etag, true, &w.sub), &o, None));
    }
    Ok(Json(json!({ "invitations": out })))
}

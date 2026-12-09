//! The OpenID Connect provider (authentik's OAuth2/OIDC provider; tools/agent/design/sso.md and
//! packages/contracts/auth/README.md § OpenID Connect): how every app and the phone sign people in.
//!
//! - `GET /oauth/authorize`: authorization code + **PKCE (S256, required)**, exact redirect URIs.
//! - `POST /oauth/token`: `authorization_code`; `refresh_token` (rotation with reuse detection,
//!   `grants.rs`); token exchange (RFC 8693: the phone's access token → a module's OwnWing token).
//! - `userinfo`, `revoke` (RFC 7009), `logout` (RP-initiated), discovery.
//!
//! The ID token **is** an OwnWing token (`token.rs`), which every app verifies. Codes and
//! access tokens live in memory (60 s and ≤ 1 h): a restart only makes clients refresh.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use base64::{Engine, engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64}};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::AppState;
use crate::api::{self, Denied, St, err, may_use, mint, session, with_cookies};
use crate::applications::{AppKind, Application, Consent, secret_ok};
use crate::audit::Entry;
use crate::env::{now_ms, now_s};
use crate::grants::{Family, Rotate};
use crate::session as s;
use crate::token::random_b64;
use crate::users::{User, sha256_hex};
use crate::lang::t;

/// An authorization code's life.
pub const CODE_MS: u64 = 60_000;
/// A module's OwnWing token from a token exchange (as the phone's `device` grant).
pub const EXCHANGE_SECONDS: i64 = 300;
pub const GRANT_EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
pub const TYPE_ACCESS: &str = "urn:ietf:params:oauth:token-type:access_token";
pub const TYPE_JWT: &str = "urn:ietf:params:oauth:token-type:jwt";
/// The OIDC scopes OwnWing knows; others asked for are ignored.
pub const SCOPES: [&str; 3] = ["openid", "profile", "offline_access"];

#[derive(Clone, Debug)]
pub struct Code {
    pub client: String,
    pub redirect_uri: String,
    /// the PKCE S256 challenge
    pub challenge: String,
    pub sub: String,
    /// the session: `b_<browser>` or `d_<device>`
    pub sid: String,
    pub auth_time: i64,
    pub amr: String,
    pub nonce: Option<String>,
    pub scope: Vec<String>,
    pub exp_ms: u64,
    used: bool,
    /// what redeeming it gave, revoked if it is shown again
    family: Option<String>,
    access: Vec<String>,
}

impl Code {
    #[allow(clippy::too_many_arguments)]
    pub fn new(client: &str, redirect_uri: &str, challenge: &str, sub: &str, sid: &str, auth_time: i64, amr: &str, nonce: Option<String>, scope: Vec<String>) -> Code {
        Code {
            client: client.into(),
            redirect_uri: redirect_uri.into(),
            challenge: challenge.into(),
            sub: sub.into(),
            sid: sid.into(),
            auth_time,
            amr: amr.into(),
            nonce,
            scope,
            exp_ms: now_ms() + CODE_MS,
            used: false,
            family: None,
            access: vec![],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Access {
    pub client: String,
    pub sub: String,
    pub sid: String,
    pub auth_time: i64,
    pub amr: String,
    pub scope: Vec<String>,
    pub exp_ms: u64,
    pub family: Option<String>,
}

/// Codes and access tokens (by SHA-256), in memory.
#[derive(Default)]
pub struct Oidc {
    codes: Mutex<HashMap<String, Code>>,
    access: Mutex<HashMap<String, Access>>,
}

impl Oidc {
    pub fn issue_code(&self, c: Code) -> String {
        let code = format!("hac_{}", random_b64(32));
        let now = now_ms();
        let mut m = self.codes.lock().unwrap();
        m.retain(|_, x| x.exp_ms > now);
        m.insert(sha256_hex(&code), c);
        code
    }

    /// Spends a code. `Err(Some)`: it was already spent (what it gave must be revoked).
    pub(crate) fn redeem(&self, code: &str) -> Result<Code, Option<Code>> {
        let now = now_ms();
        let mut m = self.codes.lock().unwrap();
        let c = m.get_mut(&sha256_hex(code)).filter(|c| c.exp_ms > now).ok_or(None)?;
        if c.used {
            return Err(Some(c.clone()));
        }
        c.used = true;
        Ok(c.clone())
    }

    pub(crate) fn redeemed(&self, code: &str, family: Option<String>, access: String) {
        if let Some(c) = self.codes.lock().unwrap().get_mut(&sha256_hex(code)) {
            c.family = family;
            c.access.push(access);
        }
    }

    /// A new access token; returns it.
    pub fn issue_access(&self, a: Access) -> String {
        let t = format!("hat_{}", random_b64(32));
        self.keep_access(&t, a);
        t
    }

    /// Keeps a token made elsewhere (a coding agent's signed one, `agents.rs`) as a live access token.
    pub fn keep_access(&self, token: &str, a: Access) {
        let now = now_ms();
        let mut m = self.access.lock().unwrap();
        m.retain(|_, x| x.exp_ms > now);
        m.insert(sha256_hex(token), a);
    }

    /// The live access token's record.
    pub fn access(&self, token: &str) -> Option<Access> {
        if token.len() < 36 {
            return None;
        }
        let now = now_ms();
        self.access.lock().unwrap().get(&sha256_hex(token)).filter(|a| a.exp_ms > now).cloned()
    }

    /// Tests: this access token's sign-in as if it were `secs` older.
    #[cfg(test)]
    pub fn age(&self, token: &str, secs: i64) {
        if let Some(a) = self.access.lock().unwrap().get_mut(&sha256_hex(token)) {
            a.auth_time -= secs;
        }
    }

    fn drop_where(&self, pick: impl Fn(&Access) -> bool) {
        self.access.lock().unwrap().retain(|_, a| !pick(a));
    }
    pub fn drop_session(&self, sid: &str) {
        self.drop_where(|a| a.sid == sid);
    }
    pub fn drop_sub(&self, sub: &str) {
        self.drop_where(|a| a.sub == sub);
    }
    pub fn drop_family(&self, family: &str) {
        self.drop_where(|a| a.family.as_deref() == Some(family));
    }
    pub(crate) fn drop_token(&self, token: &str, client: &str) {
        self.drop_hash(&sha256_hex(token), client);
    }
    fn drop_hash(&self, h: &str, client: &str) {
        self.access.lock().unwrap().retain(|k, a| !(k == h && a.client == client));
    }
}

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        // RFC 8414, what MCP clients read: the same document
        .route("/.well-known/oauth-authorization-server", get(discovery))
        .route("/oauth/authorize", get(authorize))
        .route("/oauth/token", axum::routing::post(token))
        .route("/oauth/userinfo", get(userinfo).post(userinfo))
        .route("/oauth/revoke", axum::routing::post(revoke))
        .route("/oauth/logout", get(logout))
        .route("/api/consent", get(consent_info).post(consent_give))
}

async fn discovery(State(st): St) -> Response {
    let i = &st.env.issuer;
    let mut r = Json(json!({
        "issuer": i,
        "authorization_endpoint": format!("{i}/oauth/authorize"),
        "token_endpoint": format!("{i}/oauth/token"),
        "userinfo_endpoint": format!("{i}/oauth/userinfo"),
        "jwks_uri": format!("{i}/.well-known/jwks.json"),
        "revocation_endpoint": format!("{i}/oauth/revoke"),
        "registration_endpoint": format!("{i}/oauth/register"),
        "introspection_endpoint": format!("{i}/oauth/introspect"),
        "end_session_endpoint": format!("{i}/oauth/logout"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token", GRANT_EXCHANGE],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
        "scopes_supported": SCOPES.iter().copied().chain([crate::agents::SCOPE_MCP]).collect::<Vec<_>>(),
        "claims_supported": ["iss", "sub", "aud", "iat", "exp", "jti", "auth_time", "amr", "nonce", "sid", "name", "usr", "kind", "scope", "theme", "locale", "preferred_username", "act", "access"],
        "prompt_values_supported": ["none", "login", "consent"],
        "authorization_response_iss_parameter_supported": true,
        "request_parameter_supported": false,
        "claims_parameter_supported": false,
    }))
    .into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=300"));
    r
}

// --- authorize -------------------------------------------------------------------------------------

#[derive(Deserialize, Default, Clone)]
pub struct AuthQ {
    pub(crate) response_type: Option<String>,
    pub(crate) client_id: Option<String>,
    pub(crate) redirect_uri: Option<String>,
    pub(crate) scope: Option<String>,
    pub(crate) state: Option<String>,
    pub(crate) nonce: Option<String>,
    pub(crate) code_challenge: Option<String>,
    pub(crate) code_challenge_method: Option<String>,
    pub(crate) prompt: Option<String>,
    pub(crate) max_age: Option<i64>,
    /// RFC 8707: the resource the token is for (a coding agent's: the MCP gateway)
    pub(crate) resource: Option<String>,
}

impl AuthQ {
    /// This request again (for after sign-in or consent), without `prompt`, with `max_age`.
    pub(crate) fn again(&self, max_age: Option<i64>) -> String {
        let mut parts = vec![];
        for (k, v) in [
            ("response_type", &self.response_type),
            ("client_id", &self.client_id),
            ("redirect_uri", &self.redirect_uri),
            ("scope", &self.scope),
            ("state", &self.state),
            ("nonce", &self.nonce),
            ("code_challenge", &self.code_challenge),
            ("code_challenge_method", &self.code_challenge_method),
            ("resource", &self.resource),
        ] {
            if let Some(v) = v {
                parts.push(format!("{k}={}", urlencoding::encode(v)));
            }
        }
        if let Some(m) = max_age.or(self.max_age) {
            parts.push(format!("max_age={m}"));
        }
        format!("/oauth/authorize?{}", parts.join("&"))
    }
}

/// `base` with these query pairs added.
pub fn with_query(base: &str, pairs: &[(&str, &str)]) -> String {
    let q: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={}", urlencoding::encode(v))).collect();
    format!("{base}{}{}", if base.contains('?') { "&" } else { "?" }, q.join("&"))
}

/// PKCE: base64url(SHA-256(verifier)) == challenge, with a well-formed verifier (RFC 7636 §4.1).
pub fn pkce_ok(verifier: &str, challenge: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && verifier.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        && s::ct_eq(&B64.encode(Sha256::digest(verifier.as_bytes())), challenge)
}

pub fn valid_challenge(c: &str) -> bool {
    c.len() == 43 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn valid_nonce(n: &str) -> bool {
    (1..=256).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_graphic())
}

pub fn valid_state(s: &str) -> bool {
    (8..=256).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b))
}

/// The OIDC scopes asked for that OwnWing knows, in its order.
fn known_scopes(scope: &str) -> Vec<String> {
    let asked: Vec<&str> = scope.split(' ').collect();
    SCOPES.iter().filter(|s| asked.contains(s)).map(|s| s.to_string()).collect()
}

/// An error before the redirect URI is known to be the app's: a page, never a redirect (OwnWing's
/// error page for a browser, the usual JSON otherwise).
pub fn page_err(headers: &HeaderMap, msg: &str, title: &str, text: &str) -> Response {
    crate::page::problem(headers, StatusCode::BAD_REQUEST, msg, crate::page::Problem { title, text, action: (&t("page.back_to_ownwing", "Back to OwnWing", &[]), "/"), danger: false })
}

/// The app's scopes for this person: none for the phone (its modules get theirs by exchange),
/// "access" for a protected site they may open (`Allow`).
pub fn app_scopes(st: &AppState, user: &User, app: &Application) -> Result<Vec<String>, Denied> {
    match app.kind {
        AppKind::Native => Ok(vec![]),
        AppKind::Proxy if crate::outpost::may_open(user, app) => Ok(vec!["access".into()]),
        AppKind::Proxy => Err(Denied::NoAccess),
        AppKind::Web => may_use(st, user, &app.id),
    }
}

async fn authorize(State(st): St, headers: HeaderMap, Query(q): Query<AuthQ>) -> Response {
    if q.client_id.as_deref().is_some_and(crate::agents::is_agent) {
        return crate::agents::authorize(&st, &headers, &q);
    }
    let Some(app) = q.client_id.as_deref().and_then(|c| st.apps.enabled(c)) else {
        return page_err(&headers, "Unknown app.", &t("page.app_unknown_title", "This app isn't known here", &[]), &t("page.app_unknown_text", "OwnWing doesn't know the app that sent you, or it is turned off. Open it again from your apps; if it keeps happening, an admin can check it in OwnWing › Single sign-on.", &[]));
    };
    let Some(redirect) = q.redirect_uri.clone().filter(|r| app.redirect_ok(r)) else {
        return page_err(&headers, "That address isn't one of this app's.", &t("page.redirect_title", "Can't go back to {app}", &[("app", app.name.as_str().into())]), &t("page.redirect_text", "The app asked to send you back to an address that isn't one of its own, so OwnWing stopped here. An admin can check its redirect addresses in OwnWing › Single sign-on.", &[]));
    };
    let iss = st.env.issuer.clone();
    let state = q.state.clone().unwrap_or_default();
    let back = |error: &str, desc: &str| -> Response {
        let mut pairs = vec![("error", error), ("error_description", desc)];
        if !state.is_empty() {
            pairs.push(("state", state.as_str()));
        }
        pairs.push(("iss", iss.as_str()));
        Redirect::to(&with_query(&redirect, &pairs)).into_response()
    };
    if q.response_type.as_deref() != Some("code") {
        return back("unsupported_response_type", "Only response_type=code.");
    }
    if !valid_state(&state) {
        return back("invalid_request", "state is required (8 to 256 URL-safe characters).");
    }
    if q.code_challenge_method.as_deref() != Some("S256") || !q.code_challenge.as_deref().is_some_and(valid_challenge) {
        return back("invalid_request", "PKCE is required: code_challenge with code_challenge_method=S256.");
    }
    let scope = known_scopes(q.scope.as_deref().unwrap_or(""));
    if !scope.iter().any(|s| s == "openid") {
        return back("invalid_scope", "scope must include openid.");
    }
    if q.nonce.as_deref().is_some_and(|n| !valid_nonce(n)) {
        return back("invalid_request", "Bad nonce.");
    }
    let prompt: Vec<&str> = q.prompt.as_deref().unwrap_or("").split(' ').filter(|p| !p.is_empty()).collect();
    let none = prompt.contains(&"none");
    let e = |v: &str| urlencoding::encode(v).into_owned();
    if prompt.contains(&"login") {
        if none {
            return back("invalid_request", "prompt=login and prompt=none together.");
        }
        // sign in again, then come back asking only that it was within the last minute
        return Redirect::to(&format!("/signin?return={}", e(&q.again(Some(60))))).into_response();
    }
    let signin = |max_age: Option<i64>| Redirect::to(&format!("/signin?return={}", e(&q.again(max_age)))).into_response();
    let Some((sess, user)) = session(&st, &headers) else {
        return if none { back("login_required", "Not signed in.") } else { signin(None) };
    };
    if let Some(m) = q.max_age
        && now_s() - sess.auth_time > m.max(0)
    {
        return if none { back("login_required", "A fresher sign-in is needed.") } else { signin(Some(m)) };
    }
    let ip = s::client_ip(&headers);
    let scopes = match app_scopes(&st, &user, &app) {
        Ok(s) => s,
        Err(why) => {
            let why = if why == Denied::NotReady { "notready" } else { "noaccess" };
            st.audit.log(Entry { event: "app.denied", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "app": app.id, "why": why }) });
            return if none { back("access_denied", "This person doesn't have this app.") } else { Redirect::to(&format!("/denied?app={}&why={why}", e(&app.id))).into_response() };
        }
    };
    let must_consent = (app.consent == Consent::Explicit && !st.consents.has(&user.sub, &app.id, &scopes)) || prompt.contains(&"consent");
    if must_consent {
        if none {
            return back("consent_required", "They haven't agreed to this app yet.");
        }
        return Redirect::to(&format!("/consent?client={}&return={}", e(&app.id), e(&q.again(None)))).into_response();
    }
    let sid = format!("b_{}", sess.sid);
    let code = st.oidc.issue_code(Code::new(&app.id, &redirect, q.code_challenge.as_deref().unwrap_or(""), &user.sub, &sid, sess.auth_time, &sess.amr, q.nonce.clone(), scope));
    tracing::info!("{} signed in to {} (code flow, {})", user.username, app.id, sess.amr);
    st.audit.log(Entry { event: "app.signin", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "app": app.id, "flow": "code" }) });
    Redirect::to(&with_query(&redirect, &[("code", &code), ("state", &state), ("iss", &st.env.issuer)])).into_response()
}

// --- token ---------------------------------------------------------------------------------------

/// An OAuth error answer (RFC 6749 §5.2), never cached.
pub fn oauth_err(status: StatusCode, error: &str, desc: &str) -> Response {
    let mut r = (status, Json(json!({ "error": error, "error_description": desc }))).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r.headers_mut().insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    if status == StatusCode::UNAUTHORIZED {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Basic realm=\"OwnWing\""));
    }
    r
}

pub fn oauth_ok(v: Value) -> Response {
    let mut r = Json(v).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r.headers_mut().insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    r
}

/// The request's parameters: a form (the standard) or a JSON object.
pub fn params(headers: &HeaderMap, body: &Bytes) -> HashMap<String, String> {
    let json = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|c| c.starts_with("application/json"));
    if json {
        serde_json::from_slice::<serde_json::Map<String, Value>>(body)
            .map(|m| m.into_iter().filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string()))).collect())
            .unwrap_or_default()
    } else {
        serde_urlencoded::from_bytes::<Vec<(String, String)>>(body).map(|v| v.into_iter().collect()).unwrap_or_default()
    }
}

/// The calling application: HTTP Basic (`client_secret_basic`), or `client_id` (+ `client_secret`)
/// in the body. A public client sends no secret; it proves itself with PKCE.
pub fn client(st: &AppState, headers: &HeaderMap, p: &HashMap<String, String>) -> Result<Application, Response> {
    let basic = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Basic ")).and_then(|b| STANDARD.decode(b.trim()).ok()).and_then(|b| String::from_utf8(b).ok()).and_then(|s| {
        let (id, secret) = s.split_once(':')?;
        Some((urlencoding::decode(id).ok()?.into_owned(), urlencoding::decode(secret).ok()?.into_owned()))
    });
    let (id, secret) = match (&basic, p.get("client_id")) {
        (Some((a, _)), Some(b)) if a != b => return Err(oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "Two different client ids.")),
        (Some((id, secret)), _) => (id.clone(), Some(secret.clone()).filter(|s| !s.is_empty())),
        (None, Some(id)) => (id.clone(), p.get("client_secret").cloned()),
        (None, None) => return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "Who is asking? Send client_id.")),
    };
    let Some(app) = st.apps.enabled(&id) else { return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "Unknown app.")) };
    if !secret_ok(&app, secret.as_deref()) {
        st.audit.log(Entry { event: "oauth.client.failed", actor: None, subject: Some(&app.id), ip: Some(&s::client_ip(headers)), detail: Value::Null });
        return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "That client secret is not right."));
    }
    Ok(app)
}

async fn token(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let p = params(&headers, &body);
    if crate::agents::from_agent(&headers, &p) {
        return crate::agents::token(&st, &headers, &p);
    }
    let app = match client(&st, &headers, &p) {
        Ok(a) => a,
        Err(r) => return r,
    };
    match p.get("grant_type").map(String::as_str) {
        Some("authorization_code") => code_grant(&st, &headers, &app, &p),
        Some("refresh_token") => refresh_grant(&st, &headers, &app, &p),
        Some(GRANT_EXCHANGE) => exchange_grant(&st, &app, &p),
        _ => oauth_err(StatusCode::BAD_REQUEST, "unsupported_grant_type", "grant_type is authorization_code, refresh_token or token exchange."),
    }
}

/// Whether the session a grant hangs off is still signed in, and whose it is.
pub fn session_alive(st: &AppState, sid: &str, sub: &str) -> bool {
    match sid.split_once('_') {
        // a coding agent's connection (`agents.rs`): alive while it is connected to this person
        Some(("a", id)) => st.agents.get(id).is_some_and(|a| a.sub.as_deref() == Some(sub)),
        Some(("b", id)) => st.browsers.check(id).as_deref() == Some(sub),
        Some(("d", id)) => st.devices.alive(id).is_some_and(|d| d.sub == sub),
        _ => false,
    }
}

pub fn active(st: &AppState, sub: &str) -> Option<User> {
    st.users.get(sub).filter(User::active)
}

/// The answer of a grant: an ID token (an OwnWing token for this app), an access token, and the
/// refresh token when there is one.
#[allow(clippy::too_many_arguments)]
fn tokens(st: &AppState, app: &Application, user: &User, sid: &str, auth_time: i64, amr: &str, nonce: Option<&str>, oidc_scope: &[String], app_scope: &[String], refresh: Option<(&Family, String)>) -> (Value, String) {
    // an OwnWing token's `scope` is what the person may do in that app; the phone's names its OIDC scopes
    let claim_scope: Vec<String> = if app.kind == AppKind::Native { oidc_scope.to_vec() } else { app_scope.to_vec() };
    let id_token = mint(st, user, &app.id, &claim_scope, auth_time, amr, nonce, app.id_token_seconds.min(300), Some(sid.to_string()));
    let access = st.oidc.issue_access(Access {
        client: app.id.clone(),
        sub: user.sub.clone(),
        sid: sid.into(),
        auth_time,
        amr: amr.into(),
        scope: oidc_scope.to_vec(),
        exp_ms: now_ms() + app.access_token_seconds as u64 * 1000,
        family: refresh.as_ref().map(|(f, _)| f.id.clone()),
    });
    let mut v = json!({ "access_token": access, "token_type": "Bearer", "expires_in": app.access_token_seconds, "id_token": id_token, "scope": oidc_scope.join(" ") });
    if let Some((_, rt)) = refresh {
        v["refresh_token"] = json!(rt);
    }
    (v, access)
}

/// Spends a code for `app` with every check a code gets (single use, its client, its exact
/// redirect URI, the PKCE verifier, an active person, a live session, still their app). A code
/// shown twice ends what it gave the first time (RFC 6749 §4.1.2). Used by `/oauth/token` and the
/// outpost (`outpost.rs`), which redeems its own codes inside OwnWing.
pub fn take_code(st: &AppState, headers: &HeaderMap, app: &Application, code: &str, redirect_uri: Option<&str>, verifier: Option<&str>) -> Result<(Code, User, Vec<String>), &'static str> {
    let (c, user) = spend_code(st, headers, &app.id, code, redirect_uri, verifier)?;
    let Ok(app_scope) = app_scopes(st, &user, app) else { return Err("This person no longer has this app.") };
    Ok((c, user, app_scope))
}

/// `take_code`'s checks but the app's scopes, for any client (a coding agent's too, `agents.rs`).
pub fn spend_code(st: &AppState, headers: &HeaderMap, client: &str, code: &str, redirect_uri: Option<&str>, verifier: Option<&str>) -> Result<(Code, User), &'static str> {
    let c = match st.oidc.redeem(code) {
        Ok(c) => c,
        Err(Some(spent)) => {
            if let Some(f) = &spent.family {
                st.grants.revoke(f, "code reuse");
                st.oidc.drop_family(f);
            }
            for h in &spent.access {
                st.oidc.drop_hash(h, &spent.client);
            }
            st.audit.log(Entry { event: "token.reuse", actor: None, subject: Some(&spent.sub), ip: Some(&s::client_ip(headers)), detail: json!({ "client": spent.client, "what": "code" }) });
            return Err("This code was already used.");
        }
        Err(None) => return Err("Unknown or expired code."),
    };
    if c.client != client {
        return Err("This code is for another app.");
    }
    if redirect_uri != Some(c.redirect_uri.as_str()) {
        return Err("redirect_uri must be the one the code was asked with.");
    }
    if !verifier.is_some_and(|v| pkce_ok(v, &c.challenge)) {
        return Err("The PKCE code_verifier doesn't match.");
    }
    let Some(user) = active(st, &c.sub) else { return Err("This account can't sign in.") };
    if !session_alive(st, &c.sid, &user.sub) {
        return Err("That sign-in has ended.");
    }
    Ok((c, user))
}

fn code_grant(st: &AppState, headers: &HeaderMap, app: &Application, p: &HashMap<String, String>) -> Response {
    let Some(code) = p.get("code") else { return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "code is required.") };
    let (c, user, app_scope) = match take_code(st, headers, app, code, p.get("redirect_uri").map(String::as_str), p.get("code_verifier").map(String::as_str)) {
        Ok(x) => x,
        Err(why) => return oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", why),
    };
    let offline = app.refresh() && c.scope.iter().any(|s| s == "offline_access");
    // a native app signed in through the browser (OwnWing Drive): its own device session, so it
    // outlives the browser's and is listed and revoked like the phone (`device_name`, `device_kind`)
    let mut c = c;
    if offline && app.kind == AppKind::Native && c.sid.starts_with("b_") {
        let name = p.get("device_name").map(|n| n.trim()).filter(|n| !n.is_empty()).unwrap_or(app.name.as_str());
        let expires = now_ms() + u64::from(app.refresh_max_days.max(1)) * 86_400_000;
        match st.devices.create_session(&user.sub, name, p.get("device_kind").map(String::as_str), expires) {
            Ok(d) => {
                st.audit.log(Entry { event: "signin.device", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "id": d, "name": name, "flow": "code", "client": app.id }) });
                crate::notifications::new_device(st, &user, &d, name);
                c.sid = format!("d_{d}");
            }
            Err(e) => return oauth_err(StatusCode::INTERNAL_SERVER_ERROR, "server_error", &e.to_string()),
        }
    }
    let family = if offline {
        match st.grants.create(&app.id, &user.sub, &c.sid, c.auth_time, &c.amr, &c.scope, app.refresh_idle_days, app.refresh_max_days) {
            Ok(f) => Some(f),
            Err(e) => return oauth_err(StatusCode::INTERNAL_SERVER_ERROR, "server_error", &e.to_string()),
        }
    } else {
        None
    };
    let (v, access) = tokens(st, app, &user, &c.sid, c.auth_time, &c.amr, c.nonce.as_deref(), &c.scope, &app_scope, family.as_ref().map(|(f, t)| (f, t.clone())));
    st.oidc.redeemed(code, family.map(|(f, _)| f.id), sha256_hex(&access));
    oauth_ok(v)
}

/// Ends a stolen refresh token's session: its device (or browser) is signed out, and every app
/// drops the person (who signs in again if it really was them).
fn reuse(st: &AppState, headers: &HeaderMap, f: &Family) {
    tracing::warn!("refresh token reuse for {} ({}): session {} ended", f.sub, f.client, f.sid);
    api::end_session(st, &f.sid, "reuse");
    st.events.revoke(&f.sub);
    st.audit.log(Entry { event: "token.reuse", actor: None, subject: Some(&f.sub), ip: Some(&s::client_ip(headers)), detail: json!({ "client": f.client, "what": "refresh", "generation": f.generation, "session": f.sid }) });
}

fn refresh_grant(st: &AppState, headers: &HeaderMap, app: &Application, p: &HashMap<String, String>) -> Response {
    let bad = |d: &str| oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", d);
    let Some(rt) = p.get("refresh_token") else { return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "refresh_token is required.") };
    let (f, next) = match st.grants.rotate(rt, &app.id) {
        Rotate::Ok(f, next) => (f, next),
        Rotate::Reuse(f) => {
            reuse(st, headers, &f);
            return bad("This refresh token was already used. Sign in again.");
        }
        Rotate::Invalid => return bad("Unknown, expired or revoked refresh token."),
    };
    let end = |why: &str| {
        st.grants.revoke(&f.id, why);
        st.oidc.drop_family(&f.id);
    };
    let Some(user) = active(st, &f.sub) else {
        end("inactive");
        return bad("This account can't sign in.");
    };
    if !session_alive(st, &f.sid, &user.sub) {
        end("signout");
        return bad("That sign-in has ended.");
    }
    let Ok(app_scope) = app_scopes(st, &user, app) else {
        end("access");
        return bad("This person no longer has this app.");
    };
    st.oidc.drop_family(&f.id);
    let (v, _) = tokens(st, app, &user, &f.sid, f.auth_time, &f.amr, None, &f.scope, &app_scope, Some((&f, next)));
    oauth_ok(v)
}

/// RFC 8693: the phone's access token → a module's OwnWing token (`amr ["device"]`, five minutes), as
/// the modules' `/api/auth/phone` expects.
fn exchange_grant(st: &AppState, app: &Application, p: &HashMap<String, String>) -> Response {
    if app.id == crate::agents::GATEWAY {
        return crate::agents::exchange(st, app, p);
    }
    if app.kind != AppKind::Native {
        return oauth_err(StatusCode::BAD_REQUEST, "unauthorized_client", "Only the OwnWing app exchanges tokens.");
    }
    if p.get("subject_token_type").map(String::as_str) != Some(TYPE_ACCESS) {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "subject_token_type must be an access token.");
    }
    let Some(acc) = p.get("subject_token").and_then(|t| st.oidc.access(t)).filter(|a| a.client == app.id) else {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", "Unknown or expired access token.");
    };
    let Some(user) = active(st, &acc.sub).filter(|u| session_alive(st, &acc.sid, &u.sub)) else {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", "This device is signed out of OwnWing.");
    };
    let Some(aud) = p.get("audience").filter(|a| st.apps.enabled(a).is_some_and(|x| x.kind == AppKind::Web)) else {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_target", "Unknown app.");
    };
    match may_use(st, &user, aud) {
        Ok(scopes) => oauth_ok(json!({
            "access_token": mint(st, &user, aud, &scopes, acc.auth_time, "device", None, EXCHANGE_SECONDS, Some(acc.sid.clone())),
            "issued_token_type": TYPE_JWT, "token_type": "N_A", "expires_in": EXCHANGE_SECONDS,
        })),
        Err(Denied::NotReady) => oauth_err(StatusCode::FORBIDDEN, "access_denied", &t("err.app_not_ready", "This app isn't ready for more people yet.", &[])),
        Err(Denied::NoAccess) => oauth_err(StatusCode::FORBIDDEN, "access_denied", &t("err.you_dont_have_this_app_ask", "You don't have this app. Ask your OwnWing admin.", &[])),
    }
}

// --- userinfo, revoke, logout ----------------------------------------------------------------------

pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim)
}

async fn userinfo(State(st): St, headers: HeaderMap) -> Response {
    let who = bearer(&headers).and_then(|t| st.oidc.access(t)).and_then(|a| active(&st, &a.sub).filter(|u| session_alive(&st, &a.sid, &u.sub)));
    let Some(u) = who else {
        let mut r = oauth_err(StatusCode::UNAUTHORIZED, "invalid_token", "Unknown or expired access token.");
        r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer error=\"invalid_token\""));
        return r;
    };
    let mut info = json!({ "sub": u.sub, "name": u.name, "preferred_username": u.username, "usr": u.username, "kind": u.kind.as_str(), "theme": u.theme() });
    if let Some(l) = u.locale() {
        info["locale"] = l.into(); // OIDC: a claim without a value is left out
    }
    oauth_ok(info)
}

/// RFC 7009: the app gives back a refresh token (its whole family ends) or an access token. Always
/// 200, whatever the token was.
async fn revoke(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let p = params(&headers, &body);
    if crate::agents::from_agent(&headers, &p) {
        return crate::agents::revoke_token(&st, &headers, &p);
    }
    let app = match client(&st, &headers, &p) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let t = p.get("token").map(String::as_str).unwrap_or("");
    if let Some(f) = st.grants.family_of(t).filter(|f| f.client == app.id && f.revoked_at.is_none()) {
        st.grants.revoke(&f.id, "revoked");
        st.oidc.drop_family(&f.id);
        // the phone giving back its refresh token is the phone signing itself out
        if app.kind == AppKind::Native {
            api::end_session(&st, &f.sid, "signout");
        }
        st.audit.log(Entry { event: "token.revoke", actor: Some(&f.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "client": app.id }) });
    } else {
        st.oidc.drop_token(t, &app.id);
    }
    oauth_ok(json!({}))
}

#[derive(Deserialize)]
struct LogoutQ {
    client_id: Option<String>,
    id_token_hint: Option<String>,
    post_logout_redirect_uri: Option<String>,
    state: Option<String>,
}

/// RP-initiated logout: this browser is signed out of OwnWing, then goes back to the app's
/// registered sign-out address (exact), or to the sign-in page.
async fn logout(State(st): St, headers: HeaderMap, Query(q): Query<LogoutQ>) -> Response {
    let client = q.client_id.clone().or_else(|| q.id_token_hint.as_deref().and_then(|t| crate::token::audience_of(&st.key.verifying_key(), t)));
    if let Some((sess, user)) = session(&st, &headers) {
        api::end_session(&st, &format!("b_{}", sess.sid), "signout");
        st.audit.log(Entry { event: "signout", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "client": client }) });
    }
    let to = match (client.and_then(|c| st.apps.enabled(&c)), q.post_logout_redirect_uri) {
        (Some(app), Some(uri)) if app.post_logout_uris.iter().any(|u| *u == uri) => match q.state.filter(|s| valid_state(s)) {
            Some(state) => with_query(&uri, &[("state", &state)]),
            None => uri,
        },
        _ => "/signin".to_string(),
    };
    with_cookies(Redirect::to(&to).into_response(), vec![s::clear_cookie(s::SESSION_COOKIE), s::clear_cookie(s::ENROLL_COOKIE)])
}

// --- consent (the consent stage, for applications marked explicit) ---------------------------------

#[derive(Deserialize)]
struct ConsentQ {
    client: Option<String>,
}

/// What the app asks for, in words: `{app:{id,name,detail}, scopes:[{id,label}]}`.
async fn consent_info(State(st): St, headers: HeaderMap, Query(q): Query<ConsentQ>) -> Response {
    let Some((_, user)) = session(&st, &headers) else { return api::signed_out() };
    let Some(app) = q.client.as_deref().and_then(|c| st.apps.enabled(c)) else { return err(StatusCode::NOT_FOUND, &t("err.unknown_app", "Unknown app.", &[])) };
    let scopes = app_scopes(&st, &user, &app).unwrap_or_default();
    let def = st.users.app(&app.id);
    let labels: Vec<Value> = scopes.iter().map(|s| json!({ "id": s, "label": def.and_then(|d| d.scopes.iter().find(|(x, _)| x == s)).map_or(s.as_str(), |(_, l)| l.as_str()) })).collect();
    api::ok(json!({ "app": { "id": app.id, "name": app.name, "detail": def.map_or("", |d| d.detail.as_str()) }, "scopes": labels, "given": st.consents.has(&user.sub, &app.id, &scopes) }))
}

/// `{client}`: they agree that this app may get what it asks for now.
async fn consent_give(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some((_, user)) = session(&st, &headers) else { return api::signed_out() };
    let b = api::body_json(&body);
    let Some(app) = b.get("client").and_then(Value::as_str).and_then(|c| st.apps.enabled(c)) else { return err(StatusCode::NOT_FOUND, &t("err.unknown_app", "Unknown app.", &[])) };
    let Ok(scopes) = app_scopes(&st, &user, &app) else { return err(StatusCode::FORBIDDEN, &t("err.you_dont_have_this_app", "You don't have this app.", &[])) };
    if let Err(e) = st.consents.give(&user.sub, &app.id, &scopes) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    st.audit.log(Entry { event: "consent.give", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "app": app.id, "scopes": scopes }) });
    api::ok(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_rfc7636_appendix_b() {
        assert!(pkce_ok("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
        assert!(!pkce_ok("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXl", "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
        assert!(!pkce_ok("short", "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
        assert!(valid_challenge("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
        assert!(!valid_challenge("plain-verifier-is-not-a-challenge"));
    }

    #[test]
    fn scopes_and_queries() {
        assert_eq!(known_scopes("profile openid email offline_access"), vec!["openid", "profile", "offline_access"]);
        assert_eq!(with_query("https://a.example.com/cb", &[("code", "x y"), ("state", "s")]), "https://a.example.com/cb?code=x%20y&state=s");
        assert_eq!(with_query("https://a.example.com/cb?v=1", &[("code", "c")]), "https://a.example.com/cb?v=1&code=c");
        let q = AuthQ { client_id: Some("photos".into()), prompt: Some("login".into()), state: Some("abcdefgh".into()), ..Default::default() };
        assert_eq!(q.again(Some(60)), "/oauth/authorize?client_id=photos&state=abcdefgh&max_age=60");
    }

    #[test]
    fn codes_are_single_use_and_remember_what_they_gave() {
        let o = Oidc::default();
        let code = o.issue_code(Code::new("photos", "https://photos.example.com/auth/callback", "c", "owner", "b_abc123", 1, "passkey", None, vec!["openid".into()]));
        assert!(code.starts_with("hac_"));
        assert!(o.redeem(&code).is_ok());
        o.redeemed(&code, Some("fam".into()), "h".into());
        let Err(Some(spent)) = o.redeem(&code) else { panic!("second use") };
        assert_eq!(spent.family.as_deref(), Some("fam"));
        assert!(matches!(o.redeem("hac_nope"), Err(None)));
    }

    #[test]
    fn access_tokens_end_with_their_session() {
        let o = Oidc::default();
        let a = |sid: &str| Access { client: "ownwing-ios".into(), sub: "owner".into(), sid: sid.into(), auth_time: 1, amr: "passcode".into(), scope: vec![], exp_ms: now_ms() + 60_000, family: Some(format!("f{sid}")) };
        let t1 = o.issue_access(a("d_one111"));
        let t2 = o.issue_access(a("d_two222"));
        assert!(o.access(&t1).is_some() && o.access("hat_nope").is_none() && o.access("hid_x").is_none());
        o.drop_session("d_one111");
        assert!(o.access(&t1).is_none() && o.access(&t2).is_some());
        o.drop_family("fd_two222");
        assert!(o.access(&t2).is_none());
    }
}

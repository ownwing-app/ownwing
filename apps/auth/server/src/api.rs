//! OwnWing's routes (packages/contracts/auth/README.md): the authorize redirect, sign-in with Face ID or
//! a passcode, setup links, the phone's token endpoint, and the account page's API. Every session,
//! phone and passkey belongs to one person (ADR 0006); admin routes are in admin.rs.
use std::sync::Arc;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::services::{ServeDir, ServeFile};

use crate::AppState;
use crate::applications::AppKind;
use crate::audit::Entry;
use crate::browsers;
use crate::env::now_s;
use crate::policy;
use crate::session::{self as s, Session};
use crate::token::{Claims, kid, random_b64, sign};
use crate::users::{self, Kind, PasscodeCheck, User};
use crate::lang::t;

pub type St = State<Arc<AppState>>;

pub fn j(status: StatusCode, v: Value) -> Response {
    let mut r = (status, Json(v)).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
pub fn err(status: StatusCode, msg: &str) -> Response {
    j(status, json!({ "ok": false, "error": msg }))
}
pub fn ok(v: Value) -> Response {
    j(StatusCode::OK, json!({ "ok": true, "data": v }))
}
pub fn with_cookies(mut r: Response, cookies: Vec<HeaderValue>) -> Response {
    for c in cookies {
        r.headers_mut().append(header::SET_COOKIE, c);
    }
    r
}
pub fn body_json(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or(json!({}))
}

/// This browser's OwnWing session and whose it is: a valid cookie whose browser record is still
/// signed in, of a person who may sign in.
pub fn session(st: &AppState, headers: &HeaderMap) -> Option<(Session, User)> {
    let sess = s::verify_session(s::cookie(headers, s::SESSION_COOKIE).as_deref())?;
    let sub = st.browsers.check(&sess.sid)?;
    let user = st.users.get(&sub).filter(User::active)?;
    Some((sess, user))
}

/// Who is calling an account or admin route: a browser session, or a native app (`Authorization:
/// Bearer <access token>`). `fresh`: they proved who they are in the last half hour (a browser) or
/// signed OwnWing Drive in during the last two minutes, or the phone sent a step-up token of its
/// own session (`X-OwnWing-Step-Up`, Face ID with its key).
pub struct Caller {
    pub user: User,
    pub fresh: bool,
    /// the session calling: `b_<browser>` or `d_<device>`
    pub sid: Option<String>,
    /// when that session's person last proved who they are (seconds)
    pub auth_time: i64,
}

impl Caller {
    /// This browser's or this phone's own id, as the lists of devices name it.
    pub fn own_id(&self) -> Option<&str> {
        self.sid.as_deref().and_then(|s| s.split_once('_')).map(|(_, id)| id)
    }
}

pub const FRESH_S: i64 = 30 * 60;
/// How long a phone's step-up counts for OwnWing's own changes (a token lives at most 60 s, so a
/// series of admin changes needs a step-up each minute).
pub const FRESH_STEP_UP_S: i64 = 120;

pub fn caller(st: &AppState, headers: &HeaderMap) -> Option<Caller> {
    if let Some(tok) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim) {
        // the phone's access token (`oidc.rs`), on its live device session
        let a = st.oidc.access(tok).filter(|a| st.apps.get(&a.client).is_some_and(|x| x.kind == AppKind::Native))?;
        let dev = st.devices.alive(a.sid.strip_prefix("d_")?).filter(|d| d.sub == a.sub)?;
        let user = st.users.get(&dev.sub).filter(User::active)?;
        // fresh: a step-up of its own session (the phone's Face ID key)
        let fresh = headers.get("x-ownwing-step-up").and_then(|v| v.to_str().ok()).is_some_and(|t| crate::flows::step_up_ok(st, t, crate::flows::OWNWING_ID_AUDIENCE, &a.sid, &user.sub, FRESH_STEP_UP_S));
        return Some(Caller { user, fresh, sid: Some(a.sid), auth_time: a.auth_time });
    }
    let (sess, user) = session(st, headers)?;
    Some(Caller { user, fresh: now_s() - sess.auth_time <= FRESH_S, sid: Some(format!("b_{}", sess.sid)), auth_time: sess.auth_time })
}

pub fn signed_out() -> Response {
    err(StatusCode::UNAUTHORIZED, &t("err.sign_in_first", "Sign in first.", &[]))
}

/// A change that needs them to have proved who they are just now.
pub fn not_fresh() -> Response {
    j(StatusCode::FORBIDDEN, json!({ "ok": false, "error": t("err.confirm_its_you_first", "Confirm it's you first.", &[]), "reauth": true }))
}

/// A browser just signed in: its record (device, browser, how) and its cookie. Signing in again on
/// the same browser (to confirm it's you, or as someone else) replaces its old record.
pub fn start_session(st: &AppState, headers: &HeaderMap, sub: &str, amr: &str, hint: Option<&str>) -> Result<HeaderValue, Response> {
    if let Some(old) = s::verify_session(s::cookie(headers, s::SESSION_COOKIE).as_deref()).map(|x| x.sid) {
        end_session(st, &format!("b_{old}"), "replaced");
    }
    let exp = s::session_expiry();
    let sid = st
        .browsers
        .create(sub, &browsers::device_of(headers, hint), &browsers::browser_of(headers), amr, exp)
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    let v = s::issue_session(amr, &sid, exp, None).ok_or_else(|| err(StatusCode::INTERNAL_SERVER_ERROR, &t("err.ownwing_id_has_no_session", "OwnWing has no session secret configured.", &[])))?;
    Ok(s::set_cookie(s::SESSION_COOKIE, &v, exp, s::https(headers)))
}

pub fn router(state: Arc<AppState>) -> Router {
    let web = state.env.web.clone();
    let spa = ServeDir::new(&web).append_index_html_on_directories(false).fallback(ServeFile::new(format!("{web}/index.html")));
    Router::new()
        .route("/.well-known/jwks.json", get(jwks))
        .route("/api/me", get(me))
        .route("/api/signout", post(signout))
        .route("/api/prefs", get(prefs_get).put(prefs_put))
        .route("/api/welcome", get(welcome_info).post(welcome))
        .route("/api/setup", get(setup_info).post(setup_owner))
        .route("/api/passkeys", get(passkeys_list).post(passkeys_add).delete(passkeys_remove))
        .route("/api/passkeys/options", post(passkeys_register_options))
        .route("/api/devices", get(devices_list).delete(devices_revoke))
        .route("/api/account/passcode", post(change_passcode))
        .route("/api/account/activity", get(activity))
        .route("/api/account", get(account).post(account))
        .route("/api/apps", get(apps))
        .route("/icons/ext/{file}", get(extension_icon))
        .route("/api/account/verify", post(account_verify))
        .route("/api/account/totp", get(totp_status).post(totp_begin).delete(totp_remove))
        .route("/api/account/totp/confirm", post(totp_confirm))
        .route("/api/account/device-key", post(crate::attest::device_key_enroll).delete(device_key_remove))
        .route("/api/account/device-key/challenge", post(crate::attest::challenge))
        .merge(crate::admin::routes())
        .merge(crate::app_passwords::routes())
        .merge(crate::agents::routes())
        .merge(crate::workspace::routes())
        .merge(crate::notifications::routes())
        .merge(crate::mcp::routes(state.clone()))
        .merge(crate::oidc::routes())
        .merge(crate::flows::routes())
        .merge(crate::outpost::routes())
        .fallback_service(spa)
        .layer(middleware::from_fn_with_state(state.clone(), same_origin))
        .layer(middleware::from_fn(security_headers))
        .layer(middleware::from_fn_with_state(state.clone(), crate::lang::layer))
        // outermost: X-Real-IP is the client's address from here on (believed only from the proxy)
        .layer(middleware::from_fn_with_state(state.proxy.clone(), stack::proxy::layer))
        .with_state(state)
}

/// Where clients come with credentials of their own and never the browser's cookie: the OAuth
/// endpoints (a client secret, PKCE, a refresh or bearer token), OwnWing's MCP server (an
/// exchanged token) and the stack's internal calls (a service key or a bearer token).
fn cookieless(path: &str) -> bool {
    matches!(path, "/oauth/token" | "/oauth/revoke" | "/oauth/register" | "/oauth/introspect" | "/oauth/userinfo" | "/mcp") || path.starts_with("/internal/")
}

/// Cross-site request forgery. The session cookie is `SameSite=Lax`, which stops other sites but
/// not a sibling subdomain (an extension at `x.<domain>` is the same site), so every change (any
/// method but GET, HEAD, OPTIONS) outside `cookieless` must come from OwnWing's own pages:
///
/// - **A browser** (it sends `Origin` or `Sec-Fetch-Site` with every such request): `Sec-Fetch-Site:
///   same-origin`, or, from a browser without it, an `Origin` that is exactly OwnWing's; and a body
///   is JSON (`Content-Type: application/json`, which no form or `no-cors` request can send).
/// - **Anything else** (the phone, the gateway, a script) holds its own
///   credentials: it passes, unless it carries OwnWing's cookies without a bearer token (only a
///   browser holds them, and a browser would have said where it came from).
pub fn from_here(issuer: &str, h: &HeaderMap) -> Result<(), (StatusCode, &'static str)> {
    let text = |n: header::HeaderName| h.get(n).and_then(|v| v.to_str().ok());
    let fetch_site = text(header::HeaderName::from_static("sec-fetch-site"));
    let origin = text(header::ORIGIN);
    if fetch_site.is_some() || origin.is_some() {
        let same = match fetch_site {
            Some(site) => site == "same-origin",
            None => origin.is_some_and(|o| crate::applications::origin(issuer).as_deref() == Some(o)),
        };
        if !same {
            return Err((StatusCode::FORBIDDEN, "OwnWing takes changes only from its own pages."));
        }
        let body = h.contains_key(header::TRANSFER_ENCODING) || text(header::CONTENT_LENGTH).is_some_and(|l| l.trim() != "0");
        let json = text(header::CONTENT_TYPE).is_some_and(|c| c.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"));
        if body && !json {
            return Err((StatusCode::UNSUPPORTED_MEDIA_TYPE, "Send JSON (Content-Type: application/json)."));
        }
        return Ok(());
    }
    let bearer = text(header::AUTHORIZATION).is_some_and(|a| a.starts_with("Bearer "));
    if !bearer && (s::cookie(h, s::SESSION_COOKIE).is_some() || s::cookie(h, s::ENROLL_COOKIE).is_some()) {
        return Err((StatusCode::FORBIDDEN, "OwnWing takes changes only from its own pages."));
    }
    Ok(())
}

async fn same_origin(State(st): St, req: Request, next: Next) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe
        && !cookieless(req.uri().path())
        && let Err((status, why)) = from_here(&st.env.issuer, req.headers())
    {
        return err(status, why);
    }
    next.run(req).await
}

/// OwnWing's pages run only their own scripts (`/theme.js` and the built bundle; no inline
/// script, no eval) and talk only to OwnWing. Styles allow inline ones (React's `style`
/// attributes); images come from anywhere (an extension's or a custom app icon, a hub thumbnail).
/// A page that sets its own (`page.rs`) keeps it.
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src * data: blob:; font-src 'self' data:; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// The sign-in page must never be framed by another site, and assets are immutable.
async fn security_headers(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    }
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    if path.starts_with("/assets/") {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
    } else if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    res
}

async fn jwks(State(st): St) -> Response {
    let pk = st.key.verifying_key();
    use base64::Engine;
    let x = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(pk.as_bytes());
    Json(json!({ "keys": [ { "kty": "OKP", "crv": "Ed25519", "alg": "EdDSA", "use": "sig", "kid": kid(&pk), "x": x } ] })).into_response()
}

// --- who may use which app -------------------------------------------------------------------

/// Why someone gets no token for an app.
#[derive(Debug, PartialEq)]
pub enum Denied {
    /// no role in it (or their kind allows nothing of their role)
    NoAccess,
    /// the app isn't ready for everyone yet (its application's `multiUser`); only the owner may use it
    NotReady,
}

/// The scopes `user` gets in `app` (an enabled web application), or why they get none.
pub fn may_use(st: &AppState, user: &User, app: &str) -> Result<Vec<String>, Denied> {
    let Some(a) = st.apps.enabled(app).filter(|a| a.kind == AppKind::Web) else { return Err(Denied::NoAccess) };
    let scopes = st.users.scopes(user, app);
    if scopes.is_empty() {
        return Err(Denied::NoAccess);
    }
    if !user.is_owner() && !a.multi_user {
        return Err(Denied::NotReady);
    }
    Ok(scopes)
}

/// The web apps this person can open, in the registry's order, each with their scopes there.
fn openable(st: &AppState, user: &User) -> Vec<(crate::applications::Application, Vec<String>)> {
    st.apps.all().into_iter().filter(|a| a.enabled && a.kind == AppKind::Web).filter_map(|a| may_use(st, user, &a.id).ok().map(|s| (a, s))).collect()
}

/// The apps this person can open, for the account page and the phone.
pub fn apps_for(st: &AppState, user: &User) -> Value {
    Value::Array(
        openable(st, user)
            .into_iter()
            .map(|(app, scopes)| {
                // its launcher colour: Home's letter tile when an extension has no icon of its own
                let color = app.launcher(&st.env.issuer, st.users.extension(&app.id))["color"].clone();
                let mut v = json!({ "id": app.id, "name": app.name, "detail": st.users.app(&app.id).map_or("", |d| d.detail.as_str()), "url": app.home_url(), "scopes": scopes, "core": crate::users::core(&app.id).is_some(), "color": color });
                // what it speaks besides English: the language list says which apps have which
                if let Some(l) = crate::applications::languages(&app.id, st.users.extension(&app.id)) {
                    v["languages"] = json!(l);
                }
                v
            })
            .collect(),
    )
}

/// The protected sites this person may open (`outpost.rs`), for the account page.
pub fn sites_for(st: &AppState, user: &User) -> Value {
    Value::Array(
        st.apps
            .all()
            .into_iter()
            .filter(|a| a.enabled && a.kind == AppKind::Proxy && crate::outpost::may_open(user, a))
            .filter_map(|a| Some(json!({ "id": a.id, "name": a.name, "url": format!("https://{}/", a.host.as_deref()?) })))
            .collect(),
    )
}

/// An OwnWing token for `aud`. `sid`: the session it comes from (`b_<browser>` or `d_<device>`).
#[allow(clippy::too_many_arguments)]
pub fn mint(st: &AppState, user: &User, aud: &str, scopes: &[String], auth_time: i64, amr: &str, nonce: Option<&str>, lifetime: i64, sid: Option<String>) -> String {
    let now = now_s();
    sign(
        &st.key,
        &Claims {
            iss: st.env.issuer.clone(),
            sub: user.sub.clone(),
            aud: aud.into(),
            iat: now,
            exp: now + lifetime,
            jti: random_b64(16),
            auth_time,
            amr: vec![amr.into()],
            nonce: nonce.map(str::to_string),
            name: Some(user.name.clone()),
            usr: Some(user.username.clone()),
            kind: Some(user.kind.as_str().into()),
            scope: Some(scopes.join(" ")),
            theme: Some(user.theme().into()),
        locale: user.locale().map(Into::into),
            sid,
            acr: None,
            act: None,
            access: None,
        },
    )
}

async fn me(State(st): St, headers: HeaderMap) -> Response {
    match session(&st, &headers) {
        Some((sess, user)) => {
            let body = json!({
                "signedIn": true, "authTime": sess.auth_time, "amr": sess.amr, "hasPasskeys": st.passkeys.has_any(),
                "user": user.public(), "apps": apps_for(&st, &user), "admin": user.kind == Kind::Admin, "theme": user.theme(), "locale": user.locale(), "mfa": user.totp.is_some(),
                "sites": sites_for(&st, &user),
            });
            ok(body)
        }
        None => ok(json!({ "signedIn": false, "hasPasskeys": st.passkeys.has_any(), "setupNeeded": !st.users.has_owner() })),
    }
}

/// A try the policies refused (`policy.rs`): 429 with when to come back.
pub fn refused(st: &AppState, headers: &HeaderMap, r: policy::Refused, username: Option<&str>) -> Response {
    st.audit.log(Entry { event: "signin.throttled", actor: None, subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "username": username, "retryAfter": r.retry_after(), "locked": matches!(r, policy::Refused::Locked(_)) }) });
    let mut res = j(StatusCode::TOO_MANY_REQUESTS, json!({ "ok": false, "error": r.message(), "retryAfter": r.retry_after() }));
    res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(r.retry_after()));
    res
}

/// One try from this address, when no username is involved (a passkey, a setup or invite link).
pub fn attempt(st: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    st.throttle.attempt(&s::client_ip(headers), None).map_err(|r| refused(st, headers, r, None))
}

/// Checks a passcode sign-in off the async threads, with the policies (windows and the account's
/// lockout). `Err` is the answer to send.
pub async fn check_passcode(st: &Arc<AppState>, headers: &HeaderMap, username: String, passcode: Option<&str>, wrong: StatusCode) -> Result<User, Response> {
    let ip = s::client_ip(headers);
    // the account the lockout counts against: the username typed, known or not
    let account = Some(username.clone());
    if let Err(r) = st.throttle.attempt(&ip, account.as_deref()) {
        return Err(refused(st, headers, r, account.as_deref()));
    }
    let Some(passcode) = passcode.filter(|p| !p.is_empty()).map(str::to_string) else {
        return Err(err(StatusCode::BAD_REQUEST, &t("err.enter_your_passcode", "Enter your passcode.", &[])));
    };
    let (st2, u2) = (st.clone(), username.clone());
    let res = tokio::task::spawn_blocking(move || st2.users.check_passcode(&u2, &passcode)).await.unwrap_or(PasscodeCheck::Wrong(None));
    match res {
        PasscodeCheck::Ok(b) => {
            // with a second factor still to come, the account's misses count on until the code is right
            if b.0.totp.is_none() {
                st.throttle.succeeded(&ip, account.as_deref());
            }
            Ok(b.0)
        }
        PasscodeCheck::Suspended(sub) => {
            st.audit.log(Entry { event: "signin.paused", actor: None, subject: Some(&sub), ip: Some(&ip), detail: json!({ "username": username }) });
            Err(err(StatusCode::FORBIDDEN, &t("err.this_account_is_paused_ask", "This account is paused. Ask your OwnWing admin.", &[])))
        }
        PasscodeCheck::Wrong(sub) => {
            st.audit.log(Entry { event: "signin.failed", actor: None, subject: sub.as_deref(), ip: Some(&ip), detail: json!({ "username": username, "method": "passcode" }) });
            if let Some(secs) = account.as_deref().and_then(|a| st.throttle.missed(a)) {
                st.audit.log(Entry { event: "signin.locked", actor: None, subject: sub.as_deref(), ip: Some(&ip), detail: json!({ "username": account, "seconds": secs }) });
            }
            Err(err(wrong, &t("err.that_username_or_passcode_is", "That username or passcode is not right.", &[])))
        }
    }
}

/// A session ended (`b_<browser>` or `d_<device>`): its record is signed out, its refresh and
/// access tokens end with it, and the apps that drop single sessions are told (`logout`).
pub fn end_session(st: &AppState, sid: &str, why: &str) {
    let sub = match sid.split_once('_') {
        Some(("b", id)) => {
            let sub = st.browsers.owner_of(id);
            let _ = st.browsers.revoke(id);
            sub
        }
        Some(("d", id)) => {
            let sub = st.devices.owner_of(id);
            let _ = st.devices.revoke(id);
            sub
        }
        _ => return,
    };
    st.grants.revoke_session(sid, why);
    st.oidc.drop_session(sid);
    st.outpost.forget_all();
    if let Some(sub) = sub {
        st.events.logout(&sub, sid, &st.apps.session_logout_apps());
    }
}

/// Signs a person out of everything here (every browser, phone, refresh and access token, app
/// password), and tells every app to drop their sessions.
pub fn sign_out_everywhere(st: &AppState, sub: &str, why: &str) {
    let _ = st.browsers.revoke_all(sub);
    crate::app_passwords::revoke_everything(st, sub);
    crate::agents::disconnect_all(st, sub, why);
    let _ = st.devices.revoke_all(sub);
    st.grants.revoke_sub(sub, why);
    st.oidc.drop_sub(sub);
    st.outpost.forget_all();
    st.events.revoke(sub);
}

/// Signing out here also signs this browser's record out, so the cookie is dead even if kept.
async fn signout(State(st): St, headers: HeaderMap) -> Response {
    if let Some(sid) = s::verify_session(s::cookie(&headers, s::SESSION_COOKIE).as_deref()).map(|x| x.sid) {
        end_session(&st, &format!("b_{sid}"), "signout");
    }
    with_cookies(ok(json!({})), vec![s::clear_cookie(s::SESSION_COOKIE), s::clear_cookie(s::ENROLL_COOKIE)])
}

// --- light or dark, for every app ------------------------------------------------------------

/// `{theme, locale}`: this person's light or dark and language for the whole suite (a browser
/// session or a phone); `locale` null = automatic.
async fn prefs_get(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "theme": c.user.theme(), "locale": c.user.locale() }))
}

/// `{theme?: "system"|"light"|"dark", locale?: "<BCP 47>"|""}` (at least one; "" = automatic): set
/// once, every app follows (a `prefs` event tells them both).
async fn prefs_put(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let body = body_json(&body);
    let (theme, locale) = (body.get("theme"), body.get("locale"));
    if theme.is_none() && locale.is_none() {
        return err(StatusCode::BAD_REQUEST, &t("err.nothing_to_change", "Nothing to change.", &[]));
    }
    let mut user = c.user.clone();
    if let Some(t) = theme {
        match st.users.set_theme(&user.sub, t.as_str().unwrap_or("")) {
            Ok(u) => user = u,
            Err(e) => return err(StatusCode::BAD_REQUEST, &e.to_string()),
        }
    }
    if let Some(l) = locale {
        match st.users.set_locale(&user.sub, l.as_str().unwrap_or("-")) {
            Ok(u) => user = u,
            Err(e) => return err(StatusCode::BAD_REQUEST, &e.to_string()),
        }
    }
    st.events.prefs(&user.sub, user.theme(), user.locale());
    ok(json!({ "theme": user.theme(), "locale": user.locale() }))
}

// --- setup links: an invite, or a reset -----------------------------------------------------

// --- first start: the owner's account (setup.rs) --------------------------------------------

/// Whether this OwnWing still needs its owner (the sign-in page then shows the setup page).
async fn setup_info(State(st): St) -> Response {
    ok(json!({ "needed": !st.users.has_owner() }))
}

/// `{code, name, username, passcode, device?}`: the owner's account, made from the one-time link the
/// server printed in its log; they're signed in on this browser and may add a passkey right after.
async fn setup_owner(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let ip = s::client_ip(&headers);
    if let Err(r) = attempt(&st, &headers) {
        return r;
    }
    if st.users.has_owner() {
        return err(StatusCode::GONE, &t("err.ownwing_id_is_already_set", "OwnWing is already set up. Sign in instead.", &[]));
    }
    let b = body_json(&body);
    let code = b.get("code").and_then(Value::as_str).unwrap_or("");
    if !st.setup.check(code) {
        return err(StatusCode::FORBIDDEN, &t("err.this_setup_link_has_expired", "This setup link has expired or isn't the latest. Run `ownwing-id setup-link` on the server for a new one.", &[]));
    }
    let username = b.get("username").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let Some(passcode) = b.get("passcode").and_then(Value::as_str).map(str::to_string) else { return err(StatusCode::BAD_REQUEST, &t("err.choose_passcode", "Choose a passcode.", &[])) };
    if !users::valid_username(&username) {
        return err(StatusCode::BAD_REQUEST, &t("err.username_is_2_24_lowercase", "A username is 2–24 lowercase letters, digits or hyphens, starting with a letter.", &[]));
    }
    if let Err(why) = users::check_new_passcode(&username, &passcode) {
        return err(StatusCode::BAD_REQUEST, &why);
    }
    let hash = tokio::task::spawn_blocking(move || s::hash_passcode(&passcode)).await.expect("hash");
    let owner = match st.users.create_owner(&username, &name, hash, &st.passkeys.owner_user_id()) {
        Ok(u) => u,
        Err(e) => return err(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    st.setup.clear();
    st.throttle.succeeded(&ip, None);
    let Some((ev, ee)) = s::issue_enroll(&owner.sub) else {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &t("err.ownwing_id_has_no_session", "OwnWing has no session secret configured.", &[]));
    };
    let sc = match start_session(&st, &headers, &owner.sub, "passcode", b.get("device").and_then(Value::as_str)) {
        Ok(c) => c,
        Err(r) => return r,
    };
    tracing::info!("set up: {} is the owner", owner.username);
    st.audit.log(Entry { event: "setup.owner", actor: Some(&owner.sub), subject: None, ip: Some(&ip), detail: Value::Null });
    with_cookies(ok(json!({ "user": owner.public() })), vec![sc, s::set_cookie(s::ENROLL_COOKIE, &ev, ee, s::https(&headers))])
}

#[derive(Deserialize)]
struct WelcomeQ {
    code: Option<String>,
}

/// Who a setup link is for ("Hi Sam"), so the page can greet them before they choose a passcode.
async fn welcome_info(State(st): St, Query(q): Query<WelcomeQ>) -> Response {
    let Some(u) = q.code.as_deref().and_then(|c| st.users.by_setup_code(c)) else {
        return err(StatusCode::NOT_FOUND, &t("err.this_link_has_expired_or", "This link has expired or was already used. Ask for a new one.", &[]));
    };
    let setup = u.setup.clone().expect("a setup code");
    ok(json!({ "user": u.public(), "purpose": setup.purpose, "expiresAt": setup.expires_at }))
}

/// `{code, passcode, device?}`: they choose their passcode and are signed in on this browser (and may
/// add Face ID / Touch ID right after, as after any passcode sign-in).
async fn welcome(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let ip = s::client_ip(&headers);
    if let Err(r) = attempt(&st, &headers) {
        return r;
    }
    let b = body_json(&body);
    let (Some(code), Some(passcode)) = (b.get("code").and_then(Value::as_str), b.get("passcode").and_then(Value::as_str)) else {
        return err(StatusCode::BAD_REQUEST, &t("err.choose_passcode", "Choose a passcode.", &[]));
    };
    let Some(u) = st.users.by_setup_code(code) else {
        return err(StatusCode::NOT_FOUND, &t("err.this_link_has_expired_or", "This link has expired or was already used. Ask for a new one.", &[]));
    };
    if let Err(why) = users::check_new_passcode(&u.username, passcode) {
        return err(StatusCode::BAD_REQUEST, &why);
    }
    let p = passcode.to_string();
    let hash = tokio::task::spawn_blocking(move || s::hash_passcode(&p)).await.expect("hash");
    let user = match st.users.redeem_setup(code, hash) {
        Ok(u) => u,
        Err(e) => return err(StatusCode::NOT_FOUND, &e.to_string()),
    };
    st.throttle.succeeded(&ip, None);
    let Some((ev, ee)) = s::issue_enroll(&user.sub) else {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &t("err.ownwing_id_has_no_session", "OwnWing has no session secret configured.", &[]));
    };
    let sc = match start_session(&st, &headers, &user.sub, "passcode", b.get("device").and_then(Value::as_str)) {
        Ok(c) => c,
        Err(r) => return r,
    };
    st.audit.log(Entry { event: "setup.done", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: Value::Null });
    with_cookies(ok(json!({ "user": user.public() })), vec![sc, s::set_cookie(s::ENROLL_COOKIE, &ev, ee, s::https(&headers))])
}

// --- account: passkeys, devices, passcode, activity -------------------------------------------

/// Children can't remove their sign-in methods or change their passcode; an admin does.
fn child_refused() -> Response {
    err(StatusCode::FORBIDDEN, &t("err.ask_your_ownwing_admin_to", "Ask your OwnWing admin to do this.", &[]))
}

fn enrolled(headers: &HeaderMap, sub: &str) -> bool {
    s::verify_enroll(s::cookie(headers, s::ENROLL_COOKIE).as_deref(), sub)
}

async fn passkeys_list(State(st): St, headers: HeaderMap) -> Response {
    let Some((_, user)) = session(&st, &headers) else { return signed_out() };
    ok(json!({ "passkeys": st.passkeys.list(&user.sub), "canAdd": enrolled(&headers, &user.sub) }))
}

async fn passkeys_register_options(State(st): St, headers: HeaderMap) -> Response {
    let Some((_, user)) = session(&st, &headers).filter(|(_, u)| enrolled(&headers, &u.sub)) else {
        return err(StatusCode::UNAUTHORIZED, &t("err.enter_your_passcode_first", "Enter your passcode first.", &[]));
    };
    ok(json!({ "options": st.passkeys.registration_options(&user.sub, &user.webauthn_id, &user.username, &user.name) }))
}

async fn passkeys_add(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some((_, user)) = session(&st, &headers).filter(|(_, u)| enrolled(&headers, &u.sub)) else {
        return err(StatusCode::UNAUTHORIZED, &t("err.enter_your_passcode_first", "Enter your passcode first.", &[]));
    };
    let b = body_json(&body);
    let Some(resp) = b.get("response") else { return err(StatusCode::BAD_REQUEST, &t("err.no_passkey_was_sent", "No passkey was sent.", &[])) };
    let device = browsers::device_of(&headers, b.get("device").and_then(Value::as_str));
    if let Err(e) = st.passkeys.register(&user.sub, resp, b.get("name").and_then(Value::as_str).unwrap_or("Passkey"), &device) {
        tracing::warn!("passkey registration rejected: {e}");
        return err(StatusCode::BAD_REQUEST, &t("err.passkey_could_not_be_saved", "The passkey could not be saved. Try again.", &[]));
    }
    st.audit.log(Entry { event: "passkey.add", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "device": device }) });
    // one passkey per passcode entry
    with_cookies(ok(json!({})), vec![s::clear_cookie(s::ENROLL_COOKIE)])
}

async fn passkeys_remove(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some((_, user)) = session(&st, &headers) else { return signed_out() };
    if user.kind == Kind::Child {
        return child_refused();
    }
    let Some(id) = body_json(&body).get("id").and_then(Value::as_str).map(str::to_string) else { return err(StatusCode::BAD_REQUEST, "Which passkey?") };
    match st.passkeys.remove(&user.sub, Some(&id)) {
        Ok(left) => {
            st.audit.log(Entry { event: "passkey.remove", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: Value::Null });
            ok(json!({ "left": left }))
        }
        Err(e) => err(StatusCode::NOT_FOUND, &e.to_string()),
    }
}

/// Everything this person has signed in: the apps on phones and iPads (`devices`), and the browsers
/// (`browsers`, `current` being the one asking: this browser, or the phone asking with its token).
async fn devices_list(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "devices": st.devices.list(&c.user.sub), "browsers": st.browsers.list(&c.user.sub), "current": c.own_id() }))
}

/// Signs out one of this person's apps or browsers (a browser session, or a phone with its token);
/// signing out this browser also drops its cookies.
async fn devices_revoke(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let user = &c.user;
    let Some(id) = body_json(&body).get("id").and_then(Value::as_str).map(str::to_string) else { return err(StatusCode::BAD_REQUEST, "Which device?") };
    // "others": every app and browser of theirs but this one
    if id == "others" {
        if user.kind == Kind::Child {
            return child_refused();
        }
        return match revoke_others(&st, &user.sub, c.own_id().unwrap_or("")) {
            Ok(n) => {
                st.audit.log(Entry { event: "device.signout", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "id": "others", "count": n }) });
                ok(json!({ "signedOut": false, "count": n }))
            }
            Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    let me = c.own_id() == Some(id.as_str());
    if user.kind == Kind::Child && !me {
        return child_refused();
    }
    match revoke_own(&st, &user.sub, &id) {
        Ok(true) => {
            tracing::info!("{id} signed out by {}", user.username);
            st.audit.log(Entry { event: "device.signout", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "id": id }) });
            let browser_me = me && c.sid.as_deref().is_some_and(|x| x.starts_with("b_"));
            with_cookies(ok(json!({ "signedOut": me })), if browser_me { vec![s::clear_cookie(s::SESSION_COOKIE), s::clear_cookie(s::ENROLL_COOKIE)] } else { vec![] })
        }
        Ok(false) => err(StatusCode::NOT_FOUND, &t("err.no_such_device", "No such device.", &[])),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// The phone's account view (`account.json`): who is signed in, their apps, their phones and
/// browsers, their passkeys. `device`: the phone asking.
fn account_view(st: &AppState, user: &User, device: &str) -> Value {
    let list = st.passkeys.list(&user.sub);
    let passkeys = list.as_array().map_or(0, Vec::len);
    json!({
        "deviceId": device, "devices": st.devices.list(&user.sub), "browsers": st.browsers.list(&user.sub), "passkeys": passkeys, "passkeyList": list,
        "user": user.public(), "apps": apps_for(st, user), "admin": user.kind == Kind::Admin, "theme": user.theme(), "locale": user.locale(), "mfa": user.totp.is_some(),
    })
}

/// `GET /api/account` (the phone, `Authorization: Bearer <access token>`): its account view. `POST {unlock?, faceSignIn?}` also records how the phone opens and signs in.
async fn account(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let Some(device) = c.sid.as_deref().and_then(|x| x.strip_prefix("d_")).map(str::to_string) else {
        return err(StatusCode::BAD_REQUEST, "This is the phone's view; a browser has /api/me.");
    };
    let b = body_json(&body);
    let unlock = b.get("unlock").and_then(Value::as_str);
    let face = b.get("faceSignIn").and_then(Value::as_bool);
    if (unlock.is_some() || face.is_some()) && let Err(e) = st.devices.set_security(&device, unlock, face) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    ok(account_view(&st, &c.user, &device))
}

/// The launcher (tools/agent/design/extensions.md): every app this person may open, core apps and
/// extensions alike, as `{id, name, url, icon, color, core, ui?}` with `url` its public origin. How the phone
/// and the web apps' switchers find the apps knowing only OwnWing's address
/// (`packages/contracts/auth/apps.json`). The browser session or the phone's bearer.
async fn apps(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "apps": openable(&st, &c.user).iter().map(|(a, _)| a.launcher(&st.env.issuer, st.users.extension(&a.id))).collect::<Vec<_>>() }))
}

/// An extension's launcher icon, from its manifest's folder (`extensions.rs`): `/icons/ext/<id>.svg`,
/// and the same as a PNG for the phones, `/icons/ext/<id>.png` (`mark` on `/api/apps`). Public, like
/// OwnWing's own icons.
async fn extension_icon(State(st): St, axum::extract::Path(file): axum::extract::Path<String>) -> Response {
    if let Some(id) = file.strip_suffix(".png") {
        let png = st.users.extension(id).and_then(|e| e.icon.as_deref().and_then(|svg| crate::extensions::icon_png(id, svg)));
        return crate::extensions::icon_png_response(png);
    }
    let svg = file.strip_suffix(".svg").and_then(|id| st.users.extension(id)).and_then(|e| e.icon.as_deref());
    crate::extensions::icon_response(svg)
}

/// `{passcode}`: a signed-in phone checks this person's passcode before keeping it behind Face ID
/// Same policies as signing in; nothing is issued. 403 when wrong.
async fn account_verify(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    match check_passcode(&st, &headers, c.user.username.clone(), body_json(&body).get("passcode").and_then(Value::as_str), StatusCode::FORBIDDEN).await {
        Ok(_) => ok(json!({})),
        Err(r) => r,
    }
}

/// Signs out every app and browser of this person's except `keep`; returns how many.
fn revoke_others(st: &AppState, sub: &str, keep: &str) -> anyhow::Result<usize> {
    let mut n = 0;
    for list in [st.devices.list(sub), st.browsers.list(sub)] {
        for id in list.as_array().into_iter().flatten().filter_map(|d| d.get("id").and_then(Value::as_str)) {
            if id != keep && revoke_own(st, sub, id)? {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// One of this person's apps, or else one of their browsers; its tokens end with it.
fn revoke_own(st: &AppState, sub: &str, id: &str) -> anyhow::Result<bool> {
    let sid = if st.devices.revoke_for(id, sub)? {
        format!("d_{id}")
    } else if st.browsers.revoke_for(id, sub)? {
        format!("b_{id}")
    } else {
        return Ok(false);
    };
    end_session(st, &sid, "signout");
    Ok(true)
}

/// `{current, passcode}`: a new passcode (signed in with a browser or a phone).
async fn change_passcode(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    if c.user.kind == Kind::Child {
        return child_refused();
    }
    let b = body_json(&body);
    let Some(new) = b.get("passcode").and_then(Value::as_str).map(str::to_string) else { return err(StatusCode::BAD_REQUEST, &t("err.choose_new_passcode", "Choose a new passcode.", &[])) };
    if let Err(why) = users::check_new_passcode(&c.user.username, &new) {
        return err(StatusCode::BAD_REQUEST, &why);
    }
    // the current one, with the same brakes as signing in (403: they stay signed in)
    if let Err(r) = check_passcode(&st, &headers, c.user.username.clone(), b.get("current").and_then(Value::as_str), StatusCode::FORBIDDEN).await {
        return r;
    }
    let hash = tokio::task::spawn_blocking(move || s::hash_passcode(&new)).await.expect("hash");
    if let Err(e) = st.users.set_passcode(&c.user.sub, hash) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    st.audit.log(Entry { event: "account.passcode", actor: Some(&c.user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: Value::Null });
    ok(json!({}))
}

#[derive(Deserialize)]
pub struct ActivityQ {
    pub before: Option<u64>,
    pub limit: Option<usize>,
}

/// This person's own sign-ins and changes, newest first.
async fn activity(State(st): St, headers: HeaderMap, Query(q): Query<ActivityQ>) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "events": st.audit.recent(Some(&c.user.sub), q.before, q.limit.unwrap_or(50).min(200)) }))
}

// --- two-step sign-in (TOTP, `totp.rs`) -------------------------------------------------------

/// `{enabled}`: whether their passcode sign-ins also ask for a code.
async fn totp_status(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "enabled": c.user.totp.is_some() }))
}

/// A new secret for their authenticator app: `{secret, uri}` (the `otpauth://` link, also a QR
/// code on the page). It counts once a first code confirms it.
async fn totp_begin(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    match st.users.totp_begin(&c.user.sub) {
        Ok(secret) => ok(json!({ "secret": secret, "uri": crate::totp::uri(&secret, &c.user.username) })),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// `{code}`: the first code from their app; from now on a passcode sign-in asks for one.
async fn totp_confirm(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let code = body_json(&body).get("code").and_then(Value::as_str).unwrap_or("").to_string();
    match st.users.totp_confirm(&c.user.sub, &code) {
        Ok(_) => {
            st.audit.log(Entry { event: "account.totp.on", actor: Some(&c.user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: Value::Null });
            ok(json!({ "enabled": true }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// Turns it off: a fresh sign-in (or Face ID just now on the phone), and never for a child.
async fn totp_remove(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    if c.user.kind == Kind::Child {
        return child_refused();
    }
    if !c.fresh {
        return not_fresh();
    }
    match st.users.totp_remove(&c.user.sub) {
        Ok(_) => {
            st.audit.log(Entry { event: "account.totp.off", actor: Some(&c.user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: Value::Null });
            ok(json!({ "enabled": false }))
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// --- the phone's step-up key (`flows.rs` § stepup; registering it: `attest.rs`) -------------

/// The phone forgets its step-up key (Face ID enrolment changed, or turned off).
async fn device_key_remove(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let Some(device) = c.sid.as_deref().and_then(|x| x.strip_prefix("d_")) else { return err(StatusCode::BAD_REQUEST, "Only a phone has one.") };
    match st.devices.set_step_up_key(device, None) {
        Ok(()) => ok(json!({ "stepUp": false })),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

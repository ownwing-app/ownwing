//! The outpost (authentik's proxy outpost, tools/agent/design/sso.md § Protected sites): OwnWing ID in
//! front of sites that know nothing of it (an admin panel, a status page…). The reverse proxy (nginx,
//! for example Nginx Proxy Manager: "NPM" below) asks it about every request to such a site
//! (`auth_request`), and sends whoever isn't signed in through OwnWing ID first.
//!
//! No cookie is shared between a site and OwnWing ID's host (they may not even share a
//! registrable domain: `home.arpa`, for one, is a public suffix). So each protected site gets **its
//! own** cookie, set on its own host through a path the proxy forwards here (`/.ownwing-auth/…`, a
//! wire name), after an ordinary OIDC code flow with PKCE whose code OwnWing ID redeems itself:
//!
//! ```text
//! GET  https://status…/anything           NPM: auth_request /.ownwing-auth/check → 401
//!   → 302 https://status…/.ownwing-auth/start/anything            (the snippet's @ownwing_signin)
//! GET  /.ownwing-auth/start/<path>        state + PKCE in a cookie on that host, then
//!   → 303 https://id.example.com/oauth/authorize?client_id=status&redirect_uri=https://status…/.ownwing-auth/callback…
//! GET  /.ownwing-auth/callback?code&state the code is spent here (take_code), the site cookie set
//!   → 303 /<path>
//! GET  /.ownwing-auth/check               (NPM, internal) 200 + X-OwnWingLab-User… or 401
//! GET  /.ownwing-auth/signout             the site cookie dropped, then OwnWing ID's sign-out
//! ```
//!
//! The site cookie names the OwnWing ID browser session it came from: signing that browser out
//! (here, from another device, by an admin) shuts the site within `CACHE_MS`. Who may open a site
//! is its application's `allow` (admins, groups, people). The host is taken from `Host`, which NPM
//! sets to the site's own name; OwnWing ID's own host never counts as a site.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;
use crate::api::{St, with_cookies};
use crate::page::{Problem, problem};
use crate::applications::{Application, OUTPOST_PREFIX};
use crate::audit::Entry;
use crate::env::now_ms;
use crate::lang::t;
use crate::session as s;
use crate::token::random_b64;
use crate::users::{Kind, User};

/// The site's own cookie, and the one that carries a sign-in in progress.
pub const SITE_COOKIE: &str = "ow_site";
const STATE_COOKIE: &str = "ow_site_state";
/// How long a site cookie lives before a silent new sign-in (the browser session must still live).
const SITE_MS: u64 = 8 * 3_600_000;
/// How long a positive check is remembered (a page loads many files).
pub const CACHE_MS: u64 = 15_000;

/// Whether `user` may open the protected site `app`.
pub fn may_open(user: &User, app: &Application) -> bool {
    let Some(a) = &app.allow else { return false };
    user.active() && ((a.admins && user.kind == Kind::Admin) || a.people.iter().any(|p| *p == user.sub) || user.groups.iter().any(|g| a.groups.contains(g)))
}

#[derive(Default)]
pub struct Outpost {
    /// a site cookie checked lately → until when it counts
    ok: Mutex<HashMap<String, u64>>,
}

impl Outpost {
    fn remembered(&self, cookie: &str) -> bool {
        let now = now_ms();
        let mut m = self.ok.lock().unwrap();
        m.retain(|_, until| *until > now);
        m.contains_key(cookie)
    }
    fn remember(&self, cookie: &str) {
        let mut m = self.ok.lock().unwrap();
        if m.len() > 5000 {
            m.clear();
        }
        m.insert(cookie.to_string(), now_ms() + CACHE_MS);
    }
    /// Someone's access changed: nothing is remembered.
    pub fn forget_all(&self) {
        self.ok.lock().unwrap().clear();
    }
}

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(&format!("{OUTPOST_PREFIX}/check"), get(check))
        .route(&format!("{OUTPOST_PREFIX}/start"), get(start_root))
        .route(&format!("{OUTPOST_PREFIX}/start/"), get(start_root))
        .route(&format!("{OUTPOST_PREFIX}/start/{{*rest}}"), get(start))
        .route(&format!("{OUTPOST_PREFIX}/callback"), get(callback))
        .route(&format!("{OUTPOST_PREFIX}/signout"), get(signout))
}

/// The protected site this request is for: its `Host`, never OwnWing ID's own.
fn site(st: &AppState, headers: &HeaderMap) -> Option<(Application, String)> {
    let host = headers.get(header::HOST)?.to_str().ok()?.split(':').next()?.to_lowercase();
    if crate::applications::origin(&st.env.issuer).is_some_and(|o| o == format!("https://{host}") || o == format!("http://{host}")) {
        return None;
    }
    let app = st.apps.by_host(&host)?;
    Some((app, host))
}

fn not_a_site(st: &AppState, headers: &HeaderMap) -> Response {
    let msg = "OwnWing ID doesn't protect this site. Add it in OwnWing ID › Single sign-on.";
    problem(headers, StatusCode::NOT_FOUND, msg, Problem { title: &t("page.site_unprotected_title", "This site isn't protected", &[]), text: &t("page.site_unprotected_text", "OwnWing ID doesn't guard this address. An admin can add it in OwnWing ID › Single sign-on › Protected sites.", &[]), action: (&t("page.back_to_ownwing", "Back to OwnWing", &[]), &st.env.issuer), danger: false })
}

/// No session secret: nothing can be signed, so nobody can sign in anywhere.
fn no_secret(headers: &HeaderMap) -> Response {
    let msg = "OwnWing ID has no session secret configured.";
    problem(headers, StatusCode::INTERNAL_SERVER_ERROR, msg, Problem { title: &t("page.not_ready_title", "OwnWing ID isn't ready", &[]), text: &t("page.not_ready_text", "It has no session secret, so it can't sign anyone in. Whoever runs the server can fix it (OWNWING_ID_SECRET).", &[]), action: (&t("page.try_again", "Try again", &[]), ""), danger: true })
}

// --- the cookies -----------------------------------------------------------------------------------

/// `<expMs>.<authTime>.<sid>.<sub>.<mac>`, the MAC over the site's app id and host too.
fn issue(app: &str, host: &str, exp: u64, auth_time: i64, sid: &str, sub: &str) -> Option<String> {
    let k = s::key()?;
    Some(format!("{exp}.{auth_time}.{sid}.{sub}.{}", s::hmac_b64(&k, &format!("site:{app}:{host}:{exp}:{auth_time}:{sid}:{sub}"))))
}

/// The browser session and person a site cookie names, if it is this site's, signed and unexpired.
fn verify(app: &str, host: &str, value: &str) -> Option<(String, String)> {
    let k = s::key()?;
    let parts: Vec<&str> = value.split('.').collect();
    let [exp, at, sid, sub, mac] = parts.as_slice() else { return None };
    let e: u64 = exp.parse().ok()?;
    if e <= now_ms() || !crate::token::valid_sub(sub) || !sid.starts_with("b_") {
        return None;
    }
    s::ct_eq(&s::hmac_b64(&k, &format!("site:{app}:{host}:{exp}:{at}:{sid}:{sub}")), mac).then(|| (sid.to_string(), sub.to_string()))
}

fn cookie_header(name: &str, value: &str, path: &str, max_age_s: u64, secure: bool) -> HeaderValue {
    HeaderValue::from_str(&format!("{name}={value}; Path={path}; Max-Age={max_age_s}; HttpOnly; SameSite=Lax{}", if secure { "; Secure" } else { "" })).expect("cookie")
}

fn clear(name: &str, path: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("{name}=; Path={path}; Max-Age=0; HttpOnly; SameSite=Lax")).expect("cookie")
}

/// Behind NPM every site is https; a plain http request (tests, a dev box) gets cookies without `Secure`.
fn secure(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) != Some("http")
}

// --- the check NPM makes for every request --------------------------------------------------------

/// 200 with who it is (for sites that read `X-OwnWingLab-User`), or 401 (NPM then sends the browser to
/// `/.ownwing-auth/start…`). Never a redirect itself: `auth_request` only understands 2xx/401/403.
async fn check(State(st): St, headers: HeaderMap) -> Response {
    let Some((app, host)) = site(&st, &headers) else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some(value) = s::cookie(&headers, SITE_COOKIE) else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some((sid, sub)) = verify(&app.id, &host, &value) else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some(user) = st.users.get(&sub).filter(|u| may_open(u, &app)) else { return StatusCode::UNAUTHORIZED.into_response() };
    if !st.outpost.remembered(&value) {
        // the OwnWing ID browser session it came from must still be signed in
        if st.browsers.check(sid.trim_start_matches("b_")).as_deref() != Some(sub.as_str()) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        st.outpost.remember(&value);
    }
    let mut r = StatusCode::OK.into_response();
    let h = r.headers_mut();
    for (k, v) in [("x-ownwing-user", user.username.as_str()), ("x-ownwing-sub", user.sub.as_str()), ("x-ownwing-kind", user.kind.as_str())] {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.insert(k, v);
        }
    }
    // a name may have any letters: percent-encoded for the header
    if let Ok(v) = HeaderValue::from_str(&urlencoding::encode(&user.name)) {
        h.insert("x-ownwing-name", v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

// --- signing in to a site --------------------------------------------------------------------------

async fn start_root(st: St, headers: HeaderMap, q: axum::extract::RawQuery) -> Response {
    start(st, headers, Path(String::new()), q).await
}

/// The page they wanted (`/.ownwing-auth/start/<path>?<query>` → `/<path>?<query>`), then
/// OwnWing ID's authorize with PKCE. State, verifier and page wait in a signed cookie on this host.
async fn start(State(st): St, headers: HeaderMap, Path(rest): Path<String>, axum::extract::RawQuery(query): axum::extract::RawQuery) -> Response {
    let Some((app, host)) = site(&st, &headers) else { return not_a_site(&st, &headers) };
    let mut back = format!("/{}", rest.trim_start_matches('/'));
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        back.push('?');
        back.push_str(&q);
    }
    // only a page of this site, never "//elsewhere" or the outpost's own paths
    if back.starts_with("//") || back.contains('\\') || back.chars().any(|c| c.is_control() || c.is_whitespace()) || back.starts_with(OUTPOST_PREFIX) {
        back = "/".into();
    }
    let Some(k) = s::key() else { return no_secret(&headers) };
    let state = random_b64(24);
    let verifier = random_b64(48);
    let back64 = random_safe(&back);
    let mac = s::hmac_b64(&k, &format!("sitestate:{}:{host}:{state}:{verifier}:{back64}", app.id));
    let cookie = format!("{state}.{verifier}.{back64}.{mac}");
    let challenge = {
        use base64::Engine;
        use sha2::{Digest, Sha256};
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
    };
    let redirect = format!("https://{host}{OUTPOST_PREFIX}/callback");
    let to = crate::oidc::with_query(
        &format!("{}/oauth/authorize", st.env.issuer),
        &[("response_type", "code"), ("client_id", &app.id), ("redirect_uri", &redirect), ("scope", "openid"), ("state", &state), ("nonce", &state), ("code_challenge", &challenge), ("code_challenge_method", "S256")],
    );
    let mut r = with_cookies(Redirect::to(&to).into_response(), vec![cookie_header(STATE_COOKIE, &cookie, OUTPOST_PREFIX, 600, secure(&headers))]);
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn random_safe(back: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(back.as_bytes())
}

#[derive(Deserialize)]
struct CallbackQ {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

/// Back from OwnWing ID: the state must be this browser's, the code is spent here with every check
/// `/oauth/token` makes, and the site's cookie is set for the browser session that signed in.
async fn callback(State(st): St, headers: HeaderMap, Query(q): Query<CallbackQ>) -> Response {
    let Some((app, host)) = site(&st, &headers) else { return not_a_site(&st, &headers) };
    let title = t("page.couldnt_open", "Couldn't open {app}", &[("app", app.name.as_str().into())]);
    let try_again = t("page.try_again", "Try again", &[]);
    let again = format!("https://{host}/");
    let bad = |msg: &str| with_cookies(problem(&headers, StatusCode::BAD_REQUEST, msg, Problem { title: &title, text: msg, action: (&try_again, &again), danger: true }), vec![clear(STATE_COOKIE, OUTPOST_PREFIX)]);
    if let Some(e) = q.error {
        return bad(&t("page.signin_refused", "OwnWing ID didn't sign you in to {app} ({reason}).", &[("app", app.name.as_str().into()), ("reason", e.as_str().into())]));
    }
    let Some(k) = s::key() else { return no_secret(&headers) };
    let Some(saved) = s::cookie(&headers, STATE_COOKIE) else { return bad(&t("page.signin_took_too_long", "This sign-in took too long, or cookies are off. Open the site again.", &[])) };
    let parts: Vec<&str> = saved.split('.').collect();
    let [state, verifier, back64, mac] = parts.as_slice() else { return bad(&t("page.open_again", "Open the site again.", &[])) };
    if !s::ct_eq(&s::hmac_b64(&k, &format!("sitestate:{}:{host}:{state}:{verifier}:{back64}", app.id)), mac) || q.state.as_deref() != Some(*state) {
        return bad(&t("page.signin_mismatch", "This sign-in doesn't match this browser. Open the site again.", &[]));
    }
    if q.iss.as_deref().is_some_and(|i| i != st.env.issuer) {
        return bad("Wrong issuer.");
    }
    let redirect = format!("https://{host}{OUTPOST_PREFIX}/callback");
    let (c, user, _) = match crate::oidc::take_code(&st, &headers, &app, q.code.as_deref().unwrap_or(""), Some(&redirect), Some(verifier)) {
        Ok(x) => x,
        Err(why) => return bad(why),
    };
    let back = {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(back64).ok().and_then(|b| String::from_utf8(b).ok()).filter(|b| b.starts_with('/') && !b.starts_with("//")).unwrap_or_else(|| "/".into())
    };
    let Some(value) = issue(&app.id, &host, now_ms() + SITE_MS, c.auth_time, &c.sid, &user.sub) else {
        return no_secret(&headers);
    };
    st.audit.log(Entry { event: "site.signin", actor: Some(&user.sub), subject: Some(&app.id), ip: Some(&s::client_ip(&headers)), detail: json!({ "host": host }) });
    let mut r = with_cookies(Redirect::to(&back).into_response(), vec![cookie_header(SITE_COOKIE, &value, "/", SITE_MS / 1000, secure(&headers)), clear(STATE_COOKIE, OUTPOST_PREFIX)]);
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// The site's cookie dropped, then OwnWing ID's own sign-out (back to the site afterwards).
async fn signout(State(st): St, headers: HeaderMap) -> Response {
    let Some((app, host)) = site(&st, &headers) else { return not_a_site(&st, &headers) };
    let back = format!("https://{host}/");
    let to = crate::oidc::with_query(&format!("{}/oauth/logout", st.env.issuer), &[("client_id", &app.id), ("post_logout_redirect_uri", &back)]);
    with_cookies(Redirect::to(&to).into_response(), vec![clear(SITE_COOKIE, "/")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_cookie_is_this_sites_alone() {
        // SAFETY: every test that sets it uses this same value
        unsafe { std::env::set_var("OWNWING_ID_SECRET", "s".repeat(40)) };
        let v = issue("status", "status.example.com", now_ms() + 60_000, 1, "b_abc123", "owner").unwrap();
        assert_eq!(verify("status", "status.example.com", &v), Some(("b_abc123".into(), "owner".into())));
        assert_eq!(verify("wiki", "wiki.example.com", &v), None, "not another site's");
        assert_eq!(verify("status", "status.example.com", &v.replace("owner", "u_abcdefgh23")), None);
        let old = issue("status", "status.example.com", now_ms() - 1, 1, "b_abc123", "owner").unwrap();
        assert_eq!(verify("status", "status.example.com", &old), None, "expired");
        assert_eq!(verify("status", "status.example.com", &issue("status", "status.example.com", now_ms() + 60_000, 1, "d_phone1", "owner").unwrap()), None, "browser sessions only");
    }
}

//! Flows and stages (authentik's flow executor, tools/agent/design/sso.md § Flows): a sign-in is a plan of
//! stages decided as it goes, run by one executor. The client only shows the current **challenge**
//! and answers it; the state stays here for ten minutes under a random id.
//!
//! ```text
//! POST /api/flows/<slug>  {…start}              → {id, flow, stage, …challenge}
//! POST /api/flows/<slug>  {id, stage, …answer}  → the next challenge, or {stage:"done", …}
//! ```
//!
//! | Flow | Stages | Done |
//! |---|---|---|
//! | `authentication` (web; also step-up) | identification (a username, or a passkey) → passcode or passkey → TOTP after a passcode, if they have it → login | a browser session; `{redirect, offerPasskey}` |
//! | `native` (the phone) | identification → passcode → TOTP if they have it → login | a device session and a code for `/oauth/token` (PKCE) |
//! | `stepup` (a signed-in phone proves it is them, now) | bio (its Secure Enclave key signs the challenge; the key needs Face ID) or passcode (→ TOTP) | a 60-second OwnWing token for one audience with `acr` and `auth_time` = now |
//!
//! **Step-up** is how the phone proves a fresh check to a server: an app's sensitive actions, an extension's gates and OwnWing's own admin
//! changes require a step-up token (`acr` "bio" or "passcode", `auth_time` within a minute, `sid`
//! and `sub` of the session asking). The key is registered only with the passcode (at sign-in, or
//! `POST /api/account/device-key`), so a copied device token alone can't make one.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::Response,
    routing::post,
};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{self, St, body_json, err, j, ok, with_cookies};
use crate::applications::AppKind;
use crate::audit::Entry;
use crate::browsers;
use crate::env::now_ms;
use crate::oidc::Code;
use crate::passkeys::Ceremony;
use crate::session as s;
use crate::token::random_b64;
use crate::users::{User, valid_username};
use crate::lang::t;

const FLOW_MS: u64 = 10 * 60_000;
/// Wrong codes before a flow ends (the account's lockout counts them too).
const TOTP_TRIES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Slug {
    Authentication,
    Native,
    StepUp,
}

/// The audience of a step-up token for OwnWing's own API (`X-OwnWing-Step-Up`).
pub const OWNWING_ID_AUDIENCE: &str = "ownwing-id";
/// A step-up token's life.
pub const STEP_UP_SECONDS: i64 = 60;

impl Slug {
    fn parse(s: &str) -> Option<Slug> {
        match s {
            "authentication" => Some(Slug::Authentication),
            "native" => Some(Slug::Native),
            "stepup" => Some(Slug::StepUp),
            _ => None,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Slug::Authentication => "authentication",
            Slug::Native => "native",
            Slug::StepUp => "stepup",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Identification,
    Passcode,
    Passkey,
    Totp,
    Bio,
}

impl Stage {
    fn as_str(self) -> &'static str {
        match self {
            Stage::Identification => "identification",
            Stage::Passcode => "passcode",
            Stage::Passkey => "passkey",
            Stage::Totp => "totp",
            Stage::Bio => "bio",
        }
    }
}

/// What the phone asked for when it started the native flow.
#[derive(Clone, Debug)]
struct Native {
    client: String,
    redirect_uri: String,
    challenge: String,
    device_name: String,
    device_kind: Option<String>,
    /// its Secure Enclave key, registered with the passcode this flow proves
    step_up_key: Option<String>,
}

/// What a step-up is for: the phone's session and the audience of the token it will get.
#[derive(Clone, Debug)]
struct StepUp {
    sid: String,
    device: String,
    audience: String,
    /// what the phone's key signs (`message`)
    challenge: String,
}

#[derive(Clone, Debug)]
struct Flow {
    slug: Slug,
    stage: Stage,
    started: u64,
    expires: u64,
    username: Option<String>,
    /// who has proved their first factor (waiting for TOTP)
    sub: Option<String>,
    amr: Option<String>,
    misses: u32,
    /// web: the page to go back to (a path on this site)
    back: Option<String>,
    device: Option<String>,
    native: Option<Native>,
    step_up: Option<StepUp>,
}

/// Unfinished flows kept at most; past it the oldest go first.
pub const MAX_FLOWS: usize = 1000;
/// Flows one address (an IPv6 one: its /64) may start per window (as long as a flow lives, so
/// also how many it can keep unfinished).
pub const STARTS_PER_ADDRESS: usize = 30;
const START_WINDOW_MS: u64 = 10 * 60_000;

#[derive(Default)]
pub struct Flows {
    map: Mutex<HashMap<String, Flow>>,
    /// address group → when it started flows lately
    starts: Mutex<HashMap<String, Vec<u64>>>,
}

impl Flows {
    /// Whether this address may start one more flow now (it counts); else the seconds to wait.
    fn may_start(&self, ip: &str) -> Result<(), u64> {
        let now = now_ms();
        let mut m = self.starts.lock().unwrap();
        m.retain(|_, v| {
            v.retain(|&t| t + START_WINDOW_MS > now);
            !v.is_empty()
        });
        let v = m.entry(crate::policy::address_group(ip)).or_default();
        if v.len() >= STARTS_PER_ADDRESS {
            return Err((v[0] + START_WINDOW_MS - now).div_ceil(1000).max(1));
        }
        v.push(now);
        Ok(())
    }
    fn put(&self, id: &str, f: Flow) {
        let now = now_ms();
        let mut m = self.map.lock().unwrap();
        m.retain(|_, x| x.expires > now);
        // a flood of unfinished flows can't grow without bound, nor end everyone's: the oldest go
        if !m.contains_key(id) && m.len() >= MAX_FLOWS {
            let mut by_age: Vec<(u64, String)> = m.iter().map(|(k, x)| (x.started, k.clone())).collect();
            by_age.sort();
            for (_, k) in by_age.into_iter().take(m.len() + 1 - MAX_FLOWS) {
                m.remove(&k);
            }
        }
        m.insert(id.to_string(), f);
    }
    fn get(&self, id: &str) -> Option<Flow> {
        let now = now_ms();
        self.map.lock().unwrap().get(id).filter(|f| f.expires > now).cloned()
    }
    fn end(&self, id: &str) {
        self.map.lock().unwrap().remove(id);
    }
}

pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/flows/{slug}", post(flow))
}

// --- the stages, shared with the old endpoints -------------------------------------------------

/// A wrong or missing second factor: 401 with `mfa: "totp"`, so a client knows to ask for the code.
fn need_code(msg: &str) -> Response {
    j(StatusCode::UNAUTHORIZED, json!({ "ok": false, "error": msg, "mfa": "totp" }))
}

/// The TOTP stage for someone who has proved their passcode. `Err` is the answer to send. Wrong
/// codes count toward the account's lockout like wrong passcodes.
pub fn check_totp(st: &AppState, headers: &HeaderMap, user: &User, code: Option<&str>) -> Result<(), Response> {
    let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
        return Err(need_code(&t("err.enter_the_6_digit_code", "Enter the 6-digit code from your authenticator app.", &[])));
    };
    let ip = s::client_ip(headers);
    if let Err(r) = st.throttle.attempt(&ip, Some(&user.username)) {
        return Err(api::refused(st, headers, r, Some(&user.username)));
    }
    if st.users.totp_check(&user.sub, code) {
        st.throttle.succeeded(&ip, Some(&user.username));
        return Ok(());
    }
    st.audit.log(Entry { event: "signin.failed", actor: None, subject: Some(&user.sub), ip: Some(&ip), detail: json!({ "username": user.username, "method": "totp" }) });
    if let Some(secs) = st.throttle.missed(&user.username) {
        st.audit.log(Entry { event: "signin.locked", actor: None, subject: Some(&user.sub), ip: Some(&ip), detail: json!({ "username": user.username, "seconds": secs }) });
    }
    Err(need_code(&t("err.that_code_is_not_right", "That code is not right.", &[])))
}

/// The passkey stage: who the assertion proves, if they may sign in.
pub fn check_passkey(st: &AppState, headers: &HeaderMap, resp: &Value, hint: Option<&str>) -> Result<User, Response> {
    let ip = s::client_ip(headers);
    let refused = |why: &str| {
        st.audit.log(Entry { event: "signin.failed", actor: None, subject: None, ip: Some(&ip), detail: json!({ "method": "passkey", "why": why }) });
        err(StatusCode::UNAUTHORIZED, &t("err.that_passkey_was_not_accepted", "That passkey was not accepted. Use your passcode.", &[]))
    };
    let (sub, handle) = match st.passkeys.verify(resp, Ceremony::Signin, &browsers::device_of(headers, hint)) {
        Ok(x) => x,
        Err(e) => {
            tracing::warn!("passkey sign-in rejected: {e}");
            return Err(refused("rejected"));
        }
    };
    let Some(user) = st.users.get(&sub) else { return Err(refused("no such person")) };
    // the authenticator's user handle, when it sends one, must be this person's
    if handle.is_some_and(|h| h != user.webauthn_id.trim_end_matches('=')) {
        return Err(refused("user handle"));
    }
    if !user.active() {
        st.audit.log(Entry { event: "signin.paused", actor: None, subject: Some(&user.sub), ip: Some(&ip), detail: Value::Null });
        return Err(err(StatusCode::FORBIDDEN, &t("err.this_account_is_paused_ask", "This account is paused. Ask your OwnWing admin.", &[])));
    }
    st.throttle.succeeded(&ip, None);
    Ok(user)
}

/// The login stage on a browser: its session cookie (and, after a passcode, the cookie that lets it
/// add a passkey right away). Audited as `signin.<amr>`.
pub fn login_browser(st: &AppState, headers: &HeaderMap, user: &User, amr: &str, hint: Option<&str>, flow: &str) -> Result<Vec<HeaderValue>, Response> {
    let mut cookies = vec![api::start_session(st, headers, &user.sub, amr, hint)?];
    if amr == "passcode" {
        let Some((ev, ee)) = s::issue_enroll(&user.sub) else {
            return Err(err(StatusCode::INTERNAL_SERVER_ERROR, &t("err.ownwing_id_has_no_session", "OwnWing has no session secret configured.", &[])));
        };
        cookies.push(s::set_cookie(s::ENROLL_COOKIE, &ev, ee, s::https(headers)));
    }
    st.audit.log(Entry {
        event: if amr == "passkey" { "signin.passkey" } else { "signin.passcode" },
        actor: Some(&user.sub),
        subject: None,
        ip: Some(&s::client_ip(headers)),
        detail: json!({ "device": browsers::device_of(headers, hint), "mfa": amr == "passcode" && user.totp.is_some(), "flow": flow }),
    });
    Ok(cookies)
}

// --- step-up ---------------------------------------------------------------------------------------

/// A P-256 public key in X9.63 form (65 bytes, uncompressed), base64url.
pub fn valid_step_up_key(k: &str) -> bool {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(k.trim_end_matches('=')).ok().is_some_and(|b| p256::ecdsa::VerifyingKey::from_sec1_bytes(&b).is_ok() && b.len() == 65)
}

/// What the phone's key signs for a step-up: the challenge, bound to its device and audience.
pub fn step_up_message(challenge: &str, device: &str, audience: &str) -> String {
    format!("ownwing-stepup:v1\n{challenge}\n{device}\n{audience}")
}

/// Whether `signature` (ECDSA P-256 over SHA-256, DER, base64url: what CryptoKit's
/// `signature(for:).derRepresentation` gives) is `key`'s over `message`.
fn signature_ok(key: &str, message: &str, signature: &str) -> bool {
    use base64::Engine;
    use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let (Ok(k), Ok(sig)) = (b64.decode(key.trim_end_matches('=')), b64.decode(signature.trim_end_matches('='))) else { return false };
    let (Ok(vk), Ok(sig)) = (VerifyingKey::from_sec1_bytes(&k), Signature::from_der(&sig)) else { return false };
    vk.verify(message.as_bytes(), &sig).is_ok()
}

/// Whether `token` is a step-up token for `audience` from this session (`sid`) and person, made
/// within `max_age` seconds. What OwnWing checks for its own API; the apps check the same.
pub fn step_up_ok(st: &AppState, token: &str, audience: &str, sid: &str, sub: &str, max_age: i64) -> bool {
    let now = crate::env::now_s();
    let want = crate::token::Expect { issuer: &st.env.issuer, audience, nonce: None, now };
    crate::token::verify(&st.key.verifying_key(), token, &want).is_ok_and(|c| {
        c.acr.as_deref().is_some_and(|a| crate::token::STEP_UP_ACRS.contains(&a)) && now - c.auth_time <= max_age && c.sid.as_deref() == Some(sid) && c.sub == sub
    })
}

/// The step-up token: an OwnWing token for `audience` with `acr` and `auth_time` = now, 60 seconds.
fn step_up_token(st: &AppState, user: &User, su: &StepUp, acr: &str) -> Result<String, Response> {
    let scopes = if su.audience == OWNWING_ID_AUDIENCE {
        vec!["account".to_string()]
    } else {
        api::may_use(st, user, &su.audience).map_err(|_| err(StatusCode::FORBIDDEN, &t("err.you_dont_have_this_app", "You don't have this app.", &[])))?
    };
    let now = crate::env::now_s();
    let claims = crate::token::Claims {
        iss: st.env.issuer.clone(),
        sub: user.sub.clone(),
        aud: su.audience.clone(),
        iat: now,
        exp: now + STEP_UP_SECONDS,
        jti: random_b64(16),
        auth_time: now,
        amr: vec!["device".into()],
        nonce: None,
        name: Some(user.name.clone()),
        usr: Some(user.username.clone()),
        kind: Some(user.kind.as_str().into()),
        scope: Some(scopes.join(" ")),
        theme: Some(user.theme().into()),
        locale: user.locale().map(Into::into),
        sid: Some(su.sid.clone()),
        acr: Some(acr.into()),
        act: None,
        access: None,
    };
    Ok(crate::token::sign(&st.key, &claims))
}

// --- the executor ------------------------------------------------------------------------------

fn challenge(st: &AppState, id: &str, f: &Flow) -> Value {
    let mut c = json!({ "id": id, "flow": f.slug.as_str(), "stage": f.stage.as_str() });
    match f.stage {
        // a passkey is offered on the web when anyone has one (the page asks for its options)
        Stage::Identification => c["passkey"] = json!(f.slug == Slug::Authentication && st.passkeys.has_any()),
        Stage::Passcode => c["username"] = json!(f.username),
        Stage::Passkey => c["options"] = st.passkeys.signin_options(Ceremony::Signin),
        Stage::Totp => {}
        Stage::Bio => {
            if let Some(s) = &f.step_up {
                c["challenge"] = json!(s.challenge);
                c["message"] = json!(step_up_message(&s.challenge, &s.device, &s.audience));
                c["audience"] = json!(s.audience);
            }
        }
    }
    c
}

/// A page on this site to go back to: a path, never another site or "//".
fn safe_back(v: Option<&str>) -> Option<String> {
    v.filter(|r| r.starts_with('/') && !r.starts_with("//") && !r.starts_with("/\\") && !r.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\')).map(str::to_string)
}

async fn flow(State(st): St, headers: HeaderMap, Path(slug): Path<String>, body: Bytes) -> Response {
    let Some(slug) = Slug::parse(&slug) else { return err(StatusCode::NOT_FOUND, &t("err.no_such_flow", "No such flow.", &[])) };
    let b = body_json(&body);
    match b.get("id").and_then(Value::as_str) {
        None => start(&st, &headers, slug, &b),
        Some(id) => match st.flows.get(id).filter(|f| f.slug == slug) {
            Some(f) => step(&st, &headers, id, f, &b).await,
            None => j(StatusCode::GONE, json!({ "ok": false, "error": t("err.this_sign_in_took_too", "This sign-in took too long. Start again.", &[]), "restart": true })),
        },
    }
}

fn start(st: &AppState, headers: &HeaderMap, slug: Slug, b: &Value) -> Response {
    if !st.users.has_owner() {
        return j(StatusCode::CONFLICT, json!({ "ok": false, "error": t("err.ownwing_id_isnt_set_up", "OwnWing isn't set up yet.", &[]), "setupNeeded": true }));
    }
    let text = |k: &str| b.get(k).and_then(Value::as_str);
    let native = if slug == Slug::Native {
        let Some(app) = text("clientId").and_then(|c| st.apps.enabled(c)).filter(|a| a.kind == AppKind::Native) else {
            return err(StatusCode::BAD_REQUEST, &t("err.unknown_app", "Unknown app.", &[]));
        };
        let Some(redirect) = text("redirectUri").filter(|r| app.redirect_ok(r)) else { return err(StatusCode::BAD_REQUEST, &t("err.that_address_isnt_one_of", "That address isn't one of this app's.", &[])) };
        if text("codeChallengeMethod") != Some("S256") || !text("codeChallenge").is_some_and(|c| c.len() == 43 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))) {
            return err(StatusCode::BAD_REQUEST, "PKCE is required: codeChallenge with codeChallengeMethod S256.");
        }
        Some(Native {
            client: app.id,
            redirect_uri: redirect.to_string(),
            challenge: text("codeChallenge").unwrap_or_default().to_string(),
            device_name: text("deviceName").map(str::trim).filter(|n| !n.is_empty()).unwrap_or("iPhone").to_string(),
            device_kind: text("deviceKind").map(str::to_string),
            step_up_key: text("stepUpKey").filter(|k| valid_step_up_key(k)).map(str::to_string),
        })
    } else {
        None
    };
    // step-up: a signed-in phone (its device or access token), for one audience
    let mut stage = Stage::Identification;
    let mut sub = None;
    let mut username = None;
    let step_up = if slug == Slug::StepUp {
        let Some(c) = api::caller(st, headers) else { return api::signed_out() };
        let Some(device) = c.sid.as_deref().and_then(|x| x.strip_prefix("d_")).and_then(|d| st.devices.alive(d)) else {
            return err(StatusCode::BAD_REQUEST, "Step-up is for the OwnWing app on a phone; a browser signs in again.");
        };
        let audience = text("audience").unwrap_or(OWNWING_ID_AUDIENCE).to_string();
        if audience != OWNWING_ID_AUDIENCE && api::may_use(st, &c.user, &audience).is_err() {
            return err(StatusCode::FORBIDDEN, &t("err.you_dont_have_this_app", "You don't have this app.", &[]));
        }
        // the key when the phone has one that counts (attested, if App Attest is required), unless it asks for the passcode
        stage = if st.attest.key_counts(&device) && text("method") != Some("passcode") { Stage::Bio } else { Stage::Passcode };
        sub = Some(c.user.sub.clone());
        username = Some(c.user.username.clone());
        Some(StepUp { sid: format!("d_{}", device.id), device: device.id, audience, challenge: random_b64(32) })
    } else {
        None
    };
    if let Err(secs) = st.flows.may_start(&s::client_ip(headers)) {
        return api::refused(st, headers, crate::policy::Refused::Busy(secs), None);
    }
    let id = random_b64(24);
    let f = Flow {
        slug,
        stage,
        started: now_ms(),
        expires: now_ms() + if slug == Slug::StepUp { 2 * 60_000 } else { FLOW_MS },
        username,
        sub,
        amr: None,
        misses: 0,
        back: safe_back(text("return")),
        device: text("device").map(str::to_string),
        native,
        step_up,
    };
    let c = challenge(st, &id, &f);
    st.flows.put(&id, f);
    ok(c)
}

async fn step(st: &Arc<AppState>, headers: &HeaderMap, id: &str, mut f: Flow, b: &Value) -> Response {
    let answer = b.get("stage").and_then(Value::as_str).unwrap_or("");
    // a step-up goes on only for the session that started it
    if let Some(su) = &f.step_up
        && api::caller(st, headers).and_then(|c| c.sid) != Some(su.sid.clone())
    {
        return api::signed_out();
    }
    match (f.stage, answer) {
        // the phone's key signed the message (only possible after Face ID)
        (Stage::Bio, "bio") => {
            let su = f.step_up.clone().expect("a step-up");
            let Some(user) = f.sub.as_deref().and_then(|x| st.users.get(x)).filter(User::active) else { return api::signed_out() };
            let key = st.devices.alive(&su.device).and_then(|d| d.step_up_key);
            let sig = b.get("signature").and_then(Value::as_str).unwrap_or("");
            st.flows.end(id);
            if !key.is_some_and(|k| signature_ok(&k, &step_up_message(&su.challenge, &su.device, &su.audience), sig)) {
                st.audit.log(Entry { event: "stepup.failed", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "method": "bio", "audience": su.audience }) });
                return j(StatusCode::UNAUTHORIZED, json!({ "ok": false, "error": t("err.quick_sign_in_didnt_confirm_it", "Quick sign-in didn't confirm it. Try again.", &[]), "restart": true }));
            }
            return step_up_done(st, headers, id, &user, &su, "bio");
        }
        // a username: on to the passcode, whether or not it exists (the page says nothing either way)
        (Stage::Identification | Stage::Passcode | Stage::Passkey, "identification") if f.step_up.is_none() => {
            let u = b.get("username").and_then(Value::as_str).map(|u| u.trim().to_lowercase()).unwrap_or_default();
            if !valid_username(&u) {
                return err(StatusCode::BAD_REQUEST, &t("err.enter_your_username", "Enter your username.", &[]));
            }
            f.username = Some(u);
            f.stage = Stage::Passcode;
        }
        // a passkey (web only): its options first, then its answer
        (Stage::Identification | Stage::Passkey, "passkey") if f.slug == Slug::Authentication => match b.get("response") {
            None => f.stage = Stage::Passkey,
            Some(resp) => {
                // a passkey that verifies is never held back (nothing to guess, and no flood of
                // wrong passcodes may keep its owner out); one that doesn't counts as a try
                let user = match check_passkey(st, headers, resp, f.device.as_deref()) {
                    Ok(u) => u,
                    Err(r) => return api::attempt(st, headers).err().unwrap_or(r),
                };
                // a passkey is possession and biometrics already: no second factor asked
                return done(st, headers, id, &f, &user, "passkey");
            }
        },
        (Stage::Passcode, "passcode") | (Stage::Bio, "passcode") => {
            let user = match api::check_passcode(st, headers, f.username.clone().unwrap_or_default(), b.get("passcode").and_then(Value::as_str), StatusCode::UNAUTHORIZED).await {
                Ok(u) => u,
                Err(r) => return r,
            };
            if f.step_up.is_some() && Some(&user.sub) != f.sub.as_ref() {
                st.flows.end(id);
                return api::signed_out();
            }
            if user.totp.is_none() {
                return match &f.step_up {
                    Some(su) => step_up_done(st, headers, id, &user, su, "passcode"),
                    None => done(st, headers, id, &f, &user, "passcode"),
                };
            }
            f.sub = Some(user.sub);
            f.amr = Some("passcode".into());
            f.stage = Stage::Totp;
        }
        (Stage::Totp, "totp") => {
            let Some(user) = f.sub.as_deref().and_then(|x| st.users.get(x)).filter(User::active) else {
                st.flows.end(id);
                return err(StatusCode::FORBIDDEN, &t("err.this_account_cant_sign_in", "This account can't sign in.", &[]));
            };
            if let Err(r) = check_totp(st, headers, &user, b.get("code").and_then(Value::as_str)) {
                f.misses += 1;
                if f.misses >= TOTP_TRIES {
                    st.flows.end(id);
                    return j(StatusCode::UNAUTHORIZED, json!({ "ok": false, "error": t("err.too_many_wrong_codes_start", "Too many wrong codes. Start again.", &[]), "restart": true }));
                }
                st.flows.put(id, f);
                return r;
            }
            if let Some(su) = &f.step_up {
                return step_up_done(st, headers, id, &user, su, "passcode");
            }
            return done(st, headers, id, &f, &user, "passcode");
        }
        _ => return err(StatusCode::BAD_REQUEST, &format!("This sign-in is at its {} step.", f.stage.as_str())),
    }
    let c = challenge(st, id, &f);
    st.flows.put(id, f);
    ok(c)
}

/// The login stage: a browser session (web), or a device session and a code (the phone).
fn done(st: &AppState, headers: &HeaderMap, id: &str, f: &Flow, user: &User, amr: &str) -> Response {
    st.flows.end(id);
    match &f.native {
        None => match login_browser(st, headers, user, amr, f.device.as_deref(), "authentication") {
            Ok(cookies) => with_cookies(
                ok(json!({ "id": id, "flow": f.slug.as_str(), "stage": "done", "user": user.public(), "redirect": f.back.clone().unwrap_or_else(|| "/".into()), "offerPasskey": amr == "passcode" })),
                cookies,
            ),
            Err(r) => r,
        },
        Some(n) => {
            let app = st.apps.enabled(&n.client);
            let expires = now_ms() + u64::from(app.as_ref().map_or(180, |a| a.refresh_max_days.max(1))) * 86_400_000;
            let device = match st.devices.create_session(&user.sub, &n.device_name, n.device_kind.as_deref(), expires) {
                Ok(d) => d,
                Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
            };
            if let Some(k) = &n.step_up_key {
                let _ = st.devices.set_step_up_key(&device, Some(k));
            }
            let auth_time = (now_ms() / 1000) as i64;
            let scope = vec!["openid".to_string(), "offline_access".to_string()];
            let code = st.oidc.issue_code(Code::new(&n.client, &n.redirect_uri, &n.challenge, &user.sub, &format!("d_{device}"), auth_time, amr, None, scope));
            tracing::info!("device {device} ({}) signed in for {} (native flow)", n.device_name, user.username);
            st.audit.log(Entry { event: "signin.device", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "id": device, "name": n.device_name, "flow": "native", "mfa": user.totp.is_some() }) });
            crate::notifications::new_device(st, &user, &device, &n.device_name);
            ok(json!({ "id": id, "flow": f.slug.as_str(), "stage": "done", "user": user.public(), "code": code, "redirectUri": n.redirect_uri }))
        }
    }
}

fn step_up_done(st: &AppState, headers: &HeaderMap, id: &str, user: &User, su: &StepUp, acr: &str) -> Response {
    st.flows.end(id);
    let token = match step_up_token(st, user, su, acr) {
        Ok(t) => t,
        Err(r) => return r,
    };
    st.audit.log(Entry { event: "stepup", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "method": acr, "audience": su.audience, "device": su.device }) });
    ok(json!({ "id": id, "flow": "stepup", "stage": "done", "token": token, "expiresIn": STEP_UP_SECONDS, "acr": acr, "audience": su.audience }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow_at(started: u64) -> Flow {
        Flow { slug: Slug::Authentication, stage: Stage::Identification, started, expires: now_ms() + FLOW_MS, username: None, sub: None, amr: None, misses: 0, back: None, device: None, native: None, step_up: None }
    }

    #[test]
    fn a_flood_of_flows_drops_the_oldest_not_everyones() {
        let f = Flows::default();
        let now = now_ms();
        for i in 0..MAX_FLOWS as u64 {
            f.put(&format!("f{i}"), flow_at(now - 60_000 + i));
        }
        f.put("newest", flow_at(now));
        assert!(f.get("f0").is_none(), "the oldest went");
        assert!(f.get("f1").is_some() && f.get("newest").is_some(), "the others stay");
        assert_eq!(f.map.lock().unwrap().len(), MAX_FLOWS);
    }

    #[test]
    fn an_address_starts_a_few_flows_at_a_time() {
        let f = Flows::default();
        for i in 0..STARTS_PER_ADDRESS {
            assert!(f.may_start(&format!("2001:db8:5:6::{i:x}")).is_ok());
        }
        assert!(f.may_start("2001:db8:5:6:ffff::1").is_err_and(|s| s > 0 && s <= 600), "the same /64");
        assert!(f.may_start("2001:db8:5:7::1").is_ok() && f.may_start("10.0.0.9").is_ok(), "others aren't slowed");
    }

    #[test]
    fn back_is_a_path_on_this_site() {
        assert_eq!(safe_back(Some("/oauth/authorize?x=1")).as_deref(), Some("/oauth/authorize?x=1"));
        for bad in ["//evil.test", "/\\evil.test", "https://evil.test", "/a b", "/a\\b", ""] {
            assert_eq!(safe_back(Some(bad)), None, "{bad}");
        }
    }
}

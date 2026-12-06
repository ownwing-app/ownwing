//! OwnWing ID: the one sign-in for every app (packages/contracts/auth/README.md, binding). Photos never sees a
//! password; it accepts a short-lived OwnWing token signed by OwnWing ID (Ed25519 compact JWS)
//! and turns it into its own `photos_session`. Verification is the spec's "Verifying" steps 1–5.
//!
//! A browser signs in with OpenID Connect (packages/contracts/auth § OpenID Connect): authorization code
//! + PKCE, the code redeemed server to server at `OWNWING_ID_TOKEN_URL`; the ID token it answers is a
//! OwnWing token, checked here like any other, with the nonce this browser was given ([`Pending`]).
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;

/// Photos' client id at OwnWing ID (the token's `aud`); `PHOTOS_CLIENT_ID` sets another one (a
/// second Photos on the same OwnWing ID, a development copy).
pub const CLIENT: &str = "photos";
/// Where the server redeems a sign-in's code by default: OwnWing ID on the Docker network
/// (the stack's network, as `id`), never through the proxy. Browsers use `OWNWING_ID_URL`.
pub const TOKEN_URL: &str = "http://id:3000/oauth/token";
/// The longest an OwnWing token may live (`exp - iat`), and the clock skew allowed on `iat`.
const MAX_LIFETIME: i64 = 300;
const SKEW: i64 = 60;

#[derive(Deserialize, Debug, Clone)]
#[allow(dead_code)] // auth_time is part of the token; Photos has no step-up that reads it yet
pub struct Claims {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub auth_time: i64,
    pub amr: Vec<String>,
    #[serde(default)]
    pub nonce: Option<String>,
    /// who the person is and what they may do here (`scope` is always there)
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub usr: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    /// light or dark for every app (packages/contracts/auth § Light or dark): "system", "light" or "dark";
    /// absent means "system"
    #[serde(default)]
    pub theme: Option<String>,
    /// the person's language (OIDC `locale`, a BCP 47 tag), only when they picked one
    #[serde(default)]
    pub locale: Option<String>,
    /// the OwnWing ID session this token came from (`b_…` a browser, `d_…` a device): a `logout`
    /// event names it to end only the app sessions it started
    #[serde(default)]
    pub sid: Option<String>,
    /// a coding agent's token (the MCP server's exchange, packages/contracts/auth § Coding agents): who it is
    #[serde(default)]
    pub act: Option<Act>,
    /// with `act`: what the agent may do here, "read" or "write"
    #[serde(default)]
    pub access: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Act {
    pub sub: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// The language a `locale` claim or event names, as the BCP 47 tag OwnWing speaks (`de-AT` is
/// `de`); None for nothing, "" (automatic) or a tag OwnWing doesn't know.
pub fn locale_of(l: Option<&str>) -> Option<String> {
    let code = crate::i18n::match_locale(l?.trim())?;
    Some(crate::i18n::locale(code).bcp47.to_string())
}

/// The person's light-or-dark choice, as Photos keeps and serves it: "system", "light" or "dark"
/// (anything else, or nothing, is "system").
pub fn theme_of(t: Option<&str>) -> &'static str {
    match t {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => "system",
    }
}

/// What a verified event from OwnWing ID asks of Photos.
#[derive(Debug, PartialEq)]
pub enum OwnWingEvent {
    /// end every session of this person
    Revoke { sub: String },
    /// this person's light or dark or language changed (every session of theirs); `locale` is None
    /// when the event doesn't say (an older OwnWing ID), Some(None) for automatic
    Prefs { sub: String, theme: &'static str, locale: Option<Option<String>> },
    /// end only this person's sessions started from OwnWing ID session `sid` (one browser or device
    /// signed out there)
    Logout { sub: String, sid: String },
    /// an event Photos doesn't know: verified, then ignored (never taken for a revoke)
    Other { evt: String },
}

/// Steps 1–3 and 5: signature, claims and nonce. `nonce: Some(state)` is the web flow; `None` is
/// the device exchange. The jti set (step 4) is kept by [`OwnWingId::check`], which the server uses.
#[cfg(test)]
pub fn verify(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, nonce: Option<&str>, now: i64) -> Result<Claims, &'static str> {
    let c = verify_claims(key, issuer, audience, token, now)?;
    check_nonce(&c, nonce)?;
    Ok(c)
}

/// Steps 1–3: the header, the strict Ed25519 signature and the claims.
fn verify_claims(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64) -> Result<Claims, &'static str> {
    // 1. three parts, header alg EdDSA
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else { return Err("malformed token") };
    let header: serde_json::Value = B64.decode(h).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed token header")?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("EdDSA") {
        return Err("token algorithm is not EdDSA");
    }
    // 2. strict Ed25519 over the ASCII bytes "part0.part1"
    let sig: [u8; 64] = B64.decode(s).ok().and_then(|b| b.try_into().ok()).ok_or("malformed token signature")?;
    key.verify_strict(format!("{h}.{p}").as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| "token signature is not valid")?;
    // 3. claims
    let payload: serde_json::Value = B64.decode(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed token payload")?;
    // an event (packages/contracts/auth § Events) never signs anyone in
    if payload.get("evt").is_some() {
        return Err("token is an event, not a sign-in");
    }
    let c: Claims = serde_json::from_value(payload).map_err(|_| "malformed token payload")?;
    if c.iss != issuer {
        return Err("token issuer is not OwnWing ID");
    }
    if !valid_sub(&c.sub) {
        return Err("token subject is not an OwnWing person");
    }
    if !valid_scope(c.scope.as_deref()) {
        return Err("token scope is missing or malformed");
    }
    if c.aud != audience {
        return Err("token is for another app");
    }
    if now < c.iat - SKEW {
        return Err("token is issued in the future");
    }
    if now >= c.exp {
        return Err("token has expired");
    }
    if c.exp - c.iat > MAX_LIFETIME {
        return Err("token lives too long");
    }
    Ok(c)
}

/// Step 5. Web flow: the nonce is this browser's state. Device exchange: amr device, no nonce.
fn check_nonce(c: &Claims, nonce: Option<&str>) -> Result<(), &'static str> {
    match (nonce, c.nonce.as_deref()) {
        (Some(_), _) if c.amr == ["device"] => Err("a device token can't sign a browser in"),
        (Some(want), Some(got)) if want == got => Ok(()),
        (Some(_), _) => Err("token nonce does not match this sign-in"),
        (None, None) if c.amr == ["device"] => Ok(()),
        (None, _) => Err("not a device token"),
    }
}

/// The subjects an OwnWing token may name: the owner, or `u_` and ten base32 characters.
pub fn valid_sub(s: &str) -> bool {
    s == "owner" || (s.len() == 12 && s.starts_with("u_") && s[2..].bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')))
}

/// An OwnWing ID session id as tokens carry it (`b_…` a browser, `d_…` a device): URL-safe and
/// bounded; Photos only compares it.
pub fn valid_sid(s: &str) -> bool {
    (1..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The scope rule: present and well formed (lowercase words, one space apart).
fn valid_scope(scope: Option<&str>) -> bool {
    scope.is_some_and(|s| s.split(' ').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_lowercase())))
}

/// Where spent token ids (step 4) are kept, each until its token expires: in memory for a library
/// on its own, in `gateway.db` for the gateway (so a restart doesn't make a token captured in its
/// last five minutes usable again).
pub trait Spent: Send + Sync {
    /// Records `jti` as spent until `exp`; false when it already was.
    fn spend(&self, jti: &str, exp: i64) -> bool;
    /// Forgets the ids whose tokens have expired.
    fn prune(&self, now: i64);
}

/// Spent ids in memory: jti → exp.
#[derive(Default)]
pub struct MemorySpent(Mutex<HashMap<String, i64>>);

impl Spent for MemorySpent {
    fn spend(&self, jti: &str, exp: i64) -> bool {
        self.0.lock().unwrap().insert(jti.to_string(), exp).is_none()
    }
    fn prune(&self, now: i64) {
        self.0.lock().unwrap().retain(|_, exp| *exp > now);
    }
}

/// OwnWing ID as configured from the environment, plus the set of used token ids.
pub struct OwnWingId {
    key: Result<VerifyingKey, String>,
    pub issuer: String,
    /// where browsers go: `{url}/oauth/authorize`, `{url}/oauth/logout`
    pub url: String,
    /// where this server redeems a code (`OWNWING_ID_TOKEN_URL`)
    pub token_url: String,
    pub public_url: String,
    /// this app's client id at OwnWing ID, the `aud` of its tokens (`PHOTOS_CLIENT_ID`)
    pub client: String,
    /// each token (and event) is accepted once
    spent: std::sync::Arc<dyn Spent>,
    /// several people, each with their own library (the gateway, ADR 0006); otherwise only the
    /// owner, whose library this one process holds
    people: bool,
}

impl OwnWingId {
    /// `OWNWING_ID_PUBLIC_KEY` (base64url, 32 bytes), `OWNWING_ID_ISSUER`, `OWNWING_ID_URL`,
    /// `OWNWING_ID_TOKEN_URL`, `PHOTOS_PUBLIC_URL`, `PHOTOS_CLIENT_ID`.
    pub fn from_env() -> Self {
        let var = |k: &str, d: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string());
        let key = match std::env::var("OWNWING_ID_PUBLIC_KEY").ok().filter(|v| !v.trim().is_empty()) {
            None => Err("OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not set".to_string()),
            Some(v) => parse_key(&v).ok_or_else(|| "OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not a base64url Ed25519 public key (32 bytes)".to_string()),
        };
        if let Err(e) = &key {
            tracing::warn!("{e}; signing in is refused until it is set");
        }
        Self::new(key, &var("OWNWING_ID_ISSUER", "https://id.ownwing.localhost"), &var("OWNWING_ID_URL", "https://id.ownwing.localhost"), &var("PHOTOS_PUBLIC_URL", "https://photos.ownwing.localhost"))
            .with_token_url(&var("OWNWING_ID_TOKEN_URL", TOKEN_URL))
            .with_client(&var("PHOTOS_CLIENT_ID", CLIENT))
    }

    pub fn new(key: Result<VerifyingKey, String>, issuer: &str, url: &str, public_url: &str) -> Self {
        OwnWingId {
            key,
            issuer: issuer.to_string(),
            url: url.trim_end_matches('/').to_string(),
            token_url: TOKEN_URL.to_string(),
            public_url: public_url.trim_end_matches('/').to_string(),
            client: CLIENT.to_string(),
            spent: std::sync::Arc::new(MemorySpent::default()),
            people: false,
        }
    }

    /// Err with a clear message when the public key is missing or invalid (sign-in fails closed).
    pub fn ready(&self) -> Result<&VerifyingKey, &str> {
        self.key.as_ref().map_err(String::as_str)
    }

    pub fn redirect_uri(&self) -> String {
        format!("{}/auth/callback", self.public_url)
    }

    /// The person's OwnWing ID account (their name, passkeys, devices): its Your account page.
    pub fn account_url(&self) -> String {
        format!("{}/account", self.url)
    }

    /// OwnWing ID's launcher (its home, the Apps page): every app this person may open.
    pub fn apps_url(&self) -> String {
        format!("{}/", self.url)
    }

    /// OwnWing ID's sign-out for this browser (OpenID Connect logout), back to Photos' front door.
    pub fn logout_url(&self) -> String {
        format!("{}/oauth/logout?client_id={}&post_logout_redirect_uri={}", self.url, enc(&self.client), enc(&self.public_url))
    }

    /// Takes tokens for (and signs in as) `client` instead of [`CLIENT`].
    pub fn with_client(mut self, client: &str) -> Self {
        self.client = client.to_string();
        self
    }

    /// Redeems codes at `url` instead of [`TOKEN_URL`].
    pub fn with_token_url(mut self, url: &str) -> Self {
        self.token_url = url.to_string();
        self
    }

    /// OwnWing ID's authorization endpoint for this sign-in: a code, with PKCE (S256), the state
    /// and the nonce the browser's `ow_state` cookie keeps; `fresh` asks for a new sign-in.
    pub fn authorize_url(&self, p: &Pending, fresh: &Fresh) -> String {
        let mut u = format!(
            "{}/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&scope=openid%20profile&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
            self.url,
            enc(&self.client),
            enc(&self.redirect_uri()),
            enc(&p.state),
            enc(&p.nonce),
            p.challenge()
        );
        if let Some(pr) = fresh.prompt {
            u.push_str(&format!("&prompt={pr}"));
        }
        if let Some(m) = fresh.max_age {
            u.push_str(&format!("&max_age={m}"));
        }
        u
    }

    /// Trades a sign-in's code for its ID token, server to server (`token_url`): Photos is a public
    /// client, so no secret; the PKCE verifier proves this server started the sign-in. Blocking.
    pub fn redeem(&self, code: &str, verifier: &str) -> Result<String, Redeem> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .timeout_connect(Some(std::time::Duration::from_secs(5)))
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build()
            .into();
        let redirect = self.redirect_uri();
        let form = [("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect.as_str()), ("code_verifier", verifier), ("client_id", self.client.as_str())];
        let mut res = agent.post(&self.token_url).header("accept", "application/json").send_form(form).map_err(|e| Redeem::Unreachable(format!("{}: {e}", self.token_url)))?;
        let status = res.status().as_u16();
        let body = res.body_mut().with_config().limit(256 * 1024).read_to_string().map_err(|e| Redeem::Unreachable(format!("{}: {e}", self.token_url)))?;
        let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| Redeem::Unreachable(format!("{} answered {status} without JSON", self.token_url)))?;
        match (status, v.get("id_token").and_then(|t| t.as_str())) {
            (200, Some(t)) => Ok(t.to_string()),
            (200, None) => Err(Redeem::Refused("no ID token in OwnWing ID's answer".into())),
            _ => {
                let what = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(200).collect::<String>();
                Err(Redeem::Refused(format!("{} {}", what("error"), what("error_description")).trim().to_string()))
            }
        }
    }

    /// The whole check, steps 1–5, for a token meant for Photos. A token that passes steps 1–3 has
    /// its jti spent (step 4) before the nonce is compared, in the spec's order.
    pub fn check(&self, token: &str, nonce: Option<&str>, now: i64) -> Result<Claims, String> {
        let key = self.ready()?;
        self.spent.prune(now);
        let c = verify_claims(key, &self.issuer, &self.client, token, now)?;
        if !self.spent.spend(&c.jti, c.exp) {
            return Err("token was already used".into());
        }
        // only /mcp takes a coding agent's token (`check_agent`), read-only or not: it never signs a
        // browser or a phone in, which would give the agent a full session
        if c.act.is_some() {
            return Err("a coding agent's token can't sign anyone in".into());
        }
        check_nonce(&c, nonce)?;
        // one process holds one library: without the gateway, that is the owner's alone
        if !self.people && c.sub != "owner" {
            return Err("only the owner can use this Photos library".into());
        }
        Ok(c)
    }

    /// A coding agent's token for Photos' MCP server: steps 1-3 and the device shape (no nonce), with
    /// `act` and `access`. Not single use: the MCP gateway reuses one exchanged token (120 s) for the
    /// calls of its minute.
    pub fn check_agent(&self, token: &str, now: i64) -> Result<Claims, String> {
        let key = self.ready()?;
        let c = verify_claims(key, &self.issuer, &self.client, token, now)?;
        check_nonce(&c, None)?;
        if !c.act.as_ref().is_some_and(|a| a.sub.starts_with("agent:")) {
            return Err("not a coding agent's token".into());
        }
        if !matches!(c.access.as_deref(), Some("read" | "write")) {
            return Err("an agent's token says read or write".into());
        }
        Ok(c)
    }

    /// Lets every OwnWing person in: the gateway gives each their own library (ADR 0006).
    pub fn for_people(mut self) -> Self {
        self.people = true;
        self
    }

    /// Keeps spent token ids in `spent` (the gateway's database) instead of in memory.
    pub fn with_spent(mut self, spent: std::sync::Arc<dyn Spent>) -> Self {
        self.spent = spent;
        self
    }

    /// An event from OwnWing ID (packages/contracts/auth § Events), once: a revoke, a change of light or
    /// dark, or one Photos doesn't know (ignored).
    pub fn check_event(&self, token: &str, now: i64) -> Result<OwnWingEvent, String> {
        let key = self.ready()?;
        let e = verify_event(key, &self.issuer, &self.client, token, now)?;
        self.spent.prune(now);
        if !self.spent.spend(&e.jti, e.exp) {
            return Err("event already used".into());
        }
        Ok(match e.evt.as_str() {
            "revoke" => OwnWingEvent::Revoke { sub: e.sub },
            "prefs" => OwnWingEvent::Prefs { sub: e.sub, theme: theme_of(e.theme.as_deref()), locale: e.locale.as_deref().map(|l| locale_of(Some(l))) },
            // a logout without its session says nothing Photos can act on (never taken for a revoke)
            "logout" => match e.sid.filter(|s| valid_sid(s)) {
                Some(sid) => OwnWingEvent::Logout { sub: e.sub, sid },
                None => OwnWingEvent::Other { evt: e.evt },
            },
            _ => OwnWingEvent::Other { evt: e.evt },
        })
    }

    /// A service call from OwnWing ID about one person (packages/contracts/workspace § A service call): the
    /// `X-OwnWing-Service` token is an event token, checked exactly like an event (signature, claims,
    /// single use), whose `evt` must be the one the route takes. Returns the person it is about.
    pub fn check_service(&self, token: &str, evt: &str, now: i64) -> Result<String, String> {
        let key = self.ready()?;
        let e = verify_event(key, &self.issuer, &self.client, token, now)?;
        if e.evt != evt {
            return Err(format!("a service token for {:?}, not {evt:?}", e.evt));
        }
        self.spent.prune(now);
        if !self.spent.spend(&e.jti, e.exp) {
            return Err("service token already used".into());
        }
        Ok(e.sub)
    }
}

/// Why a code didn't become an ID token.
#[derive(Debug, PartialEq)]
pub enum Redeem {
    /// OwnWing ID couldn't be reached, or answered something that isn't OAuth
    Unreachable(String),
    /// OwnWing ID said no (an OAuth error: a spent or unknown code, a wrong verifier, …)
    Refused(String),
}

/// A browser's sign-in on its way, from `/auth/login` to `/auth/callback`: kept in the
/// `ow_state` cookie (HttpOnly, Path=/auth, 10 minutes) as `state.nonce.verifier.base64url(next)`.
#[derive(Debug, PartialEq)]
pub struct Pending {
    pub state: String,
    /// the ID token's `nonce` must be this
    pub nonce: String,
    /// PKCE: 64 URL-safe characters (RFC 7636 asks 43–128)
    pub verifier: String,
    /// where to go back to (checked again with `safe_next` on the way back)
    pub next: String,
}

impl Pending {
    pub fn new(next: &str) -> Self {
        Pending { state: crate::auth::random_token(24), nonce: crate::auth::random_token(24), verifier: crate::auth::random_token(48), next: next.to_string() }
    }

    /// The PKCE challenge: base64url(SHA-256(verifier)), 43 characters.
    pub fn challenge(&self) -> String {
        B64.encode(Sha256::digest(self.verifier.as_bytes()))
    }

    pub fn cookie_value(&self) -> String {
        format!("{}.{}.{}.{}", self.state, self.nonce, self.verifier, B64.encode(&self.next))
    }

    /// The cookie back; anything else (an older cookie, an edited one) is no sign-in of ours.
    pub fn from_cookie(v: &str) -> Option<Self> {
        let mut it = v.splitn(4, '.');
        let (state, nonce, verifier, next) = (it.next()?, it.next()?, it.next()?, it.next()?);
        let url_safe = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !url_safe(state) || !url_safe(nonce) || !url_safe(verifier) || !(43..=128).contains(&verifier.len()) {
            return None;
        }
        let next = B64.decode(next).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        Some(Pending { state: state.into(), nonce: nonce.into(), verifier: verifier.into(), next })
    }
}

/// A fresh sign-in the app asks OwnWing ID for: `prompt` (`login`: Face ID or the passcode again;
/// `none`: only if already signed in; `consent`) and `max_age` (seconds since the last real check).
#[derive(Debug, Default, PartialEq)]
pub struct Fresh {
    pub prompt: Option<&'static str>,
    pub max_age: Option<u64>,
}

impl Fresh {
    /// From `/auth/login`'s query; unknown values are dropped.
    pub fn of(prompt: Option<&str>, max_age: Option<&str>) -> Self {
        let prompt = match prompt {
            Some("login") => Some("login"),
            Some("none") => Some("none"),
            Some("consent") => Some("consent"),
            _ => None,
        };
        let max_age = max_age.filter(|m| !m.is_empty() && m.len() <= 9 && m.bytes().all(|b| b.is_ascii_digit())).and_then(|m| m.parse().ok());
        Fresh { prompt, max_age }
    }
}

/// What a token lets its person do in Photos: its scopes.
pub fn scopes_of(c: &Claims) -> Vec<String> {
    c.scope.as_deref().unwrap_or("").split(' ').filter(|x| !x.is_empty()).map(str::to_string).collect()
}

#[derive(Deserialize, Debug)]
pub struct Event {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub evt: String,
    /// `prefs`: the person's new light or dark
    #[serde(default)]
    pub theme: Option<String>,
    /// `prefs`: the person's new language ("" = automatic; absent from an older OwnWing ID)
    #[serde(default)]
    pub locale: Option<String>,
    /// `logout`: the OwnWing ID session that ended
    #[serde(default)]
    pub sid: Option<String>,
}

pub fn verify_event(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64) -> Result<Event, String> {
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else { return Err("malformed event".into()) };
    let header: serde_json::Value = B64.decode(h).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed event header")?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("EdDSA") {
        return Err("event algorithm is not EdDSA".into());
    }
    let sig: [u8; 64] = B64.decode(s).ok().and_then(|b| b.try_into().ok()).ok_or("malformed event signature")?;
    key.verify_strict(format!("{h}.{p}").as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| "event signature is not valid")?;
    let e: Event = B64.decode(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed event payload")?;
    if e.iss != issuer || !valid_sub(&e.sub) || e.aud != audience {
        return Err("event is not for Photos".into());
    }
    if now >= e.exp || e.iat - SKEW > now || e.exp - e.iat > MAX_LIFETIME {
        return Err("event has expired".into());
    }
    Ok(e)
}

pub fn parse_key(s: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = B64.decode(s.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

/// Percent-encode a query value (RFC 3986 unreserved characters pass).
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The client id the contract's vectors are signed for (an install that kept Photos' first id).
    const VECTORS_CLIENT: &str = "photos";

    fn vectors() -> serde_json::Value {
        // the repo's packages/contracts/auth/vectors.json (scripts/dev.sh mounts it at /contracts)
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/auth/vectors.json");
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
    }

    #[test]
    fn vectors_from_contracts() {
        let v = vectors();
        let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 10);
        for case in cases {
            let (name, token, aud, nonce, now) = (case["name"].as_str().unwrap(), case["token"].as_str().unwrap(), case["audience"].as_str().unwrap(), case["nonce"].as_str(), case["now"].as_i64().unwrap());
            let want = case["valid"].as_bool().unwrap();
            let got = verify(&key, v["issuer"].as_str().unwrap(), aud, token, nonce, now);
            assert_eq!(got.is_ok(), want, "{name}: {got:?}");
            // the full check (with the jti set) agrees on the cases meant for Photos
            if aud == VECTORS_CLIENT {
                let hid = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost", "https://photos.ownwing.localhost").with_client(VECTORS_CLIENT);
                let full = hid.check(token, nonce, now);
                // until Photos keeps people apart, only the owner gets past the full check
                let owner = got.as_ref().is_ok_and(|c| c.sub == "owner");
                assert_eq!(full.is_ok(), want && owner, "{name} (check): {full:?}");
            }
        }
    }

    #[test]
    fn events_and_people() {
        let v = vectors();
        let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
        for case in v["events"].as_array().unwrap() {
            let got = verify_event(&key, v["issuer"].as_str().unwrap(), case["audience"].as_str().unwrap(), case["token"].as_str().unwrap(), case["now"].as_i64().unwrap());
            assert_eq!(got.is_ok(), case["valid"].as_bool().unwrap(), "{}: {:?}", case["name"], got.map(|e| e.sub));
            // the full check (single use, what the event asks) on the ones meant for Photos
            if case["audience"] == VECTORS_CLIENT {
                let hid = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost", "https://photos.ownwing.localhost").with_client(VECTORS_CLIENT);
                let (tok, now) = (case["token"].as_str().unwrap(), case["now"].as_i64().unwrap());
                let full = hid.check_event(tok, now);
                assert_eq!(full.is_ok(), case["valid"].as_bool().unwrap(), "{} (check_event): {full:?}", case["name"]);
                if let Ok(e) = full {
                    match case["name"].as_str().unwrap() {
                        "revoke" => assert_eq!(e, OwnWingEvent::Revoke { sub: "u_abcdefgh23".into() }),
                        n if n.starts_with("prefs") => assert_eq!(e, OwnWingEvent::Prefs { sub: "u_abcdefgh23".into(), theme: "dark", locale: None }),
                        n => panic!("{n}: a valid event the test doesn't know"),
                    }
                    assert_eq!(hid.check_event(tok, now).unwrap_err(), "event already used");
                }
            }
        }
        // a sign-in token carries the person's theme; one without says nothing (= system)
        let themed = v["cases"].as_array().unwrap().iter().find(|c| c["name"] == "member with a theme").unwrap();
        let c = verify(&key, v["issuer"].as_str().unwrap(), VECTORS_CLIENT, themed["token"].as_str().unwrap(), themed["nonce"].as_str(), themed["now"].as_i64().unwrap()).unwrap();
        assert_eq!(theme_of(c.theme.as_deref()), "dark");
        assert_eq!((theme_of(None), theme_of(Some("sepia")), theme_of(Some("light"))), ("system", "system", "light"));
        // the gateway lets a member in; one library on its own doesn't
        let member = v["cases"].as_array().unwrap().iter().find(|c| c["name"] == "member, web").unwrap();
        let (tok, nonce, now) = (member["token"].as_str().unwrap(), member["nonce"].as_str(), member["now"].as_i64().unwrap());
        let alone = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost", "https://photos.ownwing.localhost").with_client(VECTORS_CLIENT);
        assert!(alone.check(tok, nonce, now).is_err());
        let gateway = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost", "https://photos.ownwing.localhost").with_client(VECTORS_CLIENT).for_people();
        let c = gateway.check(tok, nonce, now).unwrap();
        assert_eq!((c.sub.as_str(), scopes_of(&c)), ("u_abcdefgh23", vec!["library".to_string(), "shared".to_string()]));
    }

    #[test]
    fn replay_and_missing_key() {
        let v = vectors();
        let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
        let case = &v["cases"][0];
        assert_eq!(case["audience"], VECTORS_CLIENT);
        assert_eq!(case["valid"], true);
        let (token, nonce, now) = (case["token"].as_str().unwrap(), case["nonce"].as_str(), case["now"].as_i64().unwrap());
        let mem = std::sync::Arc::new(MemorySpent::default());
        let hid = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost/", "https://photos.ownwing.localhost").with_client(VECTORS_CLIENT).with_spent(mem.clone());
        assert!(hid.check(token, nonce, now).is_ok());
        assert_eq!(hid.check(token, nonce, now).unwrap_err(), "token was already used");
        // the spent id is forgotten once the token has expired (and the token is refused anyway)
        assert!(hid.check(token, nonce, now + 3600).unwrap_err().contains("expired"));
        assert!(mem.0.lock().unwrap().is_empty());

        let off = OwnWingId::new(Err("OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not set".into()), "https://id.ownwing.localhost", "https://id.ownwing.localhost", "https://photos.ownwing.localhost");
        assert!(off.check(token, nonce, now).unwrap_err().contains("OWNWING_ID_PUBLIC_KEY"));
        let p = Pending { state: "ab-c_1".into(), nonce: "n0nce".into(), verifier: "v".repeat(43), next: "/".into() };
        assert_eq!(
            hid.authorize_url(&p, &Fresh::default()),
            format!(
                "https://id.ownwing.localhost/oauth/authorize?response_type=code&client_id=photos&redirect_uri=https%3A%2F%2Fphotos.ownwing.localhost%2Fauth%2Fcallback&scope=openid%20profile&state=ab-c_1&nonce=n0nce&code_challenge={}&code_challenge_method=S256",
                p.challenge()
            )
        );
        assert!(hid.authorize_url(&p, &Fresh::of(Some("login"), Some("300"))).ends_with("&code_challenge_method=S256&prompt=login&max_age=300"));
        assert_eq!(Fresh::of(Some("select_account"), Some("-1")), Fresh::default(), "unknown values are dropped");
    }

    #[test]
    fn pkce_and_the_state_cookie() {
        // RFC 7636 appendix B
        let p = Pending { state: "s".into(), nonce: "n".into(), verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(), next: "/x".into() };
        assert_eq!(p.challenge(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let fresh = Pending::new("/albums/3?q=a b");
        assert!((43..=128).contains(&fresh.verifier.len()) && fresh.state != fresh.nonce);
        assert_eq!(Pending::from_cookie(&fresh.cookie_value()), Some(fresh));
        // an older cookie (state.next) or a short verifier is no sign-in of ours
        assert_eq!(Pending::from_cookie("abcdefgh.Lw"), None);
        assert_eq!(Pending::from_cookie("s.n.short.Lw"), None);
        assert_eq!(Pending::from_cookie(&format!("s.n.{}.%%", "v".repeat(43))).unwrap().next, "", "a garbled next is no next");
    }

    #[test]
    fn spec_example_shapes() {
        assert!(parse_key("6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw").is_some());
        assert!(parse_key("6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw=").is_none(), "padding is refused");
        assert!(parse_key("short").is_none());
    }
}

#[cfg(test)]
mod locale_tests {
    use super::locale_of;

    #[test]
    fn a_locale_claim_is_a_language_ownwing_speaks_or_nothing() {
        assert_eq!(locale_of(Some("fr")).as_deref(), Some("fr"));
        assert_eq!(locale_of(Some("de-AT")).as_deref(), Some("de"));
        assert_eq!(locale_of(Some("")), None);
        assert_eq!(locale_of(Some("xx-YY")), None);
        assert_eq!(locale_of(None), None);
    }
}

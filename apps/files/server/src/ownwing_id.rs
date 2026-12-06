//! OwnWing ID: the one sign-in for every app (packages/contracts/auth/README.md, binding). Files never sees a
//! password; it accepts a short-lived OwnWing token signed by OwnWing ID (Ed25519 compact JWS)
//! and turns it into its own `files_session`. Verification is the spec's "Verifying" steps 1–5.
//! Copied from Photos' verifier (apps/photos/server/src/ownwing_id.rs); Files keeps people apart from its
//! first day, so every OwnWing person is let in, each to their own space.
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

use crate::names;

/// Files' client id at OwnWing ID (the token's `aud`); `FILES_CLIENT_ID` sets another one (a
/// second Files on the same OwnWing ID, a development copy).
pub const CLIENT: &str = "files";
/// Where the server redeems a sign-in's code by default: OwnWing ID on the Docker network
/// (the stack's network, as `id`), plain HTTP, never through the proxy. Browsers use `OWNWING_ID_URL`.
pub const TOKEN_URL: &str = "http://id:3000/oauth/token";
/// The longest an OwnWing token may live (`exp - iat`), and the clock skew allowed on `iat`.
const MAX_LIFETIME: i64 = 300;
const SKEW: i64 = 60;

#[derive(Deserialize, Debug, Clone)]
#[allow(dead_code)] // not every claim is read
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
    /// who the person is and what they may do here: OwnWing ID always sets `scope` and `usr`, and a
    /// token without them is refused
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub usr: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    /// the person's light or dark at OwnWing ID (packages/contracts/auth § Light or dark): system, light,
    /// dark; absent = system
    #[serde(default)]
    pub theme: Option<String>,
    /// the person's language at OwnWing ID, a BCP 47 tag (the OIDC `locale` claim); absent =
    /// automatic (packages/contracts/auth § Languages)
    #[serde(default)]
    pub locale: Option<String>,
    /// step-up tokens only (packages/contracts/auth § Step-up): "bio" (Face ID) or "passcode"; the Vault reads it
    #[serde(default)]
    pub acr: Option<String>,
    /// the OwnWing ID session this token came from (`b_…` a browser, `d_…` a device): a `logout`
    /// event names it to end only the Files sessions it started
    #[serde(default)]
    pub sid: Option<String>,
    /// a coding agent's token only (packages/contracts/auth § Coding agents): who acts for the person, and
    /// what it may do here: `read` (no writes, whatever `scope` allows) or `write`
    #[serde(default)]
    pub act: Option<Act>,
    #[serde(default)]
    pub access: Option<String>,
}

/// An OwnWing ID session id as tokens carry it: URL-safe and bounded; Files only compares it.
pub fn valid_sid(s: &str) -> bool {
    (1..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The agent a token was exchanged for (`act`): `agent:<client id>` and its name ("Claude Code").
#[derive(Deserialize, Debug, Clone)]
pub struct Act {
    pub sub: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// The language Files keeps for a tag: its BCP 47 form when OwnWing speaks it, else none (automatic).
pub fn locale_of(l: Option<&str>) -> Option<&'static str> {
    l.and_then(crate::i18n::match_locale).map(|code| crate::i18n::locale(code).bcp47)
}

/// The suite's light or dark, as Files keeps it: "system", "light" or "dark" (anything else is
/// "system", as is a token without the claim).
pub fn theme_of(t: Option<&str>) -> &'static str {
    match t {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => "system",
    }
}

/// Steps 1–3 and 5: signature, claims and nonce. `nonce: Some(state)` is the web flow; `None` is
/// the device exchange. The jti set (step 4) is kept by [`OwnWingId::check`], which the server uses.
#[cfg(test)]
pub fn verify(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, nonce: Option<&str>, now: i64) -> Result<Claims, &'static str> {
    let c = verify_claims(key, issuer, audience, token, now)?;
    check_nonce(&c, nonce)?;
    Ok(c)
}

/// Steps 1–2, for an OwnWing token and an event alike: three parts, the header's `alg` EdDSA, and a
/// strict Ed25519 signature over the ASCII bytes "part0.part1". Answers the payload.
fn decode_jws(key: &VerifyingKey, token: &str) -> Result<serde_json::Value, &'static str> {
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else { return Err("malformed token") };
    let header: serde_json::Value = B64.decode(h).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed token header")?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("EdDSA") {
        return Err("token algorithm is not EdDSA");
    }
    let sig: [u8; 64] = B64.decode(s).ok().and_then(|b| b.try_into().ok()).ok_or("malformed token signature")?;
    key.verify_strict(format!("{h}.{p}").as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| "token signature is not valid")?;
    B64.decode(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed token payload")
}

/// Steps 1–3: the header, the strict Ed25519 signature and the claims.
fn verify_claims(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64) -> Result<Claims, &'static str> {
    let payload = decode_jws(key, token)?;
    // 3. claims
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

/// The scope rule: present and well formed (lowercase words, one space apart).
fn valid_scope(scope: Option<&str>) -> bool {
    scope.is_some_and(|s| s.split(' ').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_lowercase())))
}

/// OwnWing ID as configured from the environment, plus the set of used token ids.
pub struct OwnWingId {
    key: Result<VerifyingKey, String>,
    pub issuer: String,
    /// where browsers go: `{url}/oauth/authorize`
    pub url: String,
    /// where this server redeems a code (`OWNWING_ID_TOKEN_URL`)
    pub token_url: String,
    pub public_url: String,
    /// this app's client id at OwnWing ID, the `aud` of its tokens (`FILES_CLIENT_ID`)
    pub client: String,
    /// jti → exp: each token is accepted once; entries leave once their token has expired
    used: Mutex<HashMap<String, i64>>,
}

impl OwnWingId {
    /// `OWNWING_ID_PUBLIC_KEY` (base64url, 32 bytes), `OWNWING_ID_ISSUER`, `OWNWING_ID_URL`,
    /// `OWNWING_ID_TOKEN_URL`, `FILES_PUBLIC_URL`, `FILES_CLIENT_ID`.
    pub fn from_env() -> Self {
        let var = |k: &str, d: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string());
        let key = match std::env::var("OWNWING_ID_PUBLIC_KEY").ok().filter(|v| !v.trim().is_empty()) {
            None => Err("OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not set".to_string()),
            Some(v) => parse_key(&v).ok_or_else(|| "OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not a base64url Ed25519 public key (32 bytes)".to_string()),
        };
        if let Err(e) = &key {
            tracing::warn!("{e}; signing in is refused until it is set");
        }
        Self::new(key, &var("OWNWING_ID_ISSUER", "https://id.ownwing.localhost"), &var("OWNWING_ID_URL", "https://id.ownwing.localhost"), &var("FILES_PUBLIC_URL", "https://files.ownwing.localhost"))
            .with_token_url(&var("OWNWING_ID_TOKEN_URL", TOKEN_URL))
            .with_client(&var("FILES_CLIENT_ID", CLIENT))
    }

    pub fn new(key: Result<VerifyingKey, String>, issuer: &str, url: &str, public_url: &str) -> Self {
        OwnWingId {
            key,
            issuer: issuer.to_string(),
            url: url.trim_end_matches('/').to_string(),
            token_url: TOKEN_URL.to_string(),
            public_url: public_url.trim_end_matches('/').to_string(),
            client: CLIENT.to_string(),
            used: Mutex::new(HashMap::new()),
        }
    }

    /// Err with a clear message when the public key is missing or invalid (sign-in fails closed).
    pub fn ready(&self) -> Result<&VerifyingKey, &str> {
        self.key.as_ref().map_err(String::as_str)
    }

    pub fn redirect_uri(&self) -> String {
        format!("{}/auth/callback", self.public_url)
    }

    /// Takes tokens for (and signs in as) `client` instead of [`CLIENT`].
    pub fn with_client(mut self, client: &str) -> Self {
        self.client = client.to_string();
        self
    }

    /// The person's OwnWing ID account (their name, passkeys, devices): its Your account page.
    pub fn account_url(&self) -> String {
        format!("{}/account", self.url)
    }

    /// OwnWing ID's launcher (its home, the Apps page): every app this person may open.
    pub fn apps_url(&self) -> String {
        format!("{}/", self.url)
    }

    /// OwnWing ID's sign-out for this browser (OpenID Connect logout), back on Files' signed-out
    /// card (`/?state=signedout`).
    pub fn logout_url(&self) -> String {
        format!("{}/oauth/logout?client_id={}&post_logout_redirect_uri={}&state=signedout", self.url, names::pct_encode(&self.client), names::pct_encode(&self.public_url))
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
            names::pct_encode(&self.client),
            names::pct_encode(&self.redirect_uri()),
            names::pct_encode(&p.state),
            names::pct_encode(&p.nonce),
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

    /// Trades a sign-in's code for its ID token, server to server (`token_url`): Files is a public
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

    /// The whole check, steps 1–5, for a token meant for Files. A token that passes steps 1–3 has
    /// its jti spent (step 4) before the nonce is compared, in the spec's order.
    pub fn check(&self, token: &str, nonce: Option<&str>, now: i64) -> Result<Claims, String> {
        let key = self.ready()?;
        self.used.lock().unwrap().retain(|_, exp| *exp > now);
        let c = verify_claims(key, &self.issuer, &self.client, token, now)?;
        {
            let mut used = self.used.lock().unwrap();
            if used.contains_key(&c.jti) {
                return Err("token was already used".into());
            }
            used.insert(c.jti.clone(), c.exp);
        }
        // only /mcp takes an agent's token (`check_agent`): a sign-in never does
        if c.act.is_some() {
            return Err("a coding agent's token can't sign anyone in".into());
        }
        check_nonce(&c, nonce)?;
        Ok(c)
    }

    /// The exchanged token a coding agent brings to `/mcp` (packages/contracts/auth § The gateway): an
    /// OwnWing token for Files (steps 1-3 of the check, `amr ["device"]`, no nonce) that names the
    /// agent (`act`) and what it may do (`access`). Its `jti` is *not* spent: the gateway keeps one
    /// session per agent and sends the same 120-second token on each of its requests.
    pub fn check_agent(&self, token: &str, now: i64) -> Result<Claims, String> {
        let key = self.ready()?;
        let c = verify_claims(key, &self.issuer, &self.client, token, now)?;
        if c.amr != ["device"] || c.nonce.is_some() {
            return Err("not an exchanged token".into());
        }
        if !c.act.as_ref().is_some_and(|a| a.sub.starts_with("agent:") && a.sub.len() > 6) {
            return Err("not a coding agent's token".into());
        }
        if !matches!(c.access.as_deref(), Some("read" | "write")) {
            return Err("the token doesn't say what the agent may do".into());
        }
        Ok(c)
    }

    /// An event from OwnWing ID (packages/contracts/auth § Events), once: what it asks of Files.
    pub fn check_event(&self, token: &str, now: i64) -> Result<OwnWingEvent, String> {
        let key = self.ready()?;
        let e = verify_event(key, &self.issuer, &self.client, token, now)?;
        let mut used = self.used.lock().unwrap();
        used.retain(|_, exp| *exp > now);
        if used.insert(e.jti.clone(), e.exp).is_some() {
            return Err("event already used".into());
        }
        Ok(OwnWingEvent::of(e))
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
        let mut used = self.used.lock().unwrap();
        used.retain(|_, exp| *exp > now);
        if used.insert(e.jti.clone(), e.exp).is_some() {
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
        use crate::session::random_token;
        Pending { state: random_token(24), nonce: random_token(24), verifier: random_token(48), next: next.to_string() }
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

/// What a token lets its person do in Files: its scopes (a verified token always has some).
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
    /// `prefs`: their language, a BCP 47 tag, "" for automatic
    #[serde(default)]
    pub locale: Option<String>,
    /// `logout`: the OwnWing ID session that ended
    #[serde(default)]
    pub sid: Option<String>,
}

/// What a verified event asks: end a person's sessions, or keep their new light or dark. Any other
/// `evt` is ignored (never taken for a revoke).
#[derive(Debug, PartialEq)]
pub enum OwnWingEvent {
    Revoke(String),
    /// `locale`: None when the event didn't say (keep what is kept), `Some("")` for automatic
    Prefs { sub: String, theme: &'static str, locale: Option<String> },
    /// end only this person's sessions started from OwnWing ID session `sid`
    Logout { sub: String, sid: String },
    Other(String),
}

impl OwnWingEvent {
    fn of(e: Event) -> Self {
        match e.evt.as_str() {
            "revoke" => OwnWingEvent::Revoke(e.sub),
            "prefs" => OwnWingEvent::Prefs { theme: theme_of(e.theme.as_deref()), locale: e.locale, sub: e.sub },
            // a logout without its session says nothing Files can act on (never taken for a revoke)
            "logout" => match e.sid.filter(|s| valid_sid(s)) {
                Some(sid) => OwnWingEvent::Logout { sub: e.sub, sid },
                None => OwnWingEvent::Other(e.evt),
            },
            _ => OwnWingEvent::Other(e.evt),
        }
    }
}

pub fn verify_event(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64) -> Result<Event, String> {
    let e: Event = serde_json::from_value(decode_jws(key, token)?).map_err(|_| "malformed event payload")?;
    if e.iss != issuer || !valid_sub(&e.sub) || e.aud != audience {
        return Err("event is not for Files".into());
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

#[cfg(test)]
pub mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn vectors() -> serde_json::Value {
        // the repo's packages/contracts/auth/vectors.json (scripts/dev.sh mounts the repo's packages/contracts/)
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/auth/vectors.json");
        let p = if p.exists() { p } else { std::path::PathBuf::from("/contracts/auth/vectors.json") };
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
    }

    /// A test OwnWing ID: a fixed key that signs Home tokens for Files.
    pub struct TestIssuer {
        key: SigningKey,
    }

    impl TestIssuer {
        pub fn new() -> Self {
            TestIssuer { key: SigningKey::from_bytes(&[7u8; 32]) }
        }
        /// Someone else's key: what it signs Files refuses.
        pub fn other() -> Self {
            TestIssuer { key: SigningKey::from_bytes(&[9u8; 32]) }
        }
        pub fn ownwing_id(&self) -> OwnWingId {
            OwnWingId::new(Ok(self.key.verifying_key()), "https://id.ownwing.localhost", "https://id.ownwing.localhost", "https://files.ownwing.localhost")
        }
        pub fn sign(&self, payload: serde_json::Value) -> String {
            let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
            let p = B64.encode(serde_json::to_vec(&payload).unwrap());
            let sig = self.key.sign(format!("{h}.{p}").as_bytes());
            format!("{h}.{p}.{}", B64.encode(sig.to_bytes()))
        }
        /// A web sign-in token for `sub` with `scope`, for the state `nonce`.
        pub fn token(&self, sub: &str, usr: &str, scope: &str, nonce: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60,
                "jti": format!("j{}{sub}{nonce}", now), "auth_time": now, "amr": ["passkey"], "nonce": nonce,
                "name": usr, "usr": usr, "kind": "member", "scope": scope}))
        }
        /// The same, carrying the person's light or dark.
        pub fn token_with_theme(&self, sub: &str, usr: &str, scope: &str, nonce: &str, theme: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60,
                "jti": format!("t{}{sub}{nonce}", now), "auth_time": now, "amr": ["passkey"], "nonce": nonce,
                "name": usr, "usr": usr, "kind": "member", "scope": scope, "theme": theme}))
        }
        /// A `prefs` event carrying the person's language ("" = automatic).
        pub fn prefs_locale(&self, sub: &str, locale: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60, "jti": format!("p{now}{sub}{locale}"), "evt": "prefs", "locale": locale}))
        }
        /// A `logout` event for one OwnWing ID session.
        pub fn logout(&self, sub: &str, sid: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60, "jti": format!("l{now}{sub}{sid}"), "evt": "logout", "sid": sid}))
        }
        /// A phone token for `sub` carrying the OwnWing ID session `sid`.
        pub fn phone_token(&self, sub: &str, usr: &str, scope: &str, sid: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60,
                "jti": format!("d{now}{sub}{sid}"), "auth_time": now, "amr": ["device"],
                "name": usr, "usr": usr, "kind": "member", "scope": scope, "sid": sid}))
        }
        /// A service token from OwnWing ID (`X-OwnWing-Service`) for `evt` about `sub`.
        pub fn service(&self, sub: &str, evt: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60, "jti": format!("s{now}{sub}{evt}{}", crate::session::random_token(6)), "evt": evt}))
        }
        pub fn event(&self, sub: &str, now: i64) -> String {
            self.sign(serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60, "jti": format!("e{now}{sub}"), "evt": "revoke"}))
        }
        /// Any event: `prefs` with a theme, or one Files doesn't know.
        pub fn event_of(&self, sub: &str, evt: &str, theme: Option<&str>, now: i64) -> String {
            let mut p = serde_json::json!({"iss": "https://id.ownwing.localhost", "sub": sub, "aud": CLIENT, "iat": now, "exp": now + 60, "jti": format!("e{now}{sub}{evt}{theme:?}"), "evt": evt});
            if let Some(t) = theme {
                p["theme"] = t.into();
            }
            self.sign(p)
        }
    }

    #[test]
    fn vectors_from_contracts() {
        let v = vectors();
        let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 10);
        for case in cases {
            let (name, token, aud, nonce, now) = (case["name"].as_str().unwrap(), case["token"].as_str().unwrap(), case["audience"].as_str().unwrap(), case["nonce"].as_str(), case["now"].as_i64().unwrap());
            let got = verify(&key, v["issuer"].as_str().unwrap(), aud, token, nonce, now);
            let valid = case["valid"].as_bool().unwrap();
            assert_eq!(got.is_ok(), valid, "{name}: {got:?}");
            // a token for another app is never Files'
            if aud != CLIENT {
                let hid = OwnWingId::new(Ok(key), v["issuer"].as_str().unwrap(), "https://id.ownwing.localhost", "https://files.ownwing.localhost");
                assert!(hid.check(token, nonce, now).is_err(), "{name}: taken by Files");
            }
        }
        // the theme claim (packages/contracts/auth § Light or dark)
        let iss = v["issuer"].as_str().unwrap();
        let themed = cases.iter().find(|c| c["name"] == "member with a theme").expect("vector: member with a theme");
        let c = verify(&key, iss, "photos", themed["token"].as_str().unwrap(), themed["nonce"].as_str(), themed["now"].as_i64().unwrap()).unwrap();
        assert_eq!(theme_of(c.theme.as_deref()), "dark");
        let plain = cases.iter().find(|c| c["name"] == "member, web").unwrap();
        let c = verify(&key, iss, "photos", plain["token"].as_str().unwrap(), plain["nonce"].as_str(), plain["now"].as_i64().unwrap()).unwrap();
        assert_eq!(theme_of(c.theme.as_deref()), "system", "no claim = system");
        let events = v["events"].as_array().unwrap();
        for case in events {
            let got = verify_event(&key, iss, case["audience"].as_str().unwrap(), case["token"].as_str().unwrap(), case["now"].as_i64().unwrap());
            assert_eq!(got.is_ok(), case["valid"].as_bool().unwrap(), "{}: {:?}", case["name"], got.map(|e| e.sub));
        }
        // a `prefs` event is never a revoke
        let prefs = events.iter().find(|c| c["name"] == "prefs (light or dark)").expect("vector: prefs");
        let e = verify_event(&key, iss, "photos", prefs["token"].as_str().unwrap(), prefs["now"].as_i64().unwrap()).unwrap();
        assert_eq!(OwnWingEvent::of(e), OwnWingEvent::Prefs { sub: "u_abcdefgh23".into(), theme: "dark", locale: None });
        let revoke = events.iter().find(|c| c["name"] == "revoke").unwrap();
        let e = verify_event(&key, iss, "photos", revoke["token"].as_str().unwrap(), revoke["now"].as_i64().unwrap()).unwrap();
        assert!(matches!(OwnWingEvent::of(e), OwnWingEvent::Revoke(_)));
    }

    #[test]
    fn people_replay_and_events() {
        let t = TestIssuer::new();
        let hid = t.ownwing_id();
        let now = 1_900_000_000;
        let tok = t.token("u_abcdefgh23", "sara", "files shared", "state-1", now);
        let c = hid.check(&tok, Some("state-1"), now).unwrap();
        assert_eq!((c.sub.as_str(), scopes_of(&c)), ("u_abcdefgh23", vec!["files".to_string(), "shared".to_string()]));
        assert_eq!(hid.check(&tok, Some("state-1"), now).unwrap_err(), "token was already used");
        assert!(hid.check(&t.token("u_abcdefgh23", "sara", "files", "state-2", now), Some("other"), now).is_err(), "wrong state");
        assert!(hid.check(&t.event("owner", now), None, now).is_err(), "an event never signs in");
        assert_eq!(hid.check_event(&t.event("u_abcdefgh23", now), now).unwrap(), OwnWingEvent::Revoke("u_abcdefgh23".into()));
        assert_eq!(hid.check_event(&t.event_of("owner", "prefs", Some("light"), now), now).unwrap(), OwnWingEvent::Prefs { sub: "owner".into(), theme: "light", locale: None });
        assert_eq!(hid.check_event(&t.event_of("owner", "prefs", Some("purple"), now), now).unwrap(), OwnWingEvent::Prefs { sub: "owner".into(), theme: "system", locale: None });
        assert_eq!(hid.check_event(&t.event_of("owner", "hello", None, now), now).unwrap(), OwnWingEvent::Other("hello".into()));
        let off = OwnWingId::new(Err("OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not set".into()), "https://id.ownwing.localhost", "https://id.ownwing.localhost", "https://files.ownwing.localhost");
        assert!(off.check(&tok, Some("state-1"), now).unwrap_err().contains("OWNWING_ID_PUBLIC_KEY"));
        let p = Pending { state: "ab-c_1".into(), nonce: "n0nce".into(), verifier: "v".repeat(43), next: "/".into() };
        assert_eq!(
            hid.authorize_url(&p, &Fresh::default()),
            format!(
                "https://id.ownwing.localhost/oauth/authorize?response_type=code&client_id=files&redirect_uri=https%3A%2F%2Ffiles.ownwing.localhost%2Fauth%2Fcallback&scope=openid%20profile&state=ab-c_1&nonce=n0nce&code_challenge={}&code_challenge_method=S256",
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
        let fresh = Pending::new("/search?q=a b");
        assert!((43..=128).contains(&fresh.verifier.len()) && fresh.state != fresh.nonce);
        assert_eq!(Pending::from_cookie(&fresh.cookie_value()), Some(fresh));
        // an older cookie (state.next) or a short verifier is no sign-in of ours
        assert_eq!(Pending::from_cookie("abcdefgh.Lw"), None);
        assert_eq!(Pending::from_cookie("s.n.short.Lw"), None);
    }
}

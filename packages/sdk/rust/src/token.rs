//! Home tokens and events (packages/contracts/auth/README.md § OwnWing token, § Verifying, § Events): a
//! compact JWS signed with Ed25519 by OwnWing ID. Pure checks: no environment, no network.
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;

/// The longest an OwnWing token may live (`exp - iat`), and the clock skew allowed on `iat`.
const MAX_LIFETIME: i64 = 300;
const SKEW: i64 = 60;
/// How long a step-up counts as "just now" (packages/contracts/auth § Step-up).
pub const STEP_UP_SECONDS: i64 = 60;

/// A verified sign-in token's claims.
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Claims {
    pub iss: String,
    /// "owner", or `u_` and ten base32 characters
    pub sub: String,
    /// your client id
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    /// when the person last proved who they are at OwnWing ID
    pub auth_time: i64,
    pub amr: Vec<String>,
    /// the web's ID tokens carry the sign-in's nonce; the phone's don't
    #[serde(default)]
    pub nonce: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// the username: the folder name under /users
    #[serde(default)]
    pub usr: Option<String>,
    /// "admin", "member", "child" or "guest"
    #[serde(default)]
    pub kind: Option<String>,
    /// your manifest's role slugs this person has, space-separated (always there once verified)
    #[serde(default)]
    pub scope: Option<String>,
    /// "system", "light" or "dark"; absent = "system"
    #[serde(default)]
    pub theme: Option<String>,
    /// their language for every app, a BCP 47 tag (the OIDC `locale` claim); absent = automatic:
    /// follow the browser's Accept-Language ([`crate::i18n::negotiate`])
    #[serde(default)]
    pub locale: Option<String>,
    /// the OwnWing ID session it came from
    #[serde(default)]
    pub sid: Option<String>,
    /// step-up tokens only: "bio" (Face ID) or "passcode"
    #[serde(default)]
    pub acr: Option<String>,
    /// a coding agent's exchanged token only (`{"sub":"agent:<client id>","name"}`, [`crate::agent`])
    #[serde(default)]
    pub act: Option<Act>,
    /// with `act`: what the person gave the agent in this app, "read" or "write"
    #[serde(default)]
    pub access: Option<String>,
}

/// Who acts for the person (`act`).
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Act {
    pub sub: String,
    #[serde(default)]
    pub name: Option<String>,
}

impl Claims {
    /// The role slugs this person has in your app.
    pub fn scopes(&self) -> Vec<&str> {
        self.scope.as_deref().unwrap_or("").split(' ').filter(|x| !x.is_empty()).collect()
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes().contains(&scope)
    }

    /// A fresh step-up: `acr` "bio" (or "passcode", unless `bio_only`) and `auth_time` at most a
    /// minute ago. Device and exchange tokens have no `acr`, so they never count. Also check that
    /// `sub` is the person asking.
    pub fn is_fresh_step_up(&self, now: i64, bio_only: bool) -> bool {
        let acr = matches!(self.acr.as_deref(), Some("bio")) || (!bio_only && matches!(self.acr.as_deref(), Some("passcode")));
        acr && now - self.auth_time <= STEP_UP_SECONDS && self.auth_time <= now + 30
    }
}

/// The person's light or dark: "system", "light" or "dark" (anything else, or nothing, is "system").
pub fn theme_of(t: Option<&str>) -> &'static str {
    match t {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => "system",
    }
}

/// The subjects an OwnWing token may name: the owner, or `u_` and ten base32 characters.
pub fn valid_sub(s: &str) -> bool {
    s == "owner" || (s.len() == 12 && s.starts_with("u_") && s[2..].bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')))
}

/// Present and well formed: lowercase words, one space apart.
fn valid_scope(scope: Option<&str>) -> bool {
    scope.is_some_and(|s| s.split(' ').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_lowercase())))
}

/// OwnWing ID's public key from `OWNWING_ID_PUBLIC_KEY`: 32 bytes, base64url without padding.
pub fn parse_key(s: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = B64.decode(s.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

/// Where spent token ids (step 4: a token is single use) are kept, each until its token expires.
/// In memory by default ([`MemorySpent`]); keep them in your database to survive restarts.
pub trait Spent: Send + Sync {
    /// Records `jti` as spent until `exp`; false when it already was.
    fn spend(&self, jti: &str, exp: i64, now: i64) -> bool;
}

/// Spent ids in memory: jti → exp, forgotten once expired.
#[derive(Default)]
pub struct MemorySpent(Mutex<HashMap<String, i64>>);

impl Spent for MemorySpent {
    fn spend(&self, jti: &str, exp: i64, now: i64) -> bool {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, until| *until > now);
        m.insert(jti.to_string(), exp).is_none()
    }
}

/// Steps 1–2: three parts, alg EdDSA, the strict Ed25519 signature. The payload as JSON.
fn signed_payload(key: &VerifyingKey, token: &str) -> Result<serde_json::Value, &'static str> {
    if token.len() > 4096 {
        return Err("malformed token");
    }
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else { return Err("malformed token") };
    let header: serde_json::Value = B64.decode(h).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("malformed token header")?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("EdDSA") {
        return Err("token algorithm is not EdDSA");
    }
    let sig: [u8; 64] = B64.decode(s).ok().and_then(|b| b.try_into().ok()).ok_or("malformed token signature")?;
    key.verify_strict(format!("{h}.{p}").as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| "token signature is not valid")?;
    B64.decode(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(serde_json::Value::is_object).ok_or("malformed token payload")
}

/// The spec's steps 1–5 for a sign-in token. `nonce: Some(n)` is the web sign-in (the nonce this
/// browser's sign-in carried); `None` is the phone's device token (amr ["device"], no nonce).
/// The jti is spent at step 4, even when step 5 then refuses the token. A coding agent's token
/// (the MCP gateway's exchange: `act`, `access`) passes the steps but signs no one in: refused here,
/// taken only by [`crate::agent::verify_agent_token`].
pub fn verify_token(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, nonce: Option<&str>, now: i64, spent: &dyn Spent) -> Result<Claims, &'static str> {
    verify_steps(key, issuer, audience, token, nonce, now, spent, false)
}

/// Steps 1–5; `agent`: the token is a coding agent's (the MCP server's check), else a sign-in, which refuses one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_steps(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, nonce: Option<&str>, now: i64, spent: &dyn Spent, agent: bool) -> Result<Claims, &'static str> {
    let payload = signed_payload(key, token)?;
    // 3. claims. An event never signs anyone in.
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
    if c.exp <= c.iat || c.exp - c.iat > MAX_LIFETIME {
        return Err("token lives too long");
    }
    if now < c.iat - SKEW {
        return Err("token is issued in the future");
    }
    if now >= c.exp {
        return Err("token has expired");
    }
    if c.jti.is_empty() || c.jti.len() > 128 {
        return Err("token id is malformed");
    }
    if c.auth_time > c.iat {
        return Err("token auth_time is after its iat");
    }
    if c.amr.is_empty() {
        return Err("token has no amr");
    }
    // 4. single use
    if !spent.spend(&c.jti, c.exp, now) {
        return Err("token was already used");
    }
    // an agent's token is for its MCP server alone: as a sign-in it would be a full session (read-only access included)
    if !agent && c.act.is_some() {
        return Err("a coding agent's token can't sign anyone in");
    }
    // 5. web: this browser's nonce, never a device token; phone: amr ["device"], no nonce
    let device = c.amr.len() == 1 && c.amr[0] == "device";
    match (nonce, c.nonce.as_deref()) {
        (Some(_), _) if c.amr.iter().any(|m| m == "device") => Err("a device token can't sign a browser in"),
        (Some(want), Some(got)) if !want.is_empty() && want.as_bytes() == got.as_bytes() => Ok(c),
        (Some(_), _) => Err("token nonce does not match this sign-in"),
        (None, None) if device => Ok(c),
        (None, _) => Err("not a device token"),
    }
}

/// A verified event's payload.
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct Event {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub evt: String,
    /// `prefs`: their new light or dark
    #[serde(default)]
    pub theme: Option<String>,
    /// `prefs`: their language, a BCP 47 tag, or "" for automatic
    #[serde(default)]
    pub locale: Option<String>,
    /// `logout`: the one session to end
    #[serde(default)]
    pub sid: Option<String>,
}

/// What a verified event asks of your app.
#[derive(Debug, PartialEq)]
pub enum OwnWingEvent {
    /// end every session of this person (they sign in again silently if they still may)
    Revoke { sub: String },
    /// their light or dark and language changed, for every session of theirs. `locale`: a BCP 47
    /// tag, `Some("")` for automatic (the browser's own), None when OwnWing ID didn't say (keep yours)
    Prefs { sub: String, theme: &'static str, locale: Option<String> },
    /// end the one session `sid`
    Logout { sub: String, sid: String },
    /// an event you don't know: verified, then ignored (never taken for a revoke)
    Other { evt: String },
}

impl Event {
    pub fn action(&self) -> OwnWingEvent {
        match (self.evt.as_str(), &self.sid) {
            ("revoke", _) => OwnWingEvent::Revoke { sub: self.sub.clone() },
            ("prefs", _) => OwnWingEvent::Prefs { sub: self.sub.clone(), theme: theme_of(self.theme.as_deref()), locale: self.locale.clone() },
            ("logout", Some(sid)) if !sid.is_empty() => OwnWingEvent::Logout { sub: self.sub.clone(), sid: sid.clone() },
            _ => OwnWingEvent::Other { evt: self.evt.clone() },
        }
    }
}

/// An event from OwnWing ID (`POST /auth/events {token}`): signature, issuer, audience,
/// lifetime, single use. Act on it with [`Event::action`].
pub fn verify_event(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64, spent: &dyn Spent) -> Result<Event, &'static str> {
    let payload = signed_payload(key, token)?;
    let e: Event = serde_json::from_value(payload).map_err(|_| "not an event")?;
    if e.iss != issuer || !valid_sub(&e.sub) || e.aud != audience {
        return Err("event is not for this app");
    }
    if e.exp <= e.iat || e.exp - e.iat > MAX_LIFETIME || now < e.iat - SKEW || now >= e.exp {
        return Err("event has expired");
    }
    if e.jti.is_empty() {
        return Err("not an event");
    }
    if !spent.spend(&e.jti, e.exp, now) {
        return Err("event already used");
    }
    Ok(e)
}

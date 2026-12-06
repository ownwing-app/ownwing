// verify() is what the apps run; this crate uses it in tests (vectors) only
#![allow(dead_code)]
//! Home tokens: compact JWS, EdDSA (Ed25519). The spec is packages/contracts/auth/README.md; the test
//! vectors in packages/contracts/auth/vectors.json are produced by `cargo run --bin vectors` and checked
//! by every app (this crate, Photos, Files, the extensions).
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_LIFETIME: i64 = 300;
pub const SKEW: i64 = 60;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Claims {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub auth_time: i64,
    pub amr: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub nonce: Option<String>,
    /// the person's display name, username and kind (admin, member, child, guest)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub usr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub kind: Option<String>,
    /// what this person may do in this one app, space-separated, never empty (always present; the
    /// type keeps it optional only so a malformed token can be refused with a reason)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub scope: Option<String>,
    /// The person's light or dark for every app: "system", "light" or "dark" (2026-11-30). Apps
    /// keep it with the session; a `prefs` event updates it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub theme: Option<String>,
    /// The person's language for every app, a BCP 47 tag (the OIDC standard claim; 2026-12-01).
    /// Absent = automatic: the app follows the browser's Accept-Language, the phone its own language.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub locale: Option<String>,
    /// the OwnWing ID session this token came from (`b_<browser>` or `d_<device>`), so an app
    /// can later drop just that session on a `logout` event. Verifiers ignore it until then.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub sid: Option<String>,
    /// step-up (`flows.rs`, the `stepup` flow): how the person proved themselves just now on
    /// their phone: "bio" (its Secure Enclave key, usable only after Face ID) or "passcode". With it,
    /// `auth_time` is that moment. A device token without it was never a fresh check.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub acr: Option<String>,
    /// A coding agent acting for the person (RFC 8693 § 4.1, agents.rs): only on the tokens the MCP
    /// gateway gets by token exchange, `{"sub":"agent:<client id>","name":"<agent name>"}`. Apps
    /// record it as the actor; verifiers that don't know it ignore it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub act: Option<Act>,
    /// With `act`: what the person let the agent do in this app, "read" or "write". An agent's
    /// token with "read" never changes anything, whatever `scope` allows the person.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub access: Option<String>,
}

/// Who acts for the person (`act`): a coding agent, by its client id and the name it registered.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Act {
    pub sub: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub name: Option<String>,
}

/// The step-up proofs an app may require (`acr`), and how fresh (`auth_time`).
pub const STEP_UP_ACRS: [&str; 2] = ["bio", "passcode"];

/// An OwnWing ID event for one app: `revoke` = drop every session of `sub` now, `logout` = drop
/// session `sid`, `prefs` = their new light or dark and language. Never a sign-in token: verifiers refuse any
/// payload with `evt`, and it has no `auth_time`/`amr`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub iss: String,
    pub sub: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
    pub jti: String,
    pub evt: String,
    /// `prefs` events: the person's new light or dark for every app
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub theme: Option<String>,
    /// `prefs` events: their language, a BCP 47 tag, or "" for automatic (the browser's own)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub locale: Option<String>,
    /// `logout` events: the one session that ended, as tokens name it in `sid`
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub sid: Option<String>,
}

/// The subjects an OwnWing token may name: the owner, or `u_` and ten base32 characters.
pub fn valid_sub(s: &str) -> bool {
    s == "owner" || (s.len() == 12 && s.starts_with("u_") && s[2..].bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')))
}

/// Key id: the first 8 bytes of SHA-256 of the public key, base64url.
pub fn kid(public: &VerifyingKey) -> String {
    B64.encode(&Sha256::digest(public.as_bytes())[..8])
}

pub fn sign(key: &SigningKey, claims: &Claims) -> String {
    sign_json(key, &serde_json::to_string(claims).expect("claims json"))
}

pub fn sign_event(key: &SigningKey, event: &Event) -> String {
    sign_json(key, &serde_json::to_string(event).expect("event json"))
}

/// Any payload signed as OwnWing ID signs tokens (a coding agent's access token for the MCP gateway,
/// `agents.rs`: not an OwnWing token, which every verifier refuses).
pub fn sign_value(key: &SigningKey, payload: &serde_json::Value) -> String {
    sign_json(key, &payload.to_string())
}

fn sign_json(key: &SigningKey, payload: &str) -> String {
    let header = serde_json::json!({ "alg": "EdDSA", "typ": "JWT", "kid": kid(&key.verifying_key()) });
    let input = format!("{}.{}", B64.encode(header.to_string()), B64.encode(payload));
    let sig: Signature = key.sign(input.as_bytes());
    format!("{input}.{}", B64.encode(sig.to_bytes()))
}

/// What the caller expects; `nonce: Some` for the web flow, `None` for a device exchange.
pub struct Expect<'a> {
    pub issuer: &'a str,
    pub audience: &'a str,
    pub nonce: Option<&'a str>,
    pub now: i64,
}

/// The signed payload of a compact EdDSA JWS, as JSON.
fn signed_payload(public: &VerifyingKey, token: &str) -> Result<serde_json::Value, String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err("malformed".into());
    }
    let header: serde_json::Value = B64.decode(parts[0]).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("bad header")?;
    if header.get("alg").and_then(|a| a.as_str()) != Some("EdDSA") {
        return Err("wrong alg".into());
    }
    let sig_bytes: [u8; 64] = B64.decode(parts[2]).ok().and_then(|b| b.try_into().ok()).ok_or("bad signature encoding")?;
    public
        .verify_strict(format!("{}.{}", parts[0], parts[1]).as_bytes(), &Signature::from_bytes(&sig_bytes))
        .map_err(|_| "bad signature")?;
    B64.decode(parts[1]).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(|| "bad payload".into())
}

/// Steps 1–3 and 5 of packages/contracts/auth/README.md (the caller keeps the jti set, step 4).
pub fn verify(public: &VerifyingKey, token: &str, want: &Expect) -> Result<Claims, String> {
    let payload = signed_payload(public, token)?;
    if payload.get("evt").is_some() {
        return Err("an event, not a sign-in".into());
    }
    let c: Claims = serde_json::from_value(payload).map_err(|_| "bad payload")?;
    if c.iss != want.issuer {
        return Err("wrong issuer".into());
    }
    if !valid_sub(&c.sub) {
        return Err("wrong subject".into());
    }
    match c.scope.as_deref() {
        None => return Err("no scope".into()),
        Some(s) if s.split(' ').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_lowercase())) => {}
        Some(_) => return Err("bad scope".into()),
    }
    if c.aud != want.audience {
        return Err("wrong audience".into());
    }
    if want.now >= c.exp {
        return Err("expired".into());
    }
    if c.iat - SKEW > want.now {
        return Err("issued in the future".into());
    }
    if c.exp - c.iat > MAX_LIFETIME {
        return Err("lifetime too long".into());
    }
    match (want.nonce, c.nonce.as_deref()) {
        (Some(w), Some(n)) if w == n && c.amr != ["device"] => {}
        (Some(_), _) => return Err("wrong nonce".into()),
        (None, None) if c.amr == ["device"] => {}
        (None, _) => return Err("not a device token".into()),
    }
    Ok(c)
}

/// An event for this app (`evt`, `aud`, `iss`, lifetime ≤ 300 s); the caller keeps the jti set.
pub fn verify_event(public: &VerifyingKey, token: &str, issuer: &str, audience: &str, now: i64) -> Result<Event, String> {
    let e: Event = serde_json::from_value(signed_payload(public, token)?).map_err(|_| "bad payload")?;
    if e.iss != issuer {
        return Err("wrong issuer".into());
    }
    if !valid_sub(&e.sub) {
        return Err("wrong subject".into());
    }
    if e.aud != audience {
        return Err("wrong audience".into());
    }
    if now >= e.exp || e.iat - SKEW > now || e.exp - e.iat > MAX_LIFETIME {
        return Err("expired".into());
    }
    Ok(e)
}

/// The audience of a token OwnWing ID signed, even an expired one (`id_token_hint` at sign-out).
pub fn audience_of(public: &VerifyingKey, token: &str) -> Option<String> {
    signed_payload(public, token).ok()?.get("aud")?.as_str().map(str::to_string)
}

/// The claims of a token OwnWing ID signed, with its issuer, whatever its time (the agents' audit
/// entries arrive after a call ended); the caller checks the rest.
pub fn claims_of(public: &VerifyingKey, token: &str, issuer: &str) -> Option<Claims> {
    let payload = signed_payload(public, token).ok()?;
    if payload.get("evt").is_some() {
        return None;
    }
    let c: Claims = serde_json::from_value(payload).ok()?;
    (c.iss == issuer && valid_sub(&c.sub)).then_some(c)
}

/// The scopes a verified token grants.
pub fn scopes(c: &Claims) -> Option<Vec<String>> {
    c.scope.as_ref().map(|s| s.split(' ').map(str::to_string).collect())
}

pub fn public_from_b64(s: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = B64.decode(s.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

pub fn random_b64(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::fill(&mut b[..]);
    B64.encode(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors_from_contracts() {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../../../packages/contracts/auth/vectors.json")).unwrap();
        let public = public_from_b64(v["publicKey"].as_str().unwrap()).unwrap();
        for case in v["cases"].as_array().unwrap() {
            let want = Expect {
                issuer: v["issuer"].as_str().unwrap(),
                audience: case["audience"].as_str().unwrap(),
                nonce: case["nonce"].as_str(),
                now: case["now"].as_i64().unwrap(),
            };
            let got = verify(&public, case["token"].as_str().unwrap(), &want);
            assert_eq!(got.is_ok(), case["valid"].as_bool().unwrap(), "{}: {:?}", case["name"], got);
        }
        for case in v["events"].as_array().unwrap() {
            let got = verify_event(&public, case["token"].as_str().unwrap(), v["issuer"].as_str().unwrap(), case["audience"].as_str().unwrap(), case["now"].as_i64().unwrap());
            assert_eq!(got.is_ok(), case["valid"].as_bool().unwrap(), "{}: {:?}", case["name"], got);
        }
    }

    #[test]
    fn subjects() {
        for ok in ["owner", "u_abcdefgh23", "u_zzzzzzzzzz"] {
            assert!(valid_sub(ok), "{ok}");
        }
        for bad in ["", "Owner", "u_", "u_abcdefgh2", "u_abcdefgh234", "u_ABCDEFGH23", "u_abcdefgh18", "x_abcdefgh23", "root"] {
            assert!(!valid_sub(bad), "{bad}");
        }
    }
}

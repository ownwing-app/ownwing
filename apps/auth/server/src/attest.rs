//! App Attest (packages/contracts/auth/README.md § Step-up): the phone proves that its step-up key was made
//! by the genuine OwnWing app on a genuine Apple device. Before registering the key it asks
//! `POST /api/account/device-key/challenge` for a one-time challenge (five minutes, bound to its
//! device session), has `DCAppAttestService` attest a new App Attest key over
//! `clientDataHash = SHA-256(challenge (UTF-8) ‖ step-up public key (X9.63))`, and sends
//! `{attestation, keyId}` with `POST /api/account/device-key`. OwnWing ID checks the attestation as
//! Apple documents it ("Validating apps that connect to your server"), against Apple's App Attest
//! root, and keeps the attested key's id with the device.
//!
//! `OWNWING_ID_APP_ATTEST`: `off` (nothing asked or checked: dev builds, the simulator),
//! `optional` (checked when sent; Xcode's development environment accepted too), `required`
//! (production attestations only; a key without one is never used for Face ID). Default:
//! `required` when `OWNWING_ID_APP_ID` (`<team id>.<bundle id>`) is set, `off` otherwise.
use std::collections::HashMap;
use std::sync::{Mutex, RwLock};

use axum::{body::Bytes, extract::State, http::{HeaderMap, StatusCode}, response::Response};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha384};
use x509_cert::Certificate;
use x509_cert::der::{Decode, Encode, oid::ObjectIdentifier as Oid};

use crate::api::{St, body_json, caller, err, ok, signed_out};
use crate::audit::Entry;
use crate::devices::Device;
use crate::env::{now_ms, now_s};
use crate::lang::t;
use crate::session as s;
use crate::token::random_b64;

/// Apple App Attestation Root CA (https://www.apple.com/certificateauthority/), valid to 2045;
/// SHA-256 fingerprint 1C:B9:82:3B:A2:8B:A6:AD:2D:33:A0:06:94:1D:E2:AE:4F:51:3E:F1:D4:E8:31:B9:F7:E0:FA:7B:62:42:C9:32.
pub const APPLE_ROOT_PEM: &str = "-----BEGIN CERTIFICATE-----
MIICITCCAaegAwIBAgIQC/O+DvHN0uD7jG5yH2IXmDAKBggqhkjOPQQDAzBSMSYw
JAYDVQQDDB1BcHBsZSBBcHAgQXR0ZXN0YXRpb24gUm9vdCBDQTETMBEGA1UECgwK
QXBwbGUgSW5jLjETMBEGA1UECAwKQ2FsaWZvcm5pYTAeFw0yMDAzMTgxODMyNTNa
Fw00NTAzMTUwMDAwMDBaMFIxJjAkBgNVBAMMHUFwcGxlIEFwcCBBdHRlc3RhdGlv
biBSb290IENBMRMwEQYDVQQKDApBcHBsZSBJbmMuMRMwEQYDVQQIDApDYWxpZm9y
bmlhMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAERTHhmLW07ATaFQIEVwTtT4dyctdh
NbJhFs/Ii2FdCgAHGbpphY3+d8qjuDngIN3WVhQUBHAoMeQ/cLiP1sOUtgjqK9au
Yen1mMEvRq9Sk3Jm5X8U62H+xTD3FE9TgS41o0IwQDAPBgNVHRMBAf8EBTADAQH/
MB0GA1UdDgQWBBSskRBTM72+aEH/pwyp5frq5eWKoTAOBgNVHQ8BAf8EBAMCAQYw
CgYIKoZIzj0EAwMDaAAwZQIwQgFGnByvsiVbpTKwSga0kP0e8EeDS4+sQmTvb7vn
53O5+FRXgeLhpJ06ysC5PrOyAjEAp5U4xDgEgllF7En3VcE3iexZZtKeYnpqtijV
oyFraWVIyd/dganmrduC1bmTBGwD
-----END CERTIFICATE-----";

/// How long a challenge lives.
pub const CHALLENGE_S: u64 = 300;

const EC_PUBLIC_KEY: Oid = Oid::new_unwrap("1.2.840.10045.2.1");
const P256: Oid = Oid::new_unwrap("1.2.840.10045.3.1.7");
const P384: Oid = Oid::new_unwrap("1.3.132.0.34");
const ECDSA_SHA256: Oid = Oid::new_unwrap("1.2.840.10045.4.3.2");
const ECDSA_SHA384: Oid = Oid::new_unwrap("1.2.840.10045.4.3.3");
/// Apple's extension holding the nonce: SEQUENCE { [1] EXPLICIT OCTET STRING (32 bytes) }
const NONCE_EXT: Oid = Oid::new_unwrap("1.2.840.113635.100.8.2");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Off,
    Optional,
    Required,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Optional => "optional",
            Mode::Required => "required",
        }
    }
}

#[derive(Clone)]
pub struct Config {
    pub mode: Mode,
    /// `<team id>.<bundle id>`: what the attestation's rpIdHash is the SHA-256 of
    pub app_id: Option<String>,
    /// the root the chain must end at (DER): Apple's, or a test's own
    pub root: Vec<u8>,
}

impl Config {
    pub fn off() -> Config {
        Config { mode: Mode::Off, app_id: None, root: apple_root() }
    }

    /// From `OWNWING_ID_APP_ID` and `OWNWING_ID_APP_ATTEST`.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> anyhow::Result<Config> {
        let app_id = get("OWNWING_ID_APP_ID");
        if let Some(a) = &app_id {
            anyhow::ensure!(valid_app_id(a), "OWNWING_ID_APP_ID is <team id>.<bundle id>, e.g. ABCDE12345.app.ownwing (not {a:?})");
        }
        let mode = match get("OWNWING_ID_APP_ATTEST").as_deref() {
            None => if app_id.is_some() { Mode::Required } else { Mode::Off },
            Some("off") => Mode::Off,
            Some("optional") => Mode::Optional,
            Some("required") => Mode::Required,
            Some(v) => anyhow::bail!("OWNWING_ID_APP_ATTEST is off, optional or required (not {v:?})"),
        };
        anyhow::ensure!(mode == Mode::Off || app_id.is_some(), "OWNWING_ID_APP_ATTEST={} needs OWNWING_ID_APP_ID (<team id>.<bundle id>)", mode.as_str());
        Ok(Config { mode, app_id, root: apple_root() })
    }
}

/// A 10-character team id, a dot, a bundle id.
fn valid_app_id(a: &str) -> bool {
    a.split_once('.').is_some_and(|(team, bundle)| {
        team.len() == 10 && team.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) && !bundle.is_empty() && bundle.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
    })
}

fn apple_root() -> Vec<u8> {
    let body: String = APPLE_ROOT_PEM.lines().filter(|l| !l.starts_with("-----")).collect();
    base64::engine::general_purpose::STANDARD.decode(body).expect("the embedded root")
}

/// What a device keeps about its attested key, for later assertions.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AttestedKey {
    /// the App Attest key's id (base64, as `DCAppAttestService` names it)
    pub key_id: String,
    /// its public key (P-256, X9.63, base64url), which a later assertion is checked with
    pub public_key: String,
    /// Xcode's development environment rather than the App Store's
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub development: bool,
    pub at: u64,
}

/// The mode, and the challenges handed out: one per device session at a time.
pub struct AppAttest {
    config: RwLock<Config>,
    challenges: Mutex<HashMap<String, (String, u64)>>,
}

impl AppAttest {
    pub fn new(config: Config) -> AppAttest {
        AppAttest { config: RwLock::new(config), challenges: Mutex::default() }
    }

    pub fn mode(&self) -> Mode {
        self.config.read().unwrap().mode
    }

    #[cfg(test)]
    pub fn set(&self, config: Config) {
        *self.config.write().unwrap() = config;
    }

    /// Whether a device's step-up key may answer with Face ID: with `required`, only an attested one.
    pub fn key_counts(&self, d: &Device) -> bool {
        d.step_up_key.is_some() && (self.mode() != Mode::Required || d.app_attest.is_some())
    }

    /// A new challenge for this device session, replacing its last.
    fn issue(&self, device: &str) -> String {
        let c = random_b64(32);
        let now = now_ms();
        let mut all = self.challenges.lock().unwrap();
        all.retain(|_, (_, exp)| *exp > now);
        all.insert(device.to_string(), (c.clone(), now + CHALLENGE_S * 1000));
        c
    }

    /// This device's live challenge, used up.
    fn take(&self, device: &str) -> Option<String> {
        self.challenges.lock().unwrap().remove(device).filter(|(_, exp)| *exp > now_ms()).map(|(c, _)| c)
    }

    /// Checks an attestation of `public_key` (the step-up key) answering `challenge`.
    fn check(&self, attestation: &str, key_id: &str, challenge: &str, public_key: &[u8], now: u64) -> Result<AttestedKey, &'static str> {
        let cfg = self.config.read().unwrap().clone();
        let app_id = cfg.app_id.as_deref().ok_or("no app id configured")?;
        let object = b64(attestation).ok_or("attestation is not base64")?;
        let id = b64(key_id).ok_or("keyId is not base64")?;
        let v = verify(&object, &id, &client_data_hash(challenge, public_key), app_id, cfg.mode == Mode::Optional, &cfg.root, now)?;
        let e = base64::engine::general_purpose::STANDARD;
        Ok(AttestedKey { key_id: e.encode(&v.key_id), public_key: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&v.public_key), development: v.development, at: now_ms() })
    }
}

/// `SHA-256(challenge ‖ public key)`: what the phone hands `DCAppAttestService.attestKey`.
pub fn client_data_hash(challenge: &str, public_key: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(challenge.as_bytes());
    h.update(public_key);
    h.finalize().into()
}

/// base64 or base64url, padded or not.
fn b64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim().trim_end_matches('=');
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s).or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(s)).ok()
}

/// A checked attestation: the App Attest key and which environment made it.
#[derive(Debug)]
pub struct Verified {
    pub key_id: Vec<u8>,
    /// X9.63, uncompressed
    pub public_key: Vec<u8>,
    pub development: bool,
}

/// Apple's steps for an attestation object (CBOR): `fmt` "apple-appattest"; the `x5c` chain
/// (credential certificate, intermediate) signed up to `root` and valid at `now` (Unix seconds);
/// the credential certificate's nonce extension = SHA-256(authData ‖ clientDataHash); key id =
/// SHA-256(its public key); authData's rpIdHash = SHA-256(app id), counter 0, aaguid `appattest`
/// (or `appattestdevelop` when `development` is allowed), credential id = key id.
pub fn verify(object: &[u8], key_id: &[u8], client_data_hash: &[u8], app_id: &str, development: bool, root: &[u8], now: u64) -> Result<Verified, &'static str> {
    use ciborium::Value as C;
    let v: C = ciborium::from_reader(object).map_err(|_| "not CBOR")?;
    let field = |m: &C, k: &str| m.as_map().and_then(|m| m.iter().find(|(key, _)| key.as_text() == Some(k)).map(|(_, v)| v.clone()));
    if field(&v, "fmt").and_then(|f| f.as_text().map(str::to_string)).as_deref() != Some("apple-appattest") {
        return Err("fmt is not apple-appattest");
    }
    let stmt = field(&v, "attStmt").ok_or("no attStmt")?;
    let x5c: Vec<Vec<u8>> = field(&stmt, "x5c").and_then(|x| x.into_array().ok()).ok_or("no x5c")?.into_iter().filter_map(|c| c.into_bytes().ok()).collect();
    let auth = field(&v, "authData").and_then(|a| a.into_bytes().ok()).ok_or("no authData")?;
    let [leaf, inter] = x5c.as_slice() else { return Err("x5c is not two certificates") };
    let leaf = Certificate::from_der(leaf).map_err(|_| "a bad credential certificate")?;
    let inter = Certificate::from_der(inter).map_err(|_| "a bad intermediate certificate")?;
    let root = Certificate::from_der(root).map_err(|_| "a bad root")?;

    // 1. the chain
    if leaf.tbs_certificate.issuer != inter.tbs_certificate.subject || inter.tbs_certificate.issuer != root.tbs_certificate.subject {
        return Err("the chain's names don't follow");
    }
    if !signed_by(&leaf, &inter) || !signed_by(&inter, &root) {
        return Err("the chain doesn't lead to Apple's App Attest root");
    }
    if ![&leaf, &inter, &root].iter().all(|c| valid_at(c, now)) {
        return Err("a certificate is expired or not yet valid");
    }
    // 2–4. the nonce
    let mut h = Sha256::new();
    h.update(&auth);
    h.update(client_data_hash);
    let nonce = h.finalize();
    let ext = leaf.tbs_certificate.extensions.iter().flatten().find(|e| e.extn_id == NONCE_EXT).ok_or("no nonce extension")?;
    if nonce_of(ext.extn_value.as_bytes()) != Some(nonce.as_slice()) {
        return Err("the nonce doesn't match");
    }
    // 5. the key id
    let spki = &leaf.tbs_certificate.subject_public_key_info;
    let public_key = spki.subject_public_key.raw_bytes().to_vec();
    if spki.algorithm.oid != EC_PUBLIC_KEY || curve(spki) != Some(P256) || public_key.len() != 65 {
        return Err("the credential is not a P-256 key");
    }
    if Sha256::digest(&public_key).as_slice() != key_id {
        return Err("keyId is not the credential's");
    }
    // 6–9. authData: rpIdHash(32) flags(1) counter(4) aaguid(16) credentialIdLength(2) credentialId
    if auth.len() < 55 {
        return Err("authData is too short");
    }
    if auth[..32] != *Sha256::digest(app_id.as_bytes()) {
        return Err("the attestation is for another app");
    }
    if auth[33..37] != [0, 0, 0, 0] {
        return Err("the counter is not 0");
    }
    let dev = match &auth[37..53] {
        b"appattestdevelop" => true,
        a if a == b"appattest\0\0\0\0\0\0\0" => false,
        _ => return Err("an unknown aaguid"),
    };
    if dev && !development {
        return Err("a development attestation, and only production ones are accepted");
    }
    let n = usize::from(u16::from_be_bytes([auth[53], auth[54]]));
    if auth.get(55..55 + n) != Some(key_id) {
        return Err("the credential id is not keyId");
    }
    Ok(Verified { key_id: key_id.to_vec(), public_key, development: dev })
}

fn curve(spki: &x509_cert::spki::SubjectPublicKeyInfoOwned) -> Option<Oid> {
    spki.algorithm.parameters.as_ref().and_then(|p| p.decode_as::<Oid>().ok())
}

fn valid_at(c: &Certificate, now: u64) -> bool {
    let v = &c.tbs_certificate.validity;
    v.not_before.to_unix_duration().as_secs() <= now && now <= v.not_after.to_unix_duration().as_secs()
}

/// Whether `issuer`'s key (P-256 or P-384) signed `cert` (ECDSA with SHA-256 or SHA-384).
fn signed_by(cert: &Certificate, issuer: &Certificate) -> bool {
    use p256::ecdsa::signature::hazmat::PrehashVerifier;
    let Ok(tbs) = cert.tbs_certificate.to_der() else { return false };
    let digest = match cert.signature_algorithm.oid {
        ECDSA_SHA256 => Sha256::digest(&tbs).to_vec(),
        ECDSA_SHA384 => Sha384::digest(&tbs).to_vec(),
        _ => return false,
    };
    let Some(sig) = cert.signature.as_bytes() else { return false };
    let spki = &issuer.tbs_certificate.subject_public_key_info;
    if spki.algorithm.oid != EC_PUBLIC_KEY {
        return false;
    }
    let point = spki.subject_public_key.raw_bytes();
    match curve(spki) {
        Some(P256) => match (p256::ecdsa::VerifyingKey::from_sec1_bytes(point), p256::ecdsa::Signature::from_der(sig)) {
            (Ok(k), Ok(s)) => k.verify_prehash(&digest, &s).is_ok(),
            _ => false,
        },
        Some(P384) => match (p384::ecdsa::VerifyingKey::from_sec1_bytes(point), p384::ecdsa::Signature::from_der(sig)) {
            (Ok(k), Ok(s)) => k.verify_prehash(&digest, &s).is_ok(),
            _ => false,
        },
        _ => false,
    }
}

/// The 32 bytes in `SEQUENCE { [1] EXPLICIT OCTET STRING }`.
fn nonce_of(der: &[u8]) -> Option<&[u8]> {
    // short-form lengths only: the structure is 38 bytes
    let inner = |b: &[u8], tag: u8| -> Option<(usize, usize)> { (b.first() == Some(&tag) && b.get(1).is_some_and(|l| *l < 0x80)).then(|| (2, usize::from(b[1]))) };
    let (o, l) = inner(der, 0x30)?;
    let seq = der.get(o..o + l)?;
    let (o, l) = inner(seq, 0xA1)?;
    let tagged = seq.get(o..o + l)?;
    let (o, l) = inner(tagged, 0x04)?;
    tagged.get(o..o + l).filter(|n| n.len() == 32)
}

// --- the routes (`api.rs` registers them) -------------------------------------------------------

/// `POST /api/account/device-key/challenge` from a signed-in phone: `{mode}`, and unless the mode
/// is "off", `{challenge, expiresIn}` (one-time, for this device session, replacing its last).
pub async fn challenge(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let Some(device) = c.sid.as_deref().and_then(|x| x.strip_prefix("d_")) else {
        return err(StatusCode::BAD_REQUEST, "Only the OwnWing app on a phone has a step-up key.");
    };
    let mode = st.attest.mode();
    if mode == Mode::Off {
        return ok(json!({ "mode": mode.as_str() }));
    }
    ok(json!({ "mode": mode.as_str(), "challenge": st.attest.issue(device), "expiresIn": CHALLENGE_S }))
}

/// `POST /api/account/device-key {publicKey, passcode, totp?, attestation?, keyId?}` from a
/// signed-in phone: its Secure Enclave key (P-256, X9.63, base64url; made with
/// `.biometryCurrentSet`, so it signs only after Face ID) for step-up. The passcode (and code) are
/// required, so a copied device token alone can't register a key; an attestation of the key the
/// phone already has (registered with the passcode by the native flow) needs no passcode again.
/// `attestation` (base64url) and `keyId` (base64) answer this device's challenge; required when
/// the mode is "required".
pub async fn device_key_enroll(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let Some(device) = c.sid.as_deref().and_then(|x| x.strip_prefix("d_")).and_then(|d| st.devices.alive(d)) else {
        return err(StatusCode::BAD_REQUEST, "Only the OwnWing app on a phone has a step-up key.");
    };
    let b = body_json(&body);
    let text = |k: &str| b.get(k).and_then(Value::as_str).filter(|v| !v.is_empty());
    let Some(key) = text("publicKey").filter(|k| crate::flows::valid_step_up_key(k)).map(str::to_string) else {
        return err(StatusCode::BAD_REQUEST, "publicKey is a P-256 public key (X9.63, base64url).");
    };
    let mode = st.attest.mode();
    let attestation = text("attestation").zip(text("keyId")).filter(|_| mode != Mode::Off);
    if mode == Mode::Required && attestation.is_none() {
        return err(StatusCode::BAD_REQUEST, &t("err.app_attest_required", "OwnWing ID only accepts a quick sign-in key from the OwnWing app on an iPhone that can prove it (App Attest).", &[]));
    }
    let attesting_own_key = attestation.is_some() && device.step_up_key.as_deref() == Some(key.as_str());
    let user = if attesting_own_key {
        c.user
    } else {
        let user = match crate::api::check_passcode(&st, &headers, c.user.username.clone(), text("passcode"), StatusCode::FORBIDDEN).await {
            Ok(u) => u,
            Err(r) => return r,
        };
        if user.totp.is_some()
            && let Err(r) = crate::flows::check_totp(&st, &headers, &user, text("totp"))
        {
            return r;
        }
        user
    };
    let ip = s::client_ip(&headers);
    let attested = match attestation {
        None => None,
        Some((object, key_id)) => {
            let Some(challenge) = st.attest.take(&device.id) else {
                return err(StatusCode::BAD_REQUEST, "Ask for a challenge first: POST /api/account/device-key/challenge.");
            };
            let public = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(key.trim_end_matches('=')).unwrap_or_default();
            match st.attest.check(object, key_id, &challenge, &public, now_s() as u64) {
                Ok(a) => Some(a),
                Err(why) => {
                    tracing::warn!("device {}: App Attest refused: {why}", device.id);
                    st.audit.log(Entry { event: "device.stepup.attest_failed", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "id": device.id, "why": why }) });
                    return err(StatusCode::BAD_REQUEST, &t("err.app_attest_failed", "This iPhone couldn't prove it is running the OwnWing app (App Attest).", &[]));
                }
            }
        }
    };
    let is_attested = attested.is_some();
    if let Err(e) = st.devices.set_step_up_key_attested(&device.id, &key, attested) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    st.audit.log(Entry { event: "device.stepup.key", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "id": device.id, "attested": is_attested }) });
    ok(json!({ "stepUp": true, "attested": is_attested }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        serde_json::from_str(include_str!("../testdata/app-attest/development.json")).unwrap()
    }

    fn std64(s: &str) -> Vec<u8> {
        b64(s).unwrap()
    }

    /// A real attestation from an iPhone (Apple's development environment), checked against the
    /// embedded Apple root at the moment it was made.
    #[test]
    fn apples_own_attestation_checks_out() {
        let s = sample();
        let object = std64(s["attestation"].as_str().unwrap());
        let id = std64(s["keyId"].as_str().unwrap());
        let hash: [u8; 32] = Sha256::digest(s["clientData"].as_str().unwrap().as_bytes()).into();
        let app = s["appId"].as_str().unwrap();
        let at = s["at"].as_u64().unwrap();
        let v = verify(&object, &id, &hash, app, true, &apple_root(), at).unwrap();
        assert!(v.development);
        assert_eq!(v.public_key, (0..65).map(|i| u8::from_str_radix(&s["publicKey"].as_str().unwrap()[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>());
        assert_eq!(v.key_id, id);

        // each step refuses what it should
        assert_eq!(verify(&object, &id, &hash, app, false, &apple_root(), at).unwrap_err(), "a development attestation, and only production ones are accepted");
        assert_eq!(verify(&object, &id, &[0; 32], app, true, &apple_root(), at).unwrap_err(), "the nonce doesn't match");
        assert_eq!(verify(&object, &id, &hash, "ABCDE12345.app.ownwing", true, &apple_root(), at).unwrap_err(), "the attestation is for another app");
        assert_eq!(verify(&object, &[1; 32], &hash, app, true, &apple_root(), at).unwrap_err(), "keyId is not the credential's");
        assert_eq!(verify(&object, &id, &hash, app, true, &apple_root(), at + 5 * 86_400).unwrap_err(), "a certificate is expired or not yet valid");
        let (other_root, _) = test_ca();
        assert!(verify(&object, &id, &hash, app, true, &other_root, at).is_err());
        assert_eq!(verify(b"\xa0", &id, &hash, app, true, &apple_root(), at).unwrap_err(), "fmt is not apple-appattest");
    }

    #[test]
    fn the_configuration() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert_eq!(Config::from_env(env(&[])).unwrap().mode, Mode::Off);
        assert_eq!(Config::from_env(env(&[("OWNWING_ID_APP_ID", "ABCDE12345.app.ownwing")])).unwrap().mode, Mode::Required);
        assert_eq!(Config::from_env(env(&[("OWNWING_ID_APP_ID", "ABCDE12345.app.ownwing"), ("OWNWING_ID_APP_ATTEST", "optional")])).unwrap().mode, Mode::Optional);
        assert_eq!(Config::from_env(env(&[("OWNWING_ID_APP_ID", "ABCDE12345.app.ownwing"), ("OWNWING_ID_APP_ATTEST", "off")])).unwrap().mode, Mode::Off);
        assert!(Config::from_env(env(&[("OWNWING_ID_APP_ATTEST", "required")])).is_err(), "required needs the app id");
        assert!(Config::from_env(env(&[("OWNWING_ID_APP_ID", "app.ownwing")])).is_err(), "no team id");
        assert!(Config::from_env(env(&[("OWNWING_ID_APP_ID", "ABCDE12345.app.ownwing"), ("OWNWING_ID_APP_ATTEST", "yes")])).is_err());
        assert_eq!(apple_root().len(), 549);
    }

    // --- a test chain, made like Apple's: a P-384 root and intermediate, a P-256 credential -------

    use p256::ecdsa::signature::hazmat::PrehashSigner;
    use std::str::FromStr;
    use x509_cert::certificate::{TbsCertificate, Version};
    use x509_cert::der::asn1::{Any, BitString, OctetString, UtcTime};
    use x509_cert::ext::Extension;
    use x509_cert::name::Name;
    use x509_cert::serial_number::SerialNumber;
    use x509_cert::spki::{AlgorithmIdentifierOwned, SubjectPublicKeyInfoOwned};
    use x509_cert::time::{Time, Validity};

    pub const TEST_APP_ID: &str = "ABCDE12345.app.ownwing";
    /// the intermediate's signing key, fixed so that every chain made in a test run leads to `test_ca`'s root
    fn inter_key() -> p384::ecdsa::SigningKey {
        p384::ecdsa::SigningKey::from_slice(&[0x22; 48]).unwrap()
    }
    fn root_key() -> p384::ecdsa::SigningKey {
        p384::ecdsa::SigningKey::from_slice(&[0x11; 48]).unwrap()
    }

    fn spki(curve: Oid, point: &[u8]) -> SubjectPublicKeyInfoOwned {
        SubjectPublicKeyInfoOwned { algorithm: AlgorithmIdentifierOwned { oid: EC_PUBLIC_KEY, parameters: Some(Any::encode_from(&curve).unwrap()) }, subject_public_key: BitString::from_bytes(point).unwrap() }
    }

    fn cert(subject: &str, issuer: &str, key: (Oid, &[u8]), signer: &p384::ecdsa::SigningKey, sha384: bool, ext: Option<Vec<u8>>) -> Vec<u8> {
        let alg = AlgorithmIdentifierOwned { oid: if sha384 { ECDSA_SHA384 } else { ECDSA_SHA256 }, parameters: None };
        let now = now_s() as u64;
        let time = |s: u64| Time::UtcTime(UtcTime::from_unix_duration(std::time::Duration::from_secs(s)).unwrap());
        let tbs = TbsCertificate {
            version: Version::V3,
            serial_number: SerialNumber::new(&[1]).unwrap(),
            signature: alg.clone(),
            issuer: Name::from_str(issuer).unwrap(),
            validity: Validity { not_before: time(now - 3600), not_after: time(now + 3 * 86_400) },
            subject: Name::from_str(subject).unwrap(),
            subject_public_key_info: spki(key.0, key.1),
            issuer_unique_id: None,
            subject_unique_id: None,
            extensions: ext.map(|v| vec![Extension { extn_id: NONCE_EXT, critical: false, extn_value: OctetString::new(v).unwrap() }]),
        };
        let der = tbs.to_der().unwrap();
        let digest = if sha384 { Sha384::digest(&der).to_vec() } else { Sha256::digest(&der).to_vec() };
        let sig: p384::ecdsa::Signature = signer.sign_prehash(&digest).unwrap();
        Certificate { tbs_certificate: tbs, signature_algorithm: alg, signature: BitString::from_bytes(sig.to_der().as_bytes()).unwrap() }.to_der().unwrap()
    }

    const ROOT: &str = "CN=Test App Attestation Root CA,O=OwnWing Tests";
    const INTER: &str = "CN=Test App Attestation CA 1,O=OwnWing Tests";

    /// The test root (DER) and intermediate (DER).
    pub fn test_ca() -> (Vec<u8>, Vec<u8>) {
        let root_pub = root_key().verifying_key().to_encoded_point(false);
        let inter_pub = inter_key().verifying_key().to_encoded_point(false);
        (cert(ROOT, ROOT, (P384, root_pub.as_bytes()), &root_key(), true, None), cert(INTER, ROOT, (P384, inter_pub.as_bytes()), &root_key(), true, None))
    }

    /// An attestation as an iPhone makes it, of a new App Attest key over `client_data_hash`:
    /// (attestation, keyId).
    pub fn attest(client_data_hash: &[u8], app_id: &str, aaguid: &[u8; 16]) -> (Vec<u8>, Vec<u8>) {
        let credential = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let point = credential.verifying_key().to_encoded_point(false);
        let key_id = Sha256::digest(point.as_bytes()).to_vec();
        let mut auth = Sha256::digest(app_id.as_bytes()).to_vec();
        auth.push(0x40);
        auth.extend([0, 0, 0, 0]);
        auth.extend(aaguid);
        auth.extend((key_id.len() as u16).to_be_bytes());
        auth.extend(&key_id);
        let mut h = Sha256::new();
        h.update(&auth);
        h.update(client_data_hash);
        let mut ext = vec![0x30, 0x24, 0xA1, 0x22, 0x04, 0x20];
        ext.extend(h.finalize());
        let leaf = cert("CN=credential", INTER, (P256, point.as_bytes()), &inter_key(), false, Some(ext));
        let (_, inter) = test_ca();
        use ciborium::Value as C;
        let obj = C::Map(vec![
            (C::Text("fmt".into()), C::Text("apple-appattest".into())),
            (C::Text("attStmt".into()), C::Map(vec![(C::Text("x5c".into()), C::Array(vec![C::Bytes(leaf), C::Bytes(inter)])), (C::Text("receipt".into()), C::Bytes(vec![]))])),
            (C::Text("authData".into()), C::Bytes(auth)),
        ]);
        let mut out = vec![];
        ciborium::into_writer(&obj, &mut out).unwrap();
        (out, key_id)
    }

    pub const PRODUCTION: &[u8; 16] = b"appattest\0\0\0\0\0\0\0";
    pub const DEVELOPMENT: &[u8; 16] = b"appattestdevelop";

    pub fn test_config(mode: Mode) -> Config {
        Config { mode, app_id: Some(TEST_APP_ID.into()), root: test_ca().0 }
    }

    #[test]
    fn a_test_chain_checks_out() {
        let hash = [9u8; 32];
        let (obj, id) = attest(&hash, TEST_APP_ID, PRODUCTION);
        let now = now_s() as u64;
        let v = verify(&obj, &id, &hash, TEST_APP_ID, false, &test_ca().0, now).unwrap();
        assert!(!v.development);
        assert!(verify(&obj, &id, &hash, TEST_APP_ID, false, &apple_root(), now).is_err(), "Apple's root never signed it");
        let (obj, id) = attest(&hash, TEST_APP_ID, DEVELOPMENT);
        assert!(verify(&obj, &id, &hash, TEST_APP_ID, false, &test_ca().0, now).is_err());
        assert!(verify(&obj, &id, &hash, TEST_APP_ID, true, &test_ca().0, now).unwrap().development);
    }

    // --- over HTTP: the modes ----------------------------------------------------------------------

    use crate::flows_test::T;
    use reqwest::Method;

    fn phone_key() -> (p256::ecdsa::SigningKey, Vec<u8>, String) {
        let k = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let raw = k.verifying_key().to_encoded_point(false).as_bytes().to_vec();
        let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&raw);
        (k, raw, b)
    }

    async fn signed_in(t: &T, extra: Value) -> String {
        let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", extra).await;
        tok["access_token"].as_str().unwrap().to_string()
    }

    async fn challenge_of(t: &T, access: &str) -> Value {
        let (s, v) = t.bearer(Method::POST, "/api/account/device-key/challenge", access, None).await;
        assert_eq!(s, 200);
        v["data"].clone()
    }

    /// The stage a step-up starts at: "bio" when the phone's key counts, else "passcode".
    async fn stage_of(t: &T, access: &str) -> String {
        let r = t.http.post(format!("{}/api/flows/stepup", t.base)).bearer_auth(access).json(&json!({})).send().await.unwrap();
        r.json::<Value>().await.unwrap()["data"]["stage"].as_str().unwrap_or_default().to_string()
    }

    fn e64(b: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(b)
    }

    #[tokio::test]
    async fn off_asks_nothing() {
        let t = T::new().await;
        let dt = signed_in(&t, json!({})).await;
        assert_eq!(challenge_of(&t, &dt).await, json!({ "mode": "off" }));
        let (_, _, public) = phone_key();
        let (s, v) = t.bearer(Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public, "passcode": "owner-passcode-1", "attestation": "AAAA", "keyId": "AAAA" }))).await;
        assert_eq!((s.as_u16(), v["data"]["attested"].as_bool()), (200, Some(false)), "ignored when off");
        assert_eq!(stage_of(&t, &dt).await, "bio");
    }

    #[tokio::test]
    async fn required_takes_only_an_attested_key() {
        let t = T::new().await;
        t.st.attest.set(test_config(Mode::Required));
        // the native flow registers the key with the passcode; it doesn't count until attested
        let (_, raw, public) = phone_key();
        let dt = signed_in(&t, json!({ "stepUpKey": public })).await;
        assert_eq!(stage_of(&t, &dt).await, "passcode");

        // without an attestation, or without a challenge first: refused
        let body = |a: &[u8], id: &[u8]| json!({ "publicKey": public, "attestation": e64(a), "keyId": e64(id) });
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public, "passcode": "owner-passcode-1" }))).await.0, 400);
        let (a, id) = attest(&[0; 32], TEST_APP_ID, PRODUCTION);
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(body(&a, &id))).await.0, 400, "no challenge");

        // a development attestation, or one over another challenge: refused, and the challenge is spent
        let c = challenge_of(&t, &dt).await;
        assert_eq!(c["mode"], "required");
        let ch = c["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash(&ch, &raw), TEST_APP_ID, DEVELOPMENT);
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(body(&a, &id))).await.0, 400);
        let (a, id) = attest(&client_data_hash(&ch, &raw), TEST_APP_ID, PRODUCTION);
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(body(&a, &id))).await.0, 400, "one-time");
        let ch = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash("another", &raw), TEST_APP_ID, PRODUCTION);
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(body(&a, &id))).await.0, 400);

        // the phone's own key, attested over this challenge: no passcode needed, and Face ID counts
        let ch2 = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        assert_ne!(ch, ch2);
        let (a, id) = attest(&client_data_hash(&ch2, &raw), TEST_APP_ID, PRODUCTION);
        let (s, v) = t.bearer(Method::POST, "/api/account/device-key", &dt, Some(body(&a, &id))).await;
        assert_eq!((s.as_u16(), v["data"]["attested"].as_bool()), (200, Some(true)));
        assert_eq!(stage_of(&t, &dt).await, "bio");
        let device = t.st.devices.all_for_test().into_iter().find(|d| d.app_attest.is_some()).unwrap();
        assert_eq!(device.app_attest.unwrap().key_id, e64(&id));

        // a new key needs the passcode as well as an attestation
        let (_, raw2, public2) = phone_key();
        let ch = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash(&ch, &raw2), TEST_APP_ID, PRODUCTION);
        let other = json!({ "publicKey": public2, "attestation": e64(&a), "keyId": e64(&id) });
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(other.clone())).await.0, 400, "no passcode");
        let mut with = other;
        with["passcode"] = json!("owner-passcode-1");
        let ch = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash(&ch, &raw2), TEST_APP_ID, PRODUCTION);
        with["attestation"] = json!(e64(&a));
        with["keyId"] = json!(e64(&id));
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(with)).await.0, 200);

        // forgetting the key forgets its attestation
        assert_eq!(t.bearer(Method::DELETE, "/api/account/device-key", &dt, None).await.0, 200);
        assert!(t.st.devices.all_for_test().iter().all(|d| d.app_attest.is_none()));
    }

    #[tokio::test]
    async fn optional_checks_what_is_sent() {
        let t = T::new().await;
        t.st.attest.set(test_config(Mode::Optional));
        let dt = signed_in(&t, json!({})).await;
        let (_, raw, public) = phone_key();
        // none sent (the simulator): the passcode registers the key as before
        assert_eq!(challenge_of(&t, &dt).await["mode"], "optional");
        let (s, v) = t.bearer(Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public, "passcode": "owner-passcode-1" }))).await;
        assert_eq!((s.as_u16(), v["data"]["attested"].as_bool()), (200, Some(false)));
        assert_eq!(stage_of(&t, &dt).await, "bio");
        // a bad one is refused; Xcode's development environment is accepted
        let ch = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash(&ch, &raw), "ZZZZZ99999.app.other", DEVELOPMENT);
        assert_eq!(t.bearer(Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public, "attestation": e64(&a), "keyId": e64(&id) }))).await.0, 400);
        let ch = challenge_of(&t, &dt).await["challenge"].as_str().unwrap().to_string();
        let (a, id) = attest(&client_data_hash(&ch, &raw), TEST_APP_ID, DEVELOPMENT);
        let (s, v) = t.bearer(Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public, "attestation": e64(&a), "keyId": e64(&id) }))).await;
        assert_eq!((s.as_u16(), v["data"]["attested"].as_bool()), (200, Some(true)));
        // a browser has no challenge
        assert_eq!(t.http.post(format!("{}/api/account/device-key/challenge", t.base)).send().await.unwrap().status(), 401);
    }
}

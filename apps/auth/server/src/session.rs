//! OwnWing ID's own session (the browser at id.example.com) and the passcode hash. The guessing
//! brakes are policies (`policy.rs`).
//! Cookie: `<expMs>.<authTimeS>.<amr>.<sid>.<base64url(HMAC-SHA256(secret, "hid:<expMs>:<authTimeS>:<amr>:<sid>"))>`,
//! where `<sid>` names this browser's record (browsers.rs).
//! Replacing secrets/session_secret signs every browser out of OwnWing ID at once.
use axum::http::{HeaderMap, HeaderValue};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::env::{now_ms, secret};

pub const SESSION_COOKIE: &str = "ow_session";
/// The passcode was typed here in the last ten minutes: this browser may add a passkey.
pub const ENROLL_COOKIE: &str = "ow_enroll";
pub const SESSION_DAYS: u64 = 30;
const DAY: u64 = 86_400_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub exp_ms: u64,
    /// seconds: when the person last proved who they are here
    pub auth_time: i64,
    /// "passkey" or "passcode"
    pub amr: String,
    /// this browser's record
    pub sid: String,
}

pub(crate) fn key() -> Option<String> {
    secret("OWNWING_ID_SECRET").filter(|k| k.len() >= 32)
}

pub(crate) fn hmac_b64(key: &str, msg: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("hmac key");
    m.update(msg.as_bytes());
    B64.encode(m.finalize().into_bytes())
}

pub fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// When a new sign-in's cookie runs out.
pub fn session_expiry() -> u64 {
    now_ms() + SESSION_DAYS * DAY
}

/// A cookie for a sign-in now (`auth_time` None) or carried over from an older cookie.
pub fn issue_session(amr: &str, sid: &str, exp: u64, auth_time: Option<i64>) -> Option<String> {
    let k = key()?;
    if !valid_sid(sid) {
        return None;
    }
    let at = auth_time.unwrap_or((now_ms() / 1000) as i64);
    Some(format!("{exp}.{at}.{amr}.{sid}.{}", hmac_b64(&k, &format!("hid:{exp}:{at}:{amr}:{sid}"))))
}

fn valid_sid(s: &str) -> bool {
    (6..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub fn verify_session(value: Option<&str>) -> Option<Session> {
    let k = key()?;
    let parts: Vec<&str> = value?.split('.').collect();
    let [exp, at, amr, sid, sig] = parts.as_slice() else { return None };
    if !valid_sid(sid) {
        return None;
    }
    let (exp, at) = (exp.parse::<u64>().ok()?, at.parse::<i64>().ok()?);
    if exp < now_ms() || !matches!(*amr, "passkey" | "passcode") {
        return None;
    }
    ct_eq(&hmac_b64(&k, &format!("hid:{exp}:{at}:{amr}:{sid}")), sig).then(|| Session { exp_ms: exp, auth_time: at, amr: amr.to_string(), sid: sid.to_string() })
}

/// "This person typed their passcode here in the last ten minutes": `<expMs>.<sub>.<mac>`, so it
/// only ever lets that same person add a passkey.
pub fn issue_enroll(sub: &str) -> Option<(String, u64)> {
    let k = key()?;
    let exp = now_ms() + 10 * 60_000;
    Some((format!("{exp}.{sub}.{}", hmac_b64(&k, &format!("enroll:{exp}:{sub}"))), exp))
}

pub fn verify_enroll(value: Option<&str>, sub: &str) -> bool {
    let (Some(k), Some(v)) = (key(), value) else { return false };
    let parts: Vec<&str> = v.split('.').collect();
    let [exp_s, who, sig] = parts.as_slice() else { return false };
    let Ok(exp) = exp_s.parse::<u64>() else { return false };
    *who == sub && exp >= now_ms() && ct_eq(&hmac_b64(&k, &format!("enroll:{exp}:{sub}")), sig)
}

// --- passcode (scrypt) ----------------------------------------------------------------------

/// Whether `input` is the passcode behind `expected` (scrypt, the suite's usual format).
pub fn hash_matches(input: &str, expected: &str) -> bool {
    if input.is_empty() || expected.is_empty() {
        return false;
    }
    if !expected.starts_with("scrypt$") {
        return ct_eq(input, &expected);
    }
    let parts: Vec<&str> = expected.split('$').collect();
    if parts.len() != 6 {
        return false;
    }
    let (Ok(n), Ok(r), Ok(p)) = (parts[1].parse::<u64>(), parts[2].parse::<u32>(), parts[3].parse::<u32>()) else { return false };
    let (Ok(salt), Ok(want)) = (B64.decode(parts[4]), B64.decode(parts[5])) else { return false };
    if want.len() < 16 || !n.is_power_of_two() {
        return false;
    }
    scrypt_raw(&nfc(input), &salt, n, r, p, want.len()).is_some_and(|got| bool::from(got.ct_eq(&want)))
}

pub fn scrypt_raw(input: &str, salt: &[u8], n: u64, r: u32, p: u32, len: usize) -> Option<Vec<u8>> {
    let params = scrypt::Params::new(n.trailing_zeros() as u8, r, p, len).ok()?;
    let mut out = vec![0u8; len];
    scrypt::scrypt(input.as_bytes(), salt, &params, &mut out).ok()?;
    Some(out)
}

fn nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfc().collect()
}

pub fn hash_passcode(input: &str) -> String {
    let n: u64 = 1 << 15;
    let mut salt = [0u8; 16];
    rand::fill(&mut salt);
    let hash = scrypt_raw(&nfc(input), &salt, n, 8, 1, 32).expect("scrypt");
    format!("scrypt${n}$8$1${}${}", B64.encode(salt), B64.encode(hash))
}

/// Burn the same time as a real check, so a missing username can't be told from a wrong passcode.
pub fn waste_a_check(input: &str) {
    let _ = scrypt_raw(&nfc(input), b"ownwing-id-decoy", 1 << 15, 8, 1, 32);
}

// --- cookies and headers -----------------------------------------------------------------

pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for h in headers.get_all("cookie") {
        let Ok(s) = h.to_str() else { continue };
        for part in s.split(';') {
            if let Some((k, v)) = part.trim().split_once('=') {
                if k == name {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

pub fn https(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https")
}

pub fn set_cookie(name: &str, value: &str, expires_ms: u64, secure: bool) -> HeaderValue {
    let expires = httpdate::fmt_http_date(std::time::UNIX_EPOCH + std::time::Duration::from_millis(expires_ms));
    HeaderValue::from_str(&format!("{name}={value}; Path=/; Expires={expires}; HttpOnly; SameSite=Lax{}", if secure { "; Secure" } else { "" })).expect("cookie")
}

/// Same attributes as when it was set, so every browser treats it as the same cookie and drops it.
pub fn clear_cookie(name: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("{name}=; Path=/; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; SameSite=Lax")).unwrap()
}

/// The client's address: `X-Real-IP`, which `stack::proxy::layer` (in front of every route) set
/// to what the proxy saw, or to the connection's own address when the proxy didn't send it.
pub fn client_ip(headers: &HeaderMap) -> String {
    headers.get("x-real-ip").and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| "local".into())
}

/// It came from outside the stack's network (through the proxy, or it says so): not for the routes
/// only the stack's own services and the MCP gateway call. No [`stack::Client`] (never, behind the
/// layer): outside.
pub fn from_outside(ext: &axum::http::Extensions) -> bool {
    ext.get::<stack::Client>().is_none_or(|c| c.forwarded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_round_trip_and_tamper() {
        // SAFETY: tests run this module's env reads only
        unsafe { std::env::set_var("OWNWING_ID_SECRET", "s".repeat(40)) };
        let v = issue_session("passkey", "abc123XYZ", session_expiry(), None).unwrap();
        let s = verify_session(Some(&v)).unwrap();
        assert_eq!(s.amr, "passkey");
        assert_eq!(s.sid, "abc123XYZ");
        assert!(verify_session(Some(&v.replace(".passkey.", ".passcode."))).is_none());
        assert!(verify_session(Some(&v.replace("abc123XYZ", "abc123XYW"))).is_none(), "the browser id is signed too");
        assert!(issue_session("passkey", "no.dots", session_expiry(), None).is_none());
        // a cookie without a browser record's id is no cookie
        let k = key().unwrap();
        let exp = session_expiry();
        let old = format!("{exp}.100.passcode.{}", hmac_b64(&k, &format!("hid:{exp}:100:passcode")));
        assert!(verify_session(Some(&old)).is_none());
        let (e, _) = issue_enroll("owner").unwrap();
        assert!(verify_enroll(Some(&e), "owner"));
        assert!(!verify_enroll(Some(&e), "u_abcdefgh23"), "only the person who typed the passcode");
        assert!(!verify_enroll(Some(&e.replace(".owner.", ".u_abcdefgh23.")), "u_abcdefgh23"));
        assert!(!verify_enroll(Some(&v), "owner"));
    }

    #[test]
    fn hashes_match() {
        let h = hash_passcode("correct horse");
        assert!(hash_matches("correct horse", &h));
        assert!(!hash_matches("correct hors", &h));
        assert!(!hash_matches("", &h));
        assert!(!hash_matches("x", ""));
    }

    #[test]
    fn scrypt_matches_node() {
        let got = scrypt_raw(&nfc("cafe\u{301} horse"), &B64.decode("c2FsdHNhbHRzYWx0c2FsdA").unwrap(), 1 << 15, 8, 1, 32).unwrap();
        assert_eq!(B64.encode(got), "MbxjaqsXebBkDSDjuLI37R1Ubt6yM-Ynd62sVRX_Odo");
    }
}

//! Time-based one-time codes (RFC 6238; HMAC-SHA1, 6 digits, 30 seconds): the second factor of a
//! passcode sign-in (tools/agent/design/sso.md § Flows). Works with Apple Passwords (which also fills the
//! code in on the iPhone), 1Password, Google Authenticator and the like.
//!
//! A code is taken one step either side of now (clocks drift), and never twice: the step it matched
//! is kept, and a code of that step or an older one is refused (no replay).
use hmac::{Hmac, Mac};
use sha1::Sha1;

pub const DIGITS: u32 = 6;
pub const PERIOD: u64 = 30;
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// RFC 4648 base32, no padding (what authenticator apps take).
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in bytes {
        buf = (buf << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            out.push(ALPHABET[((buf >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

pub fn unbase32(s: &str) -> Option<Vec<u8>> {
    let (mut buf, mut bits, mut out) = (0u32, 0u32, vec![]);
    for c in s.bytes().filter(|c| !matches!(c, b' ' | b'=')) {
        let v = ALPHABET.iter().position(|&a| a == c.to_ascii_uppercase())? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            out.push((buf >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    Some(out)
}

/// A new secret: 20 random bytes (160 bits, RFC 4226's recommendation), base32.
pub fn new_secret() -> String {
    let mut b = [0u8; 20];
    rand::fill(&mut b);
    base32(&b)
}

fn hotp(key: &[u8], counter: u64, digits: u32) -> u32 {
    let mut m = Hmac::<Sha1>::new_from_slice(key).expect("hmac key");
    m.update(&counter.to_be_bytes());
    let h = m.finalize().into_bytes();
    let o = (h[19] & 0x0f) as usize;
    let bin = (u32::from(h[o]) & 0x7f) << 24 | u32::from(h[o + 1]) << 16 | u32::from(h[o + 2]) << 8 | u32::from(h[o + 3]);
    bin % 10u32.pow(digits)
}

/// The code for a step (`unix seconds / 30`).
pub fn code_at(secret: &str, step: u64) -> Option<String> {
    let key = unbase32(secret)?;
    Some(format!("{:0width$}", hotp(&key, step, DIGITS), width = DIGITS as usize))
}

/// The step `code` matches (now, or one either side), if it is newer than `last_step`.
pub fn check(secret: &str, code: &str, now_s: u64, last_step: u64) -> Option<u64> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != DIGITS as usize || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now = now_s / PERIOD;
    [now.saturating_sub(1), now, now + 1]
        .into_iter()
        .filter(|&step| step > last_step)
        .find(|&step| code_at(secret, step).is_some_and(|c| crate::session::ct_eq(&c, &code)))
}

/// What an authenticator app scans: `otpauth://totp/OwnWing:<username>?secret=…&issuer=OwnWing`.
pub fn uri(secret: &str, username: &str) -> String {
    format!("otpauth://totp/OwnWing:{}?secret={secret}&issuer=OwnWing&algorithm=SHA1&digits={DIGITS}&period={PERIOD}", urlencoding::encode(username))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_vectors() {
        // RFC 6238 Appendix B, SHA-1, key "12345678901234567890"; its 8-digit codes, last 6 digits
        let key = base32(b"12345678901234567890");
        assert_eq!(key, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        for (t, want) in [(59u64, "287082"), (1_111_111_109, "081804"), (1_234_567_890, "005924"), (2_000_000_000, "279037")] {
            assert_eq!(code_at(&key, t / PERIOD).unwrap(), want, "T={t}");
        }
        assert_eq!(hotp(b"12345678901234567890", 1, 8), 94_287_082);
    }

    #[test]
    fn base32_round_trip() {
        for len in 0..25 {
            let b: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(unbase32(&base32(&b)).unwrap(), b);
        }
        assert_eq!(new_secret().len(), 32);
        assert!(unbase32("not base32!").is_none());
    }

    #[test]
    fn a_step_either_side_and_never_twice() {
        let s = new_secret();
        let now = 1_795_564_800u64;
        let step = now / PERIOD;
        let c = code_at(&s, step).unwrap();
        assert_eq!(check(&s, &c, now, 0), Some(step));
        assert_eq!(check(&s, &format!("{} {}", &c[..3], &c[3..]), now, 0), Some(step), "spaces are fine");
        assert_eq!(check(&s, &c, now, step), None, "already used");
        assert_eq!(check(&s, &code_at(&s, step - 1).unwrap(), now, 0), Some(step - 1));
        assert_eq!(check(&s, &code_at(&s, step + 1).unwrap(), now, 0), Some(step + 1));
        assert_eq!(check(&s, &code_at(&s, step - 2).unwrap(), now, 0), None, "too old");
        assert_eq!(check(&s, "12345", now, 0), None);
        assert_eq!(check(&s, "abcdef", now, 0), None);
        assert!(uri(&s, "alex").starts_with(&format!("otpauth://totp/OwnWing:alex?secret={s}&issuer=OwnWing")));
    }
}

//! What guards a share link's password (the links themselves are in api.rs, "share links"):
//! Argon2 hashes, the unlock cookie, and a throttle per link and per client address.
use anyhow::{Result, anyhow};
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub fn hash_password(pw: &str) -> Result<String> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| anyhow!("{e}"))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
    Ok(Argon2::default().hash_password(pw.as_bytes(), &salt).map_err(|e| anyhow!("{e}"))?.to_string())
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
}

/// The unlock cookie's name: one per link (every library is served from Photos' one address, and share
/// ids are per library, so an id would clash between people).
pub fn cookie_name(token: &str) -> String {
    format!("ps_{}", &blake3::hash(token.as_bytes()).to_hex()[..16])
}

/// `Set-Cookie` for an unlocked link: sent only to that link's own URLs, 30 days.
pub fn unlock_cookie(token: &str, value: &str, secure: bool) -> String {
    format!(
        "{}={value}; Path=/api/public/{token}; HttpOnly; SameSite=Lax; Max-Age=2592000{}",
        cookie_name(token),
        if secure { "; Secure" } else { "" }
    )
}

/// Wrong passwords, counted per link and per client address: after 5 failures, each further try
/// from that address on that link waits for the lockout (30 s more each time, at most 10 min). One
/// person guessing never locks anyone else out, nor any other link.
pub struct Throttle(Mutex<HashMap<String, Entry>>);

struct Entry {
    fails: u32,
    until: Option<Instant>,
    last: Instant,
}

/// Entries quiet for this long are forgotten (the longest lockout is 10 minutes).
const FORGET: Duration = Duration::from_secs(3600);

impl Default for Throttle {
    fn default() -> Self {
        Self::new()
    }
}

impl Throttle {
    pub fn new() -> Self {
        Throttle(Mutex::new(HashMap::new()))
    }

    fn key(link: &str, client: &str) -> String {
        format!("{link}\n{client}")
    }

    /// Err(how long to wait) while this client is locked out of this link.
    pub fn check(&self, link: &str, client: &str) -> Result<(), Duration> {
        let g = self.0.lock().unwrap();
        match g.get(&Self::key(link, client)).and_then(|e| e.until) {
            Some(until) if until > Instant::now() => Err(until - Instant::now()),
            _ => Ok(()),
        }
    }

    pub fn fail(&self, link: &str, client: &str) {
        let mut g = self.0.lock().unwrap();
        let now = Instant::now();
        if g.len() > 10_000 {
            g.retain(|_, e| now.duration_since(e.last) < FORGET);
        }
        let e = g.entry(Self::key(link, client)).or_insert(Entry { fails: 0, until: None, last: now });
        e.fails += 1;
        e.last = now;
        if e.fails >= 5 {
            e.until = Some(now + Duration::from_secs(30 * (e.fails as u64 - 4).min(20)));
        }
    }

    pub fn ok(&self, link: &str, client: &str) {
        self.0.lock().unwrap().remove(&Self::key(link, client));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords() {
        let h = hash_password("sesame").unwrap();
        assert!(verify_password("sesame", &h));
        assert!(!verify_password("Sesame", &h));
        assert!(!verify_password("sesame", "not a hash"));
    }

    #[test]
    fn the_throttle_is_per_link_and_per_address() {
        let t = Throttle::new();
        for _ in 0..5 {
            assert!(t.check("linkA", "10.0.0.9").is_ok());
            t.fail("linkA", "10.0.0.9");
        }
        assert!(t.check("linkA", "10.0.0.9").is_err(), "the guesser waits");
        assert!(t.check("linkA", "10.0.0.2").is_ok(), "someone else on the same link doesn't");
        assert!(t.check("linkB", "10.0.0.9").is_ok(), "nor does another link");
        t.ok("linkA", "10.0.0.9");
        assert!(t.check("linkA", "10.0.0.9").is_ok(), "the right password clears it");
    }

    #[test]
    fn unlock_cookies_are_per_link() {
        let (a, b) = ("u_abcdefgh23~AAAA", "BBBB");
        assert_ne!(cookie_name(a), cookie_name(b));
        let c = unlock_cookie(a, "v", true);
        assert!(c.starts_with(&format!("{}=v;", cookie_name(a))));
        assert!(c.contains(&format!("Path=/api/public/{a};")) && c.contains("HttpOnly") && c.ends_with("; Secure"));
        assert!(!unlock_cookie(b, "v", false).contains("Secure"));
    }
}

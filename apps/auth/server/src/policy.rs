//! Policies bound to the sign-in stages (authentik's "policies", tools/agent/design/sso.md): the brakes on
//! guessing. Kept in `data/lockout.json` (mode 600), so a restart doesn't hand out fresh tries.
//!
//! - **Windows:** 10 tries per address per 10 minutes (an IPv6 address counts as its /64, the
//!   network one machine or household gets), cleared by a right answer; and 100 *wrong* passcodes
//!   or codes for everyone per 10 minutes, a ceiling against guessing from many addresses. Right
//!   answers never count toward it, and a passkey that verifies is never held back by either
//!   window (`flows.rs`), so nobody can keep the owner out by trying.
//! - **Lockout per account** (the username typed, known or not, so it says nothing about who
//!   exists): after 5 misses in a row (passcode or TOTP code), that account's passcode stage is
//!   closed for 1 minute, then 2, 4, 8, at most 15 per further miss. A right answer clears it. A
//!   passkey still signs in meanwhile, so nobody can lock the owner out of everything.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use std::net::IpAddr;

use crate::env::now_ms;
use crate::lang::t;

const WINDOW_MS: u64 = 10 * 60_000;
pub const PER_ADDRESS: usize = 10;
/// Wrong passcodes and codes, from everyone, per window.
pub const EVERYONE: usize = 100;
/// Misses in a row before an account is locked.
pub const FREE_MISSES: u32 = 5;
const FIRST_LOCK_MS: u64 = 60_000;
const MAX_LOCK_MS: u64 = 15 * 60_000;
/// A miss older than this no longer counts toward a lockout.
const FORGET_MS: u64 = 24 * 3_600_000;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Account {
    misses: u32,
    last_miss_at: u64,
    locked_until: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct State {
    /// "ip:<address group>" → when each try was made; "*" → when each wrong answer was
    #[serde(default)]
    windows: HashMap<String, Vec<u64>>,
    /// "user:<username>" → misses and lock
    #[serde(default)]
    accounts: HashMap<String, Account>,
}

/// Why a try is refused, and when to come back (seconds).
#[derive(Debug, PartialEq)]
pub enum Refused {
    /// this address (or everyone) tried too often lately
    Busy(u64),
    /// this account is locked after too many misses
    Locked(u64),
}

impl Refused {
    pub fn retry_after(&self) -> u64 {
        match self {
            Refused::Busy(s) | Refused::Locked(s) => *s,
        }
    }
    pub fn message(&self) -> String {
        let minutes = self.retry_after().div_ceil(60).max(1);
        match self {
            Refused::Busy(_) => t("err.too_many_tries", "Too many tries. Wait {minutes, plural, one {a minute} other {# minutes}}.", &[("minutes", minutes.into())]),
            Refused::Locked(_) => t("err.too_many_wrong_tries", "Too many wrong tries for this account. Try again in {minutes, plural, one {a minute} other {# minutes}}, or use a passkey (Face ID, Touch ID, Windows Hello or your phone).", &[("minutes", minutes.into())]),
        }
    }
}

pub struct Throttle {
    file: Option<PathBuf>,
    state: Mutex<State>,
}

fn account_key(username: &str) -> String {
    format!("user:{}", username.trim().to_lowercase())
}

/// What one address counts as: an IPv4 address itself, an IPv6 address its /64 (one machine or
/// household gets a whole /64, so its addresses would otherwise each get the tries of one).
pub fn address_group(ip: &str) -> String {
    let ip = ip.trim();
    match ip.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => {
                let s = v6.segments();
                format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
            }
        },
        Ok(IpAddr::V4(v4)) => v4.to_string(),
        Err(_) => ip.to_string(),
    }
}

fn address_key(ip: &str) -> String {
    format!("ip:{}", address_group(ip))
}

impl Throttle {
    /// Kept in `<dir>/lockout.json`.
    pub fn new(dir: &str) -> Self {
        let file = PathBuf::from(dir).join("lockout.json");
        let state = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Throttle { file: Some(file), state: Mutex::new(state) }
    }

    /// Only in memory (tests).
    #[cfg(test)]
    pub fn in_memory() -> Self {
        Throttle { file: None, state: Mutex::new(State::default()) }
    }

    fn save(&self, s: &mut State) {
        let now = now_ms();
        s.windows.retain(|_, v| {
            v.retain(|&t| t + WINDOW_MS > now);
            !v.is_empty()
        });
        s.accounts.retain(|_, a| a.locked_until > now || a.last_miss_at + FORGET_MS > now);
        let Some(file) = &self.file else { return };
        let body = serde_json::to_string(s).unwrap_or_else(|_| "{}".into());
        if let Err(e) = crate::users::write_private(file, &body) {
            tracing::warn!("policy: could not save {}: {e}", file.display());
        }
    }

    /// One try from `ip`, for `username` when one was typed. Counts it against the address, or says
    /// why it may not happen: the account is locked, the address tried too often, or everyone got
    /// too many answers wrong lately.
    pub fn attempt(&self, ip: &str, username: Option<&str>) -> Result<(), Refused> {
        let now = now_ms();
        let mut s = self.state.lock().unwrap();
        if let Some(a) = username.and_then(|u| s.accounts.get(&account_key(u)))
            && a.locked_until > now
        {
            return Err(Refused::Locked((a.locked_until - now).div_ceil(1000)));
        }
        let recent = |s: &State, k: &str| s.windows.get(k).map(|v| v.iter().copied().filter(|&t| t + WINDOW_MS > now).collect::<Vec<_>>()).unwrap_or_default();
        let key = address_key(ip);
        let mut mine = recent(&s, &key);
        let wrong = recent(&s, "*");
        for (v, max) in [(&mine, PER_ADDRESS), (&wrong, EVERYONE)] {
            if v.len() >= max {
                let oldest = v.iter().copied().min().unwrap_or(now);
                return Err(Refused::Busy((oldest + WINDOW_MS - now).div_ceil(1000).max(1)));
            }
        }
        mine.push(now);
        s.windows.insert(key, mine);
        self.save(&mut s);
        Ok(())
    }

    /// A wrong passcode or code for `username`: it counts toward everyone's window and the
    /// account's lockout. Returns the lock (seconds) when this miss locks it.
    pub fn missed(&self, username: &str) -> Option<u64> {
        let now = now_ms();
        let mut s = self.state.lock().unwrap();
        s.windows.entry("*".into()).or_default().push(now);
        let a = s.accounts.entry(account_key(username)).or_default();
        if a.last_miss_at + FORGET_MS <= now {
            a.misses = 0;
        }
        a.misses += 1;
        a.last_miss_at = now;
        let lock = (a.misses >= FREE_MISSES).then(|| (FIRST_LOCK_MS << (a.misses - FREE_MISSES).min(10)).min(MAX_LOCK_MS));
        if let Some(ms) = lock {
            a.locked_until = now + ms;
        }
        self.save(&mut s);
        lock.map(|ms| ms / 1000)
    }

    /// A right answer: this address and this account start afresh.
    pub fn succeeded(&self, ip: &str, username: Option<&str>) {
        let mut s = self.state.lock().unwrap();
        s.windows.remove(&address_key(ip));
        if let Some(u) = username {
            s.accounts.remove(&account_key(u));
        }
        self.save(&mut s);
    }

    /// Whether `username` is locked right now (seconds left).
    pub fn locked(&self, username: &str) -> Option<u64> {
        let now = now_ms();
        let s = self.state.lock().unwrap();
        s.accounts.get(&account_key(username)).filter(|a| a.locked_until > now).map(|a| (a.locked_until - now).div_ceil(1000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gets_ten_tries_per_window() {
        let t = Throttle::in_memory();
        for _ in 0..PER_ADDRESS {
            assert!(t.attempt("10.0.0.1", None).is_ok());
        }
        assert!(matches!(t.attempt("10.0.0.1", None), Err(Refused::Busy(s)) if s > 0 && s <= 600));
        assert!(t.attempt("10.0.0.2", None).is_ok(), "another address is not slowed");
        t.succeeded("10.0.0.1", None);
        assert!(t.attempt("10.0.0.1", None).is_ok(), "a sign-in clears the address");
    }

    #[test]
    fn everyone_has_a_high_ceiling_of_wrong_answers_only() {
        let t = Throttle::in_memory();
        // right answers from everywhere never fill it
        for i in 0..EVERYONE * 2 {
            let ip = format!("10.1.{}.{}", i / 250, i % 250);
            assert!(t.attempt(&ip, None).is_ok());
            t.succeeded(&ip, None);
        }
        assert!(t.attempt("10.9.9.8", None).is_ok());
        for i in 0..EVERYONE {
            assert!(t.attempt(&format!("10.2.{}.{}", i / 250, i % 250), Some(&format!("u{i}"))).is_ok());
            t.missed(&format!("u{i}"));
        }
        assert!(matches!(t.attempt("10.9.9.9", None), Err(Refused::Busy(_))), "a hundred wrong answers");
    }

    #[test]
    fn an_ipv6_address_counts_as_its_64() {
        assert_eq!(address_group("2001:db8:1:2:aaaa::1"), "2001:db8:1:2::/64");
        assert_eq!(address_group("[2001:db8:1:2:ffff:1:2:3]"), "2001:db8:1:2::/64");
        assert_eq!(address_group("::ffff:10.0.0.1"), "10.0.0.1");
        assert_eq!(address_group(" 10.0.0.1 "), "10.0.0.1");
        let t = Throttle::in_memory();
        for i in 0..PER_ADDRESS {
            assert!(t.attempt(&format!("2001:db8:1:2::{i:x}"), None).is_ok());
        }
        assert!(matches!(t.attempt("2001:db8:1:2:dead:beef:0:1", None), Err(Refused::Busy(_))), "another address in the same /64");
        assert!(t.attempt("2001:db8:1:3::1", None).is_ok(), "the next /64 is another network");
    }

    #[test]
    fn an_account_locks_with_backoff_and_a_right_answer_clears_it() {
        let t = Throttle::in_memory();
        for _ in 0..FREE_MISSES - 1 {
            assert_eq!(t.missed("Sam"), None);
        }
        assert_eq!(t.missed("sam"), Some(60), "the fifth miss in a row locks for a minute");
        assert!(matches!(t.attempt("10.0.0.3", Some("SAM")), Err(Refused::Locked(s)) if s <= 60));
        assert!(t.attempt("10.0.0.3", Some("alex")).is_ok(), "only that account");
        assert_eq!(t.missed("sam"), Some(120));
        assert_eq!(t.missed("sam"), Some(240));
        for _ in 0..10 {
            t.missed("sam");
        }
        assert_eq!(t.locked("sam"), Some(900), "at most fifteen minutes");
        t.succeeded("10.0.0.3", Some("sam"));
        assert_eq!(t.locked("sam"), None);
        assert_eq!(t.missed("sam"), None, "the count starts again");
    }

    #[test]
    fn kept_across_restarts() {
        let dir = std::env::temp_dir().join(format!("hid-policy-{}", crate::token::random_b64(6).replace(['-', '_'], "x")));
        let d = dir.to_str().unwrap();
        let t = Throttle::new(d);
        for _ in 0..FREE_MISSES {
            t.missed("alex");
        }
        assert!(Throttle::new(d).locked("alex").is_some(), "a restart doesn't unlock");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join("lockout.json")).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn words() {
        assert_eq!(Refused::Busy(30).message(), "Too many tries. Wait a minute.");
        assert!(Refused::Locked(240).message().contains("4 minutes"));
    }
}

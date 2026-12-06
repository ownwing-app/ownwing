//! What OwnWing ID has handed out that outlives a request (tools/agent/design/sso.md): refresh-token
//! families and consents. `data/grants.json` and `data/consents.json` (mode 600).
//!
//! **Refresh tokens rotate** (OAuth 2.0 Security BCP §4.14). A token is `hrt_<family>_<secret>`;
//! only the secret's SHA-256 is kept. Each use returns a new token and the old one stops working.
//! The token just replaced is still taken for 30 seconds (a phone that lost the answer on a bad
//! network retries), which rotates again. Any other spent token of a family is **reuse**: someone
//! copied it. The whole family ends, and the caller ends its session and tells every app.
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::env::now_ms;
use crate::token::random_b64;
use crate::users::{sha256_hex, write_private};

const DAY_MS: u64 = 86_400_000;
/// How long the token just replaced is still accepted.
pub const GRACE_MS: u64 = 30_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub id: String,
    /// the application it was issued to
    pub client: String,
    pub sub: String,
    /// the session it belongs to: `b_<browser>` or `d_<device>`
    pub sid: String,
    pub auth_time: i64,
    pub amr: String,
    /// OIDC scopes granted ("openid", "offline_access", …)
    pub scope: Vec<String>,
    secret_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prev_hash: Option<String>,
    #[serde(default)]
    rotated_at: u64,
    /// how many times it has rotated
    #[serde(default)]
    pub generation: u32,
    pub created_at: u64,
    pub last_used_at: u64,
    pub idle_ms: u64,
    /// absolute end, whatever the use
    pub expires_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_why: Option<String>,
}

impl Family {
    fn live(&self, now: u64) -> bool {
        self.revoked_at.is_none() && now < self.expires_at && now < self.last_used_at + self.idle_ms
    }
}

/// What showing a refresh token did.
#[derive(Debug)]
pub enum Rotate {
    /// the family, and the new token to hand back
    Ok(Box<Family>, String),
    /// a spent token was shown again: the family is now revoked
    Reuse(Box<Family>),
    /// unknown, another client's, expired or revoked
    Invalid,
}

#[derive(Serialize, Deserialize, Default)]
struct GrantsFile {
    families: Vec<Family>,
}

pub struct Grants {
    file: PathBuf,
    lock: Mutex<()>,
}

/// `hrt_<family>_<secret>` → (family, secret).
fn parse(token: &str) -> Option<(&str, &str)> {
    let rest = token.strip_prefix("hrt_")?;
    let (id, secret) = rest.split_once('_')?;
    (id.len() == 12 && id.bytes().all(|b| b.is_ascii_alphanumeric()) && secret.len() >= 32).then_some((id, secret))
}

fn new_secret() -> String {
    random_b64(32)
}

impl Grants {
    pub fn new(dir: &str) -> Self {
        Grants { file: PathBuf::from(dir).join("grants.json"), lock: Mutex::new(()) }
    }

    fn load(&self) -> GrantsFile {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, f: &mut GrantsFile) -> anyhow::Result<()> {
        // forget the long gone: ended a month ago
        let now = now_ms();
        f.families.retain(|x| x.live(now) || x.revoked_at.unwrap_or(x.expires_at.min(x.last_used_at + x.idle_ms)) + 30 * DAY_MS > now);
        write_private(&self.file, &serde_json::to_string_pretty(f)?)
    }

    /// A new family for a session; returns it and its first token.
    #[allow(clippy::too_many_arguments)]
    pub fn create(&self, client: &str, sub: &str, sid: &str, auth_time: i64, amr: &str, scope: &[String], idle_days: u32, max_days: u32) -> anyhow::Result<(Family, String)> {
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        let mut id = random_b64(9).replace(['-', '_'], "x");
        while f.families.iter().any(|x| x.id == id) {
            id = random_b64(9).replace(['-', '_'], "x");
        }
        let secret = new_secret();
        let now = now_ms();
        let fam = Family {
            id: id.clone(),
            client: client.into(),
            sub: sub.into(),
            sid: sid.into(),
            auth_time,
            amr: amr.into(),
            scope: scope.to_vec(),
            secret_hash: sha256_hex(&secret),
            prev_hash: None,
            rotated_at: now,
            generation: 0,
            created_at: now,
            last_used_at: now,
            idle_ms: u64::from(idle_days) * DAY_MS,
            expires_at: now + u64::from(max_days) * DAY_MS,
            revoked_at: None,
            revoked_why: None,
        };
        f.families.push(fam.clone());
        self.save(&mut f)?;
        Ok((fam, format!("hrt_{id}_{secret}")))
    }

    /// Shows a refresh token on behalf of `client`: rotates it, or catches its reuse.
    pub fn rotate(&self, token: &str, client: &str) -> Rotate {
        let Some((id, secret)) = parse(token) else { return Rotate::Invalid };
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        let now = now_ms();
        let Some(fam) = f.families.iter_mut().find(|x| x.id == id) else { return Rotate::Invalid };
        if fam.client != client || !fam.live(now) {
            return Rotate::Invalid;
        }
        let h = sha256_hex(secret);
        let current = crate::session::ct_eq(&h, &fam.secret_hash);
        let retry = fam.prev_hash.as_deref().is_some_and(|p| crate::session::ct_eq(&h, p)) && now.saturating_sub(fam.rotated_at) <= GRACE_MS;
        if !current && !retry {
            fam.revoked_at = Some(now);
            fam.revoked_why = Some("reuse".into());
            let out = fam.clone();
            let _ = self.save(&mut f);
            return Rotate::Reuse(Box::new(out));
        }
        let next = new_secret();
        if current {
            // the one just shown stays good for the grace period; a retry keeps the first one's
            fam.prev_hash = Some(fam.secret_hash.clone());
            fam.rotated_at = now;
        }
        fam.secret_hash = sha256_hex(&next);
        fam.generation += 1;
        fam.last_used_at = now;
        let out = fam.clone();
        if self.save(&mut f).is_err() {
            return Rotate::Invalid;
        }
        Rotate::Ok(Box::new(out), format!("hrt_{id}_{next}"))
    }

    /// The live family a token belongs to, without using it (`/oauth/revoke`).
    pub fn family_of(&self, token: &str) -> Option<Family> {
        let (id, _) = parse(token)?;
        self.load().families.into_iter().find(|x| x.id == id)
    }

    fn revoke_where(&self, why: &str, pick: impl Fn(&Family) -> bool) -> Vec<Family> {
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        let now = now_ms();
        let mut out = vec![];
        for x in f.families.iter_mut().filter(|x| x.revoked_at.is_none() && pick(x)) {
            x.revoked_at = Some(now);
            x.revoked_why = Some(why.into());
            out.push(x.clone());
        }
        if !out.is_empty() {
            let _ = self.save(&mut f);
        }
        out
    }

    pub fn revoke(&self, id: &str, why: &str) -> bool {
        !self.revoke_where(why, |x| x.id == id).is_empty()
    }

    /// Every family of a session that ended.
    pub fn revoke_session(&self, sid: &str, why: &str) -> usize {
        self.revoke_where(why, |x| x.sid == sid).len()
    }

    /// Every family of a person.
    pub fn revoke_sub(&self, sub: &str, why: &str) -> usize {
        self.revoke_where(why, |x| x.sub == sub).len()
    }

    /// Whether a session has a live family (the phone has moved to refresh tokens).
    pub fn session_live(&self, sid: &str) -> bool {
        let now = now_ms();
        self.load().families.iter().any(|x| x.sid == sid && x.live(now))
    }
}

// --- consent -------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Given {
    sub: String,
    client: String,
    /// the app scopes they agreed to
    scopes: Vec<String>,
    at: u64,
}

/// What each person agreed an application may get (the consent stage, for applications marked
/// `explicit`). Asked again when the app would get more than they agreed to.
pub struct Consents {
    file: PathBuf,
    lock: Mutex<()>,
}

impl Consents {
    pub fn new(dir: &str) -> Self {
        Consents { file: PathBuf::from(dir).join("consents.json"), lock: Mutex::new(()) }
    }

    fn load(&self) -> Vec<Given> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn has(&self, sub: &str, client: &str, scopes: &[String]) -> bool {
        self.load().iter().any(|g| g.sub == sub && g.client == client && scopes.iter().all(|s| g.scopes.contains(s)))
    }

    pub fn give(&self, sub: &str, client: &str, scopes: &[String]) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        all.retain(|g| !(g.sub == sub && g.client == client));
        all.push(Given { sub: sub.into(), client: client.into(), scopes: scopes.to_vec(), at: now_ms() });
        write_private(&self.file, &serde_json::to_string_pretty(&all)?)
    }

    /// Forgets what a person agreed to (removed, or reset), so they are asked again.
    pub fn forget(&self, sub: &str) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        all.retain(|g| g.sub != sub);
        write_private(&self.file, &serde_json::to_string_pretty(&all)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> String {
        std::env::temp_dir().join(format!("hid-grants-{}", random_b64(6).replace(['-', '_'], "x"))).to_str().unwrap().to_string()
    }

    fn open() -> (Grants, String) {
        let d = dir();
        (Grants::new(&d), d)
    }

    #[test]
    fn rotation_hands_a_new_token_each_time() {
        let (g, d) = open();
        let (fam, t1) = g.create("ownwing-ios", "owner", "d_abc123", 100, "passcode", &["openid".into(), "offline_access".into()], 60, 180).unwrap();
        assert!(t1.starts_with(&format!("hrt_{}_", fam.id)));
        let Rotate::Ok(f2, t2) = g.rotate(&t1, "ownwing-ios") else { panic!("first use") };
        assert_eq!(f2.generation, 1);
        assert_ne!(t1, t2);
        let Rotate::Ok(f3, _t3) = g.rotate(&t2, "ownwing-ios") else { panic!("second use") };
        assert_eq!(f3.generation, 2);
        assert!(matches!(g.rotate(&t2, "photos"), Rotate::Invalid), "only its own client");
        assert!(matches!(g.rotate("hrt_nope", "ownwing-ios"), Rotate::Invalid));
        let raw = std::fs::read_to_string(std::path::Path::new(&d).join("grants.json")).unwrap();
        // the secret is everything after "hrt_<family>_" (base64url, so it may hold a '_' itself:
        // splitting on the last one left a fragment of a few characters that could appear by chance)
        let secret = t1.strip_prefix(&format!("hrt_{}_", fam.id)).unwrap();
        assert!(!raw.contains(secret), "only hashes are kept");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_lost_answer_may_be_retried_once_within_the_grace() {
        let (g, d) = open();
        let (_, t1) = g.create("ownwing-ios", "owner", "d_abc123", 100, "passcode", &[], 60, 180).unwrap();
        let Rotate::Ok(_, _lost) = g.rotate(&t1, "ownwing-ios") else { panic!() };
        // the phone never got `_lost` and shows t1 again within 30 s
        let Rotate::Ok(_, t3) = g.rotate(&t1, "ownwing-ios") else { panic!("a retry in the grace") };
        let Rotate::Ok(_, _t4) = g.rotate(&t3, "ownwing-ios") else { panic!("the retried one works") };
        // t1 is two rotations old now: no longer a retry
        assert!(matches!(g.rotate(&t1, "ownwing-ios"), Rotate::Reuse(_)));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn reuse_ends_the_family() {
        let (g, d) = open();
        let (fam, t1) = g.create("ownwing-ios", "u_abcdefgh23", "d_abc123", 100, "passcode", &[], 60, 180).unwrap();
        let Rotate::Ok(_, t2) = g.rotate(&t1, "ownwing-ios") else { panic!() };
        let Rotate::Ok(_, t3) = g.rotate(&t2, "ownwing-ios") else { panic!() };
        // t1 is spent and past the grace window (two rotations ago): a thief has it
        let Rotate::Reuse(f) = g.rotate(&t1, "ownwing-ios") else { panic!("reuse") };
        assert_eq!((f.id.as_str(), f.revoked_why.as_deref()), (fam.id.as_str(), Some("reuse")));
        assert!(matches!(g.rotate(&t3, "ownwing-ios"), Rotate::Invalid), "the rightful holder is out too");
        assert!(!g.session_live("d_abc123"));
        // a forged secret for a known family is reuse as well
        let (fam2, _) = g.create("ownwing-ios", "owner", "d_def456", 100, "passcode", &[], 60, 180).unwrap();
        assert!(matches!(g.rotate(&format!("hrt_{}_{}", fam2.id, "A".repeat(43)), "ownwing-ios"), Rotate::Reuse(_)));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn sessions_and_people_end_their_families() {
        let (g, d) = open();
        let (_, a) = g.create("ownwing-ios", "owner", "d_aaa111", 1, "passcode", &[], 60, 180).unwrap();
        let (_, b) = g.create("ownwing-ios", "owner", "d_bbb222", 1, "passcode", &[], 60, 180).unwrap();
        let (_, c) = g.create("photos", "u_abcdefgh23", "b_ccc333", 1, "passkey", &[], 1, 1).unwrap();
        assert!(g.session_live("d_aaa111"));
        assert_eq!(g.revoke_session("d_aaa111", "signout"), 1);
        assert!(matches!(g.rotate(&a, "ownwing-ios"), Rotate::Invalid));
        assert!(matches!(g.rotate(&b, "ownwing-ios"), Rotate::Ok(..)));
        assert_eq!(g.revoke_sub("u_abcdefgh23", "suspended"), 1);
        assert!(matches!(g.rotate(&c, "photos"), Rotate::Invalid));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn consent_covers_what_was_agreed() {
        let d = dir();
        let c = Consents::new(&d);
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(!c.has("owner", "files", &s(&["files"])));
        c.give("owner", "files", &s(&["files", "shared"])).unwrap();
        assert!(c.has("owner", "files", &s(&["files"])));
        assert!(!c.has("owner", "files", &s(&["files", "links"])), "more than agreed: ask again");
        assert!(!c.has("u_abcdefgh23", "files", &s(&["files"])));
        c.forget("owner").unwrap();
        assert!(!c.has("owner", "files", &s(&["files"])));
        let _ = std::fs::remove_dir_all(d);
    }
}

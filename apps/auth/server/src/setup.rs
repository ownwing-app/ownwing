//! The first start of a new OwnWing ID: nobody has an account and no passcode sits in any file. The
//! server prints a one-time setup link in its log (valid 15 minutes; `ownwing-id setup-link` makes a new
//! one); whoever opens it chooses the owner's name, username and passcode. Once the owner exists the
//! page is closed for good (the owner can't be removed, so it never reopens).
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::env::now_ms;
use crate::token::random_b64;

const MINUTES: u64 = 15;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    /// sha256 of the code (the code itself is only ever in the link)
    hash: String,
    expires_at: u64,
}

pub struct Setup {
    file: PathBuf,
}

impl Setup {
    pub fn new(dir: &str) -> Self {
        Setup { file: PathBuf::from(dir).join("setup.json") }
    }

    /// A new one-time code (the previous one stops working); returns it and when it expires.
    pub fn mint(&self) -> anyhow::Result<(String, u64)> {
        let code = random_b64(24);
        let p = Pending { hash: crate::users::sha256_hex(&code), expires_at: now_ms() + MINUTES * 60_000 };
        crate::users::write_private(&self.file, &serde_json::to_string(&p)?)?;
        Ok((code, p.expires_at))
    }

    /// Whether `code` is the current, unexpired one.
    pub fn check(&self, code: &str) -> bool {
        let Some(p) = std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str::<Pending>(&s).ok()) else { return false };
        p.expires_at > now_ms() && crate::session::ct_eq(&crate::users::sha256_hex(code), &p.hash)
    }

    pub fn clear(&self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_code_at_a_time() {
        let dir = std::env::temp_dir().join(format!("hid-setup-{}", random_b64(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Setup::new(dir.to_str().unwrap());
        assert!(!s.check("anything"), "nothing minted yet");
        let (a, exp) = s.mint().unwrap();
        assert!(exp > now_ms());
        assert!(s.check(&a) && !s.check("nope"));
        let (b, _) = s.mint().unwrap();
        assert!(!s.check(&a), "a new code replaces the old one");
        assert!(s.check(&b));
        s.clear();
        assert!(!s.check(&b));
        let _ = std::fs::remove_dir_all(dir);
    }
}

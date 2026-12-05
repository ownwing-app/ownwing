//! The signing key: 32 random bytes (base64url) in secrets/signing_key. `ownwing-id keygen` makes
//! one; `ownwing-id public-key` prints the public half for the apps' OWNWING_ID_PUBLIC_KEY.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::SigningKey;

use crate::env::secret;

pub fn load() -> anyhow::Result<SigningKey> {
    let s = secret("OWNWING_ID_SIGNING_KEY").ok_or_else(|| anyhow::anyhow!("OWNWING_ID_SIGNING_KEY(_FILE) is not set: run `ownwing-id keygen`"))?;
    let b: [u8; 32] = B64.decode(s.trim()).ok().and_then(|b| b.try_into().ok()).ok_or_else(|| anyhow::anyhow!("signing key must be 32 bytes, base64url"))?;
    Ok(SigningKey::from_bytes(&b))
}

pub fn generate() -> String {
    let mut b = [0u8; 32];
    rand::fill(&mut b);
    B64.encode(b)
}

pub fn public_b64(key: &SigningKey) -> String {
    B64.encode(key.verifying_key().as_bytes())
}

//! Face ID / Touch ID for OwnWing (passkeys bound to ownwing.example.com). Same code as the passkeys
//! other OwnWing servers keep for their own gates, minus the gates.
//!
//! The store `prefs/passkeys.json` keeps its exact shape (`{ userId, passkeys: [{ id, publicKey
//! (COSE, base64url), counter, transports?, name, synced, createdAt, lastUsedAt? }] }`) so the
//! passkeys enrolled under Next.js keep working. Options are emitted in the JSON shape
//! @simplewebauthn/browser expects. Verification follows WebAuthn L2 §7.1/§7.2: platform passkeys,
//! user verification required, attestation "none".
//!
//! Each passkey belongs to one person (`sub`, ADR 0006; older ones are the owner's), made with that
//! person's user handle (`users.rs`, `webauthnId`; the owner's is the store's `userId`). Signing in
//! needs no username: the passkey says whose it is.
use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Context, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ciborium::value::Value as Cbor;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::env::now_ms;
use crate::lang::t;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Passkey {
    pub id: String,
    pub public_key: String,
    pub counter: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transports: Option<Vec<String>>,
    pub name: String,
    pub synced: bool,
    pub created_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<u64>,
    /// the device it was made on (`browsers::KINDS`); older ones only have a name
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub device: Option<String>,
    /// every device that has signed in with it (a synced passkey reaches the iPhone, iPad and Mac)
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub used_on: Vec<UsedOn>,
    /// whose it is (`users.rs`)
    #[serde(default = "owner")]
    pub sub: String,
}

fn owner() -> String {
    crate::users::OWNER.to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsedOn {
    pub device: String,
    pub last_used_at: u64,
}

/// The device kind a passkey's name implies, for passkeys saved before kinds were kept.
fn kind_from_name(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("iphone") {
        "iphone"
    } else if n.contains("ipad") {
        "ipad"
    } else if n.contains("mac") {
        "mac"
    } else if n.contains("windows") {
        "windows"
    } else if n.contains("android") {
        "android"
    } else {
        "other"
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Store {
    user_id: String,
    passkeys: Vec<Passkey>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ceremony {
    Register,
    Signin,
}

/// The name a device shows next to its passkeys (the site is the issuer's host).
pub const RP_NAME: &str = "OwnWing";

pub struct Passkeys {
    file: PathBuf,
    origin: String,
    rp_id: String,
    rp_name: String,
    cache: Mutex<Option<Store>>,
    challenges: Mutex<HashMap<String, (Ceremony, u64)>>,
}

impl Passkeys {
    pub fn new(prefs_dir: &str, origin: &str, rp_name: &str) -> Self {
        let rp_id = origin.split("://").nth(1).unwrap_or(origin).split(['/', ':']).next().unwrap_or("").to_string();
        Passkeys {
            file: PathBuf::from(prefs_dir).join("passkeys.json"),
            origin: origin.trim_end_matches('/').to_string(),
            rp_id,
            rp_name: rp_name.to_string(),
            cache: Mutex::new(None),
            challenges: Mutex::new(HashMap::new()),
        }
    }

    fn load(&self) -> Store {
        let mut c = self.cache.lock().unwrap();
        if let Some(s) = c.as_ref() {
            return s.clone();
        }
        let parsed: Value = std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
        let user_id = parsed.get("userId").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| {
            let mut b = [0u8; 16];
            rand::fill(&mut b);
            B64.encode(b)
        });
        let passkeys = parsed.get("passkeys").and_then(|p| serde_json::from_value::<Vec<Passkey>>(p.clone()).ok()).unwrap_or_default();
        let s = Store { user_id, passkeys };
        *c = Some(s.clone());
        s
    }

    fn save(&self, store: Store) -> anyhow::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // write then rename, so a crash never leaves half a file
        let tmp = self.file.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
            f.write_all(serde_json::to_string_pretty(&store)?.as_bytes())?;
        }
        std::fs::rename(&tmp, &self.file)?;
        *self.cache.lock().unwrap() = Some(store);
        Ok(())
    }

    /// The user handle the owner's passkeys were made with (users.rs gives it to the owner).
    pub fn owner_user_id(&self) -> String {
        let s = self.load();
        if !self.file.exists() {
            // keep the generated handle, so the owner's first passkey uses the one users.json records
            let _ = self.save(s.clone());
        }
        s.user_id
    }

    /// This person's passkeys.
    pub fn list(&self, sub: &str) -> Value {
        Value::Array(
            self.load()
                .passkeys
                .iter()
                .filter(|p| p.sub == sub)
                .map(|p| {
                    let device = p.device.clone().unwrap_or_else(|| kind_from_name(&p.name).to_string());
                    let mut used: Vec<&UsedOn> = p.used_on.iter().collect();
                    used.sort_by_key(|u| std::cmp::Reverse(u.last_used_at));
                    let mut o = json!({ "id": p.id, "name": p.name, "synced": p.synced, "createdAt": p.created_at, "device": device, "usedOn": used });
                    if let Some(l) = p.last_used_at {
                        o["lastUsedAt"] = json!(l);
                    }
                    o
                })
                .collect(),
        )
    }

    /// Whether anyone has a passkey (the sign-in page then offers Face ID / Touch ID first).
    pub fn has_any(&self) -> bool {
        !self.load().passkeys.is_empty()
    }

    pub fn count(&self, sub: &str) -> usize {
        self.load().passkeys.iter().filter(|p| p.sub == sub).count()
    }

    /// Removes one of this person's passkeys, or all of them when no id is given. Returns how many
    /// they have left; someone else's passkey is never touched.
    pub fn remove(&self, sub: &str, id: Option<&str>) -> anyhow::Result<usize> {
        let mut s = self.load();
        let before = s.passkeys.len();
        match id {
            Some(id) => s.passkeys.retain(|p| !(p.sub == sub && p.id == id)),
            None => s.passkeys.retain(|p| p.sub != sub),
        }
        if id.is_some() {
            ensure!(s.passkeys.len() < before, t("err.no_such_passkey", "No such passkey.", &[]));
        }
        let left = s.passkeys.iter().filter(|p| p.sub == sub).count();
        self.save(s)?;
        Ok(left)
    }

    // --- challenges: single use, five minutes -------------------------------------------

    fn remember(&self, kind: Ceremony) -> String {
        let mut b = [0u8; 32];
        rand::fill(&mut b);
        let challenge = B64.encode(b);
        let now = now_ms();
        let mut c = self.challenges.lock().unwrap();
        c.retain(|_, (_, exp)| *exp >= now);
        if c.len() > 100 {
            c.clear();
        }
        c.insert(challenge.clone(), (kind, now + 5 * 60_000));
        challenge
    }

    fn consume(&self, challenge: &str, kind: Ceremony) -> bool {
        match self.challenges.lock().unwrap().remove(challenge) {
            Some((k, exp)) => k == kind && exp > now_ms(),
            None => false,
        }
    }

    fn descriptors<'a>(keys: impl Iterator<Item = &'a Passkey>) -> Value {
        Value::Array(
            keys.map(|p| {
                    let mut d = json!({ "id": p.id, "type": "public-key" });
                    if let Some(t) = &p.transports {
                        d["transports"] = json!(t);
                    }
                    d
            })
            .collect(),
        )
    }

    /// A new passkey for this person: `handle` is their WebAuthn user id, `username` and `name` what
    /// the device shows in its passkey list ("sam · OwnWing").
    pub fn registration_options(&self, sub: &str, handle: &str, username: &str, name: &str) -> Value {
        let s = self.load();
        let challenge = self.remember(Ceremony::Register);
        json!({
            "challenge": challenge,
            "rp": { "name": self.rp_name, "id": self.rp_id },
            "user": { "id": handle, "name": username, "displayName": name },
            // ES256 (every Apple passkey) and RS256 (Windows Hello)
            "pubKeyCredParams": [ { "alg": -7, "type": "public-key" }, { "alg": -257, "type": "public-key" } ],
            "timeout": 60000,
            "attestation": "none",
            // a device that already holds one (or got it through iCloud Keychain) is told so
            // (only this person's: another person's passkey on the same Mac must not block theirs)
            "excludeCredentials": Self::descriptors(s.passkeys.iter().filter(|p| p.sub == sub)),
            "authenticatorSelection": { "authenticatorAttachment": "platform", "residentKey": "required", "requireResidentKey": true, "userVerification": "required" },
            "extensions": { "credProps": true },
            "hints": [],
        })
    }

    /// A challenge for signing in, or for opening a gate (the terminal, the Mac screen, Remote).
    pub fn signin_options(&self, kind: Ceremony) -> Value {
        let s = self.load();
        let challenge = self.remember(kind);
        json!({
            "challenge": challenge,
            "rpId": self.rp_id,
            // naming the passkeys lets Safari go straight to Face ID instead of a picker
            "allowCredentials": Self::descriptors(s.passkeys.iter()),
            "timeout": 60000,
            "userVerification": "required",
        })
    }

    fn check_client_data(&self, b64: &str, want_type: &str, kind: Ceremony) -> anyhow::Result<Vec<u8>> {
        let raw = B64.decode(b64.trim_end_matches('=')).context("clientDataJSON")?;
        let cd: Value = serde_json::from_slice(&raw).context("clientDataJSON json")?;
        ensure!(cd.get("type").and_then(Value::as_str) == Some(want_type), "unexpected ceremony type");
        let challenge = cd.get("challenge").and_then(Value::as_str).ok_or_else(|| anyhow!("no challenge"))?;
        ensure!(self.consume(challenge.trim_end_matches('='), kind), "unknown or expired challenge");
        ensure!(cd.get("origin").and_then(Value::as_str) == Some(self.origin.as_str()), "unexpected origin");
        Ok(raw)
    }

    fn check_auth_data(&self, ad: &[u8]) -> anyhow::Result<(u8, u32)> {
        ensure!(ad.len() >= 37, "authenticator data too short");
        let rp_hash = Sha256::digest(self.rp_id.as_bytes());
        ensure!(ad[..32] == rp_hash[..], "unexpected RP ID");
        let flags = ad[32];
        ensure!(flags & 0x01 != 0, "user not present");
        ensure!(flags & 0x04 != 0, "user not verified");
        Ok((flags, u32::from_be_bytes([ad[33], ad[34], ad[35], ad[36]])))
    }

    /// POST /api/passkeys { response, name }: a passkey for `sub`, made on `device` (`browsers::KINDS`).
    pub fn register(&self, sub: &str, response: &Value, name: &str, device: &str) -> anyhow::Result<()> {
        let r = response.get("response").ok_or_else(|| anyhow!("no response"))?;
        self.check_client_data(r.get("clientDataJSON").and_then(Value::as_str).unwrap_or(""), "webauthn.create", Ceremony::Register)?;
        let att = B64.decode(r.get("attestationObject").and_then(Value::as_str).unwrap_or("").trim_end_matches('=')).context("attestationObject")?;
        let att: Cbor = ciborium::de::from_reader(att.as_slice()).context("attestation cbor")?;
        let auth_data = cbor_get(&att, "authData").and_then(|v| v.as_bytes().cloned()).ok_or_else(|| anyhow!("no authData"))?;
        let (flags, counter) = self.check_auth_data(&auth_data)?;
        ensure!(flags & 0x40 != 0, "no attested credential");
        ensure!(auth_data.len() >= 55, "attested data too short");
        let id_len = u16::from_be_bytes([auth_data[53], auth_data[54]]) as usize;
        ensure!(auth_data.len() >= 55 + id_len, "credential id truncated");
        let cred_id = &auth_data[55..55 + id_len];
        let rest = &auth_data[55 + id_len..];
        let mut cur = Cursor::new(rest);
        let key: Cbor = ciborium::de::from_reader(&mut cur).context("credential public key")?;
        let key_bytes = &rest[..cur.position() as usize];
        CoseKey::parse(&key)?; // only keys we can verify later
        let id = B64.encode(cred_id);
        ensure!(response.get("id").and_then(Value::as_str).map(|s| s.trim_end_matches('=')) == Some(id.as_str()), "credential id mismatch");
        let transports = r.get("transports").and_then(|t| serde_json::from_value::<Vec<String>>(t.clone()).ok());
        let mut s = self.load();
        let name: String = name.chars().take(40).collect();
        let pk = Passkey {
            id: id.clone(),
            public_key: B64.encode(key_bytes),
            counter: counter as u64,
            transports,
            name: if name.is_empty() { "Passkey".into() } else { name },
            synced: flags & 0x10 != 0,
            created_at: now_ms(),
            last_used_at: None,
            device: Some(device.to_string()),
            used_on: vec![],
            sub: sub.to_string(),
        };
        // credential ids are public (sign-in lists them), so an id that is someone else's is refused,
        // never replaced
        ensure!(!s.passkeys.iter().any(|p| p.id == id && p.sub != sub), "That passkey belongs to someone else.");
        s.passkeys.retain(|p| p.id != id);
        s.passkeys.push(pk);
        self.save(s)
    }

    /// Checks a sign-in assertion; updates the counter and last use, on `device`. Returns whose
    /// passkey it is and the user handle the authenticator sent (when it sent one).
    pub fn verify(&self, response: &Value, kind: Ceremony, device: &str) -> anyhow::Result<(String, Option<String>)> {
        let id = response.get("id").and_then(Value::as_str).ok_or_else(|| anyhow!("no id"))?.trim_end_matches('=');
        let mut s = self.load();
        let idx = s.passkeys.iter().position(|p| p.id == id).ok_or_else(|| anyhow!("unknown passkey"))?;
        let r = response.get("response").ok_or_else(|| anyhow!("no response"))?;
        let client_data = self.check_client_data(r.get("clientDataJSON").and_then(Value::as_str).unwrap_or(""), "webauthn.get", kind)?;
        let auth_data = B64.decode(r.get("authenticatorData").and_then(Value::as_str).unwrap_or("").trim_end_matches('=')).context("authenticatorData")?;
        let (_, counter) = self.check_auth_data(&auth_data)?;
        let sig = B64.decode(r.get("signature").and_then(Value::as_str).unwrap_or("").trim_end_matches('=')).context("signature")?;
        let key_bytes = B64.decode(&s.passkeys[idx].public_key).context("stored key")?;
        let key: Cbor = ciborium::de::from_reader(key_bytes.as_slice()).context("stored key cbor")?;
        let mut signed = auth_data.clone();
        signed.extend_from_slice(&Sha256::digest(&client_data));
        CoseKey::parse(&key)?.verify(&signed, &sig)?;
        let stored = s.passkeys[idx].counter;
        // a counter that doesn't move forward means a cloned authenticator (synced passkeys stay at 0)
        if (counter as u64 > 0 || stored > 0) && counter as u64 <= stored {
            bail!("counter did not increase");
        }
        let handle = r.get("userHandle").and_then(Value::as_str).filter(|h| !h.is_empty()).map(|h| h.trim_end_matches('=').to_string());
        let now = now_ms();
        let p = &mut s.passkeys[idx];
        p.counter = counter as u64;
        p.last_used_at = Some(now);
        match p.used_on.iter_mut().find(|u| u.device == device) {
            Some(u) => u.last_used_at = now,
            None => p.used_on.push(UsedOn { device: device.to_string(), last_used_at: now }),
        }
        let sub = p.sub.clone();
        self.save(s)?;
        Ok((sub, handle))
    }
}

fn cbor_get<'a>(map: &'a Cbor, key: &str) -> Option<&'a Cbor> {
    map.as_map()?.iter().find(|(k, _)| k.as_text() == Some(key)).map(|(_, v)| v)
}

fn cbor_int<'a>(map: &'a Cbor, key: i64) -> Option<&'a Cbor> {
    map.as_map()?.iter().find(|(k, _)| k.as_integer().map(i128::from) == Some(key as i128)).map(|(_, v)| v)
}

enum CoseKey {
    Es256(p256::ecdsa::VerifyingKey),
    Rs256(rsa::RsaPublicKey),
}

impl CoseKey {
    fn parse(key: &Cbor) -> anyhow::Result<CoseKey> {
        let kty = cbor_int(key, 1).and_then(Cbor::as_integer).map(i128::from).ok_or_else(|| anyhow!("no kty"))?;
        let alg = cbor_int(key, 3).and_then(Cbor::as_integer).map(i128::from);
        match (kty, alg) {
            (2, Some(-7) | None) => {
                let crv = cbor_int(key, -1).and_then(Cbor::as_integer).map(i128::from);
                ensure!(crv == Some(1), "only P-256 keys are supported");
                let x = cbor_int(key, -2).and_then(Cbor::as_bytes).ok_or_else(|| anyhow!("no x"))?;
                let y = cbor_int(key, -3).and_then(Cbor::as_bytes).ok_or_else(|| anyhow!("no y"))?;
                ensure!(x.len() == 32 && y.len() == 32, "bad P-256 point");
                let mut sec1 = vec![0x04];
                sec1.extend_from_slice(x);
                sec1.extend_from_slice(y);
                Ok(CoseKey::Es256(p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1).context("P-256 key")?))
            }
            (3, Some(-257) | None) => {
                let n = cbor_int(key, -1).and_then(Cbor::as_bytes).ok_or_else(|| anyhow!("no n"))?;
                let e = cbor_int(key, -2).and_then(Cbor::as_bytes).ok_or_else(|| anyhow!("no e"))?;
                Ok(CoseKey::Rs256(rsa::RsaPublicKey::new(rsa::BigUint::from_bytes_be(n), rsa::BigUint::from_bytes_be(e)).context("RSA key")?))
            }
            _ => bail!("unsupported key type {kty} / alg {alg:?}"),
        }
    }

    fn verify(&self, msg: &[u8], sig: &[u8]) -> anyhow::Result<()> {
        match self {
            CoseKey::Es256(k) => {
                use p256::ecdsa::signature::Verifier;
                let s = p256::ecdsa::Signature::from_der(sig).context("ES256 signature")?;
                k.verify(msg, &s).map_err(|_| anyhow!("bad signature"))
            }
            CoseKey::Rs256(k) => {
                use rsa::signature::Verifier;
                let vk = rsa::pkcs1v15::VerifyingKey::<Sha256>::new(k.clone());
                let s = rsa::pkcs1v15::Signature::try_from(sig).context("RS256 signature")?;
                vk.verify(msg, &s).map_err(|_| anyhow!("bad signature"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};

    /// A software authenticator: registers, then signs in, through the same JSON the browser sends.
    #[test]
    fn register_then_sign_in() {
        let dir = std::env::temp_dir().join(format!("pk-test-{}", now_ms()));
        let pk = Passkeys::new(dir.to_str().unwrap(), "https://ownwing.example.com", RP_NAME);
        let sk = SigningKey::random(&mut p256::elliptic_curve::rand_core::OsRng);
        let point = sk.verifying_key().to_encoded_point(false);
        let cose = Cbor::Map(vec![
            (Cbor::Integer(1.into()), Cbor::Integer(2.into())),
            (Cbor::Integer(3.into()), Cbor::Integer((-7).into())),
            (Cbor::Integer((-1).into()), Cbor::Integer(1.into())),
            (Cbor::Integer((-2).into()), Cbor::Bytes(point.x().unwrap().to_vec())),
            (Cbor::Integer((-3).into()), Cbor::Bytes(point.y().unwrap().to_vec())),
        ]);
        let mut cose_bytes = vec![];
        ciborium::ser::into_writer(&cose, &mut cose_bytes).unwrap();
        let cred_id = b"credential-0001".to_vec();
        let rp_hash = Sha256::digest(b"ownwing.example.com");

        // registration
        let opts = pk.registration_options("u_abcdefgh23", "sam-handle", "sam", "Sam");
        assert_eq!(opts["user"]["id"], "sam-handle");
        let challenge = opts["challenge"].as_str().unwrap();
        let cd = json!({ "type": "webauthn.create", "challenge": challenge, "origin": "https://ownwing.example.com" }).to_string();
        let mut ad = rp_hash.to_vec();
        ad.push(0x01 | 0x04 | 0x10 | 0x40);
        ad.extend_from_slice(&0u32.to_be_bytes());
        ad.extend_from_slice(&[0u8; 16]);
        ad.extend_from_slice(&(cred_id.len() as u16).to_be_bytes());
        ad.extend_from_slice(&cred_id);
        ad.extend_from_slice(&cose_bytes);
        let att = Cbor::Map(vec![
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
            (Cbor::Text("authData".into()), Cbor::Bytes(ad)),
        ]);
        let mut att_bytes = vec![];
        ciborium::ser::into_writer(&att, &mut att_bytes).unwrap();
        let reg = json!({ "id": B64.encode(&cred_id), "response": { "clientDataJSON": B64.encode(cd.as_bytes()), "attestationObject": B64.encode(&att_bytes), "transports": ["internal", "hybrid"] } });
        pk.register("u_abcdefgh23", &reg, "iPhone", "iphone").unwrap();
        assert!(pk.has_any());
        assert_eq!((pk.count("u_abcdefgh23"), pk.count("owner")), (1, 0));
        // the challenge was single use
        assert!(pk.register("u_abcdefgh23", &reg, "iPhone", "iphone").is_err());
        // the owner's new-passkey options don't exclude Sam's passkey
        assert_eq!(pk.registration_options("owner", "o", "alex", "Alex")["excludeCredentials"], json!([]));

        // sign in
        let opts = pk.signin_options(Ceremony::Signin);
        let challenge = opts["challenge"].as_str().unwrap();
        let cd = json!({ "type": "webauthn.get", "challenge": challenge, "origin": "https://ownwing.example.com" }).to_string();
        let mut ad = rp_hash.to_vec();
        ad.push(0x01 | 0x04);
        ad.extend_from_slice(&0u32.to_be_bytes());
        let mut msg = ad.clone();
        msg.extend_from_slice(&Sha256::digest(cd.as_bytes()));
        let sig: p256::ecdsa::Signature = sk.sign(&msg);
        let assertion = json!({ "id": B64.encode(&cred_id), "response": { "clientDataJSON": B64.encode(cd.as_bytes()), "authenticatorData": B64.encode(&ad), "signature": B64.encode(sig.to_der().as_bytes()) } });
        assert_eq!(pk.verify(&assertion, Ceremony::Signin, "mac").unwrap(), ("u_abcdefgh23".to_string(), None));
        // replay fails (challenge consumed); a gate challenge can't be used to sign in
        assert!(pk.verify(&assertion, Ceremony::Signin, "mac").is_err());
        // made on the iPhone, used on the Mac (synced)
        let l = pk.list("u_abcdefgh23");
        assert_eq!(l[0]["device"], "iphone");
        assert_eq!(pk.list("owner"), json!([]), "nobody sees another person's passkeys");
        assert_eq!(l[0]["usedOn"][0]["device"], "mac");
        // wrong origin fails
        let o = pk.signin_options(Ceremony::Signin);
        let bad = json!({ "type": "webauthn.get", "challenge": o["challenge"], "origin": "https://evil.example" }).to_string();
        let a3 = json!({ "id": B64.encode(&cred_id), "response": { "clientDataJSON": B64.encode(bad.as_bytes()), "authenticatorData": B64.encode(&ad), "signature": B64.encode(sig.to_der().as_bytes()) } });
        assert!(pk.verify(&a3, Ceremony::Signin, "mac").is_err());
        // the file keeps the Next.js shape
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("passkeys.json")).unwrap()).unwrap();
        assert!(saved["userId"].is_string());
        assert_eq!(saved["passkeys"][0]["synced"], json!(true));
        assert_eq!(saved["passkeys"][0]["transports"], json!(["internal", "hybrid"]));
        assert!(saved["passkeys"][0]["lastUsedAt"].is_number());
        // someone else can't remove it; Sam can
        assert!(pk.remove("owner", Some(&B64.encode(&cred_id))).is_err());
        assert_eq!(pk.remove("u_abcdefgh23", Some(&B64.encode(&cred_id))).unwrap(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn passkeys_from_before_people_are_the_owners() {
        let dir = std::env::temp_dir().join(format!("pk-old-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("passkeys.json"), r#"{"userId":"old-handle","passkeys":[{"id":"cred1","publicKey":"x","counter":0,"name":"Mac","synced":true,"createdAt":1}]}"#).unwrap();
        let pk = Passkeys::new(dir.to_str().unwrap(), "https://ownwing.example.com", RP_NAME);
        assert_eq!(pk.owner_user_id(), "old-handle");
        assert_eq!(pk.count("owner"), 1);
        assert_eq!(pk.list("owner")[0]["id"], "cred1");
        let _ = std::fs::remove_dir_all(dir);
    }
}

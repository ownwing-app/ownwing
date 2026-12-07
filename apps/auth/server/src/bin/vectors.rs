#![allow(dead_code)]
//! `cargo run --bin vectors > ../../../packages/contracts/auth/vectors.json`: deterministic test vectors
//! for every OwnWing token verifier. Fixed key (NOT the real one), fixed times.
#[path = "../token.rs"]
mod token;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ed25519_dalek::SigningKey;
use serde_json::json;
use token::{Act, Claims, Event, sign, sign_event};

fn main() {
    let key = SigningKey::from_bytes(&[7u8; 32]);
    let other = SigningKey::from_bytes(&[9u8; 32]);
    let iss = "https://ownwing.example.com";
    let t0 = 1_795_564_800i64;
    // the owner: who the person is and what they may do in this one app
    let base = |aud: &str, nonce: Option<&str>, amr: &str| Claims {
        iss: iss.into(), sub: "owner".into(), aud: aud.into(), iat: t0, exp: t0 + 60, jti: "dGVzdC1qdGktMDAwMQ".into(),
        auth_time: t0 - 10, amr: vec![amr.into()], nonce: nonce.map(str::to_string),
        name: Some("Alex".into()), usr: Some("alex".into()), kind: Some("admin".into()), scope: Some("library purge links shared".into()),
        theme: None, locale: None, sid: Some("b_abc123XYZ".into()), acr: None, act: None, access: None,
    };
    // another person
    let member = |c: Claims| Claims {
        sub: "u_abcdefgh23".into(), name: Some("Sara".into()), usr: Some("sara".into()), kind: Some("member".into()),
        scope: Some("library shared".into()), ..c
    };
    let web = base("photos", Some("state-abc"), "passkey");
    let dev = Claims { exp: t0 + 300, scope: Some("files share links shared".into()), sid: Some("d_phone123".into()), ..base("files", None, "device") };
    let mut cases = vec![];
    let mut push = |name: &str, token: String, audience: &str, nonce: Option<&str>, now: i64, valid: bool| {
        cases.push(json!({ "name": name, "token": token, "audience": audience, "nonce": nonce, "now": now, "valid": valid }));
    };
    push("web token, right nonce", sign(&key, &web), "photos", Some("state-abc"), t0 + 5, true);
    push("device token", sign(&key, &dev), "files", None, t0 + 5, true);
    push("wrong audience", sign(&key, &web), "files", Some("state-abc"), t0 + 5, false);
    push("wrong nonce", sign(&key, &web), "photos", Some("state-xyz"), t0 + 5, false);
    push("web token used as device token", sign(&key, &web), "photos", None, t0 + 5, false);
    push("device amr in the web flow", sign(&key, &Claims { amr: vec!["device".into()], ..web.clone() }), "photos", Some("state-abc"), t0 + 5, false);
    push("device token where a nonce is expected", sign(&key, &dev), "files", Some("state-abc"), t0 + 5, false);
    push("expired", sign(&key, &web), "photos", Some("state-abc"), t0 + 60, false);
    push("issued in the future", sign(&key, &web), "photos", Some("state-abc"), t0 - 61, false);
    push("signed by another key", sign(&other, &web), "photos", Some("state-abc"), t0 + 5, false);
    push("lifetime too long", sign(&key, &Claims { exp: t0 + 301, ..web.clone() }), "photos", Some("state-abc"), t0 + 5, false);
    push("wrong issuer", sign(&key, &Claims { iss: "https://evil.example.com".into(), ..web.clone() }), "photos", Some("state-abc"), t0 + 5, false);
    push("wrong subject", sign(&key, &Claims { sub: "someone".into(), ..web.clone() }), "photos", Some("state-abc"), t0 + 5, false);
    push("owner without scope", sign(&key, &Claims { scope: None, ..web.clone() }), "photos", Some("state-abc"), t0 + 5, false);
    push("step-up token (acr, fresh auth_time)", sign(&key, &Claims { acr: Some("bio".into()), auth_time: t0, exp: t0 + 60, ..dev.clone() }), "files", None, t0 + 5, true);
    push("member, web", sign(&key, &member(web.clone())), "photos", Some("state-abc"), t0 + 5, true);
    push("member with a theme", sign(&key, &Claims { theme: Some("dark".into()), ..member(web.clone()) }), "photos", Some("state-abc"), t0 + 5, true);
    push("member, device", sign(&key, &member(Claims { aud: "photos".into(), ..dev.clone() })), "photos", None, t0 + 5, true);
    push("member without scope", sign(&key, &Claims { scope: None, ..member(web.clone()) }), "photos", Some("state-abc"), t0 + 5, false);
    push("empty scope", sign(&key, &Claims { scope: Some("".into()), ..member(web.clone()) }), "photos", Some("state-abc"), t0 + 5, false);
    push("malformed scope", sign(&key, &Claims { scope: Some("library  Shared".into()), ..member(web.clone()) }), "photos", Some("state-abc"), t0 + 5, false);
    push("malformed subject", sign(&key, &Claims { sub: "u_ABCDEFGH23".into(), ..member(web.clone()) }), "photos", Some("state-abc"), t0 + 5, false);
    // a coding agent's token, from the MCP gateway's token exchange: a device token naming the agent
    let agent = Claims { exp: t0 + 120, sid: Some("a_ag_k2m4p6r8t2v4x6z2".into()), act: Some(Act { sub: "agent:ag_k2m4p6r8t2v4x6z2".into(), name: Some("Claude Code".into()) }), access: Some("read".into()), ..dev.clone() };
    push("agent token (act, access)", sign(&key, &agent), "files", None, t0 + 5, true);
    push("agent token where a nonce is expected", sign(&key, &agent), "files", Some("state-abc"), t0 + 5, false);
    let event = Event { iss: iss.into(), sub: "u_abcdefgh23".into(), aud: "photos".into(), iat: t0, exp: t0 + 300, jti: "dGVzdC1qdGktMDAwMg".into(), evt: "revoke".into(), theme: None, locale: None, sid: None };
    // an event dressed up with sign-in fields must still never sign anyone in
    let mut dressed = serde_json::to_value(&member(web.clone())).unwrap();
    dressed["evt"] = json!("revoke");
    let dressed = {
        let h = B64.encode(json!({ "alg": "EdDSA", "typ": "JWT", "kid": token::kid(&key.verifying_key()) }).to_string());
        let p = B64.encode(dressed.to_string());
        use ed25519_dalek::Signer;
        let sig = key.sign(format!("{h}.{p}").as_bytes());
        format!("{h}.{p}.{}", B64.encode(sig.to_bytes()))
    };
    push("event used to sign in (device)", sign_event(&key, &event), "photos", None, t0 + 5, false);
    push("event used to sign in (web)", sign_event(&key, &event), "photos", Some("state-abc"), t0 + 5, false);
    push("sign-in token carrying evt", dressed.clone(), "photos", Some("state-abc"), t0 + 5, false);
    let good = sign(&key, &web);
    let mut parts: Vec<String> = good.split('.').map(str::to_string).collect();
    let mut payload: serde_json::Value = serde_json::from_slice(&B64.decode(&parts[1]).unwrap()).unwrap();
    payload["aud"] = json!("files");
    parts[1] = B64.encode(payload.to_string());
    push("payload changed after signing", parts.join("."), "files", Some("state-abc"), t0 + 5, false);
    let none_alg = format!("{}.{}.", B64.encode(r#"{"alg":"none","typ":"JWT"}"#), good.split('.').nth(1).unwrap());
    push("alg none", none_alg, "photos", Some("state-abc"), t0 + 5, false);
    let mut events = vec![];
    let mut ev = |name: &str, token: String, audience: &str, now: i64, valid: bool| {
        events.push(json!({ "name": name, "token": token, "audience": audience, "now": now, "valid": valid }));
    };
    ev("revoke", sign_event(&key, &event), "photos", t0 + 5, true);
    ev("prefs (light or dark)", sign_event(&key, &Event { evt: "prefs".into(), theme: Some("dark".into()), ..event.clone() }), "photos", t0 + 5, true);
    ev("wrong audience", sign_event(&key, &event), "files", t0 + 5, false);
    ev("expired", sign_event(&key, &event), "photos", t0 + 300, false);
    ev("lifetime too long", sign_event(&key, &Event { exp: t0 + 301, ..event.clone() }), "photos", t0 + 5, false);
    ev("signed by another key", sign_event(&other, &event), "photos", t0 + 5, false);
    ev("wrong issuer", sign_event(&key, &Event { iss: "https://evil.example.com".into(), ..event.clone() }), "photos", t0 + 5, false);
    ev("a sign-in token is not an event", sign(&key, &member(web.clone())), "photos", t0 + 5, false);
    let out = json!({
        "comment": "OwnWing test vectors (packages/contracts/auth/README.md). Fixed test key, never used in production. `cases` are sign-in tokens, `events` are event tokens.",
        "issuer": iss,
        "publicKey": B64.encode(key.verifying_key().as_bytes()),
        "cases": cases,
        "events": events,
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}

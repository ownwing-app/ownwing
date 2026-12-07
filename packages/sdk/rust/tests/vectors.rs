//! packages/contracts/auth/vectors.json: every implementation runs them (packages/contracts/auth/README.md).
use ownwing::agent::verify_agent_token;
use ownwing::token::{OwnWingEvent, MemorySpent, parse_key, theme_of, verify_event, verify_token};

fn vectors() -> serde_json::Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/auth/vectors.json");
    serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}

#[test]
fn sign_in_tokens() {
    let v = vectors();
    let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
    let issuer = v["issuer"].as_str().unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    for c in cases {
        let (name, want) = (c["name"].as_str().unwrap(), c["valid"].as_bool().unwrap());
        let (tok, aud, now) = (c["token"].as_str().unwrap(), c["audience"].as_str().unwrap(), c["now"].as_i64().unwrap());
        let got = verify_token(&key, issuer, aud, tok, c["nonce"].as_str(), now, &MemorySpent::default());
        if want && agents(tok) {
            // the vectors check steps 1–5; an agent's token that passes them is for its MCP server alone
            assert_eq!(got.unwrap_err(), "a coding agent's token can't sign anyone in", "{name}");
            assert!(verify_agent_token(&key, issuer, aud, tok, now).is_ok(), "{name}");
        } else {
            assert_eq!(got.is_ok(), want, "{name}: {got:?}");
        }
    }
}

/// A coding agent's token (the MCP gateway's exchange): it carries `act`.
fn agents(token: &str) -> bool {
    use base64::Engine;
    let p = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token.split('.').nth(1).unwrap()).unwrap();
    serde_json::from_slice::<serde_json::Value>(&p).unwrap().get("act").is_some()
}

#[test]
fn events() {
    let v = vectors();
    let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
    let issuer = v["issuer"].as_str().unwrap();
    for c in v["events"].as_array().unwrap() {
        let (name, want) = (c["name"].as_str().unwrap(), c["valid"].as_bool().unwrap());
        let spent = MemorySpent::default();
        let (tok, aud, now) = (c["token"].as_str().unwrap(), c["audience"].as_str().unwrap(), c["now"].as_i64().unwrap());
        let got = verify_event(&key, issuer, aud, tok, now, &spent);
        assert_eq!(got.is_ok(), want, "{name}: {got:?}");
        if let Ok(e) = got {
            match name {
                "revoke" => assert_eq!(e.action(), OwnWingEvent::Revoke { sub: "u_abcdefgh23".into() }),
                n if n.starts_with("prefs") => assert_eq!(e.action(), OwnWingEvent::Prefs { sub: "u_abcdefgh23".into(), theme: "dark", locale: None }),
                n => panic!("{n}: a valid event the test doesn't know"),
            }
            assert_eq!(verify_event(&key, issuer, aud, tok, now, &spent).unwrap_err(), "event already used");
        }
    }
}

#[test]
fn single_use_scopes_theme_and_step_up() {
    let v = vectors();
    let key = parse_key(v["publicKey"].as_str().unwrap()).unwrap();
    let issuer = v["issuer"].as_str().unwrap();
    let find = |n: &str| v["cases"].as_array().unwrap().iter().find(|c| c["name"] == n).unwrap().clone();
    let run = |c: &serde_json::Value, spent: &MemorySpent| verify_token(&key, issuer, c["audience"].as_str().unwrap(), c["token"].as_str().unwrap(), c["nonce"].as_str(), c["now"].as_i64().unwrap(), spent);

    let spent = MemorySpent::default();
    let web = find("web token, right nonce");
    assert!(run(&web, &spent).is_ok());
    assert_eq!(run(&web, &spent).unwrap_err(), "token was already used");

    let themed = run(&find("member with a theme"), &MemorySpent::default()).unwrap();
    assert_eq!(theme_of(themed.theme.as_deref()), "dark");
    assert!(themed.has_scope("library") && !themed.has_scope("purge"));
    assert_eq!((theme_of(None), theme_of(Some("sepia"))), ("system", "system"));

    let step = find("step-up token (acr, fresh auth_time)");
    let c = run(&step, &MemorySpent::default()).unwrap();
    assert!(c.is_fresh_step_up(step["now"].as_i64().unwrap(), false));
    assert!(!c.is_fresh_step_up(c.auth_time + 61, false));
    let device = run(&find("device token"), &MemorySpent::default()).unwrap();
    assert!(!device.is_fresh_step_up(device.iat, false), "no acr, never fresh");

    assert!(parse_key("6kpsY-KcUgq-9VB7Ey7F-ZVHdq6-vnuSQh7qaRRG0iw=").is_none(), "padding is refused");
}

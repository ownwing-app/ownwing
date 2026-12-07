//! The web sign-in against a fake OwnWing token endpoint.
#![cfg(feature = "redeem")]
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signer, SigningKey};
use ownwing::signin::{Config, Fresh, Pending, Refused, SignIn, safe_next};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

const ISSUER: &str = "https://ownwing.example.com";

fn sign(key: &SigningKey, claims: serde_json::Value) -> String {
    let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT","kid":"test"}"#);
    let p = B64.encode(serde_json::to_vec(&claims).unwrap());
    let s = B64.encode(key.sign(format!("{h}.{p}").as_bytes()).to_bytes());
    format!("{h}.{p}.{s}")
}

/// A one-request token endpoint: checks the form like OwnWing, answers an ID token for `nonce`.
fn fake_endpoint(key: SigningKey, challenge: String, nonce: String, now: i64) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut r = BufReader::new(stream.try_clone().unwrap());
        let mut len = 0;
        loop {
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            if line == "\r\n" {
                break;
            }
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        let form: std::collections::HashMap<String, String> = String::from_utf8(body).unwrap().split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.into(), v.replace("%3A", ":").replace("%2F", "/"))).collect();
        let pkce_ok = B64.encode(Sha256::digest(form["code_verifier"].as_bytes())) == challenge;
        let (status, answer) = if form["grant_type"] == "authorization_code" && form["code"] == "hac_good" && form["client_id"] == "pomodoro" && form["redirect_uri"] == "https://pomodoro.example.com/auth/callback" && pkce_ok {
            let t = sign(&key, serde_json::json!({"iss": ISSUER, "sub": "u_abcdefgh23", "aud": "pomodoro", "iat": now, "exp": now + 60, "jti": "j1", "auth_time": now - 5, "amr": ["passkey"], "nonce": nonce, "usr": "sam", "scope": "view edit"}));
            (200, serde_json::json!({"access_token": "hat_x", "token_type": "Bearer", "id_token": t}))
        } else {
            (400, serde_json::json!({"error": "invalid_grant", "error_description": "no"}))
        };
        let body = answer.to_string();
        let mut w = stream;
        write!(w, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    format!("http://{addr}/oauth/token")
}

fn setup(key: &SigningKey, token_url: &str) -> SignIn {
    let public = B64.encode(key.verifying_key().to_bytes());
    let vars = |k: &str| match k {
        "OWNWING_ID_ISSUER" => Some(ISSUER.to_string()),
        "OWNWING_ID_PUBLIC_KEY" => Some(public.clone()),
        "OWNWING_ID_TOKEN_URL" => Some(token_url.to_string()),
        _ => None,
    };
    SignIn::new(Config::from_vars("pomodoro", "https://pomodoro.example.com/", vars))
}

#[test]
fn code_pkce_and_the_id_token() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let now = 1_800_000_000;
    let p = Pending::new("/shared?x=1");
    let url = fake_endpoint(key.clone(), p.challenge(), p.nonce.clone(), now);
    let s = setup(&key, &url);
    let authorize = s.authorize_url(&p, &Fresh::default());
    assert!(authorize.starts_with("https://ownwing.example.com/oauth/authorize?response_type=code&client_id=pomodoro&redirect_uri=https%3A%2F%2Fpomodoro.example.com%2Fauth%2Fcallback&scope=openid%20profile&state="));
    assert!(authorize.ends_with(&format!("&code_challenge={}&code_challenge_method=S256", p.challenge())));

    // the cookie round trip, then the callback
    let back = Pending::from_cookie(&p.cookie_value()).unwrap();
    assert!(back.same_state(Some(&p.state)) && !back.same_state(Some("other")) && !back.same_state(None));
    let c = s.finish("hac_good", &back, now + 1).unwrap();
    assert_eq!((c.sub.as_str(), c.usr.as_deref(), c.scopes()), ("u_abcdefgh23", Some("sam"), vec!["view", "edit"]));
    assert_eq!(back.next, "/shared?x=1");
}

#[test]
fn refusals() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let now = 1_800_000_000;
    // a bad code
    let p = Pending::new("/");
    let s = setup(&key, &fake_endpoint(key.clone(), p.challenge(), p.nonce.clone(), now));
    assert_eq!(s.finish("hac_bad", &p, now), Err(Refused::Refused("invalid_grant no".into())));
    // an ID token for another sign-in's nonce
    let other = Pending::new("/");
    let s = setup(&key, &fake_endpoint(key.clone(), p.challenge(), other.nonce.clone(), now));
    assert!(matches!(s.finish("hac_good", &p, now), Err(Refused::Refused(e)) if e.contains("nonce")));
    // OwnWing down
    assert!(matches!(setup(&key, "http://127.0.0.1:9/oauth/token").finish("hac_good", &p, now), Err(Refused::Unreachable(_))));
    // no key: fail closed
    let off = SignIn::new(Config::from_vars("pomodoro", "https://pomodoro.example.com", |_| None));
    assert_eq!(off.finish("hac_good", &p, now), Err(Refused::NotConfigured));
    assert_eq!(off.logout_url(), "https://ownwing.ownwing.localhost/oauth/logout?client_id=pomodoro&post_logout_redirect_uri=https%3A%2F%2Fpomodoro.example.com%2F");
}

#[test]
fn pkce_cookie_and_next() {
    // RFC 7636 appendix B
    let p = Pending { state: "s".into(), nonce: "n".into(), verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(), next: "/x".into() };
    assert_eq!(p.challenge(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    assert_eq!(Pending::from_cookie("abcdefgh.Lw"), None);
    assert_eq!(Pending::from_cookie("s.n.short.Lw"), None);
    assert_eq!(["/a", "//evil.com", "/\\evil", "https://evil.com", "/a b"].map(|n| safe_next(Some(n))), ["/a", "/", "/", "/", "/"]);
    assert_eq!(Fresh::of(Some("login"), Some("60")), Fresh { prompt: Some("login"), max_age: Some(60) });
    assert_eq!(Fresh::of(Some("select_account"), Some("-1")), Fresh::default());
}

//! OwnWing end to end over HTTP (tools/agent/design/sso.md): the OIDC code flow with PKCE, refresh
//! rotation and reuse, token exchange, sessions ending their tokens, sign-out, consent, the
//! applications registry, the lockout, two-step codes, step-up and protected sites.
use base64::Engine;
use reqwest::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::flows_test::{CHALLENGE, T, VERIFIER, cookie_of};

const STATE: &str = "state-abc123";

fn challenge_of(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

impl T {
    async fn signin(&self, username: &str, passcode: &str) -> String {
        let (s, v, c) = self.browser_signin(None, username, passcode).await;
        assert_eq!(s, 200, "sign in {username}: {v}");
        c.unwrap()
    }

    /// `GET /oauth/authorize` for `app` with PKCE; the Location it answers.
    async fn oauth_authorize(&self, cookie: Option<&str>, app: &str, extra: &str) -> (StatusCode, String) {
        let redirect = urlencoding::encode(&crate::flows_test::callback(app)).into_owned();
        let url = format!("{}/oauth/authorize?response_type=code&client_id={app}&redirect_uri={redirect}&scope=openid%20profile&state={STATE}&nonce={STATE}&code_challenge={CHALLENGE}&code_challenge_method=S256{extra}", self.base);
        let mut r = self.http.get(url);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        let r = r.send().await.unwrap();
        (r.status(), r.headers().get("location").map(|l| l.to_str().unwrap().to_string()).unwrap_or_default())
    }
}

fn param(loc: &str, name: &str) -> Option<String> {
    let q = loc.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix(&format!("{name}="))).map(|v| urlencoding::decode(v).unwrap().into_owned())
}

#[tokio::test]
async fn code_flow_with_pkce() {
    let t = T::new().await;
    let d = t.get("/.well-known/openid-configuration", None).await.1;
    assert_eq!(d["issuer"], "https://ownwing.example.com");
    assert_eq!(d["token_endpoint"], "https://ownwing.example.com/oauth/token");
    assert_eq!(d["code_challenge_methods_supported"], json!(["S256"]));
    assert_eq!(d["id_token_signing_alg_values_supported"], json!(["EdDSA"]));

    // not signed in: to the sign-in page, then back here; prompt=none says so instead
    let (_, loc) = t.oauth_authorize(None, "photos", "").await;
    assert!(loc.starts_with("/signin?return=%2Foauth%2Fauthorize%3F"), "{loc}");
    let (_, loc) = t.oauth_authorize(None, "photos", "&prompt=none").await;
    assert!(loc.starts_with("https://photos.example.com/auth/callback?error=login_required"), "{loc}");
    assert_eq!(param(&loc, "state").as_deref(), Some(STATE));

    let owner = t.signin("owner", "owner-passcode-1").await;
    // an address that isn't the app's exactly: a page, never a redirect
    let r = t.http.get(format!("{}/oauth/authorize?response_type=code&client_id=photos&redirect_uri=https%3A%2F%2Fphotos.example.com%2Fauth%2Fcallback%2F&state={STATE}&code_challenge={CHALLENGE}&code_challenge_method=S256&scope=openid", t.base)).header("cookie", &owner).send().await.unwrap();
    assert_eq!((r.status(), r.headers().get("location").is_none()), (StatusCode::BAD_REQUEST, true));
    // PKCE is required
    let redirect = urlencoding::encode("https://photos.example.com/auth/callback").into_owned();
    let r = t.http.get(format!("{}/oauth/authorize?response_type=code&client_id=photos&redirect_uri={redirect}&state={STATE}&scope=openid", t.base)).header("cookie", &owner).send().await.unwrap();
    assert_eq!(param(r.headers()["location"].to_str().unwrap(), "error").as_deref(), Some("invalid_request"));

    // signed in: straight back with a code (and the issuer, RFC 9207)
    let (s, loc) = t.oauth_authorize(Some(&owner), "photos", "").await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    assert!(loc.starts_with("https://photos.example.com/auth/callback?code=hac_"), "{loc}");
    assert_eq!(param(&loc, "iss").as_deref(), Some("https://ownwing.example.com"));
    let code = param(&loc, "code").unwrap();
    let cb = "https://photos.example.com/auth/callback";

    // the wrong verifier: refused
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "photos"), ("code", &code), ("redirect_uri", cb), ("code_verifier", &"x".repeat(43))]).await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_grant")));
    // (that spent the code: codes are single use whatever happens)
    let (_, loc) = t.oauth_authorize(Some(&owner), "photos", "").await;
    let code = param(&loc, "code").unwrap();
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "photos"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["token_type"], "Bearer");
    assert!(v.get("refresh_token").is_none(), "web apps get no refresh token");
    // the ID token is an OwnWing token: the app's verifier, its nonce
    let c = t.check(v["id_token"].as_str().unwrap(), "photos", Some(STATE));
    assert_eq!((c.sub.as_str(), c.scope.as_deref()), ("owner", Some("library purge links shared")));
    assert!(c.sid.as_deref().is_some_and(|s| s.starts_with("b_")));
    let access = v["access_token"].as_str().unwrap().to_string();
    let (s, ui) = t.bearer(reqwest::Method::GET, "/oauth/userinfo", &access, None).await;
    assert_eq!((s, ui["preferred_username"].as_str()), (StatusCode::OK, Some("owner")));
    // shown again: refused, and what it gave ends
    let (s, _) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "photos"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 400);
    assert_eq!(t.bearer(reqwest::Method::GET, "/oauth/userinfo", &access, None).await.0, 401);
    // another app can't redeem it
    let (_, loc) = t.oauth_authorize(Some(&owner), "photos", "").await;
    let code = param(&loc, "code").unwrap();
    let (s, _) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "sample-notes"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 400);
    assert_eq!(challenge_of(VERIFIER), CHALLENGE);

    // signing out of OwnWing ends what the session gave
    let (_, loc) = t.oauth_authorize(Some(&owner), "photos", "").await;
    let code = param(&loc, "code").unwrap();
    let (_, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "photos"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).await;
    let access = v["access_token"].as_str().unwrap().to_string();
    let r = t.http.get(format!("{}/oauth/logout?client_id=photos&post_logout_redirect_uri={}&state=bye-bye-1", t.base, urlencoding::encode("https://photos.example.com"))).header("cookie", &owner).send().await.unwrap();
    assert_eq!(r.headers()["location"], "https://photos.example.com?state=bye-bye-1");
    assert_eq!(t.get("/api/me", Some(&owner)).await.1["data"]["signedIn"], false);
    assert_eq!(t.bearer(reqwest::Method::GET, "/oauth/userinfo", &access, None).await.0, 401);
    // only a registered sign-out address
    let r = t.http.get(format!("{}/oauth/logout?client_id=photos&post_logout_redirect_uri={}", t.base, urlencoding::encode("https://evil.test/"))).send().await.unwrap();
    assert_eq!(r.headers()["location"], "/signin");
}

#[tokio::test]
async fn access_policies_consent_and_the_registry() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    // a member without Sample Notes is sent to "not your app"
    let (s, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    assert_eq!(s, 200);
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    let r = t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
    let sam = cookie_of(&r, "ow_session").unwrap();
    assert_eq!(t.oauth_authorize(Some(&sam), "sample-notes", "").await.1, "/denied?app=sample-notes&why=noaccess");

    // explicit consent: asked once, then remembered
    let (s, v) = t.send(reqwest::Method::PATCH, "/api/admin/apps/photos", Some(&owner), Some(json!({ "consent": "explicit" }))).await;
    assert_eq!((s, v["data"]["app"]["consent"].as_str()), (StatusCode::OK, Some("explicit")), "{v}");
    let (_, loc) = t.oauth_authorize(Some(&sam), "photos", "").await;
    assert!(loc.starts_with("/consent?client=photos&return=%2Foauth%2Fauthorize"), "{loc}");
    let (_, info) = t.get("/api/consent?client=photos", Some(&sam)).await;
    assert_eq!(info["data"]["app"]["name"], "Photos");
    assert_eq!(info["data"]["scopes"][0]["label"], "Their own photo library and phone backup");
    let (_, loc) = t.oauth_authorize(Some(&sam), "photos", "&prompt=none").await;
    assert_eq!(param(&loc, "error").as_deref(), Some("consent_required"));
    assert_eq!(t.send(reqwest::Method::POST, "/api/consent", Some(&sam), Some(json!({ "client": "photos" }))).await.0, 200);
    assert!(t.oauth_authorize(Some(&sam), "photos", "").await.1.contains("?code=hac_"));

    // a confidential client: its secret is required at the token endpoint
    let (_, v) = t.send(reqwest::Method::POST, "/api/admin/apps/sample-notes/secret", Some(&owner), Some(json!({}))).await;
    let secret = v["data"]["secret"].as_str().unwrap().to_string();
    assert_eq!(v["data"]["app"]["hasSecret"], true);
    assert!(!v["data"]["app"].to_string().contains("secretHash"));
    let (_, loc) = t.oauth_authorize(Some(&owner), "sample-notes", "").await;
    let code = param(&loc, "code").unwrap();
    let cb = "https://sample-notes.example.com/auth/callback";
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "sample-notes"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("invalid_client")));
    let r = t.http.post(format!("{}/oauth/token", t.base)).basic_auth("sample-notes", Some(&secret)).form(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", cb), ("code_verifier", VERIFIER)]).send().await.unwrap();
    assert_eq!(r.status(), 200, "a 401 for the client doesn't spend the code");
    // a disabled app: no one gets in; admins only, fresh
    assert_eq!(t.send(reqwest::Method::PATCH, "/api/admin/apps/photos", Some(&sam), Some(json!({ "enabled": false }))).await.0, 403);
    t.send(reqwest::Method::PATCH, "/api/admin/apps/photos", Some(&owner), Some(json!({ "enabled": false }))).await;
    assert_eq!(t.oauth_authorize(Some(&owner), "photos", "").await.0, StatusCode::BAD_REQUEST);
    let (_, me) = t.get("/api/me", Some(&owner)).await;
    assert!(!me["data"]["apps"].as_array().unwrap().iter().any(|a| a["id"] == "photos"));
    let (_, list) = t.get("/api/admin/apps", Some(&owner)).await;
    let ids: Vec<&str> = list["data"]["apps"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["photos", "files", "notes", "calendar", "reminders", "contacts", "sample-notes", "ownwing-ios", "ownwing-android", "ownwing-drive", "mcp", "status"]);
    let audit = t.st.audit.recent(None, None, 50);
    assert!(audit.iter().any(|e| e["event"] == "admin.app" && e["subject"] == "photos"));
    assert!(audit.iter().any(|e| e["event"] == "oauth.client.failed"));
}

#[tokio::test]
async fn the_phone_rotates_its_refresh_token() {
    let t = T::new().await;
    let (s, v) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    assert_eq!(s, 200, "{v}");
    let rt1 = v["refresh_token"].as_str().unwrap().to_string();
    let access = v["access_token"].as_str().unwrap().to_string();

    // its account view and its devices, with the access token
    let (s, acct) = t.bearer(reqwest::Method::POST, "/api/account", &access, Some(json!({ "unlock": "faceid" }))).await;
    assert_eq!(s, 200, "{acct}");
    let dev_id = acct["data"]["deviceId"].as_str().unwrap().to_string();
    assert_eq!(acct["data"]["devices"][0]["unlock"], "faceid");
    assert_eq!(t.bearer(reqwest::Method::GET, "/api/devices", &access, None).await.1["data"]["current"], dev_id.as_str());
    assert_eq!(t.bearer(reqwest::Method::POST, "/api/account/verify", &access, Some(json!({ "passcode": "nope-nope-1" }))).await.0, 403);
    assert_eq!(t.bearer(reqwest::Method::POST, "/api/account/verify", &access, Some(json!({ "passcode": "owner-passcode-1" }))).await.0, 200);

    // a module's OwnWing token by exchange: amr device, no nonce, as before
    let exchange = |aud: &'static str, tok: String| {
        let t = &t;
        async move { t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "ownwing-ios"), ("subject_token", &tok), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", aud)]).await }
    };
    let (s, v) = exchange("photos", access.clone()).await;
    assert_eq!(s, 200, "{v}");
    let c = t.check(v["access_token"].as_str().unwrap(), "photos", None);
    assert_eq!((c.amr, c.sid), (vec!["device".to_string()], Some(format!("d_{dev_id}"))));
    assert_eq!(exchange("nowhere", access.clone()).await.1["error"], "invalid_target");
    assert_eq!(t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "photos"), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "photos")]).await.1["error"], "unauthorized_client");

    // refresh: a new token each time
    let refresh = |rt: String| {
        let t = &t;
        async move { t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-ios"), ("refresh_token", &rt)]).await }
    };
    let (s, v) = refresh(rt1.clone()).await;
    assert_eq!(s, 200);
    let rt2 = v["refresh_token"].as_str().unwrap().to_string();
    let (_, v) = refresh(rt2.clone()).await;
    let rt3 = v["refresh_token"].as_str().unwrap().to_string();
    let access3 = v["access_token"].as_str().unwrap().to_string();
    assert_ne!(rt2, rt3);
    // rt1 again, long spent: someone copied it. The phone's session ends; it must sign in again.
    let (s, v) = refresh(rt1).await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_grant")));
    assert_eq!(refresh(rt3).await.0, 400, "the family is over");
    assert_eq!(t.bearer(reqwest::Method::GET, "/api/account", &access3, None).await.0, 401);
    assert!(t.st.audit.recent(None, None, 20).iter().any(|e| e["event"] == "token.reuse"));
    let (_, devs) = t.get("/api/admin/people", Some(&t.signin("owner", "owner-passcode-1").await)).await;
    let _ = cookie_of;
    assert_eq!(devs["data"]["people"][0]["devices"], 1, "only the browser just signed in; the phone is out");
}

#[tokio::test]
async fn sessions_end_their_tokens() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    let (_, v) = t.phone_signin("owner", "owner-passcode-1", "iPad", json!({})).await;
    let (rt, access) = (v["refresh_token"].as_str().unwrap().to_string(), v["access_token"].as_str().unwrap().to_string());
    // the account page signs the iPad out: its refresh and access tokens end
    let id = t.get("/api/devices", Some(&owner)).await.1["data"]["devices"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(t.send(reqwest::Method::DELETE, "/api/devices", Some(&owner), Some(json!({ "id": id }))).await.0, 200);
    assert_eq!(t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-ios"), ("refresh_token", &rt)]).await.0, 400);
    assert_eq!(t.bearer(reqwest::Method::GET, "/api/account", &access, None).await.0, 401);

    // the phone giving its refresh token back signs it out
    let (_, v) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let rt = v["refresh_token"].as_str().unwrap().to_string();
    assert_eq!(t.form("/oauth/revoke", &[("client_id", "ownwing-ios"), ("token", &rt)]).await.0, 200);
    assert_eq!(t.get("/api/devices", Some(&owner)).await.1["data"]["devices"].as_array().unwrap().len(), 0);
    assert_eq!(t.form("/oauth/revoke", &[("client_id", "ownwing-ios"), ("token", "whatever")]).await.0, 200, "always 200");
}

#[tokio::test]
async fn an_account_locks_after_five_misses() {
    let t = T::new().await;
    for _ in 0..crate::policy::FREE_MISSES {
        assert_eq!(t.browser_signin(None, "owner", "not-it-at-all").await.0, 401);
    }
    let (s, v, _) = t.browser_signin(None, "owner", "owner-passcode-1").await;
    assert_eq!(s, 429, "locked, even with the right passcode");
    assert!(v["retryAfter"].as_u64().unwrap() <= 60);
    // another account isn't (the address window is 10 tries)
    assert_eq!(t.browser_signin(None, "sam", "whatever-1").await.0, 401);
    let audit = t.st.audit.recent(None, None, 20);
    assert!(audit.iter().any(|e| e["event"] == "signin.locked"));
    assert!(audit.iter().any(|e| e["event"] == "signin.throttled"));
}

#[tokio::test]
async fn changes_come_only_from_ownwing_ids_own_pages() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    // `/api/signout` signs this browser out when it goes through
    let signout = |headers: &[(&str, &str)], ctype: &str| {
        let mut r = t.http.post(format!("{}/api/signout", t.base)).header("cookie", &owner).header("content-type", ctype).body("{}");
        for (k, v) in headers {
            r = r.header(*k, *v);
        }
        async move { r.send().await.unwrap().status() }
    };
    let json = "application/json";
    // a sibling subdomain (an extension, same site, so SameSite=Lax lets its cookie through)
    assert_eq!(signout(&[("origin", "https://notes.example.com")], json).await, 403);
    assert_eq!(signout(&[("origin", "https://notes.example.com"), ("sec-fetch-site", "same-site")], json).await, 403);
    assert_eq!(signout(&[("sec-fetch-site", "cross-site")], json).await, 403);
    assert_eq!(signout(&[("origin", "null")], json).await, 403);
    // its own origin, but a body a form or `no-cors` request can send
    assert_eq!(signout(&[("origin", "https://ownwing.example.com")], "text/plain").await, 415);
    assert_eq!(signout(&[("sec-fetch-site", "same-origin")], "application/x-www-form-urlencoded").await, 415);
    // the browser's cookie without the browser saying where it came from
    assert_eq!(signout(&[], json).await, 403);
    assert_eq!(t.get("/api/me", Some(&owner)).await.1["data"]["signedIn"], true, "none of that went through");
    // the endpoints that take no cookie: any client, anywhere
    let r = t.via.post(format!("{}/oauth/register", t.base)).header("origin", "https://evil.example").header("x-real-ip", "10.0.0.20").json(&json!({ "client_name": "x", "redirect_uris": ["http://127.0.0.1/cb"] })).send().await.unwrap();
    assert_eq!(r.status(), 201);
    // the phone: a bearer token, no Origin
    let (_, v) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let access = v["access_token"].as_str().unwrap();
    assert_eq!(t.bearer(reqwest::Method::PUT, "/api/prefs", access, Some(json!({ "theme": "dark" }))).await.0, 200);
    // its own page (through the dev server's proxy: Sec-Fetch-Site says so whatever the Origin)
    assert_eq!(signout(&[("origin", "http://localhost:5173"), ("sec-fetch-site", "same-origin")], json).await, 200);
    assert_eq!(t.get("/api/me", Some(&owner)).await.1["data"]["signedIn"], false);
}

/// A software passkey for `owner`, registered straight in the store; `assert` answers a challenge
/// as the browser would.
struct SoftPasskey {
    key: p256::ecdsa::SigningKey,
    id: Vec<u8>,
}

impl SoftPasskey {
    fn register(t: &T) -> SoftPasskey {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
        use ciborium::value::Value as Cbor;
        let key = p256::ecdsa::SigningKey::random(&mut p256::elliptic_curve::rand_core::OsRng);
        let point = key.verifying_key().to_encoded_point(false);
        let cose = Cbor::Map(vec![
            (Cbor::Integer(1.into()), Cbor::Integer(2.into())),
            (Cbor::Integer(3.into()), Cbor::Integer((-7).into())),
            (Cbor::Integer((-1).into()), Cbor::Integer(1.into())),
            (Cbor::Integer((-2).into()), Cbor::Bytes(point.x().unwrap().to_vec())),
            (Cbor::Integer((-3).into()), Cbor::Bytes(point.y().unwrap().to_vec())),
        ]);
        let mut cose_bytes = vec![];
        ciborium::ser::into_writer(&cose, &mut cose_bytes).unwrap();
        let id = b"soft-passkey-01".to_vec();
        let opts = t.st.passkeys.registration_options("owner", &t.st.passkeys.owner_user_id(), "owner", "Owner");
        let cd = json!({ "type": "webauthn.create", "challenge": opts["challenge"], "origin": "https://ownwing.example.com" }).to_string();
        let mut ad = Sha256::digest(b"ownwing.example.com").to_vec();
        ad.push(0x01 | 0x04 | 0x40);
        ad.extend_from_slice(&0u32.to_be_bytes());
        ad.extend_from_slice(&[0u8; 16]);
        ad.extend_from_slice(&(id.len() as u16).to_be_bytes());
        ad.extend_from_slice(&id);
        ad.extend_from_slice(&cose_bytes);
        let att = Cbor::Map(vec![(Cbor::Text("fmt".into()), Cbor::Text("none".into())), (Cbor::Text("attStmt".into()), Cbor::Map(vec![])), (Cbor::Text("authData".into()), Cbor::Bytes(ad))]);
        let mut att_bytes = vec![];
        ciborium::ser::into_writer(&att, &mut att_bytes).unwrap();
        let reg = json!({ "id": B64.encode(&id), "response": { "clientDataJSON": B64.encode(cd.as_bytes()), "attestationObject": B64.encode(&att_bytes) } });
        t.st.passkeys.register("owner", &reg, "Mac", "mac").unwrap();
        SoftPasskey { key, id }
    }

    fn assert(&self, challenge: &str) -> Value {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
        use p256::ecdsa::signature::Signer;
        let cd = json!({ "type": "webauthn.get", "challenge": challenge, "origin": "https://ownwing.example.com" }).to_string();
        let mut ad = Sha256::digest(b"ownwing.example.com").to_vec();
        ad.push(0x01 | 0x04);
        ad.extend_from_slice(&1u32.to_be_bytes());
        let mut msg = ad.clone();
        msg.extend_from_slice(&Sha256::digest(cd.as_bytes()));
        let sig: p256::ecdsa::Signature = self.key.sign(&msg);
        json!({ "id": B64.encode(&self.id), "response": { "clientDataJSON": B64.encode(cd.as_bytes()), "authenticatorData": B64.encode(&ad), "signature": B64.encode(sig.to_der().as_bytes()) } })
    }
}

#[tokio::test]
async fn nobody_can_keep_the_owner_out_by_trying() {
    let t = T::new().await;
    let passkey = SoftPasskey::register(&t);
    // right answers, many of them, never fill everyone's window
    for _ in 0..crate::policy::EVERYONE + 5 {
        t.st.throttle.attempt("10.0.0.1", Some("owner")).unwrap();
        t.st.throttle.succeeded("10.0.0.1", Some("owner"));
    }
    assert_eq!(t.browser_signin(None, "owner", "owner-passcode-1").await.0, 200);
    // a hundred wrong passcodes from everywhere close the passcode, and this address tried too often
    for i in 0..crate::policy::EVERYONE {
        t.st.throttle.missed(&format!("guess{i}"));
    }
    for _ in 0..crate::policy::PER_ADDRESS {
        let _ = t.st.throttle.attempt("10.0.0.8", None);
    }
    assert_eq!(t.browser_signin(None, "owner", "owner-passcode-1").await.0, 429);
    // a passkey that verifies still signs in, from that very address
    let (_, v, _) = t.flow("authentication", json!({})).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    let (_, v, _) = t.flow("authentication", json!({ "id": id, "stage": "passkey" })).await;
    let challenge = v["data"]["options"]["challenge"].as_str().unwrap().to_string();
    let (s, v, cookie) = t.flow("authentication", json!({ "id": id, "stage": "passkey", "response": passkey.assert(&challenge) })).await;
    assert_eq!((s, v["data"]["stage"].as_str()), (StatusCode::OK, Some("done")), "{v}");
    assert_eq!(t.get("/api/me", Some(&cookie.unwrap())).await.1["data"]["user"]["username"], "owner");
    // one that doesn't is a try like any other
    let (_, v, _) = t.flow("authentication", json!({})).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("authentication", json!({ "id": id, "stage": "passkey" })).await;
    for _ in 0..crate::policy::PER_ADDRESS {
        let _ = t.st.throttle.attempt("10.0.0.8", None);
    }
    let (s, _, _) = t.flow("authentication", json!({ "id": id, "stage": "passkey", "response": passkey.assert("not-the-challenge") })).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn starting_sign_ins_is_limited_per_address() {
    let t = T::new().await;
    for _ in 0..crate::flows::STARTS_PER_ADDRESS {
        assert_eq!(t.flow("authentication", json!({})).await.0, 200);
    }
    let (s, v, _) = t.flow("authentication", json!({})).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS, "{v}");
    assert!(v["retryAfter"].as_u64().is_some_and(|s| s > 0 && s <= 600));
    // another address isn't slowed
    assert_eq!(t.browser_signin(None, "owner", "owner-passcode-1").await.0, 200);
}

#[tokio::test]
async fn x_real_ip_counts_only_from_the_proxy() {
    let t = T::new().await;
    let start = |c: &reqwest::Client, ip: String| c.post(format!("{}/api/flows/authentication", t.base)).header("x-real-ip", ip).json(&json!({})).send();
    // a peer on the stack's network (an extension) naming a new address each time is still itself
    for i in 0..crate::flows::STARTS_PER_ADDRESS {
        assert_eq!(start(&t.http, format!("10.9.0.{i}")).await.unwrap().status(), 200);
    }
    assert_eq!(start(&t.http, "10.9.9.9".into()).await.unwrap().status(), StatusCode::TOO_MANY_REQUESTS);
    // through the proxy, X-Real-IP is the browser's: that one isn't slowed
    assert_eq!(start(&t.via, "10.9.9.9".into()).await.unwrap().status(), 200);
}

// --- flows and stages (flows.rs) -------------------------------------------------------------------

impl T {
    async fn flow(&self, slug: &str, body: Value) -> (StatusCode, Value, Option<String>) {
        let r = self.via.post(format!("{}/api/flows/{slug}", self.base)).header("x-real-ip", "10.0.0.8").json(&body).send().await.unwrap();
        let cookie = cookie_of(&r, "ow_session");
        (r.status(), r.json().await.unwrap_or(Value::Null), cookie)
    }
}

fn now_step() -> u64 {
    crate::env::now_s() as u64 / crate::totp::PERIOD
}

#[tokio::test]
async fn the_web_sign_in_is_a_flow_of_stages() {
    let t = T::new().await;
    let (s, v, _) = t.flow("authentication", json!({ "return": "/oauth/authorize?client_id=photos", "device": "mac" })).await;
    assert_eq!(s, 200);
    let id = v["data"]["id"].as_str().unwrap().to_string();
    assert_eq!((v["data"]["stage"].as_str(), v["data"]["passkey"].as_bool()), (Some("identification"), Some(false)));
    // out of order: refused, the flow stays where it is
    assert_eq!(t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "x" })).await.0, 400);
    let (_, v, _) = t.flow("authentication", json!({ "id": id, "stage": "identification", "username": "Owner" })).await;
    assert_eq!((v["data"]["stage"].as_str(), v["data"]["username"].as_str()), (Some("passcode"), Some("owner")));
    let (s, v, _) = t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "wrong-wrong-1" })).await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("That username or passcode is not right.")));
    let (s, v, cookie) = t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["stage"], "done");
    assert_eq!(v["data"]["redirect"], "/oauth/authorize?client_id=photos");
    assert_eq!(v["data"]["offerPasskey"], true);
    let cookie = cookie.unwrap();
    assert_eq!(t.get("/api/me", Some(&cookie)).await.1["data"]["user"]["username"], "owner");
    assert_eq!(t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await.0, 410, "a flow ends with its sign-in");
    // an unknown username goes to the passcode stage all the same, and fails the same way
    let (_, v, _) = t.flow("authentication", json!({ "return": "https://evil.test/" })).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(t.flow("authentication", json!({ "id": id, "stage": "identification", "username": "nobody" })).await.1["data"]["stage"], "passcode");
    let (s, v, _) = t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "anything-1" })).await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("That username or passcode is not right.")));
    assert_eq!(t.flow("nope", json!({})).await.0, 404);
}

#[tokio::test]
async fn two_step_sign_in_with_totp() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    // turn it on: a secret for the app, then its first code
    let (s, v) = t.send(reqwest::Method::POST, "/api/account/totp", Some(&owner), Some(json!({}))).await;
    assert_eq!(s, 200);
    let secret = v["data"]["secret"].as_str().unwrap().to_string();
    assert!(v["data"]["uri"].as_str().unwrap().starts_with("otpauth://totp/OwnWing:owner?secret="));
    let step = now_step();
    assert_eq!(t.send(reqwest::Method::POST, "/api/account/totp/confirm", Some(&owner), Some(json!({ "code": "000000" }))).await.0, 400);
    let (s, _) = t.send(reqwest::Method::POST, "/api/account/totp/confirm", Some(&owner), Some(json!({ "code": crate::totp::code_at(&secret, step).unwrap() }))).await;
    assert_eq!(s, 200);
    assert_eq!(t.get("/api/me", Some(&owner)).await.1["data"]["mfa"], true);

    // a passcode now leads to the code stage
    let (_, v, _) = t.flow("authentication", json!({})).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("authentication", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    let (_, v, cookie) = t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    assert_eq!((v["data"]["stage"].as_str(), cookie), (Some("totp"), None), "no session before the second factor");
    let (s, v, _) = t.flow("authentication", json!({ "id": id, "stage": "totp", "code": "123456" })).await;
    assert_eq!((s, v["mfa"].as_str()), (StatusCode::UNAUTHORIZED, Some("totp")));
    // the code that confirmed it can't be used again; the next one can
    let (s, _, _) = t.flow("authentication", json!({ "id": id, "stage": "totp", "code": crate::totp::code_at(&secret, step).unwrap() })).await;
    assert_eq!(s, 401, "never the same code twice");
    let (s, v, cookie) = t.flow("authentication", json!({ "id": id, "stage": "totp", "code": crate::totp::code_at(&secret, step + 1).unwrap() })).await;
    assert_eq!((s, v["data"]["stage"].as_str()), (StatusCode::OK, Some("done")), "{v}");
    assert!(cookie.is_some());
    let signin = t.st.audit.recent(Some("owner"), None, 5).into_iter().find(|e| e["event"] == "signin.passcode").unwrap();
    assert_eq!(signin["detail"]["mfa"], true);

    // the phone asks for it too: a wrong code is refused
    let (s, v) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({ "totp": "999999" })).await;
    assert_eq!((s, v["mfa"].as_str()), (StatusCode::UNAUTHORIZED, Some("totp")));
    // turning it off needs a fresh sign-in, which this is
    assert_eq!(t.send(reqwest::Method::DELETE, "/api/account/totp", Some(&owner), None).await.0, 200);
    let (s, v, c) = t.browser_signin(None, "owner", "owner-passcode-1").await;
    assert_eq!((s, v["data"]["stage"].as_str(), c.is_some()), (StatusCode::OK, Some("done"), true), "no code asked any more");
    let events: Vec<String> = t.st.audit.recent(Some("owner"), None, 30).iter().map(|e| e["event"].as_str().unwrap().to_string()).collect();
    assert!(events.contains(&"account.totp.on".to_string()) && events.contains(&"account.totp.off".to_string()));
}

#[tokio::test]
async fn wrong_codes_end_the_flow_and_lock_the_account() {
    let t = T::new().await;
    let secret = t.st.users.totp_begin("owner").unwrap();
    t.st.users.totp_confirm("owner", &crate::totp::code_at(&secret, now_step()).unwrap()).unwrap();
    let (_, v, _) = t.flow("authentication", json!({})).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("authentication", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    t.flow("authentication", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    for _ in 0..4 {
        assert_eq!(t.flow("authentication", json!({ "id": id, "stage": "totp", "code": "000001" })).await.0, 401);
    }
    let (_, v, _) = t.flow("authentication", json!({ "id": id, "stage": "totp", "code": "000001" })).await;
    assert_eq!(v["restart"], true);
    // the right passcode doesn't clear misses while a code is still owed: the account is locked
    assert_eq!(t.browser_signin(None, "owner", "owner-passcode-1").await.0, 429);
}

#[tokio::test]
async fn the_phone_signs_in_with_the_native_flow() {
    let t = T::new().await;
    let start = json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "Alex's iPhone", "deviceKind": "iphone" });
    // PKCE and the app's own address are required
    assert_eq!(t.flow("native", json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback" })).await.0, 400);
    assert_eq!(t.flow("native", json!({ "clientId": "photos", "redirectUri": "https://photos.example.com/auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256" })).await.0, 400);
    let (_, v, _) = t.flow("native", start).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(v["data"]["passkey"], false, "no passkeys in the native flow");
    assert_eq!(t.flow("native", json!({ "id": id, "stage": "passkey" })).await.0, 400);
    t.flow("native", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    let (s, v, cookie) = t.flow("native", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    assert_eq!((s, v["data"]["stage"].as_str(), cookie), (StatusCode::OK, Some("done"), None), "{v}");
    let code = v["data"]["code"].as_str().unwrap().to_string();
    // the code, with the phone's verifier: tokens for the OwnWing app
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 200, "{v}");
    let id_token = t.st.key.verifying_key();
    let c = crate::token::audience_of(&id_token, v["id_token"].as_str().unwrap());
    assert_eq!(c.as_deref(), Some("ownwing-ios"));
    assert!(v["refresh_token"].as_str().unwrap().starts_with("hrt_"));
    let access = v["access_token"].as_str().unwrap().to_string();
    let (_, acct) = t.bearer(reqwest::Method::GET, "/api/account", &access, None).await;
    assert_eq!(acct["data"]["devices"][0]["name"], "Alex's iPhone");
    assert_eq!(acct["data"]["mfa"], false);
    // the launcher, as the phone finds it: each app it may open, at its public origin
    let (s, found) = t.bearer(reqwest::Method::GET, "/api/apps", &access, None).await;
    assert_eq!(s, 200);
    let apps = found["data"]["apps"].as_array().unwrap();
    let urls: Vec<(&str, &str)> = apps.iter().map(|a| (a["id"].as_str().unwrap(), a["url"].as_str().unwrap())).collect();
    assert_eq!(urls, [("photos", "https://photos.example.com"), ("notes", "https://notes.example.com"), ("calendar", "https://calendar.example.com"), ("reminders", "https://reminders.example.com"), ("contacts", "https://contacts.example.com"), ("sample-notes", "https://sample-notes.example.com")], "Files is off in these tests");
    assert_eq!(apps[0], json!({ "id": "photos", "name": "Photos", "url": "https://photos.example.com", "icon": "https://ownwing.example.com/icons/photos.svg", "color": "#FF7FA8", "core": true, "languages": crate::applications::languages("photos", None) }));
    assert_eq!((apps[2]["icon"].as_str(), apps[2]["color"].as_str()), (Some("https://ownwing.example.com/icons/calendar.svg"), Some("#FF6152")));
    // an extension's tile: its manifest's colour and its own icon, served by OwnWing
    assert_eq!(apps[5], json!({ "id": "sample-notes", "name": "Sample Notes", "url": "https://sample-notes.example.com", "icon": "https://ownwing.example.com/icons/ext/sample-notes.svg", "color": "#FFD60A", "core": false, "ui": { "entry": "/api/ui/home", "accessory": "/api/ui/accessory", "live": "/api/live" }, "mark": "https://ownwing.example.com/icons/ext/sample-notes.png", "languages": [], "health": { "path": "/api/health", "read": ["steps", "workouts"] } }));
    // the same icon as a PNG for the phones, which draw no SVG
    let png = t.http.get(format!("{}/icons/ext/sample-notes.png", t.base)).send().await.unwrap();
    assert_eq!((png.status().as_u16(), png.headers()["content-type"].to_str().unwrap()), (200, "image/png"));
    assert!(png.bytes().await.unwrap().starts_with(b"\x89PNG"));
    assert_eq!(t.http.get(format!("{}/icons/ext/photos.png", t.base)).send().await.unwrap().status(), 404);
    let icon = t.http.get(format!("{}/icons/ext/sample-notes.svg", t.base)).send().await.unwrap();
    assert_eq!((icon.status().as_u16(), icon.headers()["content-type"].to_str().unwrap()), (200, "image/svg+xml"));
    assert!(icon.headers()["content-security-policy"].to_str().unwrap().contains("sandbox"));
    assert!(icon.text().await.unwrap().contains("<svg"));
    assert_eq!(t.http.get(format!("{}/icons/ext/photos.svg", t.base)).send().await.unwrap().status(), 404);
    assert_eq!(t.get("/api/apps", None).await.0, 401);
    // and a browser, with its session
    let (s, web) = t.get("/api/apps", Some(&t.signin("owner", "owner-passcode-1").await)).await;
    assert_eq!((s, &web["data"]), (StatusCode::OK, &found["data"]));
    // a username is required, on the phone as on the web
    let (_, v, _) = t.flow("native", json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "iPhone" })).await;
    assert_eq!(t.flow("native", json!({ "id": v["data"]["id"], "stage": "identification", "username": "" })).await.0, 400);
    let (_, v, _) = t.flow("authentication", json!({})).await;
    assert_eq!(t.flow("authentication", json!({ "id": v["data"]["id"], "stage": "identification", "username": "" })).await.0, 400);
}

#[tokio::test]
async fn the_android_app_signs_in_as_its_own_native_client() {
    let t = T::new().await;
    let start = json!({ "clientId": "ownwing-android", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "Alex's Pixel", "deviceKind": "android" });
    let (_, v, _) = t.flow("native", start).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("native", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    let (_, v, _) = t.flow("native", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    let code = v["data"]["code"].as_str().unwrap().to_string();
    // the code is bound to the Android client: the iPhone's can't redeem it
    let (s, _) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 400);
    let (_, v, _) = t.flow("native", json!({ "clientId": "ownwing-android", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "Alex's Pixel", "deviceKind": "android" })).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("native", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    let (_, v, _) = t.flow("native", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    let code = v["data"]["code"].as_str().unwrap().to_string();
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-android"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(crate::token::audience_of(&t.st.key.verifying_key(), v["id_token"].as_str().unwrap()).as_deref(), Some("ownwing-android"));
    let access = v["access_token"].as_str().unwrap().to_string();
    let rt = v["refresh_token"].as_str().unwrap().to_string();
    let (_, acct) = t.bearer(reqwest::Method::GET, "/api/account", &access, None).await;
    assert_eq!((&acct["data"]["devices"][0]["name"], &acct["data"]["devices"][0]["kind"]), (&json!("Alex's Pixel"), &json!("android")));
    // a module's token by exchange, as on the iPhone; only for the client the access token is from
    let exchange = |client: &'static str| {
        let access = access.clone();
        let t = &t;
        async move { t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", client), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "photos")]).await }
    };
    let (s, v) = exchange("ownwing-ios").await;
    assert_eq!((s, v["error"].as_str()), (StatusCode::BAD_REQUEST, Some("invalid_grant")));
    let (s, v) = exchange("ownwing-android").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(crate::token::audience_of(&t.st.key.verifying_key(), v["access_token"].as_str().unwrap()).as_deref(), Some("photos"));
    // the refresh token rotates, and giving it back signs the device out
    let (s, v) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-android"), ("refresh_token", &rt)]).await;
    assert_eq!(s, 200, "{v}");
    let rt2 = v["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(rt, rt2);
    assert_eq!(t.form("/oauth/revoke", &[("client_id", "ownwing-android"), ("token", &rt2)]).await.0, 200);
    let (s, _) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-android"), ("refresh_token", &rt2)]).await;
    assert_eq!(s, 400, "signed out");
}

#[tokio::test]
async fn groups_give_their_members_access() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    let (_, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member", "apps": {} }))).await;
    let sam_sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    let sam = cookie_of(&t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await, "ow_session").unwrap();
    assert!(t.authorize(&sam, "photos").await.is_err(), "no Photos of her own");
    let (s, v) = t.send(reqwest::Method::POST, "/api/admin/groups", Some(&owner), Some(json!({ "name": "Family", "apps": { "photos": "photos.library" }, "members": [sam_sub] }))).await;
    assert_eq!(s, 200, "{v}");
    let gid = v["data"]["group"]["id"].as_str().unwrap().to_string();
    assert_eq!(v["data"]["group"]["members"], json!([sam_sub]));
    let tok = t.authorize(&sam, "photos").await.unwrap();
    assert_eq!(t.check(&tok, "photos", Some("state-abc123")).scope.as_deref(), Some("library purge links shared"));
    let (_, people) = t.get("/api/admin/people", Some(&owner)).await;
    assert_eq!(people["data"]["people"][1]["groups"], json!([gid]));
    // out of the group: out of Photos
    let (s, _) = t.send(reqwest::Method::PATCH, &format!("/api/admin/people/{sam_sub}"), Some(&owner), Some(json!({ "groups": [] }))).await;
    assert_eq!(s, 200);
    assert!(t.authorize(&sam, "photos").await.is_err());
    assert_eq!(t.send(reqwest::Method::PUT, &format!("/api/admin/groups/{gid}"), Some(&owner), Some(json!({ "name": "Family", "apps": { "photos": "photos.shared" }, "members": [sam_sub] }))).await.0, 200);
    assert_eq!(t.check(&t.authorize(&sam, "photos").await.unwrap(), "photos", Some("state-abc123")).scope.as_deref(), Some("shared"));
    assert_eq!(t.send(reqwest::Method::DELETE, &format!("/api/admin/groups/{gid}"), Some(&owner), None).await.0, 200);
    assert!(t.authorize(&sam, "photos").await.is_err());
    assert_eq!(t.get("/api/admin/groups", Some(&sam)).await.0, 403);
}

// --- step-up (flows.rs § stepup) -------------------------------------------------------------------

impl T {
    async fn flow_as(&self, slug: &str, bearer: &str, body: Value, headers: &[(&str, &str)]) -> (StatusCode, Value) {
        let mut r = self.via.post(format!("{}/api/flows/{slug}", self.base)).bearer_auth(bearer).header("x-real-ip", "10.0.0.9").json(&body);
        for (k, v) in headers {
            r = r.header(*k, *v);
        }
        let r = r.send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }
}

/// A Secure Enclave key, played by a software P-256 key: its public half as the phone sends it.
fn phone_key() -> (p256::ecdsa::SigningKey, String) {
    let k = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
    let public = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(k.verifying_key().to_encoded_point(false).as_bytes());
    (k, public)
}

fn sign(k: &p256::ecdsa::SigningKey, message: &str) -> String {
    use p256::ecdsa::signature::Signer;
    let sig: p256::ecdsa::Signature = k.sign(message.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig.to_der().as_bytes())
}

#[tokio::test]
async fn step_up_proves_a_fresh_face_id_to_the_server() {
    let t = T::new().await;
    let (key, public) = phone_key();
    // the phone registers its key with the passcode it signs in with
    let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({ "stepUpKey": public })).await;
    let dt = tok["access_token"].as_str().unwrap().to_string();
    let (_, acct) = t.bearer(reqwest::Method::GET, "/api/account", &dt, None).await;
    assert_eq!(acct["data"]["devices"][0]["stepUp"], true);
    let dev = acct["data"]["deviceId"].as_str().unwrap().to_string();

    // a step-up for an extension: the key signs the challenge (Face ID on the phone)
    let (s, v) = t.flow_as("stepup", &dt, json!({ "audience": "sample-notes" }), &[]).await;
    assert_eq!((s, v["data"]["stage"].as_str()), (StatusCode::OK, Some("bio")), "{v}");
    let id = v["data"]["id"].as_str().unwrap().to_string();
    let message = v["data"]["message"].as_str().unwrap().to_string();
    assert_eq!(message, crate::flows::step_up_message(v["data"]["challenge"].as_str().unwrap(), &dev, "sample-notes"));
    let (s, v) = t.flow_as("stepup", &dt, json!({ "id": id, "stage": "bio", "signature": sign(&key, &message) }), &[]).await;
    assert_eq!(s, 200, "{v}");
    let c = t.check(v["data"]["token"].as_str().unwrap(), "sample-notes", None);
    assert_eq!((c.acr.as_deref(), c.amr.clone(), c.sid.clone()), (Some("bio"), vec!["device".to_string()], Some(format!("d_{dev}"))));
    assert!(crate::env::now_s() - c.auth_time <= 1 && c.exp - c.iat == 60);
    // a module's token by exchange has no acr: never fresh
    let (_, v) = t.exchange(&dt, "sample-notes").await;
    assert_eq!(t.check(v["access_token"].as_str().unwrap(), "sample-notes", None).acr, None);

    // another key's signature, or the challenge of another flow: refused, the flow ends
    let (other, _) = phone_key();
    let (_, v) = t.flow_as("stepup", &dt, json!({ "audience": "sample-notes" }), &[]).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    let (s, v) = t.flow_as("stepup", &dt, json!({ "id": id, "stage": "bio", "signature": sign(&other, v["data"]["message"].as_str().unwrap()) }), &[]).await;
    assert_eq!((s, v["restart"].as_bool()), (StatusCode::UNAUTHORIZED, Some(true)));
    assert!(t.st.audit.recent(None, None, 10).iter().any(|e| e["event"] == "stepup.failed"));

    // or the passcode, when Face ID isn't at hand
    let (_, v) = t.flow_as("stepup", &dt, json!({ "audience": "ownwing-id", "method": "passcode" }), &[]).await;
    assert_eq!(v["data"]["stage"], "passcode");
    let id = v["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(t.flow_as("stepup", &dt, json!({ "id": id, "stage": "identification", "username": "sam" }), &[]).await.0, 400, "a step-up is for the signed-in person");
    let (s, v) = t.flow_as("stepup", &dt, json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" }), &[]).await;
    assert_eq!((s, v["data"]["acr"].as_str()), (StatusCode::OK, Some("passcode")), "{v}");
    let home = v["data"]["token"].as_str().unwrap().to_string();

    // OwnWing's own admin changes from the phone need its step-up token; a header the app could
    // set by itself proves nothing
    let owner = t.signin("owner", "owner-passcode-1").await;
    let create = |name: &str| json!({ "username": name, "name": name, "kind": "member" });
    let r = t.http.post(format!("{}/api/admin/people", t.base)).bearer_auth(&dt).json(&create("bob")).send().await.unwrap();
    assert_eq!(r.status(), 403);
    let r = t.http.post(format!("{}/api/admin/people", t.base)).bearer_auth(&dt).header("x-ownwing-confirmed", "1").json(&create("bob")).send().await.unwrap();
    assert_eq!(r.status(), 403);
    let r = t.http.post(format!("{}/api/admin/people", t.base)).bearer_auth(&dt).header("x-ownwing-step-up", &home).json(&create("cal")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    // a token for another audience, or another session, doesn't count
    let (_, v) = t.flow_as("stepup", &dt, json!({ "audience": "sample-notes" }), &[]).await;
    let (_, v) = t.flow_as("stepup", &dt, json!({ "id": v["data"]["id"], "stage": "bio", "signature": sign(&key, v["data"]["message"].as_str().unwrap()) }), &[]).await;
    let other_aud = v["data"]["token"].as_str().unwrap().to_string();
    let r = t.http.post(format!("{}/api/admin/people", t.base)).bearer_auth(&dt).header("x-ownwing-step-up", &other_aud).json(&create("dan")).send().await.unwrap();
    assert_eq!(r.status(), 403);

    // a browser has no step-up: it signs in again (prompt=login)
    let r = t.http.post(format!("{}/api/flows/stepup", t.base)).header("cookie", &owner).header("origin", crate::flows_test::ORIGIN).json(&json!({})).send().await.unwrap();
    assert_eq!(r.status(), 400);
    assert_eq!(t.flow("stepup", json!({})).await.0, 401, "signed in first");
}

#[tokio::test]
async fn a_step_up_key_needs_the_passcode() {
    let t = T::new().await;
    let (key, public) = phone_key();
    // the native flow registers it
    let start = json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "iPad", "deviceKind": "ipad", "stepUpKey": public });
    let (_, v, _) = t.flow("native", start).await;
    let id = v["data"]["id"].as_str().unwrap().to_string();
    t.flow("native", json!({ "id": id, "stage": "identification", "username": "owner" })).await;
    let (_, v, _) = t.flow("native", json!({ "id": id, "stage": "passcode", "passcode": "owner-passcode-1" })).await;
    let code = v["data"]["code"].as_str().unwrap().to_string();
    let (_, tok) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    let access = tok["access_token"].as_str().unwrap().to_string();
    let (_, v) = t.flow_as("stepup", &access, json!({ "audience": "photos" }), &[]).await;
    assert_eq!(v["data"]["stage"], "bio");
    let (s, _) = t.flow_as("stepup", &access, json!({ "id": v["data"]["id"], "stage": "bio", "signature": sign(&key, v["data"]["message"].as_str().unwrap()) }), &[]).await;
    assert_eq!(s, 200);

    // a phone without a key gets the passcode stage; registering one later needs the passcode
    let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let dt = tok["access_token"].as_str().unwrap().to_string();
    assert_eq!(t.flow_as("stepup", &dt, json!({}), &[]).await.1["data"]["stage"], "passcode");
    let (_, public2) = phone_key();
    assert_eq!(t.bearer(reqwest::Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public2 }))).await.0, 400);
    assert_eq!(t.bearer(reqwest::Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public2, "passcode": "not-it-1234" }))).await.0, 403);
    assert_eq!(t.bearer(reqwest::Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": "AAAA", "passcode": "owner-passcode-1" }))).await.0, 400);
    let (s, v) = t.bearer(reqwest::Method::POST, "/api/account/device-key", &dt, Some(json!({ "publicKey": public2, "passcode": "owner-passcode-1" }))).await;
    assert_eq!((s, v["data"]["stepUp"].as_bool()), (StatusCode::OK, Some(true)));
    assert_eq!(t.flow_as("stepup", &dt, json!({}), &[]).await.1["data"]["stage"], "bio");
    assert_eq!(t.bearer(reqwest::Method::DELETE, "/api/account/device-key", &dt, None).await.0, 200);
    assert_eq!(t.flow_as("stepup", &dt, json!({}), &[]).await.1["data"]["stage"], "passcode");
}

// --- protected sites (outpost.rs) -----------------------------------------------------------------

impl T {
    /// A request as NPM forwards it for a protected site: its own `Host`.
    async fn site(&self, host: &str, path: &str, cookie: Option<&str>) -> reqwest::Response {
        let mut r = self.http.get(format!("{}{path}", self.base)).header("host", host);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        r.send().await.unwrap()
    }

    /// The whole sign-in to a site, as a browser signed in to OwnWing with `hid` goes through it:
    /// start → authorize → callback. The site cookie, or where it was sent instead.
    async fn site_signin(&self, host: &str, hid: &str, page: &str) -> Result<(String, String), String> {
        let r = self.site(host, &format!("/.ownwing-auth/start{page}"), None).await;
        let to = r.headers()["location"].to_str().unwrap().to_string();
        let state_cookie = cookie_of(&r, "ow_site_state").unwrap();
        let path = to.strip_prefix("https://ownwing.example.com").unwrap().to_string();
        let r = self.http.get(format!("{}{path}", self.base)).header("cookie", hid).send().await.unwrap();
        let back = r.headers()["location"].to_str().unwrap().to_string();
        let Some(cb) = back.strip_prefix(&format!("https://{host}")) else { return Err(back) };
        let r = self.site(host, cb, Some(&state_cookie)).await;
        let page = r.headers()["location"].to_str().unwrap().to_string();
        Ok((cookie_of(&r, "ow_site").ok_or(format!("{}", r.status()))?, page))
    }
}

#[tokio::test]
async fn protected_sites_sign_in_through_ownwing_id() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    // nobody signed in to the site: 401, which NPM turns into the start of a sign-in
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/check", None).await.status(), 401);
    let r = t.site("status.example.com", "/.ownwing-auth/start/board/1?tab=a&b=2", None).await;
    let to = r.headers()["location"].to_str().unwrap().to_string();
    assert!(to.starts_with("https://ownwing.example.com/oauth/authorize?response_type=code&client_id=status&redirect_uri=https%3A%2F%2Fstatus.example.com%2F.ownwing-auth%2Fcallback"), "{to}");
    assert!(to.contains("code_challenge_method=S256"));

    // the owner (an admin) goes through, back to the page they wanted
    let (site, page) = t.site_signin("status.example.com", &owner, "/board/1?tab=a&b=2").await.unwrap();
    assert_eq!(page, "/board/1?tab=a&b=2");
    let r = t.site("status.example.com", "/.ownwing-auth/check", Some(&site)).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["x-ownwing-user"], "owner");
    // that cookie is Status page's alone
    assert_eq!(t.site("wiki.example.com", "/.ownwing-auth/check", Some(&site)).await.status(), 401);
    // OwnWing's own host is never a site; an unknown host isn't one either
    assert_eq!(t.site("ownwing.example.com", "/.ownwing-auth/start/", None).await.status(), 404);
    assert_eq!(t.site("nginx.example.com", "/.ownwing-auth/start/", None).await.status(), 404);
    // a callback with another browser's state, or none: refused
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/callback?code=hac_x&state=nope", None).await.status(), 400);
    // the page to go back to stays on the site
    let r = t.site("status.example.com", "/.ownwing-auth/start//evil.test", None).await;
    let state = cookie_of(&r, "ow_site_state").unwrap();
    assert!(!state.contains("evil"));

    // a member isn't an admin: not let in, until the site's allow list names her
    let (_, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    let sam_sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    let sam = cookie_of(&t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await, "ow_session").unwrap();
    assert_eq!(t.site_signin("status.example.com", &sam, "/").await.unwrap_err(), "/denied?app=status&why=noaccess");
    let (s, v) = t.send(reqwest::Method::PATCH, "/api/admin/apps/status", Some(&owner), Some(json!({ "allow": { "admins": true, "people": [sam_sub] } }))).await;
    assert_eq!(s, 200, "{v}");
    let (sam_site, _) = t.site_signin("status.example.com", &sam, "/").await.unwrap();
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/check", Some(&sam_site)).await.status(), 200);
    assert!(t.get("/api/me", Some(&sam)).await.1["data"]["sites"].as_array().unwrap().iter().any(|x| x["id"] == "status"));
    // taken off the list: out at once
    t.send(reqwest::Method::PATCH, "/api/admin/apps/status", Some(&owner), Some(json!({ "allow": { "admins": true } }))).await;
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/check", Some(&sam_site)).await.status(), 401);

    // signing out of OwnWing closes the site too
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/check", Some(&site)).await.status(), 200);
    t.post("/api/signout", Some(&owner), json!({})).await;
    assert_eq!(t.site("status.example.com", "/.ownwing-auth/check", Some(&site)).await.status(), 401);
    // and the site's own sign-out goes through OwnWing's
    let r = t.site("status.example.com", "/.ownwing-auth/signout", Some(&site)).await;
    assert_eq!(r.headers()["location"], "https://ownwing.example.com/oauth/logout?client_id=status&post_logout_redirect_uri=https%3A%2F%2Fstatus.example.com%2F");
    assert!(t.st.audit.recent(None, None, 40).iter().any(|e| e["event"] == "site.signin"));
}

#[tokio::test]
async fn admins_add_and_remove_protected_sites() {
    let t = T::new().await;
    let owner = t.signin("owner", "owner-passcode-1").await;
    let (s, v) = t.send(reqwest::Method::POST, "/api/admin/apps", Some(&owner), Some(json!({ "id": "pihole", "name": "Pi-hole", "host": "pihole.example.com" }))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["app"]["kind"], "proxy");
    assert_eq!(v["data"]["app"]["redirectUris"], json!(["https://pihole.example.com/.ownwing-auth/callback"]));
    assert!(v["data"]["app"]["npmSnippet"].as_str().unwrap().contains("auth_request /.ownwing-auth/check;"));
    for bad in [json!({ "id": "me", "name": "OwnWing", "host": "ownwing.example.com" }), json!({ "id": "pihole", "name": "Again", "host": "x.example.com" }), json!({ "id": "lumatoo", "name": "Photos", "host": "photos.example.com" }), json!({ "id": "bad", "name": "Bad", "host": "not a host" })] {
        assert_eq!(t.send(reqwest::Method::POST, "/api/admin/apps", Some(&owner), Some(bad.clone())).await.0, 400, "{bad}");
    }
    assert_eq!(t.send(reqwest::Method::PATCH, "/api/admin/apps/photos", Some(&owner), Some(json!({ "allow": { "admins": true } }))).await.0, 400, "only sites have allow lists");
    assert_eq!(t.send(reqwest::Method::DELETE, "/api/admin/apps/photos", Some(&owner), None).await.0, 400);
    assert_eq!(t.send(reqwest::Method::DELETE, "/api/admin/apps/pihole", Some(&owner), None).await.0, 200);
    assert_eq!(t.site("pihole.example.com", "/.ownwing-auth/start/", None).await.status(), 404);
}

/// The fixtures in packages/contracts/auth, from the real server: `cargo test dump_fixtures -- --ignored
/// --nocapture` prints `FIXTURE <file> <json>` lines (the Swift tests decode them).
#[tokio::test]
#[ignore]
async fn dump_fixtures() {
    let t = T::new().await;
    let print = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    print("openid-configuration.json", &t.get("/.well-known/openid-configuration", None).await.1);
    let owner = t.signin("owner", "owner-passcode-1").await;
    let (_, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    let sam_sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
    t.send(reqwest::Method::POST, "/api/admin/groups", Some(&owner), Some(json!({ "name": "Family", "apps": { "photos": "photos.library" }, "members": [sam_sub] }))).await;
    let secret = t.st.users.totp_begin(&sam_sub).unwrap();
    t.st.users.totp_confirm(&sam_sub, &crate::totp::code_at(&secret, now_step()).unwrap()).unwrap();
    print("groups.json", &t.get("/api/admin/groups", Some(&owner)).await.1);
    print("applications.json", &t.get("/api/admin/apps", Some(&owner)).await.1);
    print("catalog.json", &t.get("/api/admin/roles", Some(&owner)).await.1);

    // Sam's phone: the native flow, with her two-step code
    let (_, start, _) = t.flow("native", json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": "Sam's iPhone", "deviceKind": "iphone" })).await;
    let id = start["data"]["id"].as_str().unwrap().to_string();
    let (_, passcode, _) = t.flow("native", json!({ "id": id, "stage": "identification", "username": "sam" })).await;
    let (_, totp, _) = t.flow("native", json!({ "id": id, "stage": "passcode", "passcode": "blue-kite-42" })).await;
    let (_, wrong, _) = t.flow("native", json!({ "id": id, "stage": "totp", "code": "000000" })).await;
    let (_, done, _) = t.flow("native", json!({ "id": id, "stage": "totp", "code": crate::totp::code_at(&secret, now_step() + 1).unwrap() })).await;
    print("flow.json", &json!({ "identification": start, "passcode": passcode, "totp": totp, "wrongCode": wrong, "done": done }));
    let code = done["data"]["code"].as_str().unwrap().to_string();
    let (_, tokens) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    let access = tokens["access_token"].as_str().unwrap().to_string();
    let (_, exchange) = t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "ownwing-ios"), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "photos")]).await;
    let (_, denied) = t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "ownwing-ios"), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "sample-notes")]).await;
    let (_, account) = t.bearer(reqwest::Method::POST, "/api/account", &access, Some(json!({ "unlock": "faceid", "faceSignIn": true }))).await;
    print("account.json", &account);
    let (_, reused) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await;
    print("token.json", &json!({ "code": tokens, "exchange": exchange, "denied": denied, "error": reused }));
    print("people.json", &t.get("/api/admin/people", Some(&owner)).await.1);

    // the owner's phone steps up for an extension (Sample Notes) with its key (Face ID on the phone)
    let (key, public) = phone_key();
    let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({ "stepUpKey": public })).await;
    let dt = tok["access_token"].as_str().unwrap().to_string();
    let (_, bio) = t.flow_as("stepup", &dt, json!({ "audience": "sample-notes" }), &[]).await;
    let (_, done) = t.flow_as("stepup", &dt, json!({ "id": bio["data"]["id"], "stage": "bio", "signature": sign(&key, bio["data"]["message"].as_str().unwrap()) }), &[]).await;
    let (_, passcode) = t.flow_as("stepup", &dt, json!({ "audience": "ownwing-id", "method": "passcode" }), &[]).await;
    print("stepup.json", &json!({ "bio": bio, "passcode": passcode, "done": done }));
    print("apps.json", &t.bearer(reqwest::Method::GET, "/api/apps", &dt, None).await.1);

    // the owner's phone turns on two-step codes: the key for an authenticator, then its first code
    let (_, begin) = t.bearer(reqwest::Method::POST, "/api/account/totp", &dt, Some(json!({}))).await;
    let key = begin["data"]["secret"].as_str().unwrap().to_string();
    let (_, confirm) = t.bearer(reqwest::Method::POST, "/api/account/totp/confirm", &dt, Some(json!({ "code": crate::totp::code_at(&key, now_step()).unwrap() }))).await;
    let (_, status) = t.bearer(reqwest::Method::GET, "/api/account/totp", &dt, None).await;
    print("totp.json", &json!({ "begin": begin, "confirm": confirm, "status": status }));
    // an admin gives Photos a client secret (shown once), then takes it away
    let (_, given) = t.send(reqwest::Method::POST, "/api/admin/apps/photos/secret", Some(&owner), Some(json!({}))).await;
    let (_, removed) = t.send(reqwest::Method::POST, "/api/admin/apps/photos/secret", Some(&owner), Some(json!({ "remove": true }))).await;
    print("app-secret.json", &json!({ "given": given, "removed": removed }));
}

#[tokio::test]
async fn the_drive_app_signs_in_through_the_browser_and_opens_files_as_the_phone_does() {
    let t = T::new().await;
    t.st.apps.update("files", &json!({ "enabled": true })).unwrap();
    let owner = t.signin("owner", "owner-passcode-1").await;
    let authorize = |redirect: &str| {
        let url = format!("{}/oauth/authorize?response_type=code&client_id=ownwing-drive&redirect_uri={}&scope=openid%20offline_access&state={STATE}&code_challenge={CHALLENGE}&code_challenge_method=S256", t.base, urlencoding::encode(redirect));
        let r = t.http.get(url).header("cookie", &owner);
        async move {
            let r = r.send().await.unwrap();
            (r.status(), r.headers().get("location").map(|l| l.to_str().unwrap().to_string()).unwrap_or_default())
        }
    };
    // the loopback address on whatever port it listens on (RFC 8252); nothing else
    for bad in ["http://127.0.0.1:53682/other", "http://127.0.0.1:/auth/callback", "http://127.0.0.1:123456/auth/callback", "http://localhost:53682/auth/callback", "ownwing://auth/callback"] {
        assert_eq!(authorize(bad).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let redirect = "http://127.0.0.1:53682/auth/callback";
    let (s, loc) = authorize(redirect).await;
    assert_eq!(s, StatusCode::SEE_OTHER, "{loc}");
    assert!(loc.starts_with(redirect));
    let code = param(&loc, "code").unwrap();
    let (s, v) = t.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-drive"), ("code", &code), ("redirect_uri", redirect), ("code_verifier", VERIFIER), ("device_name", "Alex's Mac"), ("device_kind", "mac")]).await;
    assert_eq!(s, 200, "{v}");
    let (rt, access) = (v["refresh_token"].as_str().unwrap().to_string(), v["access_token"].as_str().unwrap().to_string());
    // listed with the person's devices, under its own name
    let devices = t.get("/api/devices", Some(&owner)).await.1["data"]["devices"].clone();
    assert_eq!((devices[0]["name"].as_str(), devices[0]["kind"].as_str()), (Some("Alex's Mac"), Some("mac")), "{devices}");
    // Files' OwnWing token by token exchange, for Files' /api/auth/phone (OwnWing in Finder or Explorer)
    let (s, v) = t.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "ownwing-drive"), ("subject_token", &access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", "files")]).await;
    assert_eq!(s, 200, "{v}");
    assert!(v["access_token"].as_str().is_some_and(|a| !a.is_empty()), "{v}");
    // and it is no more trusted than a phone: an app password needs a step-up it doesn't have
    let (s, v) = t.bearer(reqwest::Method::POST, "/api/account/app-passwords", &access, Some(json!({ "name": "Alex's Mac", "apps": { "files": "write" } }))).await;
    assert_eq!((s, v["reauth"].as_bool()), (StatusCode::FORBIDDEN, Some(true)), "{v}");
    // signing the browser out leaves the computer signed in
    t.http.get(format!("{}/oauth/logout?client_id=photos", t.base)).header("cookie", &owner).send().await.unwrap();
    let (s, v) = t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-drive"), ("refresh_token", &rt)]).await;
    assert_eq!(s, 200, "{v}");
    let rt2 = v["refresh_token"].as_str().unwrap().to_string();
    // and giving the refresh token back signs the computer out
    assert_eq!(t.form("/oauth/revoke", &[("client_id", "ownwing-drive"), ("token", &rt2)]).await.0, 200);
    assert_eq!(t.form("/oauth/token", &[("grant_type", "refresh_token"), ("client_id", "ownwing-drive"), ("refresh_token", &rt2)]).await.0, 400);
}

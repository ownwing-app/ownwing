//! Two people end to end over HTTP (ADR 0006): an invite, sign-in, tokens with each person's scopes,
//! refusals, the people manager, pausing, and the owner's old clients.
use std::sync::Arc;

use base64::Engine;
use reqwest::{Client, StatusCode, redirect::Policy};
use serde_json::{Value, json};

use crate::token::{Expect, public_from_b64, verify};
use crate::users::Kind;
use crate::{AppState, applications, audit, browsers, devices, env, events, flows, grants, oidc, passkeys, policy, session, setup, users};

pub const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
pub const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

pub struct T {
    pub base: String,
    /// a client on the stack's network (127.0.0.1): its X-Real-IP isn't believed
    pub http: Client,
    /// through the proxy (from [`PROXY`]): what a browser or phone sends, its X-Real-IP believed
    pub via: Client,
    pub st: Arc<AppState>,
}

/// The tests' proxy: another loopback address, which the `via` client connects from.
pub const PROXY: &str = "127.0.0.2";
/// The key to OwnWing's internal routes in the tests' install.
pub const INTERNAL_KEY: &str = "test-internal-key-0123456789abcdef0123456789abcdef";

/// An app's sign-in callback in the tests' install (`Seed::example`: everything under example.com).
pub fn callback(app: &str) -> String {
    format!("{}/auth/callback", applications::Seed::example().url(app).unwrap())
}

/// What a browser on OwnWing's own pages sends as `Origin` (the test install's issuer).
pub const ORIGIN: &str = "https://ownwing.example.com";

pub fn cookie_of(r: &reqwest::Response, name: &str) -> Option<String> {
    r.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).find(|c| c.starts_with(&format!("{name}=")) && !c.starts_with(&format!("{name}=;"))).map(|c| c.split(';').next().unwrap().to_string())
}

impl T {
    pub async fn new() -> T {
        T::build(true).await
    }

    /// `owner`: an install that's set up; false: a new one, waiting for its setup page.
    pub async fn build(owner: bool) -> T {
        // SAFETY: every test in this crate that sets it uses this same value
        unsafe { std::env::set_var("OWNWING_ID_SECRET", "s".repeat(40)) };
        let dir = std::env::temp_dir().join(format!("hid-flows-{}", crate::token::random_b64(6).replace(['-', '_'], "x")));
        let data = dir.to_str().unwrap().to_string();
        let seed = applications::Seed::example();
        let env = env::Env {
            issuer: seed.id_url.clone(),
            data: data.clone(),
            web: format!("{data}/web"),
            port: 0,
            seed: seed.clone(),
        };
        // as the tests were written: Files off, and only Photos ready for everyone
        let apps = applications::Applications::open(&data, seed).unwrap();
        apps.update("files", &serde_json::json!({ "enabled": false })).unwrap();
        apps.update("sample-notes", &serde_json::json!({ "multiUser": false })).unwrap();
        let pk = passkeys::Passkeys::new(&data, &env.issuer, passkeys::RP_NAME);
        let people = users::Users::open(&data).unwrap();
        if owner {
            people.create_owner("owner", "Owner", session::hash_passcode("owner-passcode-1"), &pk.owner_user_id()).unwrap();
        }
        let st = Arc::new(AppState {
            key: ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]),
            passkeys: pk,
            devices: devices::Devices::new(&data),
            browsers: browsers::Browsers::new(&data),
            users: people,
            apps,
            audit: audit::Audit::new(&data),
            events: Arc::new(events::Events::new(&data, vec![])),
            throttle: policy::Throttle::new(&data),
            grants: grants::Grants::new(&data),
            consents: grants::Consents::new(&data),
            oidc: oidc::Oidc::default(),
            flows: flows::Flows::default(),
            outpost: crate::outpost::Outpost::default(),
            setup: setup::Setup::new(&data),
            app_passwords: crate::app_passwords::AppPasswords::new(&data),
            agents: crate::agents::Agents::new(&data),
            attest: crate::attest::AppAttest::new(crate::attest::Config::off()),
            proxy: Arc::new(stack::Proxy::new(PROXY)),
            internal_key: stack::ServiceKey::new(INTERNAL_KEY),
            notifications: crate::notifications::Notifications::new(&data),
            env,
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = crate::api::router(st.clone());
        tokio::spawn(async move { axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap() });
        let via = Client::builder().redirect(Policy::none()).local_address(PROXY.parse::<std::net::IpAddr>().ok()).build().unwrap();
        T { base, http: Client::builder().redirect(Policy::none()).build().unwrap(), via, st }
    }

    pub async fn post(&self, path: &str, cookie: Option<&str>, body: Value) -> reqwest::Response {
        let mut r = self.via.post(format!("{}{path}", self.base)).json(&body).header("x-real-ip", "10.0.0.1").header("origin", ORIGIN);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        r.send().await.unwrap()
    }

    pub async fn send(&self, method: reqwest::Method, path: &str, cookie: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        let mut r = self.http.request(method, format!("{}{path}", self.base)).header("origin", ORIGIN);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        if let Some(b) = body {
            r = r.json(&b);
        }
        let res = r.send().await.unwrap();
        let status = res.status();
        (status, res.json().await.unwrap_or(Value::Null))
    }

    pub async fn get(&self, path: &str, cookie: Option<&str>) -> (StatusCode, Value) {
        self.send(reqwest::Method::GET, path, cookie, None).await
    }

    /// `/oauth/authorize` for an app (code + PKCE, nonce "state-abc123"), then `/oauth/token`: the ID
    /// token it hands back, or where it sent the browser instead.
    pub async fn authorize(&self, cookie: &str, app: &str) -> Result<String, String> {
        let redirect = callback(app);
        let url = format!(
            "{}/oauth/authorize?response_type=code&client_id={app}&redirect_uri={}&scope=openid&state=state-abc123&nonce=state-abc123&code_challenge={CHALLENGE}&code_challenge_method=S256",
            self.base,
            urlencoding::encode(&redirect)
        );
        let r = self.http.get(url).header("cookie", cookie).send().await.unwrap();
        let Some(loc) = r.headers().get("location").map(|l| l.to_str().unwrap().to_string()) else { return Err(r.status().to_string()) };
        let Some(code) = loc.split_once("?code=").map(|(_, rest)| urlencoding::decode(rest.split('&').next().unwrap()).unwrap().into_owned()) else { return Err(loc) };
        let (s, v) = self.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", app), ("code", &code), ("redirect_uri", &redirect), ("code_verifier", VERIFIER)]).await;
        if s != 200 {
            return Err(format!("{s} {v}"));
        }
        Ok(v["id_token"].as_str().unwrap().to_string())
    }

    /// The web sign-in (the `authentication` flow), as a browser holding `cookie` goes through it:
    /// the last answer, and the session cookie when it signed in.
    pub async fn browser_signin(&self, cookie: Option<&str>, username: &str, passcode: &str) -> (StatusCode, Value, Option<String>) {
        let step = |body: Value| async move {
            let mut r = self.via.post(format!("{}/api/flows/authentication", self.base)).header("x-real-ip", "10.0.0.1").header("origin", ORIGIN).json(&body);
            if let Some(c) = cookie {
                r = r.header("cookie", c);
            }
            let r = r.send().await.unwrap();
            let c = cookie_of(&r, "ow_session");
            (r.status(), r.json::<Value>().await.unwrap_or(Value::Null), c)
        };
        let (_, v, _) = step(json!({})).await;
        let id = v["data"]["id"].as_str().unwrap().to_string();
        step(json!({ "id": id, "stage": "identification", "username": username })).await;
        step(json!({ "id": id, "stage": "passcode", "passcode": passcode })).await
    }

    /// The phone's sign-in (the `native` flow, `extra` in its start), then the code for tokens:
    /// the token answer, or the flow's refusal.
    pub async fn phone_signin(&self, username: &str, passcode: &str, name: &str, extra: Value) -> (StatusCode, Value) {
        let mut start = json!({ "clientId": "ownwing-ios", "redirectUri": "ownwing://auth/callback", "codeChallenge": CHALLENGE, "codeChallengeMethod": "S256", "deviceName": name, "deviceKind": "iphone" });
        for (k, v) in extra.as_object().into_iter().flatten() {
            start[k] = v.clone();
        }
        let step = |body: Value| async move {
            let r = self.via.post(format!("{}/api/flows/native", self.base)).header("x-real-ip", "10.0.0.1").json(&body).send().await.unwrap();
            (r.status(), r.json::<Value>().await.unwrap_or(Value::Null))
        };
        let (_, v) = step(start).await;
        let id = v["data"]["id"].as_str().unwrap().to_string();
        step(json!({ "id": id, "stage": "identification", "username": username })).await;
        let (mut s, mut v) = step(json!({ "id": id, "stage": "passcode", "passcode": passcode })).await;
        if v["data"]["stage"] == "totp" {
            let Some(code) = extra.get("totp").and_then(Value::as_str) else { return (s, v) };
            (s, v) = step(json!({ "id": id, "stage": "totp", "code": code })).await;
        }
        let Some(code) = v["data"]["code"].as_str().map(str::to_string) else { return (s, v) };
        self.form("/oauth/token", &[("grant_type", "authorization_code"), ("client_id", "ownwing-ios"), ("code", &code), ("redirect_uri", "ownwing://auth/callback"), ("code_verifier", VERIFIER)]).await
    }

    /// A module's OwnWing token for the phone: its access token exchanged (RFC 8693).
    pub async fn exchange(&self, access: &str, aud: &str) -> (StatusCode, Value) {
        self.form("/oauth/token", &[("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"), ("client_id", "ownwing-ios"), ("subject_token", access), ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"), ("audience", aud)]).await
    }

    pub async fn form(&self, path: &str, pairs: &[(&str, &str)]) -> (StatusCode, Value) {
        let r = self.via.post(format!("{}{path}", self.base)).header("x-real-ip", "10.0.0.7").form(pairs).send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    pub async fn bearer(&self, method: reqwest::Method, path: &str, token: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut r = self.http.request(method, format!("{}{path}", self.base)).bearer_auth(token);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let r = r.send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    pub fn check(&self, token: &str, aud: &str, nonce: Option<&str>) -> crate::token::Claims {
        let public = public_from_b64(&base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(self.st.key.verifying_key().as_bytes())).unwrap();
        verify(&public, token, &Expect { issuer: "https://ownwing.example.com", audience: aud, nonce, now: crate::env::now_s() }).unwrap()
    }
}

#[tokio::test]
async fn two_people() {
    let t = T::new().await;

    // the owner signs in
    let (s, _, owner) = t.browser_signin(None, "owner", "owner-passcode-1").await;
    assert_eq!(s, 200);
    let owner = owner.unwrap();

    // the owner invites Sam: a member with Photos; the change needs a fresh sign-in, which it is
    let (s, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    assert_eq!(s, 200, "{v}");
    let link = v["data"]["setupLink"].as_str().unwrap().to_string();
    let sam_sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
    assert!(link.starts_with("https://ownwing.example.com/welcome#"));
    let code = link.split('#').nth(1).unwrap();

    // Sam opens her link: greeted, then chooses a passcode and is signed in
    let (s, v) = t.get(&format!("/api/welcome?code={code}"), None).await;
    assert_eq!((s, v["data"]["user"]["name"].as_str()), (StatusCode::OK, Some("Sam")));
    let r = t.post("/api/welcome", None, json!({ "code": code, "passcode": "short" })).await;
    assert_eq!(r.status(), 400);
    let r = t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
    assert_eq!(r.status(), 200);
    let sam = cookie_of(&r, "ow_session").unwrap();
    let enroll = cookie_of(&r, "ow_enroll").unwrap();
    assert_eq!(t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-43" })).await.status(), 404, "single use");

    // she sees herself and only her apps
    let (_, me) = t.get("/api/me", Some(&sam)).await;
    assert_eq!(me["data"]["user"]["username"], "sam");
    assert_eq!(me["data"]["admin"], false);
    let apps: Vec<&str> = me["data"]["apps"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(apps, ["photos", "notes", "calendar", "reminders", "contacts"]);
    let (_, me) = t.get("/api/me", Some(&owner)).await;
    assert_eq!(me["data"]["apps"].as_array().unwrap().len(), 6);

    // her Photos token says who she is and what she may do
    let tok = t.authorize(&sam, "photos").await.unwrap();
    let c = t.check(&tok, "photos", Some("state-abc123"));
    assert_eq!((c.sub.as_str(), c.usr.as_deref(), c.kind.as_deref(), c.scope.as_deref()), (sam_sub.as_str(), Some("sam"), Some("member"), Some("library purge links shared")));
    let tok = t.authorize(&owner, "photos").await.unwrap();
    assert_eq!(t.check(&tok, "photos", Some("state-abc123")).sub, "owner");

    // no Sample Notes for her; and it isn't ready for more people even once she has a role
    assert_eq!(t.authorize(&sam, "sample-notes").await.unwrap_err(), "/denied?app=sample-notes&why=noaccess");
    let (s, _) = t.send(reqwest::Method::PATCH, &format!("/api/admin/people/{sam_sub}"), Some(&owner), Some(json!({ "apps": { "photos": "photos.library", "sample-notes": "sample-notes.admin" } }))).await;
    assert_eq!(s, 200);
    assert_eq!(t.authorize(&sam, "sample-notes").await.unwrap_err(), "/denied?app=sample-notes&why=notready");
    // a member never gets an admin-only role, whatever the role says
    assert_eq!(t.st.users.scopes(&t.st.users.get(&sam_sub).unwrap(), "sample-notes"), ["view", "edit", "share", "archive"]);

    // she isn't an admin
    assert_eq!(t.get("/api/admin/people", Some(&sam)).await.0, 403);
    assert_eq!(t.get("/api/admin/people", Some(&owner)).await.1["data"]["people"].as_array().unwrap().len(), 2);
    // the enrol cookie she got lets her (and only her) add a passkey
    let both = format!("{sam}; {enroll}");
    let (s, v) = t.send(reqwest::Method::POST, "/api/passkeys/options", Some(&both), Some(json!({}))).await;
    assert_eq!((s, v["data"]["options"]["user"]["name"].as_str()), (StatusCode::OK, Some("sam")));
    let (s, _) = t.send(reqwest::Method::POST, "/api/passkeys/options", Some(&format!("{owner}; {enroll}")), Some(json!({}))).await;
    assert_eq!(s, 401, "Sam's enrol cookie is no use to the owner's session");

    // her phone: Photos tokens by exchange, not Sample Notes (not ready for her), her own account view
    let (s, tok) = t.phone_signin("sam", "blue-kite-42", "Sam's iPhone", json!({})).await;
    assert_eq!(s, 200, "{tok}");
    let access = tok["access_token"].as_str().unwrap().to_string();
    let (s, v) = t.exchange(&access, "photos").await;
    assert_eq!(s, 200);
    assert_eq!(t.check(v["access_token"].as_str().unwrap(), "photos", None).sub, sam_sub);
    assert_eq!(t.exchange(&access, "sample-notes").await.0, 403);
    let (_, acct) = t.bearer(reqwest::Method::GET, "/api/account", &access, None).await;
    assert_eq!(acct["data"]["user"]["username"], "sam");
    assert_eq!(acct["data"]["devices"].as_array().unwrap().len(), 1);
    assert_eq!(acct["data"]["browsers"].as_array().unwrap().len(), 1, "only her own browser");
    // she can't sign out the owner's browser
    let owner_sid = t.get("/api/devices", Some(&owner)).await.1["data"]["current"].as_str().unwrap().to_string();
    assert_eq!(t.bearer(reqwest::Method::DELETE, "/api/devices", &access, Some(json!({ "id": owner_sid }))).await.0, 404);
    assert_eq!(t.get("/api/me", Some(&owner)).await.1["data"]["signedIn"], true);

    // paused: her browser and phone are out, and her passcode says so
    let (s, _) = t.send(reqwest::Method::POST, &format!("/api/admin/people/{sam_sub}/suspend"), Some(&owner), None).await;
    assert_eq!(s, 200);
    assert_eq!(t.get("/api/me", Some(&sam)).await.1["data"]["signedIn"], false);
    assert_eq!(t.exchange(&access, "photos").await.0, 400, "the phone's tokens ended with her sessions");
    assert_eq!(t.browser_signin(None, "sam", "blue-kite-42").await.0, 403);
    assert!(t.authorize(&sam, "photos").await.unwrap_err().starts_with("/signin?"));
    // the owner can't be paused, by anyone
    assert_eq!(t.send(reqwest::Method::POST, "/api/admin/people/owner/suspend", Some(&owner), None).await.0, 400);

    // everything above is in the log; Sam's own activity is hers
    let (_, log) = t.get(&format!("/api/admin/audit?sub={sam_sub}"), Some(&owner)).await;
    let events: Vec<&str> = log["data"]["events"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    for e in ["admin.create", "setup.done", "app.signin", "app.denied", "signin.device", "admin.suspend", "signin.paused"] {
        assert!(events.contains(&e), "{e} in {events:?}");
    }
    let _ = Kind::Admin;
}

#[tokio::test]
async fn changes_need_a_fresh_sign_in() {
    let t = T::new().await;
    let fresh = t.browser_signin(None, "owner", "owner-passcode-1").await.2.unwrap();
    // the same browser, signed in an hour ago
    let v = fresh.trim_start_matches("ow_session=");
    let parts: Vec<&str> = v.split('.').collect();
    let old = session::issue_session(parts[2], parts[3], parts[0].parse().unwrap(), Some(crate::env::now_s() - 3600)).unwrap();
    let stale = format!("ow_session={old}");
    assert_eq!(t.get("/api/admin/people", Some(&stale)).await.0, 200, "reading is fine");
    let (s, v) = t.send(reqwest::Method::POST, "/api/admin/people", Some(&stale), Some(json!({ "username": "max", "name": "Max" }))).await;
    assert_eq!((s, v["reauth"].as_bool()), (StatusCode::FORBIDDEN, Some(true)));
    assert_eq!(t.send(reqwest::Method::POST, "/api/admin/people", Some(&fresh), Some(json!({ "username": "max", "name": "Max" }))).await.0, 200);
    // confirming it's you on the same browser replaces its record instead of adding one
    let again = t.browser_signin(Some(&fresh), "owner", "owner-passcode-1").await.2.unwrap();
    assert_eq!(t.get("/api/me", Some(&fresh)).await.1["data"]["signedIn"], false);
    assert_eq!(t.get("/api/devices", Some(&again)).await.1["data"]["browsers"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn first_start_sets_up_the_owner_once() {
    let t = T::build(false).await;
    assert_eq!(t.get("/api/setup", None).await.1["data"]["needed"], true);
    assert_eq!(t.get("/api/me", None).await.1["data"]["setupNeeded"], true);
    let body = |code: &str| json!({ "code": code, "name": "Alex", "username": "alex", "passcode": "blue-kite-42" });
    // no one can claim it without the link from the server's log
    assert_eq!(t.post("/api/setup", None, body("guess")).await.status(), StatusCode::FORBIDDEN);
    let (code, _) = t.st.setup.mint().unwrap();
    let r = t.post("/api/setup", None, json!({ "code": code, "name": "Alex", "username": "alex", "passcode": "short" })).await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST, "passcode rules apply");
    let r = t.post("/api/setup", None, body(&code)).await;
    assert_eq!(r.status(), StatusCode::OK);
    let c = cookie_of(&r, session::SESSION_COOKIE).expect("signed in");
    let (_, me) = t.get("/api/me", Some(&c)).await;
    assert_eq!((me["data"]["user"]["username"].as_str(), me["data"]["admin"].as_bool()), (Some("alex"), Some(true)));
    // closed for good, even with a fresh code
    let (again, _) = t.st.setup.mint().unwrap();
    assert_eq!(t.post("/api/setup", None, body(&again)).await.status(), StatusCode::GONE);
    assert_eq!(t.get("/api/setup", None).await.1["data"]["needed"], false);
    // and the owner signs in with the passcode they chose
    assert_eq!(t.browser_signin(None, "alex", "blue-kite-42").await.0, StatusCode::OK);
}

#[tokio::test]
async fn one_language_for_every_app() {
    let t = T::new().await;
    let c = t.browser_signin(None, "owner", "owner-passcode-1").await.2.unwrap();
    // automatic until they pick one: no claim, the apps follow the browser
    assert_eq!(t.get("/api/prefs", Some(&c)).await.1["data"]["locale"], Value::Null);
    let token = t.authorize(&c, "photos").await.unwrap();
    assert_eq!(t.check(&token, "photos", Some("state-abc123")).locale, None);
    assert!(!token_payload(&token).contains("locale"), "no claim at all while automatic");
    // a language OwnWing speaks, as a BCP 47 tag; anything else is refused
    for bad in [json!({ "locale": "klingon" }), json!({ "locale": "zh_CN" }), json!({ "locale": 7 }), json!({})] {
        assert_eq!(t.send(reqwest::Method::PUT, "/api/prefs", Some(&c), Some(bad.clone())).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (status, body) = t.send(reqwest::Method::PUT, "/api/prefs", Some(&c), Some(json!({ "locale": "zh-Hans-CN" }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"], json!({ "theme": "system", "locale": "zh-Hans-CN" }), "the theme is untouched");
    assert_eq!(t.get("/api/me", Some(&c)).await.1["data"]["locale"], "zh-Hans-CN");
    let token = t.authorize(&c, "photos").await.unwrap();
    assert_eq!(t.check(&token, "photos", Some("state-abc123")).locale.as_deref(), Some("zh-Hans-CN"));
    // and back to automatic
    assert_eq!(t.send(reqwest::Method::PUT, "/api/prefs", Some(&c), Some(json!({ "locale": "" }))).await.0, StatusCode::OK);
    assert_eq!(t.get("/api/me", Some(&c)).await.1["data"]["locale"], Value::Null);
}

/// A token's payload as JSON text.
fn token_payload(token: &str) -> String {
    String::from_utf8(base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token.split('.').nth(1).unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn one_theme_for_every_app_and_one_sign_out() {
    let t = T::new().await;
    let c = t.browser_signin(None, "owner", "owner-passcode-1").await.2.unwrap();
    assert_eq!(t.get("/api/prefs", Some(&c)).await.1["data"]["theme"], "system");
    assert_eq!(t.send(reqwest::Method::PUT, "/api/prefs", Some(&c), Some(json!({ "theme": "purple" }))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(t.send(reqwest::Method::PUT, "/api/prefs", Some(&c), Some(json!({ "theme": "dark" }))).await.0, StatusCode::OK);
    assert_eq!(t.get("/api/me", Some(&c)).await.1["data"]["theme"], "dark");
    // the apps get it in their sign-in token
    let token = t.authorize(&c, "photos").await.unwrap();
    assert_eq!(t.check(&token, "photos", Some("state-abc123")).theme.as_deref(), Some("dark"));
    // OwnWing-wide sign out: only an app's own registered address is followed back
    let r = t.http.get(format!("{}/oauth/logout?client_id=photos&post_logout_redirect_uri={}", t.base, urlencoding::encode("https://photos.example.com"))).header("cookie", &c).send().await.unwrap();
    assert_eq!(r.headers()["location"], "https://photos.example.com");
    let r = t.http.get(format!("{}/oauth/logout?client_id=photos&post_logout_redirect_uri={}", t.base, urlencoding::encode("https://evil.example/x"))).send().await.unwrap();
    assert_eq!(r.headers()["location"], "/signin");
    assert_eq!(t.get("/api/me", Some(&c)).await.1["data"]["signedIn"], false, "this browser is signed out");
}

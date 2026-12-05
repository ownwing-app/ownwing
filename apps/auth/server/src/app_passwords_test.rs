//! App passwords end to end over HTTP (`app_passwords.rs`): made behind a fresh check, listed,
//! checked on the internal address, rate-limited, revoked one by one and with a pause, and carried
//! by a setup profile.
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::flows_test::{T, cookie_of};

impl T {
    /// The apps' internal check (no proxy headers: the stack's network).
    async fn verify(&self, username: &str, password: &str, app: &str, address: &str) -> (StatusCode, Value) {
        let r = self.http.post(format!("{}/internal/app-passwords/verify", self.base)).json(&json!({ "username": username, "password": password, "app": app, "address": address })).send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    async fn owner(&self) -> String {
        let (s, v, c) = self.browser_signin(None, "owner", "owner-passcode-1").await;
        assert_eq!(s, 200, "{v}");
        c.unwrap()
    }

    /// Sam, a member who chose her passcode.
    async fn sam(&self, owner: &str) -> String {
        let (_, v) = self.send(Method::POST, "/api/admin/people", Some(owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
        let sub = v["data"]["person"]["sub"].as_str().unwrap().to_string();
        let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
        let r = self.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await;
        assert!(cookie_of(&r, "ow_session").is_some());
        sub
    }
}

#[tokio::test]
async fn create_list_verify_revoke() {
    let t = T::new().await;
    let owner = t.owner().await;
    let (s, v) = t.get("/api/account/app-passwords", Some(&owner)).await;
    assert_eq!(s, 200);
    assert_eq!(v["data"]["apps"], json!(["calendar", "reminders", "contacts"]), "Files is off in this install");
    assert_eq!(v["data"]["passwords"], json!([]));

    let (s, v) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": "Owner's iPhone", "apps": { "calendar": "write", "contacts": "read" } }))).await;
    assert_eq!(s, 200, "{v}");
    let pw = v["data"]["password"].as_str().unwrap().to_string();
    assert_eq!(pw.len(), 19);
    assert_eq!(v["data"]["appPassword"]["apps"], json!({ "calendar": "write", "contacts": "read" }));
    assert!(v["data"]["appPassword"].get("hash").is_none());
    let id = v["data"]["appPassword"]["id"].as_str().unwrap().to_string();

    // nothing it doesn't hold, nothing unknown, nothing off
    for (bad, why) in [(json!({ "files": "write" }), "Files is off"), (json!({ "mail": "read" }), "no such app"), (json!({ "calendar": "admin" }), "read or write"), (json!({}), "no app")] {
        let (s, _) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": "x", "apps": bad }))).await;
        assert_eq!(s, 400, "{why}");
    }
    let (s, _) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": " ", "apps": { "calendar": "read" } }))).await;
    assert_eq!(s, 400, "a name");

    let (s, v) = t.verify("owner", &pw, "calendar", "192.0.2.7").await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v, json!({ "sub": "owner", "username": "owner", "scopes": ["calendar:write"], "name": "Owner's iPhone" }));
    assert_eq!(t.verify("Owner", &pw.to_uppercase().replace('-', ""), "contacts", "192.0.2.7").await.1["scopes"], json!(["contacts:read"]), "typed any way");
    assert_eq!(t.verify("owner", &pw, "reminders", "192.0.2.7").await, (StatusCode::UNAUTHORIZED, json!({ "error": "invalid" })), "not for Reminders");
    assert_eq!(t.verify("owner", "abcd-efgh-ijkm-npqr", "calendar", "192.0.2.7").await.0, 401);
    assert_eq!(t.verify("nobody", &pw, "calendar", "192.0.2.7").await.0, 401);
    assert_eq!(t.verify("owner", &pw, "mail", "192.0.2.7").await.0, 401);

    // never through the proxy
    let r = t.http.post(format!("{}/internal/app-passwords/verify", t.base)).header("x-forwarded-for", "203.0.113.9").json(&json!({ "username": "owner", "password": pw, "app": "calendar" })).send().await.unwrap();
    assert_eq!(r.status(), 404);

    let (_, v) = t.get("/api/account/app-passwords", Some(&owner)).await;
    let listed = &v["data"]["passwords"][0];
    assert_eq!((listed["id"].as_str(), listed["name"].as_str(), listed["lastAddress"].as_str()), (Some(id.as_str()), Some("Owner's iPhone"), Some("192.0.2.7")));
    assert!(listed["lastUsedAt"].as_u64().is_some());

    // the phone: a step-up is needed to make one, not to list or revoke
    let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let access = tok["access_token"].as_str().unwrap();
    let (s, v) = t.bearer(Method::POST, "/api/account/app-passwords", access, Some(json!({ "name": "Mac", "apps": { "calendar": "read" } }))).await;
    assert_eq!((s, v["reauth"].as_bool()), (StatusCode::FORBIDDEN, Some(true)));
    assert_eq!(t.bearer(Method::GET, "/api/account/app-passwords", access, None).await.1["data"]["passwords"].as_array().unwrap().len(), 1);

    let (s, _) = t.bearer(Method::DELETE, "/api/account/app-passwords", access, Some(json!({ "id": id }))).await;
    assert_eq!(s, 200);
    assert_eq!(t.verify("owner", &pw, "calendar", "192.0.2.7").await.0, 401, "revoked");
    assert_eq!(t.send(Method::DELETE, "/api/account/app-passwords", Some(&owner), Some(json!({ "id": id }))).await.0, 404);

    // revoke all
    for name in ["A", "B"] {
        t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": name, "apps": { "calendar": "read" } }))).await;
    }
    let (_, v) = t.send(Method::DELETE, "/api/account/app-passwords", Some(&owner), Some(json!({ "id": "all" }))).await;
    assert_eq!(v["data"]["count"], 2);
}

#[tokio::test]
async fn an_app_ownwing_id_registers_needs_access_there() {
    let t = T::new().await;
    let owner = t.owner().await;
    t.st.apps.update("files", &json!({ "enabled": true })).unwrap();
    let sam = t.sam(&owner).await;
    let (_, v) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": "Laptop", "apps": { "files": "write" } }))).await;
    let pw = v["data"]["password"].as_str().unwrap().to_string();
    assert_eq!(t.verify("owner", &pw, "files", "192.0.2.8").await.1["scopes"], json!(["files:write"]));
    // Files turned off: the password stops opening it
    t.st.apps.update("files", &json!({ "enabled": false })).unwrap();
    assert_eq!(t.verify("owner", &pw, "files", "192.0.2.8").await.0, 401);
    // Sam has no role in any app: she can choose none of them
    t.st.apps.update("files", &json!({ "enabled": true })).unwrap();
    let person = t.st.users.edit(&sam, None, None, Some(Default::default()), None).unwrap();
    for app in crate::app_passwords::APPS {
        assert!(!crate::app_passwords::may_reach(&t.st, &person, app), "{app}");
    }
}

#[tokio::test]
async fn failed_checks_are_rate_limited_per_person_and_address() {
    let t = T::new().await;
    let owner = t.owner().await;
    let (_, v) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": "iPhone", "apps": { "calendar": "write" } }))).await;
    let pw = v["data"]["password"].as_str().unwrap().to_string();
    for i in 0..crate::app_passwords::MISSES_PER_PERSON {
        assert_eq!(t.verify("owner", "abcd-efgh-ijkm-npqr", "calendar", &format!("198.51.100.{i}")).await.0, 401);
    }
    let (s, v) = t.verify("owner", &pw, "calendar", "192.0.2.50").await;
    assert_eq!(s, 429, "even the right one, while limited");
    assert_eq!(v["error"], "rate_limited");
    assert!(v["retryAfter"].as_u64().is_some_and(|s| s > 0));
    // one address guessing many usernames
    for i in 0..crate::app_passwords::MISSES_PER_ADDRESS {
        t.verify(&format!("guess{i}"), "abcd-efgh-ijkm-npqr", "calendar", "203.0.113.5").await;
    }
    assert_eq!(t.verify("someone", "abcd-efgh-ijkm-npqr", "calendar", "203.0.113.5").await.0, 429);
    assert_eq!(t.verify("someone", "abcd-efgh-ijkm-npqr", "calendar", "203.0.113.6").await.0, 401, "another address isn't");
}

#[tokio::test]
async fn pausing_a_person_revokes_their_app_passwords() {
    let t = T::new().await;
    let owner = t.owner().await;
    let sam = t.sam(&owner).await;
    let (_, _, sam_cookie) = t.browser_signin(None, "sam", "blue-kite-42").await;
    let (s, v) = t.send(Method::POST, "/api/account/app-passwords", sam_cookie.as_deref(), Some(json!({ "name": "Sam's iPhone", "apps": { "contacts": "write" } }))).await;
    assert_eq!(s, 200, "{v}");
    let pw = v["data"]["password"].as_str().unwrap().to_string();
    assert_eq!(t.verify("sam", &pw, "contacts", "192.0.2.9").await.1["sub"], json!(sam));
    let (s, v) = t.send(Method::POST, &format!("/api/admin/people/{sam}/suspend"), Some(&owner), Some(json!({}))).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(t.verify("sam", &pw, "contacts", "192.0.2.9").await.0, 401);
    assert!(t.st.app_passwords.list(&sam).is_empty(), "gone, not only refused while paused");
}

fn between<'a>(s: &'a str, after: &str, until: &str) -> &'a str {
    let i = s.find(after).unwrap() + after.len();
    &s[i..i + s[i..].find(until).unwrap()]
}

#[tokio::test]
async fn a_setup_profile_carries_a_fresh_app_password_once() {
    let t = T::new().await;
    let owner = t.owner().await;
    std::fs::write(format!("{}/ca-root.crt", t.st.env.data), "-----BEGIN CERTIFICATE-----\nTUlJQg==\n-----END CERTIFICATE-----\n").unwrap();
    let (s, v) = t.send(Method::POST, "/api/account/app-passwords/profile", Some(&owner), Some(json!({ "name": "Owner's Mac" }))).await;
    assert_eq!(s, 200, "{v}");
    let url = v["data"]["url"].as_str().unwrap().to_string();
    assert!(url.starts_with("https://id.example.com/api/account/app-passwords/profile/"));
    assert_eq!(v["data"]["appPassword"]["apps"], json!({ "calendar": "write", "contacts": "write", "reminders": "write" }));
    let path = url.trim_start_matches("https://id.example.com");
    let r = t.http.get(format!("{}{path}", t.base)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "application/x-apple-aspen-config");
    let body = r.text().await.unwrap();
    assert!(body.contains("com.apple.caldav.account") && body.contains("com.apple.carddav.account") && body.contains("<data>TUlJQg==</data>"), "{body}");
    assert_eq!(between(&body, "<key>CalDAVHostName</key>\n\t\t\t<string>", "<"), "calendar.example.com", "the registered Calendar's own host");
    let pw = between(&body, "<key>CalDAVPassword</key>\n\t\t\t<string>", "<").to_string();
    assert_eq!(t.verify("owner", &pw, "reminders", "192.0.2.10").await.1["scopes"], json!(["reminders:write"]));
    // once
    assert_eq!(t.http.get(format!("{}{path}", t.base)).send().await.unwrap().status(), 410);
    // behind a fresh check
    let (_, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    let (s, _) = t.bearer(Method::POST, "/api/account/app-passwords/profile", tok["access_token"].as_str().unwrap(), Some(json!({}))).await;
    assert_eq!(s, 403);
}

/// `packages/contracts/auth/app-passwords.json`: run with the other fixtures
/// (`cargo test dump_fixtures -- --ignored --nocapture`).
#[tokio::test]
#[ignore]
async fn dump_fixtures_app_passwords() {
    let t = T::new().await;
    let owner = t.owner().await;
    let (_, created) = t.send(Method::POST, "/api/account/app-passwords", Some(&owner), Some(json!({ "name": "Alice's iPhone", "apps": { "calendar": "write", "contacts": "write", "reminders": "read" } }))).await;
    let pw = created["data"]["password"].as_str().unwrap().to_string();
    let (_, verified) = t.verify("owner", &pw, "calendar", "192.0.2.7").await;
    let (_, invalid) = t.verify("owner", "abcd-efgh-ijkm-npqr", "calendar", "192.0.2.7").await;
    for _ in 1..crate::app_passwords::MISSES_PER_PERSON {
        t.verify("owner", "abcd-efgh-ijkm-npqr", "calendar", "198.51.100.1").await;
    }
    let (_, limited) = t.verify("owner", &pw, "calendar", "192.0.2.7").await;
    let (_, profile) = t.send(Method::POST, "/api/account/app-passwords/profile", Some(&owner), Some(json!({ "name": "Alice's Mac" }))).await;
    let (_, list) = t.get("/api/account/app-passwords", Some(&owner)).await;
    let (_, revoked) = t.send(Method::DELETE, "/api/account/app-passwords", Some(&owner), Some(json!({ "id": "all" }))).await;
    let fixture = json!({ "list": list, "created": created, "profile": profile, "revoked": revoked, "verify": { "ok": verified, "invalid": invalid, "limited": limited } });
    println!("FIXTURE app-passwords.json {}", serde_json::to_string(&fixture).unwrap());
}

//! Notifications over HTTP (notifications.rs, packages/contracts/notifications/README.md): a core
//! app posts with OwnWing's internal key, an extension by its address, the person reads, marks,
//! clears and turns apps off; nothing comes in through the proxy or from a stranger.
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::flows_test::{INTERNAL_KEY, T};

/// The owner signed in; Files on (the tests' install has it off).
async fn signin(t: &T) -> String {
    t.st.apps.update("files", &json!({ "enabled": true })).unwrap();
    let (s, v, c) = t.browser_signin(None, "owner", "owner-passcode-1").await;
    assert_eq!(s, 200, "{v}");
    c.unwrap()
}

/// An internal call on the stack's network (127.0.0.1), with OwnWing's internal key or without.
async fn internal(t: &T, method: Method, path: &str, key: bool, body: Option<Value>) -> (StatusCode, Value) {
    let mut r = t.http.request(method, format!("{}{path}", t.base));
    if key {
        r = r.header(stack::service::HEADER, INTERNAL_KEY);
    }
    if let Some(b) = body {
        r = r.json(&b);
    }
    let r = r.send().await.unwrap();
    (r.status(), r.json().await.unwrap_or(Value::Null))
}

fn backup_failed() -> Value {
    json!({ "sub": "owner", "app": "photos", "kind": "backup.failed", "title": "Backup didn't finish", "body": "12 photos are waiting.", "url": "/backup", "actions": [{ "id": "retry", "title": "Try again", "url": "/backup?retry=1" }] })
}

#[tokio::test]
async fn a_core_app_posts_and_the_person_reads_marks_and_clears() {
    let t = T::new().await;
    let owner = signin(&t).await;
    let (s, v) = internal(&t, Method::POST, "/internal/notifications", true, Some(backup_failed())).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["kept"], true);
    let (s, v) = internal(&t, Method::POST, "/internal/notifications", true, Some(json!({ "sub": "owner", "app": "files", "kind": "share", "title": "Sam shared Taxes with you", "url": "/f/42", "key": "share-42" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");

    let (s, v) = t.get("/api/notifications", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    let d = &v["data"];
    assert_eq!(d["unread"], 2);
    assert_eq!(d["items"][0]["app"], "files", "newest first");
    let photos = &d["items"][1];
    assert_eq!(photos["url"], "https://photos.example.com/backup", "made absolute on the app's address");
    assert_eq!(photos["actions"][0]["url"], "https://photos.example.com/backup?retry=1");
    assert_eq!(photos["read"], false);
    assert_eq!(d["apps"].as_array().unwrap().iter().map(|a| a["app"].as_str().unwrap()).collect::<Vec<_>>(), ["photos", "files"], "the launcher's order");
    assert_eq!(d["apps"][0]["name"], "Photos");

    // one app's place
    let (_, v) = t.get("/api/notifications?app=photos", Some(&owner)).await;
    assert_eq!((v["data"]["items"].as_array().unwrap().len(), v["data"]["unread"].as_i64()), (1, Some(1)));
    // only the counts, for a badge
    let (_, v) = t.get("/api/notifications?limit=0", Some(&owner)).await;
    assert!(v["data"]["items"].as_array().unwrap().is_empty() && v["data"]["unread"] == 2 && v["data"]["next"].is_null());

    let id = photos["id"].as_str().unwrap();
    let (s, v) = t.send(Method::POST, "/api/notifications/read", Some(&owner), Some(json!({ "ids": [id] }))).await;
    assert_eq!((s, v["data"]["unread"].as_i64()), (StatusCode::OK, Some(1)));
    let (_, v) = t.send(Method::POST, "/api/notifications/clear", Some(&owner), Some(json!({ "app": "files" }))).await;
    assert_eq!(v["data"]["unread"], 0);
    let (_, v) = t.get("/api/notifications", Some(&owner)).await;
    assert_eq!(v["data"]["items"].as_array().unwrap().len(), 1);

    // an app's own page reads through its server: that person, that app only
    let (s, v) = internal(&t, Method::GET, "/internal/notifications?sub=owner&app=photos", true, None).await;
    assert_eq!((s, v["items"].as_array().unwrap().len()), (StatusCode::OK, 1), "{v}");
    let (_, v) = internal(&t, Method::POST, "/internal/notifications/clear", true, Some(json!({ "sub": "owner", "app": "photos" }))).await;
    assert_eq!(v["unread"], 0);
    let (_, v) = t.get("/api/notifications", Some(&owner)).await;
    assert!(v["data"]["items"].as_array().unwrap().is_empty());

    // unsigned: nothing
    assert_eq!(t.get("/api/notifications", None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_app_turned_off_posts_nothing() {
    let t = T::new().await;
    let owner = signin(&t).await;
    let (_, v) = t.get("/api/notifications/settings", Some(&owner)).await;
    let apps = v["data"]["apps"].as_array().unwrap();
    assert_eq!(apps[0]["app"], "ownwing", "OwnWing's own first");
    assert!(apps.iter().all(|a| a["on"] == true));
    let (s, v) = t.send(Method::PUT, "/api/notifications/settings", Some(&owner), Some(json!({ "app": "photos", "on": false }))).await;
    assert_eq!(s, 200, "{v}");
    assert!(v["data"]["apps"].as_array().unwrap().iter().any(|a| a["app"] == "photos" && a["on"] == false));
    let (s, v) = internal(&t, Method::POST, "/internal/notifications", true, Some(backup_failed())).await;
    assert_eq!((s, &v["kept"]), (StatusCode::OK, &json!(false)));
    let (_, v) = internal(&t, Method::GET, "/internal/notifications/person?sub=owner&app=photos", true, None).await;
    assert_eq!(v, json!({ "locale": "en", "on": false }));
    assert_eq!(t.send(Method::PUT, "/api/notifications/settings", Some(&owner), Some(json!({ "app": "nope", "on": false }))).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn only_the_stacks_apps_post_and_never_through_the_proxy() {
    let t = T::new().await;
    // no key, and not an extension's address
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", false, Some(backup_failed())).await.0, StatusCode::FORBIDDEN);
    // the key, but through the proxy
    let r = t.via.post(format!("{}/internal/notifications", t.base)).header(stack::service::HEADER, INTERNAL_KEY).header("x-real-ip", "10.0.0.1").json(&backup_failed()).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    // a core app names a core app, and paths stay on its address
    let mut b = backup_failed();
    b["app"] = json!("sample-notes");
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", true, Some(b)).await.0, StatusCode::BAD_REQUEST);
    let mut b = backup_failed();
    b["url"] = json!("https://elsewhere.example.com/");
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", true, Some(b)).await.0, StatusCode::BAD_REQUEST);
    // a person who isn't: nothing kept, nothing said about them
    let mut b = backup_failed();
    b["sub"] = json!("u_nobody0000");
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", true, Some(b)).await.1["kept"], false);
}

#[tokio::test]
async fn an_extension_posts_as_itself_by_its_address() {
    let t = T::new().await;
    let owner = signin(&t).await;
    crate::notifications::TEST_HOSTS.lock().unwrap().insert("sample-notes".into(), vec!["127.0.0.1".parse().unwrap()]);
    let note = json!({ "sub": "owner", "kind": "note.shared", "title": "Sam shared Groceries with you", "url": "/n/7" });
    let (s, v) = internal(&t, Method::POST, "/internal/notifications", false, Some(note.clone())).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    // only the kinds its manifest declares, only as itself
    let mut b = note.clone();
    b["kind"] = json!("digest");
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", false, Some(b)).await.0, StatusCode::BAD_REQUEST);
    let mut b = note.clone();
    b["app"] = json!("photos");
    assert_eq!(internal(&t, Method::POST, "/internal/notifications", false, Some(b)).await.0, StatusCode::FORBIDDEN);
    let (_, v) = internal(&t, Method::GET, "/internal/notifications?sub=owner", false, None).await;
    assert_eq!(v["items"][0]["url"], "https://sample-notes.example.com/n/7");
    assert_eq!(v["apps"][0]["name"], "Sample Notes");
    let (_, v) = t.get("/api/notifications?app=sample-notes", Some(&owner)).await;
    assert_eq!(v["data"]["unread"], 1);
    crate::notifications::TEST_HOSTS.lock().unwrap().remove("sample-notes");
}

#[tokio::test]
async fn a_new_device_tells_its_person() {
    let t = T::new().await;
    let (s, v) = t.phone_signin("owner", "owner-passcode-1", "Owner's iPhone", json!({})).await;
    assert_eq!(s, 200, "{v}");
    let access = v["access_token"].as_str().unwrap();
    let (s, v) = t.bearer(Method::GET, "/api/notifications", access, None).await;
    assert_eq!(s, 200, "{v}");
    let n = &v["data"]["items"][0];
    assert_eq!((n["app"].as_str(), n["kind"].as_str()), (Some("ownwing"), Some("device.new")));
    assert_eq!(n["title"], "New sign-in on Owner's iPhone");
    assert!(n["url"].as_str().unwrap().starts_with("https://ownwing.example.com/security/devices/"));
    assert_eq!(v["data"]["apps"][0], json!({ "app": "ownwing", "name": "OwnWing", "url": "https://ownwing.example.com", "unread": 1 }));
}

/// `cargo test dump_fixtures_notifications -- --ignored --nocapture` prints
/// packages/contracts/notifications/{list,settings}.json.
#[tokio::test]
#[ignore]
async fn dump_fixtures_notifications() {
    let t = T::new().await;
    let owner = signin(&t).await;
    let print = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    crate::notifications::new_device(&t.st, &t.st.users.get("owner").unwrap(), "d_example", "Alice's iPhone");
    for b in [
        backup_failed(),
        json!({ "sub": "owner", "app": "files", "kind": "share", "title": "Sam shared “Taxes” with you", "body": "A folder, can edit", "url": "/f/42" }),
        json!({ "sub": "owner", "app": "reminders", "kind": "reminder.due", "title": "Water the plants", "body": "Due now · Home", "url": "/r/9" }),
    ] {
        assert_eq!(internal(&t, Method::POST, "/internal/notifications", true, Some(b)).await.0, StatusCode::CREATED);
    }
    let (_, v) = t.get("/api/notifications", Some(&owner)).await;
    let id = v["data"]["items"][3]["id"].as_str().unwrap().to_string();
    t.send(Method::POST, "/api/notifications/read", Some(&owner), Some(json!({ "ids": [id] }))).await;
    print("list.json", &t.get("/api/notifications", Some(&owner)).await.1);
    t.send(Method::PUT, "/api/notifications/settings", Some(&owner), Some(json!({ "app": "notes", "on": false }))).await;
    print("settings.json", &t.get("/api/notifications/settings", Some(&owner)).await.1);
}

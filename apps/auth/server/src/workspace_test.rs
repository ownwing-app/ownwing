//! Across the apps over HTTP (workspace.rs): the search, storage and removing a person for good,
//! against fake apps that check what OwnWing ID sends them as a real app would.
use std::sync::{Arc, Mutex};

use axum::{Json, Router, extract::Query, http::HeaderMap, http::StatusCode, response::IntoResponse, routing::get, routing::post};
use reqwest::Method;
use serde_json::{Value, json};

use crate::flows_test::T;
use crate::token::{Expect, verify, verify_event};

/// A fake app: what it was asked (`calls`), answering as `fail` says ("export", "search", or none).
#[derive(Clone)]
struct Fake {
    id: &'static str,
    key: ed25519_dalek::VerifyingKey,
    calls: Arc<Mutex<Vec<String>>>,
    fail: Arc<Mutex<Option<&'static str>>>,
}

impl Fake {
    fn log(&self, s: String) {
        self.calls.lock().unwrap().push(s);
    }
    fn failing(&self, what: &str) -> bool {
        *self.fail.lock().unwrap() == Some(what)
    }
    /// The service token's person, when it is OwnWing ID's for this `evt`.
    fn service(&self, h: &HeaderMap, evt: &str) -> Option<String> {
        let tok = h.get("x-ownwing-service")?.to_str().ok()?;
        let e = verify_event(&self.key, tok, "https://id.example.com", self.id, crate::env::now_s()).ok()?;
        (e.evt == evt).then_some(e.sub)
    }

    async fn start(self) -> String {
        let (a, b, c, d, e) = (self.clone(), self.clone(), self.clone(), self.clone(), self.clone());
        let app = Router::new()
            .route(
                "/api/auth/phone",
                post(move |Json(v): Json<Value>| async move {
                    let tok = v["token"].as_str().unwrap_or("");
                    match verify(&a.key, tok, &Expect { issuer: "https://id.example.com", audience: a.id, nonce: None, now: crate::env::now_s() }) {
                        Ok(c) if c.amr == ["device"] && c.sid.as_deref().is_some_and(|s| s.starts_with("b_")) => {
                            a.log(format!("phone {}", c.sub));
                            Json(json!({ "token": format!("sess-{}", c.sub) })).into_response()
                        }
                        _ => StatusCode::UNAUTHORIZED.into_response(),
                    }
                }),
            )
            .route(
                "/api/search",
                get(move |h: HeaderMap, Query(q): Query<std::collections::HashMap<String, String>>| async move {
                    if b.failing("search") {
                        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                    }
                    let who = h.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    b.log(format!("search {} {} {}", who, q["q"], q["limit"]));
                    Json(json!({ "app": b.id, "items": [
                        { "id": 7, "title": "IMG_2011.jpg", "subtitle": "2026-11-02 · Lyon, France", "kind": "photo", "url": "/search?q=lease&photo=7", "date": 1792940246941i64, "thumb": "/t/00000000000000a7/s" },
                        { "id": "8", "title": "elsewhere", "kind": "pdf", "url": "https://evil.example.com/" }
                    ] }))
                    .into_response()
                }),
            )
            .route("/api/memories", get(|| async { Json(json!([{ "cover": "00ab12cd34ef5678", "count": 18, "kind": "on_this_day", "place": "Lyon", "years_ago": 1, "ids": [1] }])) }))
            .route(
                "/api/usage",
                get(move |h: HeaderMap| async move {
                    match c.service(&h, "usage") {
                        Some(sub) => Json(json!({ "app": c.id, "bytes": if sub == "owner" { 3000 } else { 1000 }, "items": 3 })).into_response(),
                        None => StatusCode::UNAUTHORIZED.into_response(),
                    }
                }),
            )
            .route(
                "/api/export",
                post(move |h: HeaderMap| async move {
                    let Some(sub) = d.service(&h, "export") else { return StatusCode::UNAUTHORIZED.into_response() };
                    d.log(format!("export {sub}"));
                    if d.failing("export") {
                        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                    }
                    ([("content-type", "application/zip")], format!("PK zip of {sub}")).into_response()
                }),
            )
            .route(
                "/api/erase",
                post(move |h: HeaderMap| async move {
                    let Some(sub) = e.service(&h, "erase") else { return StatusCode::UNAUTHORIZED.into_response() };
                    e.log(format!("erase {sub}"));
                    Json(json!({ "app": e.id, "erased": true })).into_response()
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }
}

/// Photos is a fake app answering everything; Files one that answers 404 to everything (an app
/// that keeps nothing of the kind).
async fn install() -> (T, Fake) {
    let t = T::new().await;
    let fake = Fake { id: "photos", key: t.st.key.verifying_key(), calls: Arc::default(), fail: Arc::default() };
    let url = fake.clone().start().await;
    t.st.apps.update("photos", &json!({ "eventsUrl": url })).unwrap();
    let empty = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let empty_url = format!("http://{}", empty.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(empty, Router::new()).await.unwrap() });
    t.st.apps.update("files", &json!({ "enabled": true, "eventsUrl": empty_url })).unwrap();
    // the test install's extension, Notes, Calendar, Reminders and Contacts aren't running here
    for id in ["sample-notes", "notes", "calendar", "reminders", "contacts"] {
        t.st.apps.update(id, &json!({ "enabled": false })).unwrap();
    }
    (t, fake)
}

async fn signin(t: &T, who: &str, passcode: &str) -> String {
    let (s, v, c) = t.browser_signin(None, who, passcode).await;
    assert_eq!(s, 200, "{v}");
    c.unwrap()
}

/// Sam, a member with Photos and a passcode; her sub.
async fn sam(t: &T, owner: &str) -> String {
    let (s, v) = t.send(Method::POST, "/api/admin/people", Some(owner), Some(json!({ "username": "sam", "name": "Sam", "kind": "member" }))).await;
    assert_eq!(s, 200, "{v}");
    let code = v["data"]["setupLink"].as_str().unwrap().split('#').nth(1).unwrap().to_string();
    assert_eq!(t.post("/api/welcome", None, json!({ "code": code, "passcode": "blue-kite-42" })).await.status(), 200);
    v["data"]["person"]["sub"].as_str().unwrap().to_string()
}

async fn wait_job(t: &T, owner: &str, sub: &str) -> Value {
    for _ in 0..100 {
        let (_, v) = t.get(&format!("/api/admin/people/{sub}/erase"), Some(owner)).await;
        if matches!(v["data"]["state"].as_str(), Some("done" | "failed")) {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the removal never finished")
}

#[tokio::test]
async fn search_across_apps() {
    let (t, fake) = install().await;
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    assert_eq!(t.get("/api/search?q=lease", None).await.0, 401);
    let (s, v) = t.get("/api/search?q=lease&limit=5", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    let groups = v["data"]["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 1, "Files answered 404: left out, not unavailable: {v}");
    assert_eq!((groups[0]["app"].as_str(), groups[0]["name"].as_str(), groups[0]["url"].as_str()), (Some("photos"), Some("Photos"), Some("https://photos.example.com")));
    let items = groups[0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "an address off the app's origin is dropped: {v}");
    assert_eq!(items[0]["url"], "https://photos.example.com/search?q=lease&photo=7");
    // the picture comes through OwnWing ID: the launcher's page can't use Photos' own cookie
    assert_eq!(items[0]["thumb"], "/api/hub/thumb?app=photos&path=%2Ft%2F00000000000000a7%2Fs");
    assert_eq!(items[0]["id"], "7");
    assert_eq!(v["data"]["unavailable"], json!([]));
    // the app was asked as the owner, through a session traded once and kept
    t.get("/api/search?q=kite&limit=5", Some(&owner)).await;
    let calls = fake.calls.lock().unwrap().clone();
    assert_eq!(calls.iter().filter(|c| c.starts_with("phone")).count(), 1, "{calls:?}");
    assert!(calls.contains(&"search Bearer sess-owner lease 5".to_string()), "{calls:?}");
    // an app that fails is named; nothing asked for an empty question
    *fake.fail.lock().unwrap() = Some("search");
    let (_, v) = t.get("/api/search?q=lease", Some(&owner)).await;
    assert_eq!((v["data"]["groups"].as_array().unwrap().len(), v["data"]["unavailable"].clone()), (0, json!(["photos"])));
    let (_, v) = t.get("/api/search?q=%20", Some(&owner)).await;
    assert_eq!(v["data"]["groups"], json!([]));
    // Sam has no Files and her own sessions in the apps
    let sam_sub = sam(&t, &owner).await;
    *fake.fail.lock().unwrap() = None;
    let sam = signin(&t, "sam", "blue-kite-42").await;
    let (_, v) = t.get("/api/search?q=lease", Some(&sam)).await;
    assert_eq!(v["data"]["groups"][0]["app"], "photos");
    assert!(fake.calls.lock().unwrap().contains(&format!("search Bearer sess-{sam_sub} lease 8")));
}

#[tokio::test]
async fn the_hub() {
    let (t, _fake) = install().await;
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    assert_eq!(t.get("/api/hub", None).await.0, 401);
    let (s, v) = t.get("/api/hub", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    // a memory from Photos; no Calendar, Reminders or Notes here, and Files had no recent list
    assert_eq!(v["data"]["memory"]["cover"], "/api/hub/thumb?app=photos&path=%2Ft%2F00ab12cd34ef5678%2Fm");
    // that picture is for a signed-in person only, and only ever an app's own /t/ path
    assert_eq!(t.get("/api/hub/thumb?app=photos&path=%2Ft%2F00ab12cd34ef5678%2Fm", None).await.0, 401);
    assert_eq!(t.get("/api/hub/thumb?app=photos&path=%2Fapi%2Fexport", Some(&owner)).await.0, 404);
    assert_eq!(t.get("/api/hub/thumb?app=nowhere&path=%2Ft%2F1%2Fs", Some(&owner)).await.0, 404);
    assert_eq!(v["data"]["memory"]["url"], "https://photos.example.com/memories");
    assert_eq!((v["data"]["today"].clone(), v["data"]["recent"].clone(), v["data"]["note"].clone()), (json!([]), Value::Null, Value::Null));
}

#[tokio::test]
async fn storage_per_person() {
    let (t, _fake) = install().await;
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    let sam_sub = sam(&t, &owner).await;
    let (s, v) = t.get("/api/account/storage", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"], json!({ "sub": "owner", "total": 3000, "quotaBytes": null, "over": false, "apps": [{ "app": "photos", "name": "Photos", "bytes": 3000, "items": 3 }], "unavailable": [] }));
    // a soft quota: over it, it says so; nothing is refused
    let (s, _) = t.send(Method::PATCH, &format!("/api/admin/people/{sam_sub}"), Some(&owner), Some(json!({ "quotaBytes": 500 }))).await;
    assert_eq!(s, 200);
    let (_, v) = t.get(&format!("/api/admin/people/{sam_sub}/storage"), Some(&owner)).await;
    assert_eq!((v["data"]["total"].as_u64(), v["data"]["quotaBytes"].as_u64(), v["data"]["over"].as_bool()), (Some(1000), Some(500), Some(true)));
    let (_, v) = t.get("/api/admin/storage", Some(&owner)).await;
    assert_eq!(v["data"]["people"].as_array().unwrap().len(), 2);
    // Sam sees her own, not anyone else's
    let sam = signin(&t, "sam", "blue-kite-42").await;
    let (_, v) = t.get("/api/account/storage", Some(&sam)).await;
    assert_eq!(v["data"]["sub"], sam_sub.as_str());
    assert_eq!(t.get("/api/admin/storage", Some(&sam)).await.0, 403);
    assert_eq!(t.get("/api/admin/people/owner/storage", Some(&sam)).await.0, 403);
}

#[tokio::test]
async fn removing_a_person_for_good() {
    let (t, fake) = install().await;
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    let sam_sub = sam(&t, &owner).await;
    let erase = |sub: String, confirm: &'static str| {
        let owner = owner.clone();
        let t = &t;
        async move { t.send(Method::POST, &format!("/api/admin/people/{sub}/erase"), Some(&owner), Some(json!({ "confirm": confirm }))).await }
    };
    // typed: their username, nothing else; never the owner, never yourself; admins only
    assert_eq!(erase(sam_sub.clone(), "Sam").await.0, 400);
    assert_eq!(erase("owner".into(), "owner").await.0, 403);
    let sam = signin(&t, "sam", "blue-kite-42").await;
    assert_eq!(t.send(Method::POST, "/api/admin/people/owner/erase", Some(&sam), Some(json!({ "confirm": "owner" }))).await.0, 403);
    // an export that fails stops it before anything is erased
    *fake.fail.lock().unwrap() = Some("export");
    let (s, v) = erase(sam_sub.clone(), "sam").await;
    assert_eq!(s, 202, "{v}");
    let v = wait_job(&t, &owner, &sam_sub).await;
    assert_eq!(v["data"]["state"], "failed", "{v}");
    assert!(!fake.calls.lock().unwrap().iter().any(|c| c.starts_with("erase")));
    assert_eq!(t.st.users.get(&sam_sub).unwrap().status, crate::users::Status::Suspended, "paused, still here");
    // then for real: every export, every erase, then OwnWing ID
    *fake.fail.lock().unwrap() = None;
    let (s, v) = erase(sam_sub.clone(), "sam").await;
    assert_eq!(s, 202, "{v}");
    let v = wait_job(&t, &owner, &sam_sub).await;
    assert_eq!(v["data"]["state"], "done", "{v}");
    let calls = fake.calls.lock().unwrap().clone();
    let ex = calls.iter().rposition(|c| *c == format!("export {sam_sub}")).unwrap();
    let er = calls.iter().position(|c| *c == format!("erase {sam_sub}")).unwrap();
    assert!(ex < er, "{calls:?}");
    let folder = v["data"]["archive"].as_str().unwrap();
    assert!(folder.starts_with("sam-"));
    let zip = std::path::Path::new(&t.st.env.data).join("archive").join(folder).join("photos.zip");
    assert_eq!(std::fs::read_to_string(zip).unwrap(), format!("PK zip of {sam_sub}"));
    assert!(!std::path::Path::new(&t.st.env.data).join("archive").join(folder).join("files.zip").exists(), "Files had nothing");
    assert_eq!(v["data"]["apps"][0], json!({ "app": "photos", "name": "Photos", "exported": true, "erased": true }));
    assert_eq!(t.st.users.get(&sam_sub).unwrap().status, crate::users::Status::Removed);
    assert_eq!(t.get("/api/me", Some(&sam)).await.1["data"]["signedIn"], false);
    let (_, audit) = t.get("/api/admin/audit", Some(&owner)).await;
    assert!(audit.to_string().contains("admin.erase"), "{audit}");
}

/// The fixtures `packages/contracts/auth/{search,storage,erase}.json` (`cargo test dump_fixtures -- --ignored
/// --nocapture`, with the others).
#[tokio::test]
#[ignore]
async fn dump_fixtures_workspace() {
    let (t, _fake) = install().await;
    let print = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    let sam_sub = sam(&t, &owner).await;
    t.send(Method::PATCH, &format!("/api/admin/people/{sam_sub}"), Some(&owner), Some(json!({ "quotaBytes": 10_737_418_240u64 }))).await;
    print("search.json", &t.get("/api/search?q=lease&limit=8", Some(&owner)).await.1);
    print("storage.json", &t.get(&format!("/api/admin/people/{sam_sub}/storage"), Some(&owner)).await.1);
    t.send(Method::POST, &format!("/api/admin/people/{sam_sub}/erase"), Some(&owner), Some(json!({ "confirm": "sam" }))).await;
    print("erase.json", &wait_job(&t, &owner, &sam_sub).await);
}

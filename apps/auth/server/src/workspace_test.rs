//! Across the apps over HTTP (workspace.rs): the search, storage and removing a person for good,
//! against fake apps that check what OwnWing sends them as a real app would.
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
    /// Which app a request is for: like the real Calendar server, a fake Calendar also answers
    /// Reminders, told apart by the host the request names.
    fn app_of(&self, h: &HeaderMap) -> &'static str {
        let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
        if self.id == "calendar" && host.starts_with("reminders.") { "reminders" } else { self.id }
    }
    /// The service token's person, when it is OwnWing's for this `evt`.
    fn service(&self, h: &HeaderMap, evt: &str) -> Option<String> {
        let tok = h.get("x-ownwing-service")?.to_str().ok()?;
        let e = verify_event(&self.key, tok, "https://ownwing.example.com", self.id, crate::env::now_s()).ok()?;
        (e.evt == evt).then_some(e.sub)
    }

    async fn start(self) -> String {
        let (a, b, c, d, e, f) = (self.clone(), self.clone(), self.clone(), self.clone(), self.clone(), self.clone());
        let app = Router::new()
            .route(
                "/api/auth/phone",
                post(move |h: HeaderMap, Json(v): Json<Value>| async move {
                    let tok = v["token"].as_str().unwrap_or("");
                    let app = a.app_of(&h);
                    match verify(&a.key, tok, &Expect { issuer: "https://ownwing.example.com", audience: app, nonce: None, now: crate::env::now_s() }) {
                        // a browser's session (`b_`) or a phone's (`d_`), never a fresh check
                        Ok(c) if c.amr == ["device"] && c.sid.as_deref().is_some_and(|s| s.starts_with("b_") || s.starts_with("d_")) => {
                            a.log(format!("phone {} {}", c.sub, &c.sid.as_deref().unwrap_or("")[..2]));
                            // as the real apps answer: Photos with a session cookie only, the others with a token
                            if app == "photos" {
                                ([("set-cookie", format!("photos_session=sess-{}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400", c.sub))], Json(json!({ "ok": true }))).into_response()
                            } else {
                                Json(json!({ "token": format!("sess-{}", c.sub) })).into_response()
                            }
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
                    let who = h.get("authorization").or_else(|| h.get("cookie")).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    let app = b.app_of(&h);
                    b.log(format!("search {} {} {}", who, q["q"], q["limit"]));
                    Json(json!({ "app": app, "items": hits(app) })).into_response()
                }),
            )
            .route(
                "/api/today",
                get(move |Query(q): Query<std::collections::HashMap<String, String>>| async move {
                    f.log(format!("today {} {}", q["days"], q.get("tz").map_or("-", |z| z)));
                    Json(json!({ "app": f.id, "items": today(f.id) }))
                }),
            )
            .route("/t/{id}/{size}", get(|| async { ([("content-type", "image/jpeg")], "JPEG").into_response() }))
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

/// What a fake app finds (made up; each kind of app its own kind of thing), one off its origin.
fn hits(app: &str) -> Value {
    let mut items = match app {
        "files" => json!([
            { "id": "42", "title": "Lease 2026.pdf", "subtitle": "Documents / Home", "kind": "pdf", "url": "/drive/3?open=42", "date": 1792940246941i64 },
            { "id": "3", "title": "Lease", "subtitle": "Documents", "kind": "folder", "url": "/drive/3" }
        ]),
        "notes" => json!([{ "id": "n1", "title": "Lease renewal checklist", "subtitle": "Home", "kind": "note", "url": "/n/n1", "date": 1792940246941i64 }]),
        "reminders" => json!([{ "id": "r1", "title": "Call the landlord about the lease", "subtitle": "Home", "kind": "reminder", "url": "/list/alex/home/r1" }]),
        "calendar" => json!([{ "id": "alex/calendar/e3", "title": "Lease signing", "subtitle": "Agency · 12 Main Street", "kind": "event", "url": "/event/alex/calendar/e3", "date": 1793030400000i64 }]),
        _ => json!([{ "id": 7, "title": "IMG_2011.jpg", "subtitle": "2026-11-02 · Lyon, France", "kind": "photo", "url": "/search?q=lease&photo=7", "date": 1792940246941i64, "thumb": "/t/00000000000000a7/s" }]),
    };
    items.as_array_mut().unwrap().push(json!({ "id": "8", "title": "elsewhere", "kind": "pdf", "url": "https://evil.example.com/" }));
    items
}

/// A fake Calendar's or Reminders' Today, one off its origin.
fn today(app: &str) -> Value {
    if app == "reminders" {
        return json!([{ "id": "r1", "title": "Call the landlord", "kind": "reminder", "url": "/list/alex/home/r1", "due": 1792944000000i64, "color": "#2DBE8D" }]);
    }
    json!([
        { "id": "e2", "title": "Dentist", "kind": "event", "url": "/event/alex/calendar/e2", "subtitle": "12 Main Street", "start": 1792951200000i64, "end": 1792954800000i64, "allDay": false, "color": "#36A9FF" },
        { "id": "e1", "title": "Standup", "kind": "event", "url": "/event/alex/calendar/e1", "start": 1792940400000i64, "end": 1792941300000i64, "allDay": false, "color": "#FF6152" },
        { "id": "x", "title": "elsewhere", "kind": "event", "url": "https://evil.example.com/" }
    ])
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

/// A fake `app` (Calendar answers Today, Files its own hits); its address.
async fn fake(t: &T, app: &'static str) -> String {
    Fake { id: app, key: t.st.key.verifying_key(), calls: Arc::default(), fail: Arc::default() }.start().await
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
    // the picture comes through OwnWing: the launcher's page can't use Photos' own cookie
    assert_eq!(items[0]["thumb"], "/api/hub/thumb?app=photos&path=%2Ft%2F00000000000000a7%2Fs");
    assert_eq!(items[0]["id"], "7");
    assert_eq!(v["data"]["unavailable"], json!([]));
    // the app was asked as the owner, through a session traded once and kept
    t.get("/api/search?q=kite&limit=5", Some(&owner)).await;
    let calls = fake.calls.lock().unwrap().clone();
    assert_eq!(calls.iter().filter(|c| c.starts_with("phone")).count(), 1, "{calls:?}");
    assert!(calls.contains(&"search photos_session=sess-owner lease 5".to_string()), "{calls:?}");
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
    assert!(fake.calls.lock().unwrap().contains(&format!("search photos_session=sess-{sam_sub} lease 8")));
}

#[tokio::test]
async fn the_phones_ask_the_same_search() {
    let (t, fake) = install().await;
    let (s, tok) = t.phone_signin("owner", "owner-passcode-1", "iPhone", json!({})).await;
    assert_eq!(s, 200, "{tok}");
    let access = tok["access_token"].as_str().unwrap();
    let (s, v) = t.bearer(Method::GET, "/api/search?q=lease&limit=5", access, None).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["groups"][0]["items"][0]["url"], "https://photos.example.com/search?q=lease&photo=7");
    // the app saw the phone's own session, not a browser's
    assert!(fake.calls.lock().unwrap().contains(&"phone owner d_".to_string()), "{:?}", fake.calls.lock().unwrap());
    // its pictures too, with the same token; anything else is refused
    let r = t.http.get(format!("{}/api/hub/thumb?app=photos&path=%2Ft%2F00000000000000a7%2Fs", t.base)).bearer_auth(access).send().await.unwrap();
    assert_eq!((r.status().as_u16(), r.text().await.unwrap()), (200, "JPEG".to_string()));
    assert_eq!(t.bearer(Method::GET, "/api/search?q=lease", "not-a-token", None).await.0, 401);
    assert_eq!(t.bearer(Method::GET, "/api/hub", "not-a-token", None).await.0, 401);
}

/// Calendar and Reminders are one server: each is asked with its own host, so the server signs in
/// the right app and searches the right things (events, reminders).
#[tokio::test]
async fn one_server_answers_two_apps() {
    let (t, _fake) = install().await;
    let url = fake(&t, "calendar").await;
    for id in ["calendar", "reminders"] {
        t.st.apps.update(id, &json!({ "enabled": true, "eventsUrl": url })).unwrap();
    }
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    let (s, v) = t.get("/api/search?q=lease", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"]["unavailable"], json!([]), "{v}");
    let group = |app: &str| v["data"]["groups"].as_array().unwrap().iter().find(|g| g["app"] == app).cloned().unwrap_or_else(|| panic!("no {app}: {v}"));
    assert_eq!(group("calendar")["items"][0]["kind"], "event");
    assert_eq!(group("reminders")["items"][0]["kind"], "reminder");
    assert_eq!(group("reminders")["items"][0]["url"], "https://reminders.example.com/list/alex/home/r1");
}

#[tokio::test]
async fn only_apps_that_answer_search_are_asked() {
    let t = T::new().await;
    let app = |id: &str| t.st.apps.get(id).unwrap();
    // every core app, at its service
    let files = crate::workspace::search_url(&t.st, &app("files")).unwrap();
    assert!(files.ends_with("/api/search"), "{files}");
    // an extension at what its manifest's `search` says, on its service
    assert_eq!(crate::workspace::search_url(&t.st, &app("sample-notes")).as_deref(), Some("http://sample-notes:3000/api/v1/search"));
    // an application that isn't a core app or a declaring extension: never asked
    let mut other = app("sample-notes");
    other.id = "elsewhere".into();
    assert_eq!(crate::workspace::search_url(&t.st, &other), None);
}

#[tokio::test]
async fn the_hub() {
    let (t, _fake) = install().await;
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    assert_eq!(t.get("/api/hub", None).await.0, 401);
    // no Calendar or Reminders: nothing today
    let (s, v) = t.get("/api/hub", Some(&owner)).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["data"], json!({ "today": [] }));
    // Calendar here (the fake answers today): its events by time, addresses made absolute, one off its origin dropped
    let calendar = Fake { id: "calendar", key: t.st.key.verifying_key(), calls: Arc::default(), fail: Arc::default() };
    let url = calendar.clone().start().await;
    t.st.apps.update("calendar", &json!({ "enabled": true, "eventsUrl": url })).unwrap();
    // the device's zone goes with the question; what isn't one doesn't
    for (tz, said) in [("?tz=America%2FToronto", "today 1 America/Toronto"), ("?tz=x%26days%3D9", "today 1 -")] {
        t.get(&format!("/api/hub{tz}"), Some(&owner)).await;
        assert_eq!(calendar.calls.lock().unwrap().last().unwrap(), said);
    }
    let (_, v) = t.get("/api/hub", Some(&owner)).await;
    let today = v["data"]["today"].as_array().unwrap();
    assert_eq!(today.iter().map(|x| x["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Standup", "Dentist"], "{v}");
    assert_eq!((today[0]["app"].as_str(), today[0]["url"].as_str()), (Some("calendar"), Some("https://calendar.example.com/event/alex/calendar/e1")));
    // a picture is for a signed-in person only, and only ever an app's own /t/ path
    assert_eq!(t.get("/api/hub/thumb?app=photos&path=%2Ft%2F00ab12cd34ef5678%2Fm", None).await.0, 401);
    assert_eq!(t.get("/api/hub/thumb?app=photos&path=%2Ft%2F00ab12cd34ef5678%2Fm", Some(&owner)).await.0, 200);
    assert_eq!(t.get("/api/hub/thumb?app=photos&path=%2Fapi%2Fexport", Some(&owner)).await.0, 404);
    assert_eq!(t.get("/api/hub/thumb?app=nowhere&path=%2Ft%2F1%2Fs", Some(&owner)).await.0, 404);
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
    // then for real: every export, every erase, then OwnWing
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

/// The fixtures `packages/contracts/auth/{search,hub,storage,erase}.json` (`cargo test dump_fixtures -- --ignored
/// --nocapture`, with the others).
#[tokio::test]
#[ignore]
async fn dump_fixtures_workspace() {
    let (t, _fake) = install().await;
    let print = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    let owner = signin(&t, "owner", "owner-passcode-1").await;
    let sam_sub = sam(&t, &owner).await;
    t.send(Method::PATCH, &format!("/api/admin/people/{sam_sub}"), Some(&owner), Some(json!({ "quotaBytes": 10_737_418_240u64 }))).await;
    for app in ["files", "notes", "calendar", "reminders"] {
        let url = fake(&t, app).await;
        t.st.apps.update(app, &json!({ "enabled": true, "eventsUrl": url })).unwrap();
    }
    print("search.json", &t.get("/api/search?q=lease&limit=5", Some(&owner)).await.1);
    print("hub.json", &t.get("/api/hub", Some(&owner)).await.1);
    print("storage.json", &t.get(&format!("/api/admin/people/{sam_sub}/storage"), Some(&owner)).await.1);
    t.send(Method::POST, &format!("/api/admin/people/{sam_sub}/erase"), Some(&owner), Some(json!({ "confirm": "sam" }))).await;
    print("erase.json", &wait_job(&t, &owner, &sam_sub).await);
}

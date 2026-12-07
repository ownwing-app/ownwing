//! OwnWing's notifications (ADR 0019), through the real router and a fake OwnWing on 127.0.0.1 that
//! records what it is sent: a share, a filled file request and a low drive are posted with the key
//! and in the person's language, and Files' own Notifications page answers for the session's person only.
use super::*;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use stack::{Notifier, ServiceKey};

const KEY: &str = "test-internal-key-0123456789-abcdefghij";
const SAM: &str = "u_samsamsams";

type Seen = Arc<Mutex<Vec<(String, Option<String>, Value)>>>;

/// A fake OwnWing: records every call (path, the key header, the body or query) and answers
/// like the real internal routes, Sara's language being French.
async fn fake() -> (String, Seen) {
    let seen: Seen = Arc::default();
    async fn record(seen: &Seen, path: &str, h: &HeaderMap, v: Value) {
        seen.lock().unwrap().push((path.into(), h.get("x-ownwing-internal-key").and_then(|k| k.to_str().ok()).map(str::to_string), v));
    }
    let app = Router::new()
        .route(
            "/internal/notifications",
            post(|State(s): State<Seen>, h: HeaderMap, axum::Json(v): axum::Json<Value>| async move {
                record(&s, "post", &h, v).await;
                (StatusCode::CREATED, axum::Json(json!({ "id": "n_x", "kept": true })))
            })
            .get(|State(s): State<Seen>, h: HeaderMap, axum::extract::Query(q): axum::extract::Query<HashMap<String, String>>| async move {
                record(&s, "list", &h, json!(q)).await;
                axum::Json(json!({ "items": [], "unread": 0, "apps": [], "next": null }))
            }),
        )
        .route(
            "/internal/notifications/person",
            get(|axum::extract::Query(q): axum::extract::Query<HashMap<String, String>>| async move {
                let locale = if q.get("sub").map(String::as_str) == Some(SARA) { "fr" } else { "en" };
                axum::Json(json!({ "locale": locale, "on": true }))
            }),
        )
        .route(
            "/internal/notifications/read",
            post(|State(s): State<Seen>, h: HeaderMap, axum::Json(v): axum::Json<Value>| async move {
                record(&s, "read", &h, v).await;
                axum::Json(json!({ "unread": 0 }))
            }),
        )
        .with_state(seen.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, seen)
}

impl T {
    /// A test server whose notifications go to `url` with `key`; Sara's catalog speaks French.
    fn notifying(url: &str, key: &str) -> T {
        let root = std::env::temp_dir().join(format!("files-test-{}", crate::session::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("users")).unwrap();
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/index.html"), "<!doctype html><title>Files</title>").unwrap();
        let issuer = TestIssuer::new();
        let cfg = Config::scratch(&root);
        std::fs::create_dir_all(&cfg.locales).unwrap();
        std::fs::write(cfg.locales.join("fr.json"), r#"{"files.notify.share": "{name} a partagé « {item} » avec vous"}"#).unwrap();
        let auth = dav::StaticAuth::default();
        let notifier = Notifier::new(url, ServiceKey::new(key));
        let app = App::with_notifier(cfg, issuer.ownwing_id(), Box::new(auth), notifier).unwrap();
        T { router: api::router(app.clone()), app, root, issuer }
    }
}

async fn posted(seen: &Seen, n: usize) -> Vec<(Option<String>, Value)> {
    for _ in 0..100 {
        let v: Vec<_> = seen.lock().unwrap().iter().filter(|(p, _, _)| p == "post").map(|(_, k, b)| (k.clone(), b.clone())).collect();
        if v.len() >= n {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("OwnWing was sent {:?}", seen.lock().unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_is_posted_to_the_person_in_their_language() {
    let (url, seen) = fake().await;
    let t = T::notifying(&url, KEY);
    let alex = t.session("owner", "alex", "files share links shared");
    t.session(SARA, "sara", "files share links shared");
    t.session(SAM, "sam", "files share links shared");
    let trip = t.folder(&alex, 1, "Trip").await;
    let (s, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    assert_eq!(s, 200, "{g}");
    let (s, _) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SAM }, "role": "viewer" }))).await;
    assert_eq!(s, 200);
    let got = posted(&seen, 2).await;
    assert!(got.iter().all(|(k, _)| k.as_deref() == Some(KEY)));
    let to = |sub: &str| got.iter().find(|(_, b)| b["sub"] == sub).unwrap().1.clone();
    let key = g["grant"]["id"].as_str().unwrap();
    let (fr, en) = (to(SARA), to(SAM));
    assert_eq!((fr["app"].as_str(), fr["kind"].as_str()), (Some("files"), Some("share")));
    assert_eq!(fr["title"], "alex a partagé « Trip » avec vous");
    assert_eq!(en["title"], "alex shared “Trip” with you");
    assert_eq!(fr["url"], format!("/shared/{key}"));
    assert_eq!(fr["key"], format!("share-{key}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_filled_request_tells_its_owner() {
    let (url, seen) = fake().await;
    let t = T::notifying(&url, KEY);
    let alex = t.session("owner", "alex", "files share links shared");
    let inbox = t.folder(&alex, 1, "Inbox").await;
    let (_, v) = t.call("POST", "/api/links", &alex, Some(json!({ "node": inbox, "kind": "request" }))).await;
    let token = v["link"]["token"].as_str().unwrap();
    let (s, _) = t.upload_via(&format!("/api/public/{token}"), &[("x-real-ip", "192.168.1.20")], json!({ "name": "scan.pdf", "size": 3, "from": "Sam" }), b"pdf").await;
    assert_eq!(s, 200);
    let got = posted(&seen, 1).await;
    let n = &got[0].1;
    assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some("owner"), Some("files"), Some("request.filled")));
    assert_eq!(n["title"], "Sam sent “scan.pdf”");
    assert_eq!(n["url"], format!("/drive/{inbox}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_low_drive_is_one_row_for_its_owner() {
    assert!(crate::notify::low(9, 100) && !crate::notify::low(10, 100) && !crate::notify::low(0, 0));
    let (url, seen) = fake().await;
    let t = T::notifying(&url, KEY);
    crate::notify::storage_low(&t.app, "owner", 7, 100);
    let n = posted(&seen, 1).await.remove(0).1;
    assert_eq!((n["kind"].as_str(), n["key"].as_str(), n["sub"].as_str()), (Some("storage.low"), Some("storage"), Some("owner")));
    assert_eq!(n["body"], "Only 7% of the space is left.");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_reads_for_the_signed_in_person_only() {
    let (url, seen) = fake().await;
    let t = T::notifying(&url, KEY);
    let alex = t.session("owner", "alex", "files");
    let sara = t.session(SARA, "sara", "files");
    let (s, v) = t.call("GET", "/api/notifications?limit=5&sub=owner", &sara, None).await;
    assert_eq!((s.as_u16(), v["unread"].as_i64()), (200, Some(0)), "{v}");
    let (s, _) = t.call("POST", "/api/notifications/read", &alex, Some(json!({ "ids": ["n_1"], "sub": SARA }))).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("POST", "/api/notifications/clear", "", None).await;
    assert_eq!(s, 401);
    let seen = seen.lock().unwrap();
    let list = seen.iter().find(|(p, _, _)| p == "list").unwrap();
    assert_eq!((list.2["sub"].as_str(), list.2["app"].as_str(), list.2["limit"].as_str()), (Some(SARA), Some("files"), Some("5")), "the query's sub is ignored");
    assert_eq!(list.1.as_deref(), Some(KEY));
    let read = seen.iter().find(|(p, _, _)| p == "read").unwrap();
    assert_eq!((read.2["sub"].as_str(), read.2["ids"][0].as_str()), (Some("owner"), Some("n_1")));
}

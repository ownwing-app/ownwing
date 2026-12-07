//! OwnWing's notifications (ADR 0019), through the real router and a fake OwnWing on 127.0.0.1 that
//! records what it is sent: a share is posted with the key and in the person's language, and
//! Notes' own Notifications page answers for the session's person only.
use super::*;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use stack::{Notifier, ServiceKey};
use std::collections::HashMap;
use std::sync::Mutex;

const KEY: &str = "test-internal-key-0123456789-abcdefghij";

type Seen = Arc<Mutex<Vec<(String, Option<String>, Value)>>>;

fn record(seen: &Seen, path: &str, h: &HeaderMap, v: Value) {
    seen.lock().unwrap().push((path.into(), h.get("x-ownwing-internal-key").and_then(|k| k.to_str().ok()).map(str::to_string), v));
}

/// A fake OwnWing: records every call (path, the key header, the body or query); Sam's language is French.
async fn fake() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let app = Router::new()
        .route(
            "/internal/notifications",
            post(|State(s): State<Seen>, h: HeaderMap, axum::Json(v): axum::Json<Value>| async move {
                record(&s, "post", &h, v);
                (StatusCode::CREATED, axum::Json(json!({ "id": "n_x", "kept": true })))
            })
            .get(|State(s): State<Seen>, h: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
                record(&s, "list", &h, json!(q));
                axum::Json(json!({ "items": [], "unread": 0, "apps": [], "next": null }))
            }),
        )
        .route(
            "/internal/notifications/person",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                let locale = if q.get("sub").map(String::as_str) == Some(SAM) { "fr" } else { "en" };
                axum::Json(json!({ "locale": locale, "on": true }))
            }),
        )
        .route(
            "/internal/notifications/clear",
            post(|State(s): State<Seen>, h: HeaderMap, axum::Json(v): axum::Json<Value>| async move {
                record(&s, "clear", &h, v);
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
    /// A test server whose notifications go to `url`; Sam's catalog speaks French.
    fn notifying(url: &str) -> T {
        let root = std::env::temp_dir().join(format!("notes-test-{}", crate::session::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/index.html"), "<!doctype html><title>Notes</title>").unwrap();
        let cfg = Config::scratch(&root);
        std::fs::create_dir_all(&cfg.locales).unwrap();
        std::fs::write(cfg.locales.join("fr.json"), r#"{"notes.notify.share": "{name} a partagé « {item} » avec vous"}"#).unwrap();
        let issuer = TestIssuer::new();
        let app = App::with_notifier(cfg, issuer.ownwing_id(), Notifier::new(url, ServiceKey::new(KEY))).unwrap();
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
async fn a_shared_note_is_posted_in_the_persons_language_once() {
    let (url, seen) = fake().await;
    let t = T::notifying(&url);
    let alice = t.session(ALICE, "alice", "notes share shared");
    t.session(SAM, "sam", "notes share shared");
    t.session(KIM, "kim", "notes share shared");
    let id = t.new_note(&alice, vec![Block::paragraph("Door code"), Block::paragraph("1234")]).await;
    let grant = |sub: &str| json!({ "grantee": { "kind": "person", "sub": sub }, "role": "viewer" });
    let uri = format!("/api/shares/note/{id}");
    let put = |grants: Vec<Value>| t.call("PUT", &uri, &alice, Some(json!({ "grants": grants })));
    assert_eq!(put(vec![grant(SAM)]).await.0, StatusCode::OK);
    let got = posted(&seen, 1).await;
    assert_eq!(got[0].0.as_deref(), Some(KEY));
    let n = &got[0].1;
    assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some(SAM), Some("notes"), Some("share")));
    assert_eq!(n["title"], "alice a partagé « Door code » avec vous");
    assert_eq!(n["url"], format!("/note/{id}"));
    assert_eq!(n["key"], format!("share-{id}"));
    // saving the same grants again, or changing a role, tells nobody; a new person is told
    let again = json!({ "grantee": { "kind": "person", "sub": SAM }, "role": "editor" });
    assert_eq!(put(vec![again, grant(KIM)]).await.0, StatusCode::OK);
    let got = posted(&seen, 2).await;
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(posted(&seen, 2).await.len(), 2, "{got:?}");
    assert_eq!(got[1].1["sub"], KIM);
    assert_eq!(got[1].1["title"], "alice shared “Door code” with you");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_asks_for_the_signed_in_person_only() {
    let (url, seen) = fake().await;
    let t = T::notifying(&url);
    let alice = t.session(ALICE, "alice", "notes");
    let sam = t.session(SAM, "sam", "notes");
    let (s, v) = t.call("GET", &format!("/api/notifications?limit=7&sub={ALICE}"), &sam, None).await;
    assert_eq!((s, v["unread"].as_i64()), (StatusCode::OK, Some(0)), "{v}");
    let (s, _) = t.call("POST", "/api/notifications/clear", &alice, Some(json!({ "ids": ["n_1"], "sub": SAM }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(t.call("GET", "/api/notifications", "nobody", None).await.0, StatusCode::UNAUTHORIZED);
    let seen = seen.lock().unwrap();
    let list = seen.iter().find(|(p, _, _)| p == "list").unwrap();
    assert_eq!((list.2["sub"].as_str(), list.2["app"].as_str(), list.2["limit"].as_str()), (Some(SAM), Some("notes"), Some("7")), "the query's sub is ignored");
    assert_eq!(list.1.as_deref(), Some(KEY));
    let clear = seen.iter().find(|(p, _, _)| p == "clear").unwrap();
    assert_eq!((clear.2["sub"].as_str(), clear.2["ids"][0].as_str()), (Some(ALICE), Some("n_1")));
}

//! Notifications against a fake OwnWing on 127.0.0.1 that records what the server posts and asks.
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{self, App};
use crate::config::Config;
use crate::session::Person;

const KEY: &str = "test-notify-key-0123456789abcdef0123456789abcdef";

/// (method, path and query, the internal key header, the JSON body)
type Seen = Arc<Mutex<Vec<(String, String, Option<String>, Value)>>>;

async fn fake_ownwing() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    let app = Router::new().fallback(move |req: Request<Body>| {
        let s = s.clone();
        async move {
            let (method, uri) = (req.method().to_string(), req.uri().to_string());
            let key = req.headers().get("x-ownwing-internal-key").and_then(|v| v.to_str().ok()).map(str::to_string);
            let bytes = req.into_body().collect().await.unwrap().to_bytes();
            let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            let out = if uri.starts_with("/internal/notifications/person") {
                json!({ "locale": "en", "on": true })
            } else if method == "POST" && uri == "/internal/notifications" {
                json!({ "id": "n_abcdefghijklmnop", "kept": true })
            } else if method == "POST" {
                json!({ "unread": 0 })
            } else {
                json!({ "items": [], "unread": 0, "apps": [], "next": null })
            };
            s.lock().unwrap().push((method, uri, key, body));
            axum::Json(out)
        }
    });
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (url, seen)
}

struct T {
    router: Router,
    alex: String,
    sam: String,
    seen: Seen,
    dir: std::path::PathBuf,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn setup() -> T {
    let (url, seen) = fake_ownwing().await;
    let dir = std::env::temp_dir().join(format!("contacts-notify-{}", crate::store::random_id()));
    std::fs::create_dir_all(dir.join("users")).unwrap();
    let cfg = Config {
        bind: "127.0.0.1:0".into(),
        data: dir.join("data"),
        users_root: dir.join("users"),
        web: dir.join("web"),
        locales: dir.join("locales"),
        contacts_url: "https://contacts.example.com".into(),
        secure_cookies: true,
        app_passwords_url: "http://127.0.0.1:1/verify".into(),
        photos_url: String::new(),
        photos_public_url: String::new(),
        internal_key: stack::ServiceKey::none(),
        photos_key: stack::ServiceKey::none(),
    };
    let notifier = stack::Notifier::new(&url, stack::ServiceKey::new(KEY));
    let app = App::build(cfg, Box::new(dav::StaticAuth::default()), |_| None, notifier).unwrap();
    let p = |sub: &str, u: &str, n: &str| Person { sub: sub.into(), username: u.into(), name: n.into(), scopes: vec!["contacts".into(), "shared".into()] };
    let alex = app.sessions.create(&p("owner", "alex", "Alex"), None, None, None).unwrap();
    let sam = app.sessions.create(&p("u_samsamsams", "sam", "Sam"), None, None, None).unwrap();
    let router = api::router(app.clone());
    let t = T { router, alex, sam, seen, dir };
    t.req("GET", "/api/me", &t.alex, None).await;
    t.req("GET", "/api/me", &t.sam, None).await;
    t
}

impl T {
    async fn req(&self, method: &str, path: &str, who: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(path).header("host", "contacts.example.com").header("authorization", format!("Bearer {who}")).header("x-contacts", "1");
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        let r = self.router.clone().oneshot(b.body(body.map(|v| Body::from(v.to_string())).unwrap_or_default()).unwrap()).await.unwrap();
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn import(&self, who: &str, text: &str) {
        let b = Request::builder().method("POST").uri("/api/books/alex/contacts/import").header("host", "contacts.example.com").header("authorization", format!("Bearer {who}")).header("x-contacts", "1");
        let r = self.router.clone().oneshot(b.body(Body::from(text.to_string())).unwrap()).await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }

    /// What was posted to OwnWing so far (waits a moment for the fire-and-forget posts).
    async fn posted(&self, n: usize) -> Vec<Value> {
        let posts = || -> Vec<_> { self.seen.lock().unwrap().iter().filter(|r| r.0 == "POST" && r.1 == "/internal/notifications").cloned().collect() };
        for _ in 0..100 {
            if posts().len() >= n {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        posts()
            .into_iter()
            .map(|r| {
                assert_eq!(r.2.as_deref(), Some(KEY), "the key to OwnWing's internal routes");
                r.3
            })
            .collect()
    }
}

#[tokio::test]
async fn a_contact_that_makes_a_duplicate_is_told() {
    let t = setup().await;
    let card = |given: &str, family: &str| json!({ "book": "alex/contacts", "name": { "given": given, "family": family } });
    t.req("POST", "/api/contacts", &t.alex, Some(card("Sam", "Rivera"))).await;
    t.req("POST", "/api/contacts", &t.alex, Some(card("Zed", "Quinn"))).await;
    assert!(t.posted(1).await.is_empty(), "nothing is the same yet");

    let (s, _) = t.req("POST", "/api/contacts", &t.alex, Some(card("sam", "rivera"))).await;
    assert_eq!(s, StatusCode::OK);
    let posts = t.posted(1).await;
    assert_eq!(posts.len(), 1);
    let n = &posts[0];
    assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some("owner"), Some("contacts"), Some("duplicates")));
    assert_eq!(n["title"], "1 possible duplicate");
    assert_eq!((n["key"].as_str(), n["url"].as_str()), (Some("duplicates"), Some("/duplicates")));
    // Sam (the other person) had no duplicates and was told nothing
    assert!(posts.iter().all(|p| p["sub"] == "owner"));
}

#[tokio::test]
async fn an_import_that_leaves_duplicates_is_told_once() {
    let t = setup().await;
    let vcf = "BEGIN:VCARD\nVERSION:4.0\nFN:Pat Quinn\nN:Quinn;Pat;;;\nEMAIL:pat@example.org\nEND:VCARD\n";
    t.import(&t.alex, vcf).await;
    assert!(t.posted(1).await.is_empty());
    t.import(&t.alex, &format!("{vcf}{vcf}")).await;
    let posts = t.posted(1).await;
    assert_eq!(posts.len(), 1, "one notification for the whole import: {posts:?}");
    assert_eq!(posts[0]["kind"], "duplicates");
    assert_eq!(posts[0]["title"], "1 possible duplicate");
}

#[tokio::test]
async fn the_relay_answers_for_the_person_and_contacts_only() {
    let t = setup().await;
    let (s, _) = t.req("GET", "/api/notifications?before=9&limit=500", &t.sam, None).await;
    assert_eq!(s, StatusCode::OK);
    t.req("POST", "/api/notifications/read", &t.sam, Some(json!({ "ids": ["n_a"], "sub": "owner", "app": "photos" }))).await;
    t.req("POST", "/api/notifications/clear", &t.alex, Some(json!({}))).await;
    assert_eq!(t.req("GET", "/api/notifications", "nobody", None).await.0, StatusCode::UNAUTHORIZED);

    let seen = t.seen.lock().unwrap().clone();
    let list = seen.iter().find(|r| r.1.starts_with("/internal/notifications?")).unwrap();
    assert_eq!(list.2.as_deref(), Some(KEY));
    for part in ["sub=u_samsamsams", "app=contacts", "before=9", "limit=100"] {
        assert!(list.1.contains(part), "{} lacks {part}", list.1);
    }
    let read = seen.iter().find(|r| r.1 == "/internal/notifications/read").unwrap();
    assert_eq!(read.3, json!({ "sub": "u_samsamsams", "app": "contacts", "ids": ["n_a"] }), "the body can't name another person or app");
    let clear = seen.iter().find(|r| r.1 == "/internal/notifications/clear").unwrap();
    assert_eq!(clear.3, json!({ "sub": "owner", "app": "contacts" }));
}

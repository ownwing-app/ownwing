//! Notifications against a fake OwnWing on 127.0.0.1 that records what the server posts and asks.
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{self, App};
use crate::config::Config;
use crate::session::Person;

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
    app: Arc<App>,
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
    let dir = std::env::temp_dir().join(format!("calendar-notify-{}", crate::store::random_id()));
    std::fs::create_dir_all(dir.join("users")).unwrap();
    let cfg = Config {
        bind: "127.0.0.1:0".into(),
        data: dir.join("data"),
        users_root: dir.join("users"),
        web: dir.join("web"),
        locales: dir.join("locales"),
        calendar_url: "https://calendar.example.com".into(),
        reminders_url: "https://reminders.example.com".into(),
        secure_cookies: true,
        app_passwords_url: "http://127.0.0.1:1/verify".into(),
        subscription_minutes: 60,
        contacts_url: String::new(),
        tz: chrono_tz::UTC,
    };
    let notifier = stack::Notifier::new(&url, stack::ServiceKey::new("test-key-test-key-test-key-test-key"));
    let app = App::build(cfg, Box::new(dav::StaticAuth::default()), Box::new(api::NoBirthdays), |_| None, notifier).unwrap();
    let p = |sub: &str, u: &str, n: &str| Person { sub: sub.into(), username: u.into(), name: n.into(), scopes: vec!["calendar".into(), "shared".into()] };
    let alex = app.sessions.create(&p("owner", "alex", "Alex"), None, None, None).unwrap();
    let sam = app.sessions.create(&p("u_samsamsams", "sam", "Sam"), None, None, None).unwrap();
    let router = api::router(app.clone());
    let t = T { app, router, alex, sam, seen, dir };
    // both are known to the app once they've used it
    t.req("GET", "/api/me", &t.alex, None, "calendar.example.com").await;
    t.req("GET", "/api/me", &t.sam, None, "calendar.example.com").await;
    t
}

impl T {
    async fn req(&self, method: &str, path: &str, who: &str, body: Option<Value>, host: &str) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(path).header("host", host).header("authorization", format!("Bearer {who}")).header("x-calendar", "1");
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        let r = self.router.clone().oneshot(b.body(body.map(|v| Body::from(v.to_string())).unwrap_or_default()).unwrap()).await.unwrap();
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// What was posted to OwnWing so far (waits a moment for the fire-and-forget posts).
    async fn posted(&self, n: usize) -> Vec<Value> {
        for _ in 0..100 {
            let posts: Vec<_> = self.seen.lock().unwrap().iter().filter(|r| r.0 == "POST" && r.1 == "/internal/notifications").cloned().collect();
            if posts.len() >= n {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        let seen = self.seen.lock().unwrap();
        seen.iter().filter(|r| r.0 == "POST" && r.1 == "/internal/notifications").map(|r| {
            assert_eq!(r.2.as_deref(), Some("test-key-test-key-test-key-test-key"), "the key to OwnWing's internal routes");
            r.3.clone()
        }).collect()
    }
}

#[tokio::test]
async fn inviting_someone_tells_them_once() {
    let t = setup().await;
    let ev = json!({ "calendar": "alex/calendar", "title": "Lunch", "start": "2026-12-08T12:00:00Z", "end": "2026-12-08T13:00:00Z", "attendees": ["u_samsamsams"] });
    let (s, made) = t.req("POST", "/api/events", &t.alex, Some(ev), "calendar.example.com").await;
    assert_eq!(s, StatusCode::OK, "{made}");
    let posts = t.posted(1).await;
    assert_eq!(posts.len(), 1);
    let n = &posts[0];
    assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some("u_samsamsams"), Some("calendar"), Some("invitation")));
    assert_eq!(n["title"], "Alex invited you to Lunch");
    let id = made["id"].as_str().unwrap();
    assert_eq!(n["url"], format!("/event/{id}"));
    assert!(n["key"].as_str().unwrap().starts_with("invitation-"));

    // saving it again with the same guest says nothing new
    let (s, _) = t.req("PATCH", &format!("/api/events/{id}"), &t.alex, Some(json!({ "title": "Late lunch", "attendees": ["u_samsamsams"] })), "calendar.example.com").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(t.posted(2).await.len(), 1);

    // an event without guests, or one that invites only oneself, says nothing
    t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "Solo", "start": "2026-12-09", "end": "2026-12-10", "allDay": true, "attendees": ["owner"] })), "calendar.example.com").await;
    assert_eq!(t.posted(2).await.len(), 1);
}

#[tokio::test]
async fn a_reminder_that_came_due_is_told_to_its_owner() {
    let t = setup().await;
    let day = |d: &str| chrono::DateTime::parse_from_rfc3339(d).unwrap().timestamp_millis();
    let (_, due) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Call the bank", "due": "2030-01-01T10:00:00Z" })), "reminders.example.com").await;
    let (_, done) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Done already", "due": "2030-01-01T10:00:00Z" })), "reminders.example.com").await;
    t.req("PATCH", &format!("/api/reminders/{}", done["id"].as_str().unwrap()), &t.alex, Some(json!({ "completed": true })), "reminders.example.com").await;
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "All day", "due": "2030-01-01", "allDay": true })), "reminders.example.com").await;
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Later", "due": "2030-01-01T11:00:00Z" })), "reminders.example.com").await;

    let a = t.app.clone();
    let (from, to) = (day("2030-01-01T09:59:00Z"), day("2030-01-01T10:01:00Z"));
    tokio::task::spawn_blocking(move || crate::notify::due_between(&a, from, to)).await.unwrap();
    let posts = t.posted(1).await;
    assert_eq!(posts.len(), 1, "{posts:?}");
    let n = &posts[0];
    assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some("owner"), Some("reminders"), Some("reminder.due")));
    assert_eq!(n["title"], "Call the bank is due");
    assert_eq!(n["url"], format!("/reminder/{}", due["id"].as_str().unwrap()));
    assert!(n["key"].as_str().unwrap().starts_with("due-"));

    // the same window again after nothing changed: still one per reminder (the key replaces it)
    let a = t.app.clone();
    tokio::task::spawn_blocking(move || crate::notify::due_between(&a, day("2030-01-01T10:01:00Z"), day("2030-01-01T10:02:00Z"))).await.unwrap();
    assert_eq!(t.posted(1).await.len(), 1);
}

#[tokio::test]
async fn the_relay_answers_for_the_person_and_the_hosts_app_only() {
    let t = setup().await;
    let (s, _) = t.req("GET", "/api/notifications?limit=5&since=7", &t.sam, None, "reminders.example.com").await;
    assert_eq!(s, StatusCode::OK);
    t.req("POST", "/api/notifications/read", &t.sam, Some(json!({ "ids": ["n_a"], "sub": "owner", "app": "photos" })), "calendar.example.com").await;
    t.req("POST", "/api/notifications/clear", &t.alex, Some(json!({})), "calendar.example.com").await;
    let (s, _) = t.req("GET", "/api/notifications", "nobody", None, "calendar.example.com").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let seen = t.seen.lock().unwrap().clone();
    let list = seen.iter().find(|r| r.1.starts_with("/internal/notifications?")).unwrap();
    assert_eq!(list.2.as_deref(), Some("test-key-test-key-test-key-test-key"));
    for part in ["sub=u_samsamsams", "app=reminders", "since=7", "limit=5"] {
        assert!(list.1.contains(part), "{} lacks {part}", list.1);
    }
    let read = seen.iter().find(|r| r.1 == "/internal/notifications/read").unwrap();
    assert_eq!(read.3, json!({ "sub": "u_samsamsams", "app": "calendar", "ids": ["n_a"] }), "the body can't name another person or app");
    let clear = seen.iter().find(|r| r.1 == "/internal/notifications/clear").unwrap();
    assert_eq!(clear.3, json!({ "sub": "owner", "app": "calendar" }));
}

//! OwnWing's notifications for Photos (packages/contracts/notifications/README.md, ADR 0019). The
//! gateway posts them, as it holds the sessions and sees every request: a shared album that someone
//! else added photos to (`album.changed`), and a phone backup the library has no room for
//! (`backup.failed`). Each is worded in the person's language and sent in the background, so a slow
//! OwnWing never slows a request. Photos' own Notifications page is answered here too: OwnWing's list
//! for the signed-in person and this app only.
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Query, Request};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use rusqlite::params;
use serde_json::Value;
use stack::Notification;
use stack::notify::{ListQuery, Relay};

use crate::gateway::{Gateway, Person};
use crate::i18n::Translator;
use crate::signin::json_err;
use crate::spaces::{FAMILY, in_family};

/// A person is told their backup is stuck at most this often (the phone retries every photo).
const BACKUP_EVERY: Duration = Duration::from_secs(600);

impl Gateway {
    /// Word and post a notification to `sub` in their language, in the background.
    fn notify(self: &Arc<Self>, sub: &str, words: impl FnOnce(&Translator) -> Notification + Send + 'static) {
        if !self.notifier.is_set() {
            return;
        }
        let Ok(rt) = tokio::runtime::Handle::try_current() else { return };
        let (gw, sub) = (self.clone(), sub.to_string());
        rt.spawn(async move {
            let id = gw.ownwing_id.client.clone();
            gw.notifier.notify(&sub, &id, |lang| words(&crate::page::messages().translator(lang))).await;
        });
    }

    /// A person's name as the others know them.
    fn name_for(&self, sub: &str) -> String {
        let (name, username, _, _) = self.sessions.profile(sub);
        name.filter(|n| !n.trim().is_empty()).or(username).unwrap_or_default()
    }
}

/// Everyone a shared album reaches (its owner, the people and, for the family, everyone in it; not
/// who left), but `except`.
fn album_members(gw: &Gateway, album: i64, except: &str) -> Vec<String> {
    let c = gw.sessions.db.lock().unwrap();
    let mut subs: Vec<String> = vec![];
    if let Ok(owner) = c.query_row("SELECT owner FROM shared_album WHERE id=?1", [album], |r| r.get::<_, String>(0)) {
        subs.push(owner);
    }
    let grants: Vec<(String, String)> = c
        .prepare("SELECT kind, sub FROM shared_grant WHERE album_id=?1")
        .and_then(|mut q| q.query_map([album], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .unwrap_or_default();
    for (kind, sub) in grants {
        if kind == "person" {
            subs.push(sub);
        } else if kind == "family" {
            // everyone with a library and sharing, as their sessions say
            let rows: Vec<(String, String)> = c
                .prepare("SELECT DISTINCT sub, scopes FROM session")
                .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
                .unwrap_or_default();
            for (s, scopes) in rows {
                let p = Person { sub: s.clone(), username: String::new(), scopes: scopes.split(' ').map(str::to_string).collect(), checked_at: 0 };
                if in_family(&p) {
                    subs.push(s);
                }
            }
        }
    }
    let left: Vec<String> = c
        .prepare("SELECT sub FROM shared_left WHERE album_id=?1")
        .and_then(|mut q| q.query_map(params![album], |r| r.get(0))?.collect())
        .unwrap_or_default();
    subs.retain(|s| s != except && s != FAMILY && !left.contains(s));
    subs.sort();
    subs.dedup();
    subs
}

/// `who` added `count` photos to the shared album `album`: everyone else in it hears of it, one row
/// per album (a later post replaces the earlier).
pub fn album_changed(gw: &Arc<Gateway>, who: &Person, album: i64, name: &str, count: usize) {
    if count == 0 || !gw.notifier.is_set() {
        return;
    }
    let by = gw.name_for(&who.sub);
    for sub in album_members(gw, album, &who.sub) {
        let (by, name) = (by.clone(), name.to_string());
        gw.notify(&sub, move |t| {
            let title = t.t(
                "photos.notify.album_changed",
                "{name} added {count, plural, one {# photo} other {# photos}} to “{album}”",
                &[("name", by.into()), ("count", count.into()), ("album", name.into())],
            );
            Notification::new("album.changed", title).url(format!("/shared/{album}")).key(format!("album-{album}"))
        });
    }
}

/// The person's phone backup was refused for lack of room (the server's or their own quota).
pub fn backup_failed(gw: &Arc<Gateway>, sub: &str) {
    if !gw.notifier.is_set() {
        return;
    }
    {
        let mut told = gw.told.lock().unwrap();
        if told.get(sub).is_some_and(|at| at.elapsed() < BACKUP_EVERY) {
            return;
        }
        if told.len() > 1000 {
            told.clear();
        }
        told.insert(sub.to_string(), Instant::now());
    }
    gw.notify(sub, |t| {
        Notification::new("backup.failed", t.t("photos.notify.backup_failed", "Photo backup is paused", &[]))
            .body(t.t("photos.notify.backup_failed_body", "There isn't enough space left for your photos.", &[]))
            .url("/backup")
            .key("backup")
    });
}

// ---------- Photos' own Notifications page ----------

/// `GET /api/notifications`, `POST /api/notifications/read` and `/clear`, for the signed-in person.
pub async fn relay(gw: &Arc<Gateway>, who: &Person, req: Request) -> Response {
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    let app = gw.ownwing_id.client.clone();
    match (method, path.as_str()) {
        (Method::GET, "/api/notifications") => match Query::<ListQuery>::try_from_uri(req.uri()) {
            Ok(Query(q)) => gw.notifier.relay(&who.sub, &app, Relay::List(q)).await,
            Err(_) => json_err(StatusCode::BAD_REQUEST, "bad query"),
        },
        (Method::POST, "/api/notifications/read" | "/api/notifications/clear") => {
            let body = axum::body::to_bytes(Body::new(req.into_body()), 64 << 10).await.unwrap_or_default();
            let ids: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let what = if path.ends_with("/read") { Relay::Read(&ids) } else { Relay::Clear(&ids) };
            gw.notifier.relay(&who.sub, &app, what).await
        }
        (_, "/api/notifications" | "/api/notifications/read" | "/api/notifications/clear") => StatusCode::METHOD_NOT_ALLOWED.into_response(),
        _ => json_err(StatusCode::NOT_FOUND, "not found"),
    }
}

/// A fake OwnWing on 127.0.0.1 that records what it is sent (the tests').
#[cfg(test)]
pub(crate) mod fake {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::{Query, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::{get, post};
    use serde_json::{Value, json};

    pub const KEY: &str = "test-internal-key-0123456789-abcdefghij";
    /// (what, the key header, the body or query)
    pub type Seen = Arc<Mutex<Vec<(String, Option<String>, Value)>>>;

    fn record(seen: &Seen, what: &str, h: &HeaderMap, v: Value) {
        seen.lock().unwrap().push((what.into(), h.get("x-ownwing-internal-key").and_then(|k| k.to_str().ok()).map(str::to_string), v));
    }

    pub async fn start() -> (String, Seen) {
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
            .route("/internal/notifications/person", get(|| async { axum::Json(json!({ "locale": "en", "on": true })) }))
            .route(
                "/internal/notifications/read",
                post(|State(s): State<Seen>, h: HeaderMap, axum::Json(v): axum::Json<Value>| async move {
                    record(&s, "read", &h, v);
                    axum::Json(json!({ "unread": 0 }))
                }),
            )
            .with_state(seen.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (url, seen)
    }

    /// The bodies posted so far, once at least `n` arrived (waits up to two seconds).
    pub async fn posted(seen: &Seen, n: usize) -> Vec<(Option<String>, Value)> {
        for _ in 0..100 {
            let v: Vec<_> = seen.lock().unwrap().iter().filter(|(w, _, _)| w == "post").map(|(_, k, b)| (k.clone(), b.clone())).collect();
            if v.len() >= n {
                return v;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("OwnWing was sent {:?}", seen.lock().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{self, KEY, posted};
    use crate::gateway::tests::{SARA, TOM, call, photo, sign_in, together_with};
    use serde_json::json;
    use stack::{Notifier, ServiceKey};

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn photos_added_to_a_shared_album_tell_the_others_once_each() {
        let (url, seen) = fake::start().await;
        let t = together_with("notify-album", Some(Notifier::new(&url, ServiceKey::new(KEY)))).await;
        let sara = sign_in(&t.gw, &t.key, SARA, "sara", "library shared").await;
        let tom = sign_in(&t.gw, &t.key, TOM, "tom", "library shared").await;
        let t1 = photo(&t.tom, "2024/t1.jpg");
        let (code, v, _) = call(&t.gw, "POST", "/api/shared-albums", Some(&sara), Some(json!({ "name": "Trip", "grants": [{ "grantee": { "kind": "person", "sub": TOM }, "role": "editor" }] }))).await;
        assert_eq!(code.as_u16(), 200, "{v}");
        let album = v["id"].as_i64().unwrap();
        // nothing yet: creating it posts nothing, and Tom is told of nothing he did himself
        let (code, v, _) = call(&t.gw, "POST", &format!("/api/shared-albums/{album}/items"), Some(&tom), Some(json!({ "ids": [t1] }))).await;
        assert_eq!((code.as_u16(), v["added"].as_i64()), (200, Some(1)), "{v}");
        let got = posted(&seen, 1).await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let got2 = posted(&seen, 1).await;
        assert_eq!(got2.len(), 1, "only Sara, once: {got2:?}");
        assert_eq!(got[0].0.as_deref(), Some(KEY));
        let n = &got[0].1;
        assert_eq!((n["sub"].as_str(), n["app"].as_str(), n["kind"].as_str()), (Some(SARA), Some("photos"), Some("album.changed")));
        assert_eq!(n["title"], "tom added 1 photo to “Trip”");
        assert_eq!(n["url"], format!("/shared/{album}"));
        assert_eq!(n["key"], format!("album-{album}"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_stuck_backup_is_told_once_in_a_while_and_the_page_reads_for_the_person() {
        let (url, seen) = fake::start().await;
        let t = together_with("notify-backup", Some(Notifier::new(&url, ServiceKey::new(KEY)))).await;
        crate::notify::backup_failed(&t.gw, SARA);
        crate::notify::backup_failed(&t.gw, SARA);
        crate::notify::backup_failed(&t.gw, TOM);
        let got = posted(&seen, 2).await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        assert_eq!(posted(&seen, 2).await.len(), 2, "once each: {got:?}");
        let n = got.iter().find(|(_, b)| b["sub"] == SARA).unwrap();
        assert_eq!(n.0.as_deref(), Some(KEY));
        assert_eq!((n.1["kind"].as_str(), n.1["key"].as_str(), n.1["app"].as_str()), (Some("backup.failed"), Some("backup"), Some("photos")));
        assert_eq!(n.1["title"], "Photo backup is paused");

        // the page: OwnWing's list for the session's person and this app only
        let sara = sign_in(&t.gw, &t.key, SARA, "sara", "library shared").await;
        let (code, v, _) = call(&t.gw, "GET", &format!("/api/notifications?limit=5&sub={TOM}&app=files"), Some(&sara), None).await;
        assert_eq!((code.as_u16(), v["unread"].as_i64()), (200, Some(0)), "{v}");
        let (code, _, _) = call(&t.gw, "POST", "/api/notifications/read", Some(&sara), Some(json!({ "ids": ["n_1"], "sub": TOM }))).await;
        assert_eq!(code.as_u16(), 200);
        assert_eq!(call(&t.gw, "GET", "/api/notifications", None, None).await.0.as_u16(), 401);
        let seen = seen.lock().unwrap();
        let list = seen.iter().find(|(w, _, _)| w == "list").unwrap();
        assert_eq!((list.2["sub"].as_str(), list.2["app"].as_str(), list.2["limit"].as_str()), (Some(SARA), Some("photos"), Some("5")), "the query's sub and app are ignored");
        assert_eq!(list.1.as_deref(), Some(KEY));
        let read = seen.iter().find(|(w, _, _)| w == "read").unwrap();
        assert_eq!((read.2["sub"].as_str(), read.2["app"].as_str(), read.2["ids"][0].as_str()), (Some(SARA), Some("photos"), Some("n_1")));
    }
}

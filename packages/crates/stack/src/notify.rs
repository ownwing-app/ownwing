//! Posting into OwnWing's notifications, for the core apps (packages/contracts/notifications/README.md,
//! ADR 0019). OwnWing keeps each person's feed; an app posts to `POST /internal/notifications` on
//! OwnWing's service address with the key to OwnWing's internal routes (`/run/service/id`), and its
//! own Notifications page reads through its server ([`Notifier::relay`]), for that person and that
//! app only. No key (a development server): nothing is posted and the page shows an empty list.
//!
//! ```ignore
//! let notifier = stack::Notifier::from_env();
//! notifier.notify("owner", "files", |lang| {
//!     let t = translator(lang);
//!     stack::Notification::new("share", t.t("notify.share", "{name} shared {item} with you", …)).url("/f/42")
//! }).await;
//! ```
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::response::{IntoResponse, Response};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ServiceKey;

/// Where OwnWing answers on the stack's network (`OWNWING_ID_INTERNAL_URL` overrides it).
pub const DEFAULT_URL: &str = "http://id:3000";
/// How long a person's language and switch are kept.
const KEEP: Duration = Duration::from_secs(5 * 60);

/// A link a notification offers besides its own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub title: String,
    /// a path on the app's address
    pub url: String,
}

/// What an app posts: a kind, a title and body in the person's language, a path to open.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Notification {
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// a path on the app's address (`/f/42`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// a later post with the same key replaces this one ("storage is low" stays one row)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

impl Notification {
    pub fn new(kind: &str, title: impl Into<String>) -> Self {
        Notification { kind: kind.into(), title: title.into(), ..Default::default() }
    }
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }
    pub fn url(mut self, path: impl Into<String>) -> Self {
        self.url = Some(path.into());
        self
    }
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn action(mut self, id: &str, title: impl Into<String>, path: impl Into<String>) -> Self {
        self.actions.push(Action { id: id.into(), title: title.into(), url: path.into() });
        self
    }
}

/// A person, as OwnWing tells an app: the language to write in, and whether the app is on for them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub locale: String,
    pub on: bool,
}

/// The client to OwnWing's notifications. Cheap to clone.
#[derive(Clone)]
pub struct Notifier {
    base: String,
    key: ServiceKey,
    http: reqwest::Client,
    people: Arc<Mutex<HashMap<(String, String), (Person, Instant)>>>,
}

impl std::fmt::Debug for Notifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notifier").field("base", &self.base).field("key", &self.key).finish()
    }
}

impl Notifier {
    /// OwnWing at `OWNWING_ID_INTERNAL_URL` (else [`DEFAULT_URL`]), with the key at `/run/service/id`.
    pub fn from_env() -> Self {
        let base = std::env::var("OWNWING_ID_INTERNAL_URL").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| DEFAULT_URL.into());
        Self::new(&base, ServiceKey::load("id"))
    }

    pub fn new(base: &str, key: ServiceKey) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).build().expect("http client");
        Notifier { base: base.trim_end_matches('/').to_string(), key, http, people: Arc::default() }
    }

    /// Nothing is posted without the key (a development server).
    pub fn is_set(&self) -> bool {
        self.key.is_set()
    }

    fn request(&self, method: reqwest::Method, path: &str) -> Option<reqwest::RequestBuilder> {
        let (h, k) = self.key.header()?;
        Some(self.http.request(method, format!("{}{path}", self.base)).header(h, k))
    }

    /// The person's language and switch for `app` (kept five minutes); None when OwnWing can't be asked.
    pub async fn person(&self, sub: &str, app: &str) -> Option<Person> {
        let k = (sub.to_string(), app.to_string());
        if let Some((p, at)) = self.people.lock().unwrap().get(&k).cloned()
            && at.elapsed() < KEEP
        {
            return Some(p);
        }
        let r = self.request(reqwest::Method::GET, "/internal/notifications/person")?.query(&[("sub", sub), ("app", app)]).send().await.ok()?;
        let p: Person = r.error_for_status().ok()?.json().await.ok()?;
        self.people.lock().unwrap().insert(k, (p.clone(), Instant::now()));
        Some(p)
    }

    /// Post `n` to `sub` as `app`: whether OwnWing kept it (false: the person turned the app off).
    pub async fn post(&self, sub: &str, app: &str, n: &Notification) -> Result<bool, String> {
        let Some(req) = self.request(reqwest::Method::POST, "/internal/notifications") else { return Ok(false) };
        let mut body = serde_json::to_value(n).map_err(|e| e.to_string())?;
        body["sub"] = json!(sub);
        body["app"] = json!(app);
        let r = req.json(&body).send().await.map_err(|e| e.to_string())?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(format!("OwnWing refused a notification ({status}): {}", v["error"].as_str().unwrap_or("")));
        }
        Ok(v["kept"].as_bool().unwrap_or(false))
    }

    /// Write and post a notification in the person's language (`words` gets their language code),
    /// unless they turned `app` off. Never fails its caller: a problem is logged.
    pub async fn notify(&self, sub: &str, app: &str, words: impl FnOnce(&str) -> Notification) {
        if !self.is_set() {
            return;
        }
        let person = self.person(sub, app).await.unwrap_or(Person { locale: "en".into(), on: true });
        if !person.on {
            return;
        }
        let n = words(&person.locale);
        if let Err(e) = self.post(sub, app, &n).await {
            tracing::warn!("notifications: {e}");
        }
    }

    /// Answer the app's own `GET /api/notifications` (`query`: the page's `since`, `before`,
    /// `limit`), `POST /api/notifications/read` and `/clear` (`body`: `{ids?}`), for `sub` and `app`
    /// only, with OwnWing's answer. No key: an empty list, and nothing to change.
    pub async fn relay(&self, sub: &str, app: &str, what: Relay<'_>) -> Response {
        let (method, path) = match what {
            Relay::List(_) => (reqwest::Method::GET, "/internal/notifications"),
            Relay::Read(_) => (reqwest::Method::POST, "/internal/notifications/read"),
            Relay::Clear(_) => (reqwest::Method::POST, "/internal/notifications/clear"),
        };
        let Some(req) = self.request(method, path) else {
            return match what {
                Relay::List(_) => axum::Json(json!({ "items": [], "unread": 0, "apps": [], "next": null })).into_response(),
                _ => axum::Json(json!({ "unread": 0 })).into_response(),
            };
        };
        let req = match what {
            Relay::List(q) => {
                let mut pairs: Vec<(&str, String)> = vec![("sub", sub.into()), ("app", app.into())];
                for (k, v) in [("since", q.since), ("before", q.before)] {
                    if let Some(v) = v {
                        pairs.push((k, v.to_string()));
                    }
                }
                if let Some(l) = q.limit {
                    pairs.push(("limit", l.min(100).to_string()));
                }
                req.query(&pairs)
            }
            Relay::Read(b) | Relay::Clear(b) => {
                let mut body = json!({ "sub": sub, "app": app });
                if let Some(ids) = b.get("ids").filter(|i| i.is_array()) {
                    body["ids"] = ids.clone();
                }
                req.json(&body)
            }
        };
        match req.send().await {
            Ok(r) => {
                let status = StatusCode::from_u16(r.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
                let v: Value = r.json().await.unwrap_or(Value::Null);
                (status, axum::Json(v)).into_response()
            }
            Err(e) => {
                tracing::warn!("notifications: OwnWing didn't answer: {e}");
                (StatusCode::BAD_GATEWAY, axum::Json(json!({ "error": "OwnWing didn't answer." }))).into_response()
            }
        }
    }
}

/// The page's query: `since`, `before`, `limit` (`axum::extract::Query<ListQuery>`).
#[derive(Deserialize, Default, Clone, Copy, Debug)]
pub struct ListQuery {
    pub since: Option<u64>,
    pub before: Option<u64>,
    pub limit: Option<u32>,
}

/// What an app's own Notifications page asks its server.
pub enum Relay<'a> {
    List(ListQuery),
    Read(&'a Value),
    Clear(&'a Value),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_is_its_contract() {
        let n = Notification::new("share", "Sam shared Taxes with you").body("A folder").url("/f/42").key("share-42").action("open", "Open", "/f/42");
        assert_eq!(
            serde_json::to_value(&n).unwrap(),
            json!({ "kind": "share", "title": "Sam shared Taxes with you", "body": "A folder", "url": "/f/42", "key": "share-42", "actions": [{ "id": "open", "title": "Open", "url": "/f/42" }] })
        );
        assert_eq!(serde_json::to_value(Notification::new("k", "t")).unwrap(), json!({ "kind": "k", "title": "t" }));
    }

    #[tokio::test]
    async fn without_a_key_nothing_is_sent() {
        let n = Notifier::new("http://127.0.0.1:9", ServiceKey::none());
        assert!(!n.is_set());
        assert_eq!(n.post("owner", "files", &Notification::new("k", "t")).await, Ok(false));
        n.notify("owner", "files", |_| panic!("never written")).await;
        let r = n.relay("owner", "files", Relay::List(ListQuery::default())).await;
        assert_eq!(r.status(), StatusCode::OK);
    }
}

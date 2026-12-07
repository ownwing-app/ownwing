//! Notifications: post into OwnWing's feed, and answer your own page's Notifications place
//! (packages/contracts/notifications/README.md; docs/extensions.md § Notifications). Your server posts to
//! OwnWing's service address (`http://id:3000`, the stack's network, never through the proxy) with no key:
//! OwnWing knows you by the address your manifest's `service` host has, and keeps only the kinds your
//! manifest's `notifications.kinds` declares. Blocking (ureq): from async code, call it in
//! `spawn_blocking`. The TypeScript twin is `@ownwing/sdk/notify` (keep them identical).
//!
//! ```no_run
//! use ownwing::notify::{Notifier, Notification, Relay, ListQuery};
//! let n = Notifier::from_env();
//! n.notify("owner", |locale| Notification::new("round.done", if locale == "fr" { "Concentration terminée" } else { "Focus done" }).url("/"));
//! // GET /api/notifications?since&before&limit, after your sign-in check, for the session's person:
//! let (status, body) = n.relay("owner", Relay::List(ListQuery::from_query("limit=50")));
//! ```
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Where OwnWing answers on the stack's network (`OWNWING_ID_INTERNAL_URL` overrides it).
pub const DEFAULT_URL: &str = "http://id:3000";
/// How long a person's language and switch are kept.
const KEEP: Duration = Duration::from_secs(5 * 60);

/// A link a notification offers besides its own (at most three).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub title: String,
    /// a path on your app's address
    pub url: String,
}

/// What you post: a kind your manifest declares, a title (≤ 120) and body (≤ 500) in the person's language, a path to open.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Notification {
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// a path on your app's address (`/a/42`); OwnWing makes it absolute
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// a later post with the same key replaces this one (marked unread again): a state that repeats stays one row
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

/// A person, as OwnWing tells your app: the language to write in, and whether your app is on for them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub locale: String,
    pub on: bool,
}

/// Why a post didn't go: OwnWing refused it (its status and reason) or didn't answer (status 0).
#[derive(Debug, Clone, PartialEq)]
pub struct NotifyError {
    pub status: u16,
    pub message: String,
}

impl std::fmt::Display for NotifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for NotifyError {}

/// The page's query: `since`, `before`, `limit`.
#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq)]
pub struct ListQuery {
    pub since: Option<u64>,
    pub before: Option<u64>,
    pub limit: Option<u32>,
}

impl ListQuery {
    /// From a raw query string (`since=…&before=…&limit=…`, with or without `?`); anything else is ignored.
    pub fn from_query(query: &str) -> ListQuery {
        let query = query.split_once('?').map_or(query, |(_, rest)| rest);
        let mut q = ListQuery::default();
        for pair in query.split('#').next().unwrap_or("").split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let n = (!v.is_empty() && v.len() <= 16 && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.parse::<u64>().ok()).flatten();
            match k {
                "since" => q.since = n,
                "before" => q.before = n,
                "limit" => q.limit = n.map(|l| l.min(100) as u32),
                _ => {}
            }
        }
        q
    }
}

/// What your own Notifications page asks your server (the bodies of `/read` and `/clear` hold `ids?`).
#[derive(Clone, Debug, PartialEq)]
pub enum Relay {
    List(ListQuery),
    Read(Option<Vec<String>>),
    Clear(Option<Vec<String>>),
}

impl Relay {
    /// `ids` of a `/read` or `/clear` body (`{"ids": [...]}`; absent: all); None when `ids` isn't a list of strings.
    pub fn ids(body: &Value) -> Option<Option<Vec<String>>> {
        match body.get("ids") {
            None | Some(Value::Null) => Some(None),
            Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().map(|v| Some(v.into_iter().take(500).collect())),
            Some(_) => None,
        }
    }
}

/// The client to OwnWing's notifications. Cheap to clone.
#[derive(Clone)]
pub struct Notifier {
    base: String,
    http: ureq::Agent,
    people: Arc<Mutex<HashMap<String, (Person, Instant)>>>,
    keep: Duration,
}

impl std::fmt::Debug for Notifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notifier").field("base", &self.base).finish()
    }
}

impl Notifier {
    /// OwnWing at `OWNWING_ID_INTERNAL_URL`, else [`DEFAULT_URL`].
    pub fn from_env() -> Self {
        let base = std::env::var("OWNWING_ID_INTERNAL_URL").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| DEFAULT_URL.into());
        Self::new(&base)
    }

    pub fn new(base: &str) -> Self {
        let http: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        Notifier { base: base.trim().trim_end_matches('/').to_string(), http, people: Arc::default(), keep: KEEP }
    }

    /// Keep a person's language and switch this long instead of five minutes (tests: zero).
    pub fn keeping(mut self, keep: Duration) -> Self {
        self.keep = keep;
        self
    }

    /// OwnWing's address this posts to.
    pub fn ownwing(&self) -> &str {
        &self.base
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// (status, JSON) of a call; Err when OwnWing didn't answer.
    fn answer(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<(u16, Value), String> {
        let mut r = r.map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        let text = r.body_mut().with_config().limit(1024 * 1024).read_to_string().unwrap_or_default();
        let v = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok((status, v))
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<(u16, Value), String> {
        let mut req = self.http.get(self.url(path)).header("accept", "application/json");
        for (k, v) in query {
            req = req.query(*k, v);
        }
        Self::answer(req.call())
    }

    fn post_json(&self, path: &str, body: &Value) -> Result<(u16, Value), String> {
        Self::answer(self.http.post(self.url(path)).header("accept", "application/json").header("content-type", "application/json").send(body.to_string()))
    }

    /// The person's language and switch for your app (kept five minutes); None when OwnWing can't be asked.
    pub fn person(&self, sub: &str) -> Option<Person> {
        if let Some((p, at)) = self.people.lock().unwrap().get(sub).cloned()
            && at.elapsed() < self.keep
        {
            return Some(p);
        }
        let (status, v) = self.get("/internal/notifications/person", &[("sub", sub.to_string())]).ok()?;
        if !(200..300).contains(&status) {
            return None;
        }
        let p: Person = serde_json::from_value(v).ok()?;
        self.people.lock().unwrap().insert(sub.to_string(), (p.clone(), Instant::now()));
        Some(p)
    }

    /// Post `n` to `sub`: whether OwnWing kept it (false: they turned your app off, or don't use it).
    pub fn post(&self, sub: &str, n: &Notification) -> Result<bool, NotifyError> {
        let mut body = serde_json::to_value(n).map_err(|e| NotifyError { status: 0, message: e.to_string() })?;
        body["sub"] = json!(sub);
        let (status, v) = self.post_json("/internal/notifications", &body).map_err(|e| NotifyError { status: 0, message: format!("OwnWing didn't answer at {}: {e}", self.base) })?;
        if !(200..300).contains(&status) {
            return Err(NotifyError { status, message: format!("OwnWing refused a notification ({status}): {}", v["error"].as_str().unwrap_or("")) });
        }
        Ok(v["kept"].as_bool().unwrap_or(false))
    }

    /// Write a notification in the person's language (`words` gets their language code) and post it, unless
    /// they turned your app off. Never fails its caller: a problem goes to stderr. Answers whether it was kept.
    pub fn notify(&self, sub: &str, words: impl FnOnce(&str) -> Notification) -> bool {
        let p = self.person(sub).unwrap_or(Person { locale: "en".into(), on: true });
        if !p.on {
            return false;
        }
        match self.post(sub, &words(&p.locale)) {
            Ok(kept) => kept,
            Err(e) => {
                eprintln!("[notifications] {e}");
                false
            }
        }
    }

    /// Answer your own page's `GET /api/notifications` and `POST /api/notifications/read|clear` for `sub`
    /// (the session's person) and your app only, with OwnWing's (status, JSON); 502 when it didn't answer.
    pub fn relay(&self, sub: &str, what: Relay) -> (u16, Value) {
        let read = matches!(what, Relay::Read(_));
        let r = match what {
            Relay::List(q) => {
                let mut pairs = vec![("sub", sub.to_string())];
                for (k, v) in [("since", q.since), ("before", q.before)] {
                    if let Some(v) = v {
                        pairs.push((k, v.to_string()));
                    }
                }
                if let Some(l) = q.limit {
                    pairs.push(("limit", l.min(100).to_string()));
                }
                self.get("/internal/notifications", &pairs)
            }
            Relay::Read(ids) | Relay::Clear(ids) => {
                let path = if read { "/internal/notifications/read" } else { "/internal/notifications/clear" };
                let mut body = json!({ "sub": sub });
                if let Some(ids) = ids {
                    body["ids"] = json!(ids);
                }
                self.post_json(path, &body)
            }
        };
        r.unwrap_or_else(|e| {
            eprintln!("[notifications] OwnWing didn't answer at {}: {e}", self.base);
            (502, json!({ "error": "OwnWing didn't answer." }))
        })
    }
}

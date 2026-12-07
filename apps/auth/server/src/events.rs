//! Telling the apps (ADR 0006): when someone is paused, removed, reset or their access changes,
//! each app gets a signed `revoke` event (packages/contracts/auth/README.md § Events) and drops that person's
//! sessions at once. Apps also re-check every 24 h, so a missed event is covered within a day.
//!
//! Where each app listens (`POST <base>/auth/events {token}`, over the Docker network) is its
//! application's `eventsUrl` (`applications.rs`).
//!
//! `logout` names one session (`sid`): it goes only to apps marked `sessionLogout`, which drop
//! that session alone. Every other app keeps getting `revoke` only. The outbox (`data/outbox.json`)
//! survives restarts; a token is signed at each attempt (five minutes of life), and an event that no
//! attempt delivered in 24 h is dropped.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::token::valid_sub;

use serde::{Deserialize, Serialize};

use crate::env::{now_ms, now_s};
use crate::token::{Event, random_b64, sign_event};

const GIVE_UP_MS: u64 = 24 * 3_600_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Pending {
    app: String,
    sub: String,
    evt: String,
    created_at: u64,
    attempts: u32,
    next_at: u64,
    /// `prefs`: the person's new light or dark
    #[serde(skip_serializing_if = "Option::is_none", default)]
    theme: Option<String>,
    /// `prefs`: their language (a BCP 47 tag, "" for automatic)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    locale: Option<String>,
    /// `logout`: the session that ended
    #[serde(skip_serializing_if = "Option::is_none", default)]
    sid: Option<String>,
}

pub struct Events {
    /// app id → base URL
    targets: Mutex<Vec<(String, String)>>,
    file: PathBuf,
    queue: Mutex<Vec<Pending>>,
}

impl Events {
    pub fn new(dir: &str, targets: Vec<(String, String)>) -> Self {
        let file = PathBuf::from(dir).join("outbox.json");
        let queue = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Events { targets: Mutex::new(targets), file, queue: Mutex::new(queue) }
    }

    fn save(&self, q: &[Pending]) {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let res = (|| -> std::io::Result<()> {
            if let Some(d) = self.file.parent() {
                std::fs::create_dir_all(d)?;
            }
            let tmp = self.file.with_extension("json.tmp");
            let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
            f.write_all(serde_json::to_string(q).unwrap_or_else(|_| "[]".into()).as_bytes())?;
            std::fs::rename(&tmp, &self.file)
        })();
        if let Err(e) = res {
            tracing::warn!("events: could not save the outbox: {e}");
        }
    }

    /// The apps' addresses changed (an admin edited an application).
    pub fn set_targets(&self, targets: Vec<(String, String)>) {
        *self.targets.lock().unwrap() = targets;
    }

    fn apps(&self) -> Vec<String> {
        self.targets.lock().unwrap().iter().map(|(a, _)| a.clone()).collect()
    }

    /// Every app drops `sub`'s sessions (they sign in again silently if they still may).
    pub fn revoke(&self, sub: &str) {
        if !valid_sub(sub) {
            return;
        }
        let now = now_ms();
        let apps = self.apps();
        let mut q = self.queue.lock().unwrap();
        for app in &apps {
            // one pending revoke per app and person is enough
            if !q.iter().any(|p| p.app == *app && p.sub == sub && p.evt == "revoke") {
                q.push(Pending { app: app.clone(), sub: sub.into(), evt: "revoke".into(), created_at: now, attempts: 0, next_at: now, theme: None, locale: None, sid: None });
            }
        }
        self.save(&q);
    }

    /// Every app learns `sub`'s light or dark and language, both at once (the latest choice replaces
    /// one not yet delivered). `locale`: a BCP 47 tag, None for automatic (sent as "").
    pub fn prefs(&self, sub: &str, theme: &str, locale: Option<&str>) {
        let now = now_ms();
        let apps = self.apps();
        let mut q = self.queue.lock().unwrap();
        q.retain(|p| !(p.sub == sub && p.evt == "prefs"));
        for app in &apps {
            q.push(Pending { app: app.clone(), sub: sub.into(), evt: "prefs".into(), created_at: now, attempts: 0, next_at: now, theme: Some(theme.into()), locale: Some(locale.unwrap_or("").into()), sid: None });
        }
        self.save(&q);
    }

    /// One session of `sub` ended (`sid`, as Home tokens carry it): the apps in `apps` (those marked
    /// `sessionLogout`) drop that session alone.
    pub fn logout(&self, sub: &str, sid: &str, apps: &[String]) {
        if !valid_sub(sub) {
            return;
        }
        let now = now_ms();
        let known = self.apps();
        let mut q = self.queue.lock().unwrap();
        for app in apps.iter().filter(|a| known.contains(a)) {
            if !q.iter().any(|p| p.app == *app && p.sub == sub && p.evt == "logout" && p.sid.as_deref() == Some(sid)) {
                q.push(Pending { app: app.clone(), sub: sub.into(), evt: "logout".into(), created_at: now, attempts: 0, next_at: now, theme: None, locale: None, sid: Some(sid.into()) });
            }
        }
        self.save(&q);
    }

    /// Delivers what is due; returns how many were delivered.
    pub async fn deliver(&self, client: &reqwest::Client, key: &ed25519_dalek::SigningKey, issuer: &str) -> usize {
        let now = now_ms();
        let due: Vec<Pending> = self.queue.lock().unwrap().iter().filter(|p| p.next_at <= now).cloned().collect();
        let mut delivered = 0;
        for p in due {
            let Some(base) = self.targets.lock().unwrap().iter().find(|(a, _)| *a == p.app).map(|(_, b)| b.clone()) else { continue };
            let t = now_s();
            let token = sign_event(key, &Event { iss: issuer.into(), sub: p.sub.clone(), aud: p.app.clone(), iat: t, exp: t + 300, jti: random_b64(16), evt: p.evt.clone(), theme: p.theme.clone(), locale: p.locale.clone(), sid: p.sid.clone() });
            let ok = client.post(format!("{base}/auth/events")).json(&serde_json::json!({ "token": token })).send().await.is_ok_and(|r| r.status().is_success());
            let mut q = self.queue.lock().unwrap();
            let Some(i) = q.iter().position(|x| x.app == p.app && x.sub == p.sub && x.evt == p.evt && x.sid == p.sid) else { continue };
            if ok {
                q.remove(i);
                delivered += 1;
                tracing::info!("events: {} told to {} {}", p.app, p.evt, p.sub);
            } else if now_ms() - q[i].created_at > GIVE_UP_MS {
                tracing::warn!("events: {} never answered {} for {}; its 24 h re-check covers it", p.app, p.evt, p.sub);
                q.remove(i);
            } else {
                q[i].attempts += 1;
                // 10 s, 20 s, 40 s … at most an hour
                q[i].next_at = now_ms() + (10_000u64 << q[i].attempts.min(9)).min(3_600_000);
            }
            self.save(&q);
        }
        delivered
    }

    pub fn pending(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    /// Runs the outbox in the background, every five seconds (apps may get an address later).
    pub fn spawn(self: &Arc<Self>, key: ed25519_dalek::SigningKey, issuer: String) {
        let me = self.clone();
        tokio::spawn(async move {
            let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build().expect("http client");
            loop {
                me.deliver(&client, &key, &issuer).await;
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::{public_from_b64, verify_event};
    use axum::{Json, Router, routing::post};
    use base64::Engine;

    #[tokio::test]
    async fn signed_delivered_and_retried() {
        // an app that keeps what it was told
        let got: Arc<Mutex<Vec<String>>> = Arc::default();
        let g = got.clone();
        let app = Router::new().route(
            "/auth/events",
            post(move |Json(b): Json<serde_json::Value>| {
                let g = g.clone();
                async move {
                    g.lock().unwrap().push(b["token"].as_str().unwrap().to_string());
                    Json(serde_json::json!({ "ok": true }))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let dir = std::env::temp_dir().join(format!("hid-events-{}", now_ms()));
        let targets = vec![("photos".to_string(), format!("http://{addr}")), ("files".to_string(), "http://127.0.0.1:9".to_string())];
        let ev = Events::new(dir.to_str().unwrap(), targets.clone());
        ev.revoke("u_abcdefgh23");
        ev.revoke("u_abcdefgh23");
        assert_eq!(ev.pending(), 2, "one per app, not one per call");
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let client = reqwest::Client::new();
        assert_eq!(ev.deliver(&client, &key, "https://ownwing.example.com").await, 1);
        // files didn't answer: still pending, later
        assert_eq!(ev.pending(), 1);
        assert_eq!(ev.deliver(&client, &key, "https://ownwing.example.com").await, 0, "not due again yet");
        // the app can check what it got
        let public = public_from_b64(&base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes())).unwrap();
        let tok = got.lock().unwrap()[0].clone();
        let e = verify_event(&public, &tok, "https://ownwing.example.com", "photos", now_s()).unwrap();
        assert_eq!((e.sub.as_str(), e.evt.as_str()), ("u_abcdefgh23", "revoke"));
        // the outbox survives a restart
        assert_eq!(Events::new(dir.to_str().unwrap(), targets.clone()).pending(), 1);
        // a session's end goes only to the apps that drop single sessions
        ev.logout("u_abcdefgh23", "b_abc123", &["photos".to_string()]);
        ev.logout("u_abcdefgh23", "b_abc123", &["photos".to_string(), "nobody".to_string()]);
        assert_eq!(ev.pending(), 2);
        assert_eq!(ev.deliver(&client, &key, "https://ownwing.example.com").await, 1);
        let tok = got.lock().unwrap()[1].clone();
        let e = verify_event(&public, &tok, "https://ownwing.example.com", "photos", now_s()).unwrap();
        assert_eq!((e.evt.as_str(), e.sid.as_deref()), ("logout", Some("b_abc123")));
        ev.revoke("not a subject");
        assert_eq!(ev.pending(), 1);
        // prefs carry light or dark and the language together; "" is automatic
        ev.prefs("u_abcdefgh23", "dark", Some("fr"));
        ev.prefs("u_abcdefgh23", "dark", None);
        assert_eq!(ev.deliver(&client, &key, "https://ownwing.example.com").await, 1, "the latest replaces the one not yet sent");
        let tok = got.lock().unwrap()[2].clone();
        let e = verify_event(&public, &tok, "https://ownwing.example.com", "photos", now_s()).unwrap();
        assert_eq!((e.evt.as_str(), e.theme.as_deref(), e.locale.as_deref()), ("prefs", Some("dark"), Some("")));
        let _ = std::fs::remove_dir_all(dir);
    }
}

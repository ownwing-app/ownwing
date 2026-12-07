//! `ownwing::notify` against a stand-in for OwnWing's internal routes (a plain TCP server, one request per
//! connection); the same cases as `packages/sdk/typescript/test/notify.test.ts`.
#![cfg(feature = "notify")]
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ownwing::notify::{ListQuery, Notification, Notifier, Relay};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
struct Call {
    method: String,
    target: String,
    body: Value,
}

/// A server answering by path with (status, JSON); every call recorded.
fn ownwing(answer: impl Fn(&str, &str, &Value) -> (u16, Value) + Send + 'static) -> (String, Arc<Mutex<Vec<Call>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let calls: Arc<Mutex<Vec<Call>>> = Arc::default();
    let seen = calls.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            let mut parts = line.split_whitespace();
            let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
            let mut len = 0;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':')
                    && k.eq_ignore_ascii_case("content-length")
                {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let (status, v) = answer(&method, &target, &body);
            seen.lock().unwrap().push(Call { method, target: target.clone(), body });
            let out = v.to_string();
            let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len());
        }
    });
    (base, calls)
}

fn path(target: &str) -> &str {
    target.split('?').next().unwrap()
}

#[test]
fn posts_as_itself_with_the_contracts_fields() {
    let (base, calls) = ownwing(|_, _, _| (201, json!({ "id": "n_1", "kept": true })));
    let n = Notifier::new(&format!("{base}/"));
    assert_eq!(n.ownwing(), base);
    let kept = n.post("owner", &Notification::new("round.done", "Focus done").body("Time for a break.").url("/").key("round")).unwrap();
    assert!(kept);
    let c = calls.lock().unwrap()[0].clone();
    assert_eq!((c.method.as_str(), c.target.as_str()), ("POST", "/internal/notifications"));
    assert_eq!(c.body, json!({ "kind": "round.done", "title": "Focus done", "body": "Time for a break.", "url": "/", "key": "round", "sub": "owner" }));
}

#[test]
fn a_refusal_is_an_error_with_ownwings_reason() {
    let (base, _) = ownwing(|_, _, _| (400, json!({ "error": "kind: not one the manifest's notifications.kinds declares" })));
    let e = Notifier::new(&base).post("owner", &Notification::new("x", "t")).unwrap_err();
    assert_eq!(e.status, 400);
    assert!(e.message.contains("declares"));
    let (base, _) = ownwing(|_, _, _| (200, json!({ "kept": false })));
    assert_eq!(Notifier::new(&base).post("owner", &Notification::new("k", "t")), Ok(false));
}

#[test]
fn writes_in_the_persons_language_asking_once_in_a_while() {
    let (base, calls) = ownwing(|_, target, _| match path(target) {
        "/internal/notifications/person" => (200, json!({ "locale": if target.contains("sub=u_fr") { "fr" } else { "en" }, "on": true })),
        _ => (201, json!({ "id": "n_1", "kept": true })),
    });
    let n = Notifier::new(&base);
    let mut seen = vec![];
    assert!(n.notify("u_fr", |l| {
        seen.push(l.to_string());
        Notification::new("k", if l == "fr" { "Terminé" } else { "Done" })
    }));
    assert!(n.notify("u_fr", |l| {
        seen.push(l.to_string());
        Notification::new("k", "x")
    }));
    assert_eq!(seen, ["fr", "fr"]);
    let c = calls.lock().unwrap().clone();
    assert_eq!(c.iter().filter(|c| path(&c.target) == "/internal/notifications/person").count(), 1);
    assert_eq!(c[1].body["title"], "Terminé");
    let fresh = Notifier::new(&base).keeping(Duration::ZERO);
    fresh.notify("owner", |_| Notification::new("k", "t"));
    fresh.notify("owner", |_| Notification::new("k", "t"));
    assert_eq!(calls.lock().unwrap().iter().filter(|c| path(&c.target) == "/internal/notifications/person").count(), 3);
}

#[test]
fn a_person_who_turned_it_off_gets_nothing_and_nothing_is_written() {
    let (base, calls) = ownwing(|_, _, _| (200, json!({ "locale": "en", "on": false })));
    assert!(!Notifier::new(&base).notify("owner", |_| panic!("never written")));
    assert_eq!(calls.lock().unwrap().len(), 1);
}

#[test]
fn never_fails_when_ownwing_is_unreachable() {
    let n = Notifier::new("http://127.0.0.1:9");
    assert!(!n.notify("owner", |_| Notification::new("k", "t")));
    assert_eq!(n.post("owner", &Notification::new("k", "t")).unwrap_err().status, 0);
    assert_eq!(n.relay("owner", Relay::List(ListQuery::default())).0, 502);
}

#[test]
fn relays_for_the_sessions_person_only() {
    let (base, calls) = ownwing(|_, target, b| match path(target) {
        "/internal/notifications" => (200, json!({ "items": [], "unread": 0, "apps": [], "next": null })),
        _ => (200, json!({ "unread": 0, "b": b })),
    });
    let n = Notifier::new(&base);
    let q = ListQuery::from_query("/api/notifications?since=12&limit=500&sub=someone-else&app=files");
    assert_eq!(q, ListQuery { since: Some(12), before: None, limit: Some(100) });
    let (status, v) = n.relay("owner", Relay::List(q));
    assert_eq!((status, v["unread"].clone()), (200, json!(0)));
    assert_eq!(calls.lock().unwrap()[0].target, "/internal/notifications?sub=owner&since=12&limit=100");
    assert_eq!(n.relay("owner", Relay::Read(None)).1["b"], json!({ "sub": "owner" }));
    let ids = Relay::ids(&json!({ "ids": ["n_a"], "sub": "x" })).unwrap();
    assert_eq!(n.relay("owner", Relay::Clear(ids)).1["b"], json!({ "sub": "owner", "ids": ["n_a"] }));
    assert_eq!(Relay::ids(&json!({ "ids": [1] })), None);
    assert_eq!(Relay::ids(&json!({})), Some(None));
    let c = calls.lock().unwrap().clone();
    assert_eq!(c.iter().map(|c| path(&c.target).to_string()).collect::<Vec<_>>(), ["/internal/notifications", "/internal/notifications/read", "/internal/notifications/clear"]);
}

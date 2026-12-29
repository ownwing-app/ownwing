//! Calendar's and Reminders' MCP server: its tools in process (permissions, other people's calendars,
//! the actor, the tasks), over HTTP with a real MCP client (sign-in by audience, resources,
//! subscriptions), and OwnWing's service calls (`/api/today`, usage, export, erase).
//! `packages/contracts/mcp/calendar.json` and `reminders.json` must equal the live catalogues.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use http_body_util::BodyExt;
use rmcp::model::*;
use rmcp::service::NotificationContext;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{Value, json};
use tower::ServiceExt as _;

use crate::api::{self, App, Which};
use crate::config::Config;
use crate::mcp::{CalendarMcp, Caller, Fail};
use crate::store::Who;

const ALICE: &str = "u_abcdefgh23";
const SAM: &str = "u_zyxwvuts76";
const ISS: &str = "https://ownwing.ownwing.localhost";
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

struct T {
    app: Arc<App>,
    root: PathBuf,
    key: SigningKey,
    mcp: CalendarMcp,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl T {
    fn new() -> T {
        let root = std::env::temp_dir().join(format!("calendar-mcp-test-{}", crate::store::random_id()));
        std::fs::create_dir_all(root.join("users")).unwrap();
        let cfg = Config {
            bind: "127.0.0.1:0".into(),
            data: root.join("data"),
            users_root: root.join("users"),
            web: root.join("web"),
            locales: root.join("locales"),
            calendar_url: "https://calendar.example.com".into(),
            reminders_url: "https://reminders.example.com".into(),
            secure_cookies: true,
            app_passwords_url: "http://127.0.0.1:1/verify".into(),
            subscription_minutes: 60,
            contacts_url: String::new(),
            tz: chrono_tz::UTC,
        };
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let public = B64.encode(key.verifying_key().to_bytes());
        let app = App::with_vars(cfg, Box::new(dav::StaticAuth::default()), Box::new(api::NoBirthdays), move |k| (k == "OWNWING_ID_PUBLIC_KEY").then(|| public.clone())).unwrap();
        T { mcp: CalendarMcp::new(app.clone()), app, root, key }
    }

    fn sign(&self, payload: Value) -> String {
        let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
        let p = B64.encode(serde_json::to_vec(&payload).unwrap());
        let sig = self.key.sign(format!("{h}.{p}").as_bytes());
        format!("{h}.{p}.{}", B64.encode(sig.to_bytes()))
    }

    /// What the gateway's exchange makes: a token for `aud` with `act` and `access`, 120 s.
    fn agent_token(&self, aud: &str, sub: &str, usr: &str, access: &str) -> String {
        let now = crate::session::now();
        self.sign(json!({"iss": ISS, "sub": sub, "aud": aud, "iat": now, "exp": now + 120, "jti": format!("a{now}{sub}{aud}{access}"), "auth_time": now, "amr": ["device"],
            "name": usr, "usr": usr, "kind": "member", "scope": "calendar reminders shared", "act": {"sub": "agent:ag_test", "name": "Claude Code"}, "access": access}))
    }

    /// OwnWing's service token (`X-OwnWing-Service`) for `evt` about `sub`, for one of the apps.
    fn service(&self, aud: &str, sub: &str, evt: &str) -> String {
        let now = crate::session::now();
        self.sign(json!({"iss": ISS, "sub": sub, "aud": aud, "iat": now, "exp": now + 60, "jti": format!("s{}", crate::store::random_id()), "evt": evt}))
    }

    fn who(&self, sub: &str, usr: &str, write: bool, which: Which) -> Caller {
        Caller::of(Who { sub: sub.into(), username: usr.into(), name: usr[..1].to_uppercase() + &usr[1..], own: true, write }, "Claude Code", write, which)
    }

    fn call(&self, who: &Caller, tool: &str, args: Value) -> Result<Value, Fail> {
        self.mcp.call(who, tool, args.as_object().unwrap())
    }

    fn ok(&self, who: &Caller, tool: &str, args: Value) -> Value {
        match self.call(who, tool, args) {
            Ok(o) => o,
            Err(f) => panic!("{tool}: [{}] {}", f.code, f.message),
        }
    }

    fn err(&self, who: &Caller, tool: &str, args: Value) -> String {
        match self.call(who, tool, args) {
            Ok(o) => panic!("{tool} should have failed: {o}"),
            Err(f) => f.code.to_string(),
        }
    }

    async fn http(&self, method: &str, path: &str, headers: &[(&str, String)]) -> (u16, Vec<u8>, axum::http::HeaderMap) {
        let mut r = Request::builder().method(method).uri(path).header("host", "calendar.example.com");
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        let resp = api::router(self.app.clone()).oneshot(r.body(Body::empty()).unwrap()).await.unwrap();
        let (s, h) = (resp.status().as_u16(), resp.headers().clone());
        (s, resp.into_body().collect().await.unwrap().to_bytes().to_vec(), h)
    }
}

fn alice_cal(t: &T) -> Caller {
    t.who(ALICE, "alice", true, Which::Calendar)
}

fn titles(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap().to_string()).collect()
}

fn tomorrow_at(h: i64) -> chrono::DateTime<chrono::Utc> {
    use chrono::Timelike;
    (chrono::Utc::now() + chrono::Duration::days(1)).with_hour(0).unwrap().with_minute(0).unwrap().with_second(0).unwrap().with_nanosecond(0).unwrap() + chrono::Duration::hours(h)
}

fn rfc(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

// ---------------------------------------------------------------------------------- the catalogue

#[test]
fn the_snapshots_equal_the_live_catalogues() {
    for (which, n) in [(Which::Calendar, 16), (Which::Reminders, 12)] {
        let live = crate::mcp::catalogue(which);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../../packages/contracts/mcp/{}.json", which.id()));
        if std::env::var("UPDATE_MCP_SNAPSHOT").is_ok() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&live).unwrap() + "\n").unwrap();
        }
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} (UPDATE_MCP_SNAPSHOT=1 writes it)", path.display()))).unwrap();
        assert_eq!(saved, live, "the tool list changed: refresh packages/contracts/mcp/{}.json (UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshots) and review it like an API change", which.id());
        let tools = live["tools"].as_array().unwrap();
        assert_eq!(tools.len(), n, "{}", which.id());
        for t in tools {
            assert!(t["outputSchema"]["type"] == "object" && t["inputSchema"]["type"] == "object", "{}", t["name"]);
            assert!(t["annotations"]["readOnlyHint"].is_boolean() && t["description"].as_str().unwrap().len() > 40, "{}", t["name"]);
        }
        assert!(live["prompts"].as_array().unwrap().len() >= 2 && live["resourceTemplates"].as_array().unwrap().len() == 2);
    }
}

// ---------------------------------------------------------------------------------- tools

#[test]
fn a_read_token_cannot_write() {
    let t = T::new();
    let write = alice_cal(&t);
    let e = t.ok(&write, "create_event", json!({"title": "Dentist", "start": rfc(tomorrow_at(9)), "end": rfc(tomorrow_at(10))}))["event"].clone();
    let id = e["id"].as_str().unwrap().to_string();
    let read = t.who(ALICE, "alice", false, Which::Calendar);
    assert_eq!(titles(&t.ok(&read, "list_events", json!({"to": rfc(tomorrow_at(48))})), "events"), ["Dentist"]);
    assert_eq!(t.ok(&read, "get_event", json!({"id": id}))["event"]["title"], "Dentist");
    for (tool, args) in [
        ("create_event", json!({"title": "x", "start": rfc(tomorrow_at(9)), "end": rfc(tomorrow_at(10))})),
        ("update_event", json!({"id": id, "title": "x"})),
        ("delete_event", json!({"id": id})),
        ("respond_invitation", json!({"id": id, "status": "accepted"})),
        ("share_calendar", json!({"calendar": "alice/calendar"})),
        ("subscribe_ics", json!({"url": "https://example.com/a.ics"})),
        ("import_ics", json!({"calendar": "alice/calendar", "ics": "BEGIN:VCALENDAR\nEND:VCALENDAR"})),
    ] {
        assert_eq!(t.err(&read, tool, args), "forbidden", "{tool}");
    }
    assert_eq!(t.ok(&write, "get_event", json!({"id": id}))["event"]["title"], "Dentist");
    // Reminders: a read agent reads, can't change
    let rw = t.who(ALICE, "alice", true, Which::Reminders);
    let rr = t.who(ALICE, "alice", false, Which::Reminders);
    let r = t.ok(&rw, "create_reminder", json!({"title": "Pay rent"}))["reminder"].clone();
    assert_eq!(titles(&t.ok(&rr, "list_reminders", json!({})), "reminders"), ["Pay rent"]);
    for (tool, args) in [("create_reminder", json!({"title": "x"})), ("complete", json!({"id": r["id"]})), ("delete", json!({"id": r["id"]})), ("assign", json!({"id": r["id"]})), ("update_reminder", json!({"id": r["id"], "title": "x"})), ("share_list", json!({"list": "alice/reminders"}))] {
        assert_eq!(t.err(&rr, tool, args), "forbidden", "{tool}");
    }
    // an app's tools are not the other's
    assert_eq!(t.err(&rr, "create_event", json!({})), "not_found");
    assert_eq!(t.err(&read, "list_reminders", json!({})), "not_found");
}

#[test]
fn an_agents_change_is_recorded_and_a_persons_clears_it() {
    let t = T::new();
    let a = alice_cal(&t);
    let e = t.ok(&a, "create_event", json!({"title": "Planning", "start": rfc(tomorrow_at(9)), "end": rfc(tomorrow_at(10)), "location": "Room 2", "alerts": [{"before": 600}]}))["event"].clone();
    assert_eq!((e["updatedBy"].as_str(), e["calendar"].as_str()), (Some("Alice, through Claude Code"), Some("alice/calendar")));
    assert!(e["uri"].as_str().unwrap().starts_with("ownwing://calendar/event/alice%2Fcalendar%2F"));
    let id = e["id"].as_str().unwrap();
    let u = t.ok(&a, "update_event", json!({"id": id, "title": "Planning (moved)", "start": rfc(tomorrow_at(14)), "end": rfc(tomorrow_at(15)), "etag": e["etag"]}))["event"].clone();
    assert_eq!((u["title"].as_str(), u["location"].as_str(), u["updatedBy"].as_str()), (Some("Planning (moved)"), Some("Room 2"), Some("Alice, through Claude Code")));
    // a stale etag is a conflict
    assert_eq!(t.err(&a, "update_event", json!({"id": id, "title": "x", "etag": e["etag"]})), "conflict");
    // the web edits it: the actor is gone (the web's own operation, no agent)
    let w = Who { sub: ALICE.into(), username: "alice".into(), name: "Alice".into(), own: true, write: true };
    let _ = api::change_event_op(&t.app, &w, "alice", "calendar", id.rsplit('/').next().unwrap(), &json!({"title": "Planning (by hand)"}), None).unwrap();
    let after = t.ok(&a, "get_event", json!({"id": id}))["event"].clone();
    assert!(after["title"] == "Planning (by hand)" && after.get("updatedBy").is_none(), "{after}");
    assert_eq!(titles(&t.ok(&a, "search", json!({"query": "hand"})), "items"), ["Planning (by hand)"]);
    t.ok(&a, "delete_event", json!({"id": id}));
    assert_eq!(t.err(&a, "get_event", json!({"id": id})), "not_found");
    assert_eq!(t.err(&a, "get_event", json!({"id": "nonsense"})), "invalid_arguments");
}

#[test]
fn repeats_one_occurrence_and_invitations() {
    let t = T::new();
    let a = alice_cal(&t);
    let sam = t.who(SAM, "sam", true, Which::Calendar);
    t.ok(&sam, "list_people", json!({}));
    let start = tomorrow_at(9);
    let e = t.ok(&a, "create_event", json!({"title": "Stand-up", "start": rfc(start), "end": rfc(start + chrono::Duration::minutes(15)), "rrule": "FREQ=DAILY", "attendees": [SAM]}))["event"].clone();
    let id = e["id"].as_str().unwrap();
    let range = json!({"from": rfc(start - chrono::Duration::hours(1)), "to": rfc(start + chrono::Duration::days(3))});
    assert_eq!(t.ok(&a, "list_events", range.clone())["count"], 3);
    // only the second occurrence moves
    let second = rfc(start + chrono::Duration::days(1));
    assert_eq!(t.err(&a, "update_event", json!({"id": id, "scope": "this", "title": "x"})), "invalid_arguments");
    t.ok(&a, "update_event", json!({"id": id, "scope": "this", "occurrence": second, "title": "Stand-up (long)"}));
    assert_eq!(titles(&t.ok(&a, "list_events", range.clone()), "events"), ["Stand-up", "Stand-up (long)", "Stand-up"]);
    // Sam was invited: he sees it as an invitation, answers, and it shows his answer
    assert_eq!(t.ok(&sam, "list_invitations", json!({}))["invitations"].as_array().unwrap().len(), 1);
    let ans = t.ok(&sam, "respond_invitation", json!({"id": id, "status": "tentative"}))["event"].clone();
    assert_eq!(ans["myStatus"], "tentative");
    // it is in Alice's calendar, which Sam can't open: he answers it, he doesn't change it
    assert_eq!(t.err(&sam, "update_event", json!({"id": id, "title": "x"})), "not_found");
    assert_eq!(t.err(&sam, "delete_event", json!({"id": id})), "not_found");
    // free/busy shows Sam busy? he only attends (tentative counts)
    let fb = t.ok(&a, "free_busy", json!({"people": ["sam"], "from": rfc(start - chrono::Duration::hours(1)), "to": rfc(start + chrono::Duration::days(1))}));
    let people = fb["people"].as_array().unwrap();
    assert_eq!(people.len(), 2);
    assert!(people.iter().all(|p| p["busy"].as_array().unwrap().len() == 1), "{fb}");
    // delete one occurrence
    t.ok(&a, "delete_event", json!({"id": id, "scope": "this", "occurrence": second}));
    assert_eq!(t.ok(&a, "list_events", range)["count"], 2);
}

#[test]
fn other_peoples_calendars_are_not_found_unless_shared() {
    let t = T::new();
    let a = alice_cal(&t);
    let sam = t.who(SAM, "sam", true, Which::Calendar);
    t.ok(&sam, "list_people", json!({}));
    let e = t.ok(&a, "create_event", json!({"title": "Private", "start": rfc(tomorrow_at(9)), "end": rfc(tomorrow_at(10))}))["event"].clone();
    let id = e["id"].as_str().unwrap();
    let cals = |c: &Caller| -> Vec<String> { t.ok(c, "list_calendars", json!({}))["calendars"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect() };
    assert!(!cals(&sam).contains(&"alice/calendar".to_string()));
    for (tool, args) in [("get_event", json!({"id": id})), ("update_event", json!({"id": id, "title": "x"})), ("delete_event", json!({"id": id})), ("share_calendar", json!({"calendar": "alice/calendar"}))] {
        assert_eq!(t.err(&sam, tool, args), "not_found", "{tool}");
    }
    assert!(titles(&t.ok(&sam, "list_events", json!({"to": rfc(tomorrow_at(48))})), "events").is_empty());
    // share as a viewer, by username: Sam reads, still can't write
    let g = t.ok(&a, "share_calendar", json!({"calendar": "alice/calendar", "grants": [{"person": "sam", "role": "viewer"}]}));
    assert_eq!(g["grants"][0]["grantee"]["sub"], SAM);
    assert!(cals(&sam).contains(&"alice/calendar".to_string()));
    assert_eq!(t.ok(&sam, "get_event", json!({"id": id}))["event"]["readonly"], true);
    assert_eq!(t.err(&sam, "update_event", json!({"id": id, "title": "x"})), "forbidden");
    assert_eq!(t.err(&sam, "share_calendar", json!({"calendar": "alice/calendar", "grants": [{"family": true, "role": "viewer"}]})), "forbidden");
    // an editor writes, and it says who
    t.ok(&a, "share_calendar", json!({"calendar": "alice/calendar", "grants": [{"person": "sam", "role": "editor"}]}));
    assert_eq!(t.ok(&sam, "update_event", json!({"id": id, "title": "Edited"}))["event"]["updatedBy"], "Sam, through Claude Code");
    t.ok(&a, "share_calendar", json!({"calendar": "alice/calendar", "grants": [{"person": "sam", "role": "none"}]}));
    assert_eq!(t.err(&sam, "get_event", json!({"id": id})), "not_found");
    assert_eq!(t.err(&a, "share_calendar", json!({"calendar": "_family/family", "grants": [{"person": "sam", "role": "viewer"}]})), "forbidden");
}

#[test]
fn import_and_subscribe() {
    let t = T::new();
    let a = alice_cal(&t);
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//\r\nBEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261210T150000Z\r\nDTEND:20261210T160000Z\r\nSUMMARY:Imported\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let r = t.ok(&a, "import_ics", json!({"calendar": "alice/calendar", "ics": ics}));
    assert_eq!((r["imported"].as_i64(), r["skipped"].as_i64()), (Some(1), Some(0)));
    assert_eq!(titles(&t.ok(&a, "list_events", json!({"from": "2026-12-10", "to": "2026-12-11"})), "events"), ["Imported"]);
    assert_eq!(t.err(&a, "import_ics", json!({"calendar": "alice/calendar", "ics": "nonsense"})), "invalid_arguments");
    assert_eq!(t.err(&a, "import_ics", json!({"calendar": "_family/nope", "ics": ics})), "not_found");
    assert_eq!(t.err(&a, "subscribe_ics", json!({"url": "ftp://example.com/x.ics"})), "invalid_arguments");
}

#[test]
fn find_free_time_and_plan_week() {
    let t = T::new();
    let a = alice_cal(&t);
    let sam = t.who(SAM, "sam", true, Which::Calendar);
    t.ok(&sam, "list_people", json!({}));
    // a Monday far ahead, in UTC: Alice 10-11 and 12-13, Sam 13-14 on his own calendar; an overlap for the plan
    let day = "2030-03-04";
    let at = |h: u32, m: u32| format!("{day}T{h:02}:{m:02}:00Z");
    for (who, title, s, e) in [(&a, "A1", at(10, 0), at(11, 0)), (&a, "A2", at(12, 0), at(13, 0)), (&a, "A3", at(12, 30), at(13, 30)), (&sam, "S1", at(13, 0), at(14, 0))] {
        let cal = if who.who.username == "alice" { "alice/calendar" } else { "sam/calendar" };
        t.ok(who, "create_event", json!({"calendar": cal, "title": title, "start": s, "end": e}));
    }
    let free = t.ok(&a, "find_free_time", json!({"minutes": 60, "from": at(0, 0), "to": "2030-03-05T00:00:00Z", "earliest_hour": 9, "latest_hour": 16}));
    let spans: Vec<(String, String)> = free["slots"].as_array().unwrap().iter().map(|s| (s["start"].as_str().unwrap()[11..16].to_string(), s["end"].as_str().unwrap()[11..16].to_string())).collect();
    assert_eq!(spans.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>(), [("09:00", "10:00"), ("11:00", "12:00"), ("13:30", "16:00")], "{free}");
    // with Sam, 13:00-14:00 is gone too
    let both = t.ok(&a, "find_free_time", json!({"minutes": 60, "people": ["sam"], "from": at(0, 0), "to": "2030-03-05T00:00:00Z", "earliest_hour": 9, "latest_hour": 16}));
    let spans: Vec<(String, String)> = both["slots"].as_array().unwrap().iter().map(|s| (s["start"].as_str().unwrap()[11..16].to_string(), s["end"].as_str().unwrap()[11..16].to_string())).collect();
    assert_eq!(spans.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>(), [("09:00", "10:00"), ("11:00", "12:00"), ("14:00", "16:00")], "{both}");
    assert_eq!(both["people"], json!(["Alice", "Sam"]));
    assert_eq!(t.err(&a, "find_free_time", json!({"minutes": 60, "people": ["nobody"]})), "invalid_arguments");
    assert_eq!(t.err(&a, "find_free_time", json!({})), "invalid_arguments");
    // the week: seven days, the overlap shows as a conflict, free blocks are 30 minutes or more
    let w = t.ok(&a, "plan_week", json!({"from": day, "earliest_hour": 9, "latest_hour": 17}));
    let days = w["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(days[0]["events"].as_array().unwrap().len(), 3);
    assert!(days[1]["events"].as_array().unwrap().is_empty());
    assert_eq!(days[0]["busyMinutes"], 150);
    assert_eq!(w["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(days[1]["free"][0]["minutes"], 480);
}

#[test]
fn reminders_filters_tasks_and_assignment() {
    let t = T::new();
    let a = t.who(ALICE, "alice", true, Which::Reminders);
    let sam = t.who(SAM, "sam", true, Which::Reminders);
    t.ok(&sam, "list_people", json!({}));
    let day = |n: i64| rfc(chrono::Utc::now() - chrono::Duration::days(n));
    let mk = |title: &str, due: Option<String>, p: u8| {
        let mut b = json!({"title": title, "priority": p});
        if let Some(d) = due {
            b["due"] = json!(d);
        }
        t.ok(&a, "create_reminder", b)["reminder"].clone()
    };
    let taxes = mk("File the taxes", Some(day(5)), 1);
    let bank = mk("Call the bank", Some(day(3)), 0);
    let gift = mk("Buy a gift", Some(day(1)), 5);
    let future = mk("Book flights", Some(rfc(chrono::Utc::now() + chrono::Duration::days(20))), 0);
    mk("Someday", None, 0);
    assert_eq!(taxes["updatedBy"], "Alice, through Claude Code");
    assert_eq!(t.ok(&a, "list_reminders", json!({}))["count"], 5);
    let overdue = t.ok(&a, "list_reminders", json!({"due_before": rfc(chrono::Utc::now())}));
    assert_eq!(titles(&overdue, "reminders"), ["File the taxes", "Call the bank", "Buy a gift"]);
    assert_eq!(titles(&t.ok(&a, "list_reminders", json!({"query": "gift"})), "reminders"), ["Buy a gift"]);
    assert_eq!(t.ok(&a, "list_reminders", json!({"limit": 2}))["nextCursor"], "2");
    // triage: high priority today, then at most per_day a day on weekdays
    let tr = t.ok(&a, "triage", json!({"per_day": 1, "include_undated": true}));
    let o = tr["overdue"].as_array().unwrap();
    assert_eq!(o.len(), 3);
    assert_eq!(o[0]["reminder"]["title"], "File the taxes");
    assert_eq!(o[0]["suggestedDue"], tr["today"]);
    let dates: Vec<&str> = o.iter().map(|x| x["suggestedDue"].as_str().unwrap()).collect();
    assert!(dates[1] != dates[2] && dates[1] >= dates[0], "{dates:?}");
    assert_eq!(tr["undated"].as_array().unwrap().len(), 1);
    // complete, assign, delete
    let done = t.ok(&a, "complete", json!({"id": bank["id"]}))["reminder"].clone();
    assert_eq!(done["completed"], true);
    assert_eq!(t.ok(&a, "list_reminders", json!({}))["count"], 4);
    assert_eq!(titles(&t.ok(&a, "list_reminders", json!({"completed": true})), "reminders"), ["Call the bank"]);
    let asg = t.ok(&a, "assign", json!({"id": gift["id"], "assignee": "sam"}))["reminder"].clone();
    assert_eq!(asg["assignee"]["sub"], SAM);
    assert_eq!(titles(&t.ok(&a, "list_reminders", json!({"assignee": "sam"})), "reminders"), ["Buy a gift"]);
    assert!(t.ok(&a, "assign", json!({"id": gift["id"]}))["reminder"]["assignee"].is_null());
    t.ok(&a, "delete", json!({"id": future["id"]}));
    assert_eq!(t.err(&a, "get_reminder", json!({"id": future["id"]})), "not_found");
    // another person's list is not found
    assert_eq!(t.err(&sam, "get_reminder", json!({"id": taxes["id"]})), "not_found");
    assert_eq!(t.err(&sam, "complete", json!({"id": taxes["id"]})), "not_found");
    assert_eq!(t.err(&sam, "list_reminders", json!({"list": "alice/reminders"})), "not_found");
    // lists
    let lists = t.ok(&a, "list_lists", json!({}));
    assert!(lists["lists"].as_array().unwrap().iter().any(|l| l["id"] == "alice/reminders" && l["count"] == 3), "{lists}");
}

// ---------------------------------------------------------------------------------- over HTTP

#[derive(Clone, Default)]
struct Seen {
    updated: Arc<std::sync::Mutex<Vec<String>>>,
}

impl ClientHandler for Seen {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
    }
    async fn on_resource_updated(&self, p: ResourceUpdatedNotificationParam, _c: NotificationContext<RoleClient>) {
        self.updated.lock().unwrap().push(p.uri);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn over_http_the_audience_picks_the_app_and_resources_prompts_and_subscriptions_work() {
    let t = T::new();
    let router = api::router(t.app.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, router).await });
    let url = format!("http://{addr}/mcp");
    let now = crate::session::now();
    let post = |tok: Option<String>| {
        let t = &t;
        async move {
            let mut h = vec![("content-type", "application/json".to_string()), ("accept", "application/json, text/event-stream".to_string())];
            if let Some(tok) = tok {
                h.push(("authorization", format!("Bearer {tok}")));
            }
            t.http("POST", "/mcp", &h).await.0
        }
    };
    // 401: no token, garbage, a web sign-in token, a token for another app, no `act`
    assert_eq!(post(None).await, 401);
    assert_eq!(post(Some("garbage".into())).await, 401);
    let web = t.sign(json!({"iss": ISS, "sub": ALICE, "aud": "calendar", "iat": now, "exp": now + 60, "jti": "w1", "auth_time": now, "amr": ["passkey"], "nonce": "n", "usr": "alice", "scope": "calendar shared"}));
    assert_eq!(post(Some(web)).await, 401);
    assert_eq!(post(Some(t.agent_token("files", ALICE, "alice", "read"))).await, 401);
    // /mcp is no sign-in for the apps: an agent's token never makes a session
    let cal = t.agent_token("calendar", ALICE, "alice", "write");
    let (s, _, _) = t.http("POST", "/api/auth/phone", &[("content-type", "application/json".into())]).await;
    assert_ne!(s, 200);
    let connect = |token: String, seen: Seen| {
        let cfg = StreamableHttpClientTransportConfig::with_uri(url.clone()).auth_header(token);
        async move { seen.serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects") }
    };
    let call = |name: &'static str, args: Value| {
        let mut p = CallToolRequestParams::new(name);
        p.arguments = args.as_object().cloned();
        p
    };
    let seen = Seen::default();
    let c = connect(cal, seen.clone()).await;
    let names: Vec<String> = c.list_all_tools().await.unwrap().into_iter().map(|t| t.name.to_string()).collect();
    assert!(names.contains(&"list_events".to_string()) && !names.contains(&"list_reminders".to_string()), "{names:?}");
    let start = tomorrow_at(9);
    let made = c.call_tool(call("create_event", json!({"title": "Over HTTP", "start": rfc(start), "end": rfc(start + chrono::Duration::hours(1))}))).await.unwrap();
    let ev = made.structured_content.unwrap()["event"].clone();
    assert_eq!(ev["updatedBy"], "alice, through Claude Code");
    let uri = ev["uri"].as_str().unwrap().to_string();
    // gateway's `ownwing_today` call: list_events {from, to}
    let day = c.call_tool(call("list_events", json!({"from": rfc(chrono::Utc::now()), "to": rfc(start + chrono::Duration::days(1))}))).await.unwrap();
    assert_eq!(day.structured_content.unwrap()["count"], 1);
    let res = c.read_resource(ReadResourceRequestParams::new(uri.clone())).await.unwrap();
    assert!(serde_json::to_string(&res.contents).unwrap().contains("Over HTTP"));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://calendar/event/alice%2Fcalendar%2Fmissing")).await.is_err());
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://reminders/list/alice%2Freminders")).await.is_err(), "the other app's resources are not here");
    let listed = serde_json::to_string(&c.list_all_resources().await.unwrap()).unwrap();
    assert!(listed.contains("ownwing://calendar/calendar/alice%2Fcalendar"));
    let prompts: Vec<String> = c.list_all_prompts().await.unwrap().into_iter().map(|p| p.name.to_string()).collect();
    assert_eq!(prompts, ["plan_my_week", "find_time_for_dinner"]);
    // a subscription: a change (here by the web's own operation) is told, once the change is made
    #[allow(deprecated)]
    c.subscribe(SubscribeRequestParams::new(uri.clone())).await.unwrap();
    let w = Who { sub: ALICE.into(), username: "alice".into(), name: "Alice".into(), own: true, write: true };
    let name = ev["id"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    let _ = api::change_event_op(&t.app, &w, "alice", "calendar", &name, &json!({"title": "Edited by hand"}), None).unwrap();
    for _ in 0..50 {
        if !seen.updated.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen.updated.lock().unwrap().first(), Some(&uri));
    #[allow(deprecated)]
    let refused = c.subscribe(SubscribeRequestParams::new("ownwing://calendar/event/bob%2Fcalendar%2Fx")).await;
    assert!(refused.is_err());
    c.cancel().await.ok();

    // Reminders: the other audience, its own tools and a read token that can't write
    let rem = connect(t.agent_token("reminders", ALICE, "alice", "read"), Seen::default()).await;
    let names: Vec<String> = rem.list_all_tools().await.unwrap().into_iter().map(|t| t.name.to_string()).collect();
    assert!(names.contains(&"list_reminders".to_string()) && !names.contains(&"list_events".to_string()));
    let w = rem.call_tool(call("create_reminder", json!({"title": "no"}))).await.unwrap();
    assert_eq!((w.is_error, w.structured_content.unwrap()["error"]["code"].clone()), (Some(true), json!("forbidden")));
    let o = rem.call_tool(call("list_reminders", json!({"completed": false}))).await.unwrap();
    assert_eq!(o.structured_content.unwrap()["count"], 0);
    assert_eq!(rem.list_all_prompts().await.unwrap().iter().filter(|p| p.name == "whats_overdue").count(), 1);
    rem.cancel().await.ok();
}

// ---------------------------------------------------------------------------------- OwnWing's service calls

fn session_of(t: &T, sub: &str, usr: &str) -> String {
    let p = crate::session::Person { sub: sub.into(), username: usr.into(), name: usr.into(), scopes: vec!["calendar".into(), "reminders".into(), "shared".into()] };
    t.app.sessions.create(&p, None, None, None).unwrap()
}

async fn api_get(t: &T, tok: &str, path: &str, host: &str) -> Value {
    let r = Request::builder().method("GET").uri(path).header("host", host).header("authorization", format!("Bearer {tok}")).body(Body::empty()).unwrap();
    let resp = api::router(t.app.clone()).oneshot(r).await.unwrap();
    assert_eq!(resp.status(), 200, "{path}");
    serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

#[tokio::test]
async fn today_answers_the_next_events_and_reminders_due() {
    let t = T::new();
    let (cal, rem) = (alice_cal(&t), t.who(ALICE, "alice", true, Which::Reminders));
    let now = chrono::Utc::now();
    t.ok(&cal, "create_event", json!({"title": "Past", "start": rfc(now - chrono::Duration::hours(3)), "end": rfc(now - chrono::Duration::hours(2))}));
    t.ok(&cal, "create_event", json!({"title": "Soon", "start": rfc(now + chrono::Duration::minutes(30)), "end": rfc(now + chrono::Duration::minutes(90)), "location": "Main St"}));
    t.ok(&cal, "create_event", json!({"title": "Next week", "start": rfc(now + chrono::Duration::days(9)), "end": rfc(now + chrono::Duration::days(9) + chrono::Duration::hours(1))}));
    t.ok(&rem, "create_reminder", json!({"title": "Overdue", "due": rfc(now - chrono::Duration::days(2))}));
    t.ok(&rem, "create_reminder", json!({"title": "Undated"}));
    let done = t.ok(&rem, "create_reminder", json!({"title": "Done", "due": rfc(now - chrono::Duration::days(1))}))["reminder"].clone();
    t.ok(&rem, "complete", json!({"id": done["id"]}));
    let tok = session_of(&t, ALICE, "alice");
    // 28 hours is more than a day away whatever the hour, so "Soon" is in on a 7 day look and the 9 day one never is
    let events = api_get(&t, &tok, "/api/today?days=7", "calendar.example.com").await;
    assert_eq!(events["app"], "calendar");
    let items = events["items"].as_array().unwrap();
    assert_eq!(items.iter().map(|i| i["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Soon"]);
    let soon = &items[0];
    assert_eq!((soon["kind"].as_str(), soon["subtitle"].as_str(), soon["allDay"].as_bool(), soon["color"].as_str()), (Some("event"), Some("Main St"), Some(false), Some("#ff6152")));
    assert!(soon["url"].as_str().unwrap().starts_with("/event/alice/calendar/") && soon["start"].as_i64().unwrap() < soon["end"].as_i64().unwrap());
    let reminders = api_get(&t, &tok, "/api/today", "reminders.example.com").await;
    assert_eq!(reminders["app"], "reminders");
    let items = reminders["items"].as_array().unwrap();
    assert_eq!(items.iter().map(|i| i["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Overdue"]);
    assert_eq!((items[0]["kind"].as_str(), items[0]["subtitle"].as_str()), (Some("reminder"), Some("Reminders")));
    assert!(items[0]["due"].as_i64().is_some() && items[0]["url"].as_str().unwrap().starts_with("/reminder/alice/reminders/"));
    // a day without a time is that day in the person's zone, and says so
    t.ok(&rem, "create_reminder", json!({"title": "Plants", "due": now.with_timezone(&chrono_tz::America::Toronto).format("%Y-%m-%d").to_string(), "allDay": true}));
    let day = api_get(&t, &tok, "/api/today?tz=America/Toronto", "reminders.example.com").await;
    let plants = day["items"].as_array().unwrap().iter().find(|i| i["title"] == "Plants").unwrap().clone();
    let start = crate::model::day_start(now.with_timezone(&chrono_tz::America::Toronto).date_naive(), chrono_tz::America::Toronto);
    assert_eq!((plants["allDay"].as_bool(), plants["due"].as_i64()), (Some(true), Some(start.timestamp_millis())));
    // the contract's fixture has the same keys
    let load = |f: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/calendar").join(f)).unwrap()).unwrap() };
    let (fixture, rfixture) = (load("today.json"), load("today-reminders.json"));
    let keys = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect() };
    assert_eq!(keys(soon), keys(&fixture["items"][0]));
    assert_eq!(keys(&items[0]), keys(&rfixture["items"][0]));
    assert_eq!((keys(&fixture), keys(&rfixture)), (keys(&events), keys(&reminders)));
    // days out of 1..7 is refused
    let r = Request::builder().method("GET").uri("/api/today?days=9").header("host", "calendar.example.com").header("authorization", format!("Bearer {tok}")).body(Body::empty()).unwrap();
    assert_eq!(api::router(t.app.clone()).oneshot(r).await.unwrap().status(), 400);
}

fn zip_names(bytes: &[u8]) -> Vec<String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect()
}

fn zip_text(bytes: &[u8], name: &str) -> String {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[tokio::test]
async fn usage_export_and_erase_on_the_event_token_scheme() {
    let t = T::new();
    let (acal, arem) = (alice_cal(&t), t.who(ALICE, "alice", true, Which::Reminders));
    let (scal, srem) = (t.who(SAM, "sam", true, Which::Calendar), t.who(SAM, "sam", true, Which::Reminders));
    let start = tomorrow_at(9);
    let hour = chrono::Duration::hours(1);
    t.ok(&acal, "create_event", json!({"title": "Alice's dentist", "start": rfc(start), "end": rfc(start + hour)}));
    t.ok(&acal, "create_event", json!({"calendar": "_family/family", "title": "Alice's family dinner", "start": rfc(start), "end": rfc(start + hour)}));
    t.ok(&arem, "create_reminder", json!({"title": "Alice's errand"}));
    t.ok(&arem, "create_reminder", json!({"list": "_family/family-list", "title": "Alice's milk"}));
    t.ok(&scal, "create_event", json!({"title": "Sam's school", "start": rfc(start), "end": rfc(start + hour)}));
    t.ok(&scal, "create_event", json!({"calendar": "_family/family", "title": "Sam's trip", "start": rfc(start), "end": rfc(start + hour)}));
    t.ok(&srem, "create_reminder", json!({"title": "Sam's homework"}));
    // Alice shares her calendar with Sam and Sam shares his with her
    t.ok(&acal, "share_calendar", json!({"calendar": "alice/calendar", "grants": [{"person": "sam", "role": "viewer"}]}));
    t.ok(&scal, "share_calendar", json!({"calendar": "sam/calendar", "grants": [{"person": "alice", "role": "editor"}]}));
    let svc = |aud: &str, sub: &str, evt: &str| vec![("x-ownwing-service", t.service(aud, sub, evt))];

    // only OwnWing: no token, a token for another evt, another audience's is the other app's, a replay
    assert_eq!(t.http("GET", "/api/usage", &[]).await.0, 401);
    assert_eq!(t.http("GET", "/api/usage", &[("x-ownwing-service", "garbage".into())]).await.0, 401);
    assert_eq!(t.http("GET", "/api/usage", &svc("calendar", ALICE, "export")).await.0, 401);
    assert_eq!(t.http("POST", "/api/erase", &svc("calendar", ALICE, "usage")).await.0, 401);
    let replay = svc("calendar", ALICE, "usage");
    let (s, body, _) = t.http("GET", "/api/usage", &replay).await;
    assert_eq!(s, 200);
    let u: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!((u["app"].as_str(), u["items"].as_i64()), (Some("calendar"), Some(1)));
    assert!(u["bytes"].as_i64().unwrap() > 100);
    assert_eq!(t.http("GET", "/api/usage", &replay).await.0, 401, "single use");
    let (_, body, _) = t.http("GET", "/api/usage", &svc("reminders", ALICE, "usage")).await;
    let r: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!((r["app"].as_str(), r["items"].as_i64()), (Some("reminders"), Some(1)));
    let (_, body, _) = t.http("GET", "/api/usage", &svc("calendar", "u_nobodynobo", "usage")).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"app": "calendar", "bytes": 0, "items": 0}));

    // export: their calendars, and copies of what they made in the family's; never Sam's
    let (s, zip, h) = t.http("POST", "/api/export", &svc("calendar", ALICE, "export")).await;
    assert_eq!((s, h["content-type"].to_str().unwrap()), (200, "application/zip"));
    let names = zip_names(&zip);
    assert_eq!(names, ["Calendars/Calendar.ics", "Family copies/Family.ics"], "{names:?}");
    let own = zip_text(&zip, "Calendars/Calendar.ics");
    assert!(own.contains("SUMMARY:Alice's dentist") && own.contains("BEGIN:VCALENDAR") && !own.contains("Sam"));
    let fam = zip_text(&zip, "Family copies/Family.ics");
    assert!(fam.contains("Alice's family dinner") && !fam.contains("Sam's trip"), "{fam}");
    let (_, zip, _) = t.http("POST", "/api/export", &svc("reminders", ALICE, "export")).await;
    assert_eq!(zip_names(&zip), ["Lists/Reminders.ics", "Family copies/Family.ics"]);
    assert!(zip_text(&zip, "Family copies/Family.ics").contains("Alice's milk"));
    assert_eq!(t.http("POST", "/api/export", &svc("calendar", "u_nobodynobo", "export")).await.0, 204);

    // erase: theirs go, the family's and Sam's stay; the grants naming them go; idempotent; the owner never
    assert_eq!(t.http("POST", "/api/erase", &svc("calendar", "owner", "erase")).await.0, 403);
    let (s, body, _) = t.http("POST", "/api/erase", &svc("calendar", ALICE, "erase")).await;
    assert_eq!((s, serde_json::from_slice::<Value>(&body).unwrap()), (200, json!({"app": "calendar", "erased": true})));
    assert_eq!(t.http("POST", "/api/erase", &svc("reminders", ALICE, "erase")).await.0, 200);
    assert!(!t.root.join("users/alice/Calendar").exists());
    let all = |who: &Caller, key: &str, tool: &str| -> Vec<String> { titles(&t.ok(who, tool, json!({"from": "2026-12-01", "to": "2028-01-01", "limit": 100, "completed": false})), key) };
    let mut sam_events = all(&scal, "events", "list_events");
    sam_events.sort();
    assert_eq!(sam_events, ["Alice's family dinner", "Sam's school", "Sam's trip"]);
    let grants = t.app.store.grants("sam", "calendar").unwrap();
    assert!(grants.is_empty(), "the grant naming Alice is gone: {grants:?}");
    assert!(t.app.store.person_by_sub(ALICE).is_none());
    let mut sam_reminders = all(&srem, "reminders", "list_reminders");
    sam_reminders.sort();
    assert_eq!(sam_reminders, ["Alice's milk", "Sam's homework"]);
    assert_eq!(t.http("POST", "/api/erase", &svc("calendar", ALICE, "erase")).await.0, 200);
    // an event token on /auth/events is no service call and the other way round
    let (s, _, _) = t.http("POST", "/api/erase", &[("x-ownwing-service", t.sign(json!({"iss": ISS, "sub": SAM, "aud": "calendar", "iat": 1, "exp": 2, "jti": "j", "evt": "erase"})))]).await;
    assert_eq!(s, 401);
}

/// The gateway's tokens (`act`) are for /mcp alone: posted to the phone's exchange they make no
/// session, while a person's own token for the app does.
#[tokio::test]
async fn an_agents_token_never_signs_a_phone_in() {
    let t = T::new();
    let now = crate::session::now();
    let phone = |tok: String| {
        let app = t.app.clone();
        async move {
            let r = Request::builder().method("POST").uri("/api/auth/phone").header("host", "calendar.example.com").header("content-type", "application/json").body(Body::from(json!({ "token": tok }).to_string())).unwrap();
            api::router(app).oneshot(r).await.unwrap().status().as_u16()
        }
    };
    let claims = |jti: &str, agent: bool| {
        let mut c = json!({"iss": ISS, "sub": ALICE, "aud": "calendar", "iat": now, "exp": now + 120, "jti": jti, "auth_time": now, "amr": ["device"], "name": "alice", "usr": "alice", "kind": "member", "scope": "calendar reminders shared"});
        if agent {
            c["act"] = json!({"sub": "agent:ag_test", "name": "Claude Code"});
            c["access"] = json!("write");
        }
        t.sign(c)
    };
    assert_eq!(phone(claims("agent-1", true)).await, 401);
    assert_eq!(phone(claims("person-1", false)).await, 200);
}

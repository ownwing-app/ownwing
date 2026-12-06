//! The server end to end on throwaway folders: the JSON API, sharing, invitations, reminders and
//! CalDAV on the same files.
use std::path::PathBuf;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::api::{self, App};
use crate::config::Config;
use crate::session::Person;

struct T {
    router: axum::Router,
    alex: String,
    sam: String,
    dir: PathBuf,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn setup() -> T {
    setup_with(Box::new(api::NoBirthdays))
}

fn test_config(dir: &std::path::Path) -> Config {
    Config {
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
    }
}

fn setup_with(birthdays: Box<dyn api::Birthdays>) -> T {
    let dir = std::env::temp_dir().join(format!("calendar-test-{}", crate::store::random_id()));
    std::fs::create_dir_all(dir.join("users")).unwrap();
    let cfg = test_config(&dir);
    let auth = dav::StaticAuth::default().with("alex", "alex-pw", "owner", &["calendar:write"]).with("sam", "sam-ro", "u_samsamsams", &["calendar:read"]);
    let app = App::new(cfg, Box::new(auth), birthdays).unwrap();
    let p = |sub: &str, u: &str, n: &str| Person { sub: sub.into(), username: u.into(), name: n.into(), scopes: vec!["calendar".into(), "shared".into()] };
    let alex = app.sessions.create(&p("owner", "alex", "Alex"), None, None, None).unwrap();
    let sam = app.sessions.create(&p("u_samsamsams", "sam", "Sam"), None, None, None).unwrap();
    let router = api::router(app.clone());
    T { router, alex, sam, dir }
}

impl T {
    async fn req(&self, method: &str, path: &str, who: &str, body: Option<Value>) -> (StatusCode, Value) {
        self.req_host(method, path, who, body, "calendar.example.com").await
    }
    async fn req_host(&self, method: &str, path: &str, who: &str, body: Option<Value>, host: &str) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(path).header("host", host).header("authorization", format!("Bearer {who}")).header("x-calendar", "1");
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        let r = self.router.clone().oneshot(b.body(body.map(|v| Body::from(v.to_string())).unwrap_or_default()).unwrap()).await.unwrap();
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into())))
    }
    async fn raw(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (StatusCode, String, axum::http::HeaderMap) {
        let mut b = Request::builder().method(method).uri(path).header("host", "calendar.example.com");
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let r = self.router.clone().oneshot(b.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let (s, h) = (r.status(), r.headers().clone());
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, String::from_utf8_lossy(&bytes).into(), h)
    }
}

fn basic(u: &str, p: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}")))
}

fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn first_use_makes_a_calendar_a_list_and_the_familys() {
    let t = setup();
    let (s, me) = t.req("GET", "/api/me", &t.alex, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(me["app"], "calendar");
    assert_eq!(me["dav"]["url"], "https://calendar.example.com/dav/");
    let (_, me) = t.req_host("GET", "/api/me", &t.alex, None, "reminders.example.com").await;
    assert_eq!(me["app"], "reminders");
    let (_, c) = t.req("GET", "/api/calendars", &t.alex, None).await;
    let got = ids(&c, "calendars");
    for id in ["alex/calendar", "alex/reminders", "_family/family", "_family/family-list", "_birthdays"] {
        assert!(got.contains(&id.to_string()), "{id} in {got:?}");
    }
    assert!(t.dir.join("users/alex/Calendar/calendar/.collection.json").is_file());
    let (s, _) = t.req("GET", "/api/me", "nope", None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn writes_need_the_header() {
    let t = setup();
    let r = Request::builder().method("POST").uri("/api/calendars").header("authorization", format!("Bearer {}", t.alex)).header("content-type", "application/json").body(Body::from(r#"{"name":"X"}"#)).unwrap();
    assert_eq!(t.router.clone().oneshot(r).await.unwrap().status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn events_repeat_change_one_and_delete_one() {
    let t = setup();
    let ev = json!({ "calendar": "alex/calendar", "title": "Stand-up", "start": "2026-12-07T14:30:00Z", "end": "2026-12-07T14:45:00Z",
                     "timeZone": "America/Toronto", "rrule": "FREQ=WEEKLY;BYDAY=MO,WE,FR", "alerts": [{ "before": 600 }] });
    let (s, e) = t.req("POST", "/api/events", &t.alex, Some(ev)).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    let id = e["id"].as_str().unwrap().to_string();
    assert!(t.dir.join(format!("users/alex/Calendar/calendar/{}.ics", e["uid"].as_str().unwrap())).is_file());
    let week = "/api/events?from=2026-12-07T00:00:00Z&to=2026-12-14T00:00:00Z";
    let (_, v) = t.req("GET", week, &t.alex, None).await;
    assert_eq!(v["events"].as_array().unwrap().len(), 3);
    // move Wednesday's to 11:00 Toronto, only that one
    let (s, r) = t.req("PATCH", &format!("/api/events/{id}"), &t.alex, Some(json!({ "occurrence": "2026-12-09T14:30:00Z", "scope": "this", "start": "2026-12-09T16:00:00Z", "end": "2026-12-09T16:15:00Z", "title": "Stand-up (late)" }))).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (_, v) = t.req("GET", week, &t.alex, None).await;
    let got: Vec<(String, String)> = v["events"].as_array().unwrap().iter().map(|e| (e["start"].as_str().unwrap().into(), e["title"].as_str().unwrap().into())).collect();
    assert_eq!(got, [("2026-12-07T14:30:00Z".into(), "Stand-up".into()), ("2026-12-09T16:00:00Z".into(), "Stand-up (late)".into()), ("2026-12-11T14:30:00Z".into(), "Stand-up".into())]);
    assert_eq!(v["events"][1]["occurrence"], "2026-12-09T14:30:00Z");
    // delete Friday's only
    let (s, _) = t.req("DELETE", &format!("/api/events/{id}?occurrence=2026-12-11T14:30:00Z&scope=this"), &t.alex, None).await;
    assert_eq!(s, StatusCode::OK);
    let (_, v) = t.req("GET", week, &t.alex, None).await;
    assert_eq!(v["events"].as_array().unwrap().len(), 2);
    // a stale etag
    let (s, _) = t.req("PATCH", &format!("/api/events/{id}"), &t.alex, Some(json!({ "title": "x", "etag": "\"old\"" }))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    // the whole series
    let (s, _) = t.req("DELETE", &format!("/api/events/{id}"), &t.alex, None).await;
    assert_eq!(s, StatusCode::OK);
    let (_, v) = t.req("GET", week, &t.alex, None).await;
    assert!(v["events"].as_array().unwrap().is_empty());
    // bad fields are 400
    let (s, _) = t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "x", "start": "nope", "end": "2026-12-07" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/reminders", "title": "x", "start": "2026-12-07", "end": "2026-12-08", "allDay": true }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "events don't go in a reminders list");
}

#[tokio::test]
async fn sharing_and_invitations() {
    let t = setup();
    t.req("GET", "/api/me", &t.sam, None).await;
    let (_, c) = t.req("POST", "/api/calendars", &t.alex, Some(json!({ "name": "Work things", "color": "#ff9f0a", "kind": "events" }))).await;
    assert_eq!(c["id"], "alex/work-things");
    let (_, e) = t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/work-things", "title": "Review", "start": "2026-12-08T15:00:00Z", "end": "2026-12-08T16:00:00Z" }))).await;
    // not shared yet: Sam doesn't see it
    let (s, _) = t.req("GET", &format!("/api/events/{}", e["id"].as_str().unwrap()), &t.sam, None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, c) = t.req("PUT", "/api/calendars/alex/work-things/grants", &t.alex, Some(json!({ "grants": [{ "grantee": { "kind": "person", "sub": "u_samsamsams" }, "role": "viewer" }] }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["grants"][0]["role"], "viewer");
    let (_, cs) = t.req("GET", "/api/calendars", &t.sam, None).await;
    let shared = cs["calendars"].as_array().unwrap().iter().find(|c| c["id"] == "alex/work-things").unwrap().clone();
    assert_eq!((shared["role"].as_str(), shared["readonly"].as_bool(), shared["grants"].as_array().unwrap().len()), (Some("viewer"), Some(true), 0));
    let (s, _) = t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "alex/work-things", "title": "x", "start": "2026-12-08", "end": "2026-12-09", "allDay": true }))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    // editor now
    t.req("PUT", "/api/calendars/alex/work-things/grants", &t.alex, Some(json!({ "grants": [{ "grantee": { "kind": "family", "sub": "" }, "role": "editor" }] }))).await;
    let (s, _) = t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "alex/work-things", "title": "x", "start": "2026-12-08", "end": "2026-12-09", "allDay": true }))).await;
    assert_eq!(s, StatusCode::OK);
    // the family calendar: both edit it
    let (s, _) = t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "_family/family", "title": "Dinner", "start": "2026-12-05T23:00:00Z", "end": "2026-12-06T01:00:00Z" }))).await;
    assert_eq!(s, StatusCode::OK);

    // an invitation from Alex's own calendar
    let (s, inv) = t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "Lunch", "start": "2026-12-10T17:00:00Z", "end": "2026-12-10T18:00:00Z", "attendees": ["u_samsamsams"] }))).await;
    assert_eq!(s, StatusCode::OK, "{inv}");
    assert_eq!(inv["attendees"][0]["status"], "needs-action");
    let (_, l) = t.req("GET", "/api/invitations", &t.sam, None).await;
    assert_eq!(l["invitations"][0]["title"], "Lunch");
    assert_eq!(l["invitations"][0]["myStatus"], "needs-action");
    let (_, v) = t.req("GET", "/api/events?from=2026-12-10T00:00:00Z&to=2026-12-11T00:00:00Z", &t.sam, None).await;
    assert_eq!(v["events"][0]["title"], "Lunch", "an invitation shows in the invitee's calendar");
    let (s, a) = t.req("POST", &format!("/api/invitations/{}", inv["id"].as_str().unwrap()), &t.sam, Some(json!({ "status": "accepted" }))).await;
    assert_eq!(s, StatusCode::OK, "{a}");
    let (_, e) = t.req("GET", &format!("/api/events/{}", inv["id"].as_str().unwrap()), &t.alex, None).await;
    assert_eq!(e["attendees"][0]["status"], "accepted", "the answer is in the organizer's event");
    let (_, l) = t.req("GET", "/api/invitations", &t.sam, None).await;
    assert!(l["invitations"].as_array().unwrap().is_empty());
    // free/busy: Alex is busy at lunch
    let (_, fb) = t.req("GET", "/api/freebusy?from=2026-12-10T00:00:00Z&to=2026-12-11T00:00:00Z&people=owner", &t.sam, None).await;
    assert_eq!(fb["people"][0]["busy"][0]["start"], "2026-12-10T17:00:00Z");
    assert!(fb["people"][0]["busy"][0].get("title").is_none());
    // Sam can't invite someone who doesn't exist
    let (s, _) = t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "sam/calendar", "title": "x", "start": "2026-12-08", "end": "2026-12-09", "allDay": true, "attendees": ["u_nobodyhere"] }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn reminders_keep_the_order_they_are_dragged_into() {
    let t = setup();
    let mut ids = Vec::new();
    for (title, due) in [("Soon", "2099-01-01"), ("Later", "2099-02-01"), ("Whenever", "")] {
        let body = if due.is_empty() { json!({ "list": "alex/reminders", "title": title }) } else { json!({ "list": "alex/reminders", "title": title, "due": due, "allDay": true }) };
        let (_, r) = t.req("POST", "/api/reminders", &t.alex, Some(body)).await;
        assert!(r["order"].is_null());
        ids.push(r["id"].as_str().unwrap().to_string());
    }
    let titles = |l: &Value| l["reminders"].as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (_, l) = t.req("GET", "/api/reminders?list=alex/reminders", &t.alex, None).await;
    assert_eq!(titles(&l), ["Soon", "Later", "Whenever"]);
    let want = [&ids[2], &ids[0], &ids[1]];
    let (s, r) = t.req("POST", "/api/reminders/reorder", &t.alex, Some(json!({ "ids": want }))).await;
    assert_eq!((s, r["changed"].as_u64()), (StatusCode::OK, Some(3)), "{r}");
    let (_, l) = t.req("GET", "/api/reminders?list=alex/reminders", &t.alex, None).await;
    assert_eq!(titles(&l), ["Whenever", "Soon", "Later"]);
    assert_eq!(l["reminders"][0]["order"], 1);
    // again, with one moved: only what changed is written
    let (_, r) = t.req("POST", "/api/reminders/reorder", &t.alex, Some(json!({ "ids": [&ids[2], &ids[1], &ids[0]] }))).await;
    assert_eq!(r["changed"], 2);
    // a reminder added later goes below the ones placed by hand
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "New", "due": "2000-01-01", "allDay": true }))).await;
    let (_, l) = t.req("GET", "/api/reminders?list=alex/reminders", &t.alex, None).await;
    assert_eq!(titles(&l), ["Whenever", "Later", "Soon", "New"]);
    // someone else's list, or two lists at once, is refused
    let (s, _) = t.req("POST", "/api/reminders/reorder", &t.sam, Some(json!({ "ids": [&ids[0]] }))).await;
    assert_ne!(s, StatusCode::OK);
    let (s, _) = t.req("POST", "/api/reminders/reorder", &t.alex, Some(json!({ "ids": [&ids[0], "alex/other/x"] }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn reminders_smart_lists_subtasks_and_completion() {
    let t = setup();
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let (s, a) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Taxes", "due": today, "allDay": true, "flagged": true, "priority": 1 }))).await;
    assert_eq!(s, StatusCode::OK, "{a}");
    let (_, b) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Print the forms", "parent": a["uid"] }))).await;
    assert_eq!(b["parent"], a["uid"]);
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "_family/family-list", "title": "Milk", "due": "2099-01-01", "allDay": true, "rrule": "FREQ=WEEKLY" }))).await;
    let (_, c) = t.req("GET", "/api/reminders/counts", &t.alex, None).await;
    assert_eq!((c["today"].as_u64(), c["scheduled"].as_u64(), c["flagged"].as_u64(), c["all"].as_u64()), (Some(1), Some(2), Some(1), Some(3)));
    assert_eq!(c["lists"]["alex/reminders"], 2);
    let (_, l) = t.req("GET", "/api/reminders?smart=today", &t.alex, None).await;
    assert_eq!(l["reminders"][0]["title"], "Taxes");
    let (s, done) = t.req("PATCH", &format!("/api/reminders/{}", a["id"].as_str().unwrap()), &t.alex, Some(json!({ "completed": true }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(done["completed"], true);
    let (_, l) = t.req("GET", "/api/reminders?smart=completed", &t.alex, None).await;
    assert_eq!(l["reminders"].as_array().unwrap().len(), 1);
    // the repeating one moves on
    let (_, l) = t.req("GET", "/api/reminders?list=_family/family-list", &t.alex, None).await;
    let milk = l["reminders"][0].clone();
    let (_, m) = t.req("PATCH", &format!("/api/reminders/{}", milk["id"].as_str().unwrap()), &t.alex, Some(json!({ "completed": true }))).await;
    assert_eq!((m["due"].as_str(), m["completed"].as_bool()), (Some("2099-01-08"), Some(false)));
    // assign it to Sam
    t.req("GET", "/api/me", &t.sam, None).await;
    let (_, m) = t.req("PATCH", &format!("/api/reminders/{}", milk["id"].as_str().unwrap()), &t.alex, Some(json!({ "assignee": "u_samsamsams" }))).await;
    assert_eq!(m["assignee"]["name"], "Sam");
    // deleting the parent takes its subtask
    t.req("DELETE", &format!("/api/reminders/{}", a["id"].as_str().unwrap()), &t.alex, None).await;
    let (_, l) = t.req("GET", "/api/reminders?list=alex/reminders", &t.alex, None).await;
    assert!(l["reminders"].as_array().unwrap().is_empty());
    // search on the reminders host finds reminders
    let (_, s) = t.req_host("GET", "/api/search?q=mil", &t.alex, None, "reminders.example.com").await;
    assert_eq!((s["app"].as_str(), s["items"][0]["kind"].as_str()), (Some("reminders"), Some("reminder")));
}

#[tokio::test]
async fn caldav_and_the_api_see_the_same_files() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let auth = basic("alex", "alex-pw");
    let (s, body, _) = t.raw("PROPFIND", "/dav/calendars/alex/", &[("authorization", &auth), ("depth", "1")], r#"<A:propfind xmlns:A="DAV:" xmlns:C="http://calendarserver.org/ns/"><A:prop><A:displayname/><C:getctag/><A:resourcetype/></A:prop></A:propfind>"#).await;
    assert_eq!(s, StatusCode::MULTI_STATUS, "{body}");
    assert!(body.contains("/dav/calendars/alex/calendar/") && body.contains("/dav/calendars/alex/_family~family/"), "{body}");
    // the iPhone writes an event
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18.0//EN\r\nBEGIN:VEVENT\r\nUID:AB12-CD34\r\nDTSTAMP:20261203T120000Z\r\nDTSTART;TZID=America/Toronto:20261204T100000\r\nDTEND;TZID=America/Toronto:20261204T110000\r\nSUMMARY:Dentist\r\nX-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let (s, _, h) = t.raw("PUT", "/dav/calendars/alex/calendar/AB12-CD34.ics", &[("authorization", &auth), ("if-none-match", "*"), ("content-type", "text/calendar")], ics).await;
    assert_eq!(s, StatusCode::CREATED);
    let etag = h["etag"].to_str().unwrap().to_string();
    let (_, v) = t.req("GET", "/api/events?from=2026-12-04T00:00:00Z&to=2026-12-05T00:00:00Z", &t.alex, None).await;
    assert_eq!((v["events"][0]["title"].as_str(), v["events"][0]["start"].as_str()), (Some("Dentist"), Some("2026-12-04T15:00:00Z")));
    // the web renames it; the iPhone's own property survives
    t.req("PATCH", "/api/events/alex/calendar/AB12-CD34", &t.alex, Some(json!({ "title": "Dentist (moved)" }))).await;
    let (_, body, h2) = t.raw("GET", "/dav/calendars/alex/calendar/AB12-CD34.ics", &[("authorization", &auth)], "").await;
    assert!(body.contains("SUMMARY:Dentist (moved)") && body.contains("X-APPLE-TRAVEL-ADVISORY-BEHAVIOR:AUTOMATIC"), "{body}");
    assert_ne!(h2["etag"].to_str().unwrap(), etag);
    // the phone's stale write is refused
    let (s, _, _) = t.raw("PUT", "/dav/calendars/alex/calendar/AB12-CD34.ics", &[("authorization", &auth), ("if-match", &etag)], ics).await;
    assert_eq!(s, StatusCode::PRECONDITION_FAILED);
    // sync-collection sees the change, then the deletion
    let sync = r#"<A:sync-collection xmlns:A="DAV:"><A:sync-token/><A:sync-level>1</A:sync-level><A:prop><A:getetag/></A:prop></A:sync-collection>"#;
    let (_, body, _) = t.raw("REPORT", "/dav/calendars/alex/calendar/", &[("authorization", &auth)], sync).await;
    let tok = body.split("<d:sync-token>").nth(1).unwrap().split('<').next().unwrap().to_string();
    t.req("DELETE", "/api/events/alex/calendar/AB12-CD34", &t.alex, None).await;
    let (_, body, _) = t.raw("REPORT", "/dav/calendars/alex/calendar/", &[("authorization", &auth)], &sync.replace("<A:sync-token/>", &format!("<A:sync-token>{tok}</A:sync-token>"))).await;
    assert!(body.contains("AB12-CD34.ics</d:href><d:status>HTTP/1.1 404"), "{body}");
    // a file changed on disk by something else is picked up
    std::fs::write(t.dir.join("users/alex/Calendar/calendar/outside.ics"), ics.replace("AB12-CD34", "outside").replace("Dentist", "From outside")).unwrap();
    let (_, v) = t.req("GET", "/api/events?from=2026-12-04T00:00:00Z&to=2026-12-05T00:00:00Z", &t.alex, None).await;
    assert_eq!(v["events"][0]["title"], "From outside");
    // a read-only app password reads but can't write; a wrong one gets a challenge
    t.req("GET", "/api/me", &t.sam, None).await;
    let (s, _, _) = t.raw("PUT", "/dav/calendars/sam/calendar/x.ics", &[("authorization", &basic("sam", "sam-ro"))], ics).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, h) = t.raw("PROPFIND", "/dav/", &[("authorization", &basic("alex", "wrong"))], "").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(h["www-authenticate"].to_str().unwrap().contains("OwnWing Calendar"));
    let (s, _, h) = t.raw("GET", "/.well-known/caldav", &[], "").await;
    assert_eq!((s, h["location"].to_str().unwrap()), (StatusCode::MOVED_PERMANENTLY, "/dav/"));
}

#[tokio::test]
async fn import_export_holidays() {
    let t = setup();
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Takeout\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:g1@takeout.example\r\nDTSTART;TZID=Europe/Paris:20261204T100000\r\nDTEND;TZID=Europe/Paris:20261204T110000\r\nSUMMARY:One\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:g2@takeout.example\r\nDTSTART;VALUE=DATE:20261205\r\nSUMMARY:Two\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nUID:t1\r\nSUMMARY:Not an event\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    let r = Request::builder().method("POST").uri("/api/calendars/alex/calendar/import").header("host", "calendar.example.com").header("authorization", format!("Bearer {}", t.alex)).header("x-calendar", "1").body(Body::from(ics)).unwrap();
    t.req("GET", "/api/me", &t.alex, None).await;
    let r = t.router.clone().oneshot(r).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!((v["imported"].as_u64(), v["skipped"].as_u64()), (Some(2), Some(1)));
    let (_, v) = t.req("GET", "/api/events?from=2026-12-01T00:00:00Z&to=2026-12-31T00:00:00Z", &t.alex, None).await;
    assert_eq!(v["events"].as_array().unwrap().len(), 2);
    assert_eq!(v["events"][1]["allDay"], true);
    let (s, body, h) = t.raw("GET", "/api/calendars/alex/calendar/export", &[("authorization", &format!("Bearer {}", t.alex))], "").await;
    assert_eq!(s, StatusCode::OK);
    assert!(h["content-type"].to_str().unwrap().starts_with("text/calendar"));
    assert_eq!(body.matches("BEGIN:VEVENT").count(), 2);
    assert_eq!(body.matches("BEGIN:VTIMEZONE").count(), 1);
    // holidays
    let (_, s) = t.req("PUT", "/api/settings", &t.alex, Some(json!({ "holidays": "CA", "weekStart": 1 }))).await;
    assert_eq!(s["holidays"], "CA");
    let (_, v) = t.req("GET", "/api/events?from=2026-12-24T00:00:00Z&to=2026-12-27T00:00:00Z", &t.alex, None).await;
    let titles: Vec<&str> = v["events"].as_array().unwrap().iter().map(|e| e["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Christmas Day", "Boxing Day"]);
    let (s, h) = t.req("PATCH", "/api/calendars/_holidays", &t.alex, Some(json!({ "hidden": true }))).await;
    assert_eq!((s, h["hidden"].as_bool()), (StatusCode::OK, Some(true)));
    let (_, v) = t.req("GET", "/api/events?from=2026-12-24T00:00:00Z&to=2026-12-27T00:00:00Z", &t.alex, None).await;
    assert!(v["events"].as_array().unwrap().is_empty(), "hidden holidays aren't sent");
    let (s, _) = t.req("PUT", "/api/settings", &t.alex, Some(json!({ "holidays": "ZZ" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, c) = t.req("GET", "/api/countries", &t.alex, None).await;
    assert!(c["countries"].as_array().unwrap().len() >= 8);
}

/// Prints the contract's fixtures from made-up data (`cargo test dump_fixtures -- --ignored --nocapture`).
#[tokio::test]
#[ignore]
async fn dump_fixtures() {
    let t = setup();
    t.req("GET", "/api/me", &t.sam, None).await;
    t.req("PUT", "/api/settings", &t.alex, Some(json!({ "holidays": "CA", "weekStart": 1 }))).await;
    t.req("POST", "/api/calendars", &t.alex, Some(json!({ "name": "Work", "color": "#ff9f0a", "kind": "events" }))).await;
    t.req("PUT", "/api/calendars/alex/calendar/grants", &t.alex, Some(json!({ "grants": [{ "grantee": { "kind": "person", "sub": "u_samsamsams" }, "role": "editor" }] }))).await;
    t.req("POST", "/api/calendars", &t.sam, Some(json!({ "name": "School", "color": "#64d2ff", "kind": "events" }))).await;
    t.req("PUT", "/api/calendars/sam/school/grants", &t.sam, Some(json!({ "grants": [{ "grantee": { "kind": "family", "sub": "" }, "role": "viewer" }] }))).await;
    t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "Dentist", "start": "2026-12-04T15:00:00Z", "end": "2026-12-04T16:00:00Z", "timeZone": "America/Toronto", "location": "12 Main Street", "notes": "Bring the form", "alerts": [{ "before": 900 }] }))).await;
    t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/work", "title": "Stand-up", "start": "2026-12-07T14:30:00Z", "end": "2026-12-07T14:45:00Z", "timeZone": "America/Toronto", "rrule": "FREQ=WEEKLY;BYDAY=MO,WE,FR" }))).await;
    t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "_family/family", "title": "Dinner at Grandma's", "start": "2026-12-05T23:00:00Z", "end": "2026-12-06T01:00:00Z", "timeZone": "America/Toronto", "attendees": ["owner"] }))).await;
    t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "Ski trip", "start": "2026-12-26", "end": "2026-12-29", "allDay": true, "busy": false }))).await;
    t.req("POST", "/api/events", &t.sam, Some(json!({ "calendar": "sam/school", "title": "Concert", "start": "2026-12-04T13:00:00Z", "end": "2026-12-04T14:00:00Z" }))).await;
    let (_, a) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "File the taxes", "due": "2026-12-04T22:00:00Z", "priority": 1, "flagged": true, "notes": "The forms are in Files" }))).await;
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Print the forms", "parent": a["uid"] }))).await;
    t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "_family/family-list", "title": "Milk", "due": "2026-12-03", "allDay": true, "assignee": "u_samsamsams", "rrule": "FREQ=WEEKLY" }))).await;
    let (_, d) = t.req("POST", "/api/reminders", &t.alex, Some(json!({ "list": "alex/reminders", "title": "Call the bank" }))).await;
    t.req("PATCH", &format!("/api/reminders/{}", d["id"].as_str().unwrap()), &t.alex, Some(json!({ "completed": true }))).await;
    let range = "from=2026-11-30T05:00:00Z&to=2027-01-04T05:00:00Z";
    for (file, path) in [
        ("me.json", "/api/me".to_string()),
        ("people.json", "/api/people".into()),
        ("settings.json", "/api/settings".into()),
        ("calendars.json", "/api/calendars".into()),
        ("events.json", format!("/api/events?{range}")),
        ("invitations.json", "/api/invitations".into()),
        ("reminders.json", "/api/reminders?smart=all".into()),
        ("counts.json", "/api/reminders/counts?tz=America/Toronto".into()),
        ("search.json", "/api/search?q=dentist".into()),
        ("freebusy.json", "/api/freebusy?from=2026-12-04T00:00:00Z&to=2026-12-05T00:00:00Z&people=u_samsamsams".into()),
        ("holidays.json", "/api/holidays?country=CA&year=2026".into()),
        ("error.json", "/api/events/alex/calendar/missing".into()),
    ] {
        let (_, v) = t.req("GET", &path, &t.alex, None).await;
        println!("FIXTURE {file} {}", serde_json::to_string(&v).unwrap());
    }
}

/// Contacts answers on the service network (a stand-in here); Calendar's Birthdays calendar is made of its answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_birthdays_calendar_reads_contacts() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            log.lock().unwrap().push(req.lines().next().unwrap_or("").to_string());
            assert!(req.to_ascii_lowercase().contains("\r\nx-ownwing-internal-key: test-contacts-key-0123456789abcdef0123456789abcdef\r\n"), "{req}");
            let body = r#"{"birthdays":[{"uid":"a","name":"Sam Rivera","date":"1990-05-17"},{"uid":"b","name":"Jordan Lee","date":"--09-02"}]}"#;
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    let t = setup_with(Box::new(crate::contacts::ContactsBirthdays::new(&base, stack::ServiceKey::new("test-contacts-key-0123456789abcdef0123456789abcdef"))));
    let (_, v) = t.req("GET", "/api/events?from=2026-05-01T00:00:00Z&to=2026-10-01T00:00:00Z&calendars=_birthdays", &t.alex, None).await;
    let got: Vec<(String, String)> = v["events"].as_array().unwrap().iter().map(|e| (e["start"].as_str().unwrap().into(), e["title"].as_str().unwrap().into())).collect();
    assert_eq!(got, [("2026-05-17".into(), "Sam Rivera's birthday (36)".into()), ("2026-09-02".into(), "Jordan Lee's birthday".into())]);
    assert!(seen.lock().unwrap()[0].starts_with("GET /internal/birthdays?sub=owner&username=alex "), "{:?}", seen.lock().unwrap());
    // kept a minute: a second look doesn't ask again
    t.req("GET", "/api/events?from=2026-05-01T00:00:00Z&to=2026-10-01T00:00:00Z&calendars=_birthdays", &t.alex, None).await;
    assert_eq!(seen.lock().unwrap().len(), 1);
    // no Contacts: no birthdays, and nothing breaks
    let t = setup_with(Box::new(crate::contacts::ContactsBirthdays::new("http://127.0.0.1:1", stack::ServiceKey::none())));
    let (s, v) = t.req("GET", "/api/events?from=2026-05-01T00:00:00Z&to=2026-10-01T00:00:00Z&calendars=_birthdays", &t.alex, None).await;
    assert_eq!((s, v["events"].as_array().unwrap().len()), (StatusCode::OK, 0));
}

/// Someone who can make links in their own folder (over SMB) can't reach another person's calendar
/// through one: a linked calendar, a linked `.ics` or a linked `Calendar` folder isn't there.
#[tokio::test]
async fn links_in_a_persons_folder_never_lead_to_someone_elses() {
    use std::os::unix::fs::symlink;
    let t = setup();
    let (s, e) = t.req("POST", "/api/events", &t.alex, Some(json!({ "calendar": "alex/calendar", "title": "Private dentist", "start": "2026-12-08T14:30:00Z", "end": "2026-12-08T15:00:00Z" }))).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    let uid = e["uid"].as_str().unwrap().to_string();
    t.req("GET", "/api/me", &t.sam, None).await;
    let (users, alex_cal) = (t.dir.join("users"), t.dir.join("users/alex/Calendar/calendar"));
    symlink(&alex_cal, users.join("sam/Calendar/stolen")).unwrap();
    symlink(alex_cal.join(format!("{uid}.ics")), users.join("sam/Calendar/calendar/peek.ics")).unwrap();
    let week = "/api/events?from=2026-12-07T00:00:00Z&to=2026-12-14T00:00:00Z";
    let sees = |v: &Value| v.to_string().contains("dentist") || v.to_string().contains("stolen");
    let (_, c) = t.req("GET", "/api/calendars", &t.sam, None).await;
    assert!(!sees(&c), "{c}");
    let (_, v) = t.req("GET", week, &t.sam, None).await;
    assert!(!sees(&v), "{v}");
    assert_eq!(t.req("GET", &format!("/api/events/sam/stolen/{uid}"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(t.req("GET", "/api/events/sam/calendar/peek", &t.sam, None).await.0, StatusCode::NOT_FOUND);
    // the whole folder swapped for a link to Alex's
    std::fs::remove_dir_all(users.join("sam/Calendar")).unwrap();
    symlink(users.join("alex/Calendar"), users.join("sam/Calendar")).unwrap();
    let (_, c) = t.req("GET", "/api/calendars", &t.sam, None).await;
    assert!(!sees(&c) && !c.to_string().contains("sam/calendar"), "{c}");
    let (_, v) = t.req("GET", week, &t.sam, None).await;
    assert!(!sees(&v), "{v}");
    assert_eq!(t.req("GET", &format!("/api/events/sam/calendar/{uid}"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    // Alex's own still reads, and is untouched
    let (_, v) = t.req("GET", week, &t.alex, None).await;
    assert!(v.to_string().contains("dentist"));
}

/// CalDAV tells OwnWing ID the client's own address, so its brakes count a guesser per client, not
/// per username under one shared address (the app's own).
#[tokio::test]
async fn dav_passes_the_client_address() {
    #[derive(Default)]
    struct Seen(std::sync::Mutex<Vec<Option<String>>>);
    impl dav::Authenticator for Seen {
        fn verify(&self, u: &str, p: &str) -> Result<dav::Principal, dav::AuthError> {
            self.verify_from(u, p, None)
        }
        fn verify_from(&self, _: &str, _: &str, address: Option<&str>) -> Result<dav::Principal, dav::AuthError> {
            self.0.lock().unwrap().push(address.map(str::to_string));
            Err(dav::AuthError::Refused)
        }
    }
    let t = setup();
    let seen = std::sync::Arc::new(Seen::default());
    let cfg = Config { data: t.dir.join("data2"), ..test_config(&t.dir) };
    let app = App::with_vars(cfg, Box::new(seen.clone()), Box::new(api::NoBirthdays), |_| None).unwrap();
    let router = api::router(app);
    for (peer, told) in [("10.0.0.9", None), ("10.0.0.9", Some("203.0.113.9"))] {
        let mut r = Request::builder().method("PROPFIND").uri("/dav/").header("host", "calendar.example.com").header("authorization", basic("alex", "x"));
        if let Some(ip) = told {
            r = r.header("x-real-ip", ip);
        }
        let mut r = r.body(Body::empty()).unwrap();
        r.extensions_mut().insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(peer.parse().unwrap(), 40000)));
        assert_eq!(router.clone().oneshot(r).await.unwrap().status(), StatusCode::UNAUTHORIZED);
    }
    // no proxy named: the connection's own address, whatever the client says
    assert_eq!(*seen.0.lock().unwrap(), vec![Some("10.0.0.9".to_string()), Some("10.0.0.9".to_string())]);
}

//! The protocol with the bodies the iPhone's Calendar (dataaccessd), macOS and Thunderbird send.
use std::time::Duration;

use base64::Engine;
use http::{HeaderMap, HeaderValue, StatusCode};

use crate::*;

const EVENT: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18.0//EN\r\nBEGIN:VEVENT\r\nUID:6B29FC40-CA47-1067-B31D-00DD010662DA\r\nDTSTAMP:20261203T120000Z\r\nDTSTART;TZID=America/Toronto:20261204T100000\r\nDTEND;TZID=America/Toronto:20261204T110000\r\nSUMMARY:Dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
const TODO: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:todo-1\r\nSUMMARY:Milk\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

fn alex() -> Principal {
    Principal { sub: "owner".into(), username: "alex".into(), scopes: vec!["calendar:write".into()], name: None }
}

fn setup() -> Dav<MemStore> {
    let s = MemStore::default();
    s.add_collection("alex", "home", "Home", &["VEVENT"]);
    s.add_collection("alex", "reminders", "Reminders", &["VTODO"]);
    Dav::new(s, "/dav", Flavor::CalDav)
}

fn h(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut m = HeaderMap::new();
    for (k, v) in pairs {
        m.insert(http::header::HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v).unwrap());
    }
    m
}

fn body(r: &Response) -> String {
    String::from_utf8(r.body().clone()).unwrap()
}

fn put(d: &Dav<MemStore>, path: &str, data: &str) -> Response {
    d.handle(&alex(), "PUT", path, &h(&[("if-none-match", "*"), ("content-type", "text/calendar")]), data.as_bytes())
}

#[test]
fn well_known_points_at_the_root() {
    let r = well_known("/.well-known/caldav", "/dav").unwrap();
    assert_eq!(r.status(), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(r.headers()["location"], "/dav/");
    assert!(well_known("/.well-known/carddav/", "/dav").is_some());
    assert!(well_known("/dav/", "/dav").is_none());
}

#[test]
fn discovery_like_ios() {
    let d = setup();
    // 1. the root: who am I
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<A:propfind xmlns:A="DAV:"><A:prop><A:current-user-principal/><A:principal-URL/><A:resourcetype/></A:prop></A:propfind>"#;
    let r = d.handle(&alex(), "PROPFIND", "/dav/", &h(&[("depth", "0")]), b.as_bytes());
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    let s = body(&r);
    assert!(s.contains("<d:current-user-principal><d:href>/dav/principals/alex/</d:href></d:current-user-principal>"), "{s}");
    assert!(s.contains("<d:principal-URL/>"), "unknown on the root: a 404 propstat\n{s}");
    assert!(s.contains("404 Not Found"));

    // 2. the principal: where are my calendars
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<A:propfind xmlns:A="DAV:" xmlns:B="urn:ietf:params:xml:ns:caldav" xmlns:C="http://calendarserver.org/ns/">
  <A:prop><B:calendar-home-set/><B:calendar-user-address-set/><A:current-user-principal/><A:displayname/>
  <C:dropbox-home-URL/><C:email-address-set/><C:notification-URL/><A:principal-collection-set/><A:principal-URL/>
  <A:resource-id/><B:schedule-inbox-URL/><B:schedule-outbox-URL/><A:supported-report-set/></A:prop>
</A:propfind>"#;
    let r = d.handle(&alex(), "PROPFIND", "/dav/principals/alex/", &h(&[("depth", "0")]), b.as_bytes());
    let s = body(&r);
    assert!(s.contains("<c:calendar-home-set><d:href>/dav/calendars/alex/</d:href></c:calendar-home-set>"), "{s}");
    assert!(s.contains("<cs:dropbox-home-URL/>"));

    // 3. the home, one level down: every calendar with its colour, ctag and sync token
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<A:propfind xmlns:A="DAV:" xmlns:B="urn:ietf:params:xml:ns:caldav" xmlns:C="http://calendarserver.org/ns/" xmlns:D="http://apple.com/ns/ical/">
  <A:prop><A:add-member/><C:allowed-sharing-modes/><D:autoprovisioned/><E:bulk-requests xmlns:E="http://me.com/_namespace/"/>
  <D:calendar-color/><B:calendar-description/><B:calendar-free-busy-set/><D:calendar-order/><B:calendar-timezone/>
  <A:current-user-privilege-set/><B:default-alarm-vevent-date/><B:default-alarm-vevent-datetime/><A:displayname/>
  <C:getctag/><A:owner/><B:supported-calendar-component-set/><A:resourcetype/><A:sync-token/></A:prop>
</A:propfind>"#;
    let r = d.handle(&alex(), "PROPFIND", "/dav/calendars/alex/", &h(&[("depth", "1")]), b.as_bytes());
    let s = body(&r);
    assert!(s.contains("<d:href>/dav/calendars/alex/home/</d:href>"), "{s}");
    assert!(s.contains("<d:resourcetype><d:collection/><c:calendar/></d:resourcetype>"));
    assert!(s.contains("<c:supported-calendar-component-set><c:comp name=\"VTODO\"/></c:supported-calendar-component-set>"));
    assert!(s.contains("<cs:getctag>0</cs:getctag>"));
    assert!(s.contains("<d:sync-token>urn:ownwing:sync:0</d:sync-token>"));
    assert!(s.contains("<x:bulk-requests xmlns:x=\"http://me.com/_namespace/\"/>"), "a foreign namespace is declared inline");
    assert!(s.contains("<d:privilege><d:write/></d:privilege>"));
}

#[test]
fn someone_elses_home_is_refused() {
    let d = setup();
    let r = d.handle(&alex(), "PROPFIND", "/dav/calendars/sam/", &h(&[("depth", "1")]), b"");
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = d.handle(&alex(), "GET", "/dav/calendars/alex/../sam/home/x.ics", &HeaderMap::new(), b"");
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
}

#[test]
fn put_get_delete_with_etags() {
    let d = setup();
    let path = "/dav/calendars/alex/home/6B29FC40-CA47-1067-B31D-00DD010662DA.ics";
    let r = put(&d, path, EVENT);
    assert_eq!(r.status(), StatusCode::CREATED);
    let etag = r.headers()["etag"].to_str().unwrap().to_string();
    // If-None-Match: * on an existing one: 412
    assert_eq!(put(&d, path, EVENT).status(), StatusCode::PRECONDITION_FAILED);
    let r = d.handle(&alex(), "GET", path, &HeaderMap::new(), b"");
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["etag"], etag.as_str());
    assert_eq!(body(&r), EVENT);
    // a stale If-Match: 412; the right one: 204
    let changed = EVENT.replace("Dentist", "Dentist (moved)");
    let r = d.handle(&alex(), "PUT", path, &h(&[("if-match", "\"stale\"")]), changed.as_bytes());
    assert_eq!(r.status(), StatusCode::PRECONDITION_FAILED);
    let r = d.handle(&alex(), "PUT", path, &h(&[("if-match", &etag)]), changed.as_bytes());
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    let new_etag = r.headers()["etag"].to_str().unwrap().to_string();
    assert_ne!(new_etag, etag);
    assert_eq!(d.handle(&alex(), "DELETE", path, &h(&[("if-match", &etag)]), b"").status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(d.handle(&alex(), "DELETE", path, &h(&[("if-match", &new_etag)]), b"").status(), StatusCode::NO_CONTENT);
    assert_eq!(d.handle(&alex(), "GET", path, &HeaderMap::new(), b"").status(), StatusCode::NOT_FOUND);
}

#[test]
fn not_icalendar_is_refused() {
    let d = setup();
    let r = put(&d, "/dav/calendars/alex/home/x.ics", "hello");
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    assert!(body(&r).contains("valid-calendar-data"));
}

#[test]
fn read_only_passwords_cannot_write() {
    let d = setup();
    let ro = Principal { scopes: vec!["calendar:read".into()], ..alex() };
    let r = d.handle(&ro, "PUT", "/dav/calendars/alex/home/x.ics", &HeaderMap::new(), EVENT.as_bytes());
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let r = d.handle(&ro, "PROPFIND", "/dav/calendars/alex/", &h(&[("depth", "1")]), b"");
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    assert!(!body(&r).contains("<d:write/>"));
}

#[test]
fn sync_collection_like_ios() {
    let d = setup();
    put(&d, "/dav/calendars/alex/home/a.ics", EVENT);
    put(&d, "/dav/calendars/alex/home/b.ics", &EVENT.replace("6B29FC40", "OTHER"));
    let first = r#"<?xml version="1.0" encoding="UTF-8"?>
<A:sync-collection xmlns:A="DAV:"><A:sync-token/><A:sync-level>1</A:sync-level><A:prop><A:getetag/><A:getcontenttype/></A:prop></A:sync-collection>"#;
    let r = d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &h(&[("depth", "1")]), first.as_bytes());
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    let s = body(&r);
    assert!(s.contains("/dav/calendars/alex/home/a.ics") && s.contains("/dav/calendars/alex/home/b.ics"), "{s}");
    assert!(s.contains("<d:sync-token>urn:ownwing:sync:2</d:sync-token>"), "{s}");
    // one changes, one goes
    let etag = d.store.get(&alex(), "home", "a.ics").unwrap().unwrap().etag;
    d.handle(&alex(), "PUT", "/dav/calendars/alex/home/a.ics", &h(&[("if-match", &etag)]), EVENT.replace("Dentist", "X").as_bytes());
    d.handle(&alex(), "DELETE", "/dav/calendars/alex/home/b.ics", &HeaderMap::new(), b"");
    let next = first.replace("<A:sync-token/>", "<A:sync-token>urn:ownwing:sync:2</A:sync-token>");
    let s = body(&d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &HeaderMap::new(), next.as_bytes()));
    assert!(s.contains("<d:href>/dav/calendars/alex/home/a.ics</d:href><d:propstat>"), "{s}");
    assert!(s.contains("<d:href>/dav/calendars/alex/home/b.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status>"), "{s}");
    assert!(s.contains("urn:ownwing:sync:4"));
    // a token from elsewhere: valid-sync-token
    let bad = first.replace("<A:sync-token/>", "<A:sync-token>http://other/sync/9</A:sync-token>");
    let r = d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &HeaderMap::new(), bad.as_bytes());
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    assert!(body(&r).contains("valid-sync-token"));
    let future = first.replace("<A:sync-token/>", "<A:sync-token>urn:ownwing:sync:99</A:sync-token>");
    assert_eq!(d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &HeaderMap::new(), future.as_bytes()).status(), StatusCode::FORBIDDEN);
}

#[test]
fn multiget_like_ios() {
    let d = setup();
    put(&d, "/dav/calendars/alex/home/a.ics", EVENT);
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<B:calendar-multiget xmlns:A="DAV:" xmlns:B="urn:ietf:params:xml:ns:caldav">
  <A:prop><A:getetag/><B:calendar-data/></A:prop>
  <A:href>/dav/calendars/alex/home/a.ics</A:href>
  <A:href>https://calendar.example.com/dav/calendars/alex/home/missing.ics</A:href>
</B:calendar-multiget>"#;
    let r = d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &h(&[("depth", "1")]), b.as_bytes());
    let s = body(&r);
    assert!(s.contains("<c:calendar-data>BEGIN:VCALENDAR&#13;\nVERSION:2.0"), "{s}");
    assert!(s.contains("SUMMARY:Dentist"));
    assert!(s.contains("<d:href>https://calendar.example.com/dav/calendars/alex/home/missing.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status>"), "{s}");
}

#[test]
fn calendar_query_like_thunderbird() {
    let d = setup();
    put(&d, "/dav/calendars/alex/home/a.ics", EVENT);
    put(&d, "/dav/calendars/alex/home/t.ics", TODO);
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop><D:getetag/></D:prop>
  <C:filter><C:comp-filter name="VCALENDAR"><C:comp-filter name="VEVENT"><C:time-range start="20261201T000000Z" end="20270101T000000Z"/></C:comp-filter></C:comp-filter></C:filter>
</C:calendar-query>"#;
    let s = body(&d.handle(&alex(), "REPORT", "/dav/calendars/alex/home/", &h(&[("depth", "1")]), b.as_bytes()));
    assert!(s.contains("a.ics") && !s.contains("t.ics"), "only events (the store doesn't filter): {s}");
    assert_eq!(
        calendar_query(&xml::parse(b.as_bytes()).unwrap().unwrap()),
        CalendarQuery { component: Some("VEVENT".into()), start: Some("20261201T000000Z".into()), end: Some("20270101T000000Z".into()) }
    );
}

#[test]
fn mkcalendar_and_proppatch_like_ios() {
    let d = setup();
    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<B:mkcalendar xmlns:B="urn:ietf:params:xml:ns:caldav"><A:set xmlns:A="DAV:"><A:prop>
  <B:supported-calendar-component-set><B:comp name="VEVENT"/></B:supported-calendar-component-set>
  <D:calendar-color xmlns:D="http://apple.com/ns/ical/" symbolic-color="orange">#FF9500FF</D:calendar-color>
  <A:displayname>Work</A:displayname><D:calendar-order xmlns:D="http://apple.com/ns/ical/">3</D:calendar-order>
</A:prop></A:set></B:mkcalendar>"#;
    let r = d.handle(&alex(), "MKCALENDAR", "/dav/calendars/alex/work/", &HeaderMap::new(), b.as_bytes());
    assert_eq!(r.status(), StatusCode::CREATED);
    let c = d.store.collection(&alex(), "work").unwrap().unwrap();
    assert_eq!((c.display_name.as_str(), c.color.as_deref(), c.components.as_slice(), c.order), ("Work", Some("#FF9500"), &["VEVENT".to_string()][..], Some(3)));
    assert_eq!(d.handle(&alex(), "MKCALENDAR", "/dav/calendars/alex/work/", &HeaderMap::new(), b"").status(), StatusCode::METHOD_NOT_ALLOWED);

    let b = r#"<?xml version="1.0" encoding="UTF-8"?>
<A:propertyupdate xmlns:A="DAV:"><A:set><A:prop><A:displayname>Office</A:displayname>
  <B:calendar-color xmlns:B="http://apple.com/ns/ical/">#34C759FF</B:calendar-color></A:prop></A:set></A:propertyupdate>"#;
    let r = d.handle(&alex(), "PROPPATCH", "/dav/calendars/alex/work/", &HeaderMap::new(), b.as_bytes());
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    assert!(body(&r).contains("200 OK"));
    let c = d.store.collection(&alex(), "work").unwrap().unwrap();
    assert_eq!((c.display_name.as_str(), c.color.as_deref()), ("Office", Some("#34C759")));
    // one property it can't keep: nothing changes
    let b = r#"<A:propertyupdate xmlns:A="DAV:"><A:set><A:prop><A:displayname>Nope</A:displayname><X:thing xmlns:X="urn:x"/></A:prop></A:set></A:propertyupdate>"#;
    let s = body(&d.handle(&alex(), "PROPPATCH", "/dav/calendars/alex/work/", &HeaderMap::new(), b.as_bytes()));
    assert!(s.contains("403 Forbidden") && s.contains("424 Failed Dependency"), "{s}");
    assert_eq!(d.store.collection(&alex(), "work").unwrap().unwrap().display_name, "Office");
    assert_eq!(d.handle(&alex(), "DELETE", "/dav/calendars/alex/work/", &HeaderMap::new(), b"").status(), StatusCode::NO_CONTENT);
}

#[test]
fn propfind_collection_lists_objects() {
    let d = setup();
    put(&d, "/dav/calendars/alex/home/a.ics", EVENT);
    let b = r#"<A:propfind xmlns:A="DAV:"><A:prop><A:getcontenttype/><A:getetag/></A:prop></A:propfind>"#;
    let s = body(&d.handle(&alex(), "PROPFIND", "/dav/calendars/alex/home/", &h(&[("depth", "1")]), b.as_bytes()));
    assert!(s.contains("<d:href>/dav/calendars/alex/home/a.ics</d:href>"), "{s}");
    assert!(s.contains("<d:getcontenttype>text/calendar; charset=utf-8</d:getcontenttype>"));
    // allprop (no body) on an object
    let s = body(&d.handle(&alex(), "PROPFIND", "/dav/calendars/alex/home/a.ics", &h(&[("depth", "0")]), b""));
    assert!(s.contains("<d:getetag>&quot;"), "{s}");
}

#[test]
fn move_between_calendars() {
    let d = setup();
    d.store.add_collection("alex", "work", "Work", &["VEVENT"]);
    put(&d, "/dav/calendars/alex/home/a.ics", EVENT);
    let r = d.handle(&alex(), "MOVE", "/dav/calendars/alex/home/a.ics", &h(&[("destination", "https://c.example.com/dav/calendars/alex/work/a.ics")]), b"");
    assert_eq!(r.status(), StatusCode::CREATED);
    assert!(d.store.get(&alex(), "home", "a.ics").unwrap().is_none());
    assert!(d.store.get(&alex(), "work", "a.ics").unwrap().is_some());
}

#[test]
fn bad_xml_is_400() {
    let d = setup();
    let r = d.handle(&alex(), "PROPFIND", "/dav/", &HeaderMap::new(), b"<A:propfind xmlns:A=\"DAV:\"><A:prop>");
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    // no DTDs (entity expansion)
    let r = d.handle(&alex(), "PROPFIND", "/dav/", &HeaderMap::new(), b"<!DOCTYPE x [<!ENTITY a \"b\">]><A:propfind xmlns:A=\"DAV:\"/>");
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
}

#[test]
fn options_speaks_caldav() {
    let d = setup();
    let r = d.handle(&alex(), "OPTIONS", "/dav/", &HeaderMap::new(), b"");
    assert!(r.headers()["dav"].to_str().unwrap().contains("calendar-access"));
}

#[test]
fn basic_auth_and_its_cache() {
    let inner = std::sync::Arc::new(StaticAuth::default().with("alex", "app-pass", "owner", &["calendar:write"]).with("kid", "ro", "u_kidkidkidk", &[]));
    let auth = Cached::new(inner.clone(), Duration::from_secs(60));
    let basic = |u: &str, p: &str| h(&[("authorization", &format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}"))))]);
    let p = authenticate(&auth, &basic("alex", "app-pass"), "OwnWing Calendar").unwrap();
    assert_eq!(p.sub, "owner");
    authenticate(&auth, &basic("alex", "app-pass"), "OwnWing Calendar").unwrap();
    assert_eq!(*inner.calls.lock().unwrap(), 1, "the second request is cached");
    let r = authenticate(&auth, &basic("alex", "wrong"), "OwnWing Calendar").unwrap_err();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    assert!(r.headers()["www-authenticate"].to_str().unwrap().starts_with("Basic realm=\"OwnWing Calendar\""));
    authenticate(&auth, &basic("alex", "wrong"), "x").unwrap_err();
    assert_eq!(*inner.calls.lock().unwrap(), 3, "failures are never cached");
    assert_eq!(authenticate(&auth, &HeaderMap::new(), "x").unwrap_err().status(), StatusCode::UNAUTHORIZED);
    // a password with no scope for this app
    assert_eq!(authenticate(&auth, &basic("kid", "ro"), "x").unwrap_err().status(), StatusCode::UNAUTHORIZED);
    // passwords with a colon
    let inner = StaticAuth::default().with("sam", "a:b", "u_samsamsams", &["calendar:read"]);
    assert_eq!(authenticate(&inner, &basic("sam", "a:b"), "x").unwrap().username, "sam");
}

#[test]
fn app_passwords_client_against_a_fake_ownwing_id() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let srv = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for answer in ["200 OK\r\nContent-Type: application/json\r\n\r\n{\"sub\":\"owner\",\"username\":\"alex\",\"scopes\":[\"calendar:write\"]}", "401 Unauthorized\r\n\r\n", "429 Too Many Requests\r\n\r\n"] {
            let (mut c, _) = l.accept().unwrap();
            // the whole request (headers, then Content-Length bytes), or the client sees a reset
            let mut req = Vec::new();
            let mut buf = [0u8; 1024];
            loop {
                let n = c.read(&mut buf).unwrap();
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    if req.len() >= end + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            seen.push(String::from_utf8_lossy(&req).to_string());
            let body = answer.split("\r\n\r\n").nth(1).unwrap_or("");
            let head = answer.split("\r\n\r\n").next().unwrap();
            write!(c, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
        seen
    });
    let key = "k".repeat(64);
    let a = AppPasswords::new(&format!("http://127.0.0.1:{port}/internal/app-passwords/verify"), "calendar", stack::ServiceKey::new(&key));
    assert_eq!(a.verify("alex", "pw").unwrap(), Principal { sub: "owner".into(), username: "alex".into(), scopes: vec!["calendar:write".into()], name: None });
    assert_eq!(a.verify("alex", "bad"), Err(AuthError::Refused));
    assert_eq!(a.verify("alex", "bad"), Err(AuthError::TooMany));
    let seen = srv.join().unwrap();
    assert!(seen[0].starts_with("POST /internal/app-passwords/verify"));
    assert!(seen[0].contains("\"calendar\"") && seen[0].contains("\"alex\""), "{}", seen[0]);
    // the key to OwnWing ID's internal routes rides along
    assert!(seen.iter().all(|r| r.to_ascii_lowercase().contains(&format!("x-ownwing-internal-key: {key}"))), "{}", seen[0]);
    let down = AppPasswords::new("http://127.0.0.1:1/verify", "calendar", stack::ServiceKey::none());
    assert!(matches!(down.verify("a", "b"), Err(AuthError::Unavailable(_))));
}

#[test]
fn carddav_flavor() {
    let s = MemStore::default();
    s.add_collection("alex", "contacts", "Contacts", &[]);
    let d = Dav::new(s, "/dav", Flavor::CardDav);
    let b = r#"<A:propfind xmlns:A="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><A:prop><C:addressbook-home-set/></A:prop></A:propfind>"#;
    let s = body(&d.handle(&alex(), "PROPFIND", "/dav/principals/alex/", &h(&[("depth", "0")]), b.as_bytes()));
    assert!(s.contains("<card:addressbook-home-set><d:href>/dav/addressbooks/alex/</d:href>"), "{s}");
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c1\r\nFN:Sam\r\nEND:VCARD\r\n";
    assert_eq!(d.handle(&alex(), "PUT", "/dav/addressbooks/alex/contacts/c1.vcf", &HeaderMap::new(), card.as_bytes()).status(), StatusCode::CREATED);
    let b = r#"<C:addressbook-multiget xmlns:A="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><A:prop><A:getetag/><C:address-data/></A:prop><A:href>/dav/addressbooks/alex/contacts/c1.vcf</A:href></C:addressbook-multiget>"#;
    let s = body(&d.handle(&alex(), "REPORT", "/dav/addressbooks/alex/contacts/", &HeaderMap::new(), b.as_bytes()));
    assert!(s.contains("<card:address-data>BEGIN:VCARD"), "{s}");
}

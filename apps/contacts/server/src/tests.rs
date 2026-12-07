//! The server end to end on throwaway folders: the JSON API, sharing, groups, duplicates, import and
//! export, Photos' faces (a stand-in Photos) and CardDAV on the same files.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
    patched: Arc<Mutex<Vec<String>>>,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The keys in the tests' install: to Contacts' internal routes, and to Photos'.
const INTERNAL_KEY: &str = "test-contacts-key-0123456789abcdef0123456789abcdef";
const PHOTOS_KEY: &str = "test-photos-key-0123456789abcdef0123456789abcdef";

/// A stand-in for Photos' gateway: one person (id 7, no name yet) with a face; only with Photos' key.
fn fake_photos(patched: Arc<Mutex<Vec<String>>>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            // the head, then as many body bytes as it says
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                got.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&got).to_string();
                let Some((head, rest)) = t.split_once("\r\n\r\n") else {
                    if n == 0 { break } else { continue }
                };
                let want = head.to_lowercase().split("content-length:").nth(1).and_then(|v| v.split("\r\n").next()).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                if rest.len() >= want || n == 0 {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&got).to_string();
            let line = req.lines().next().unwrap_or("").to_string();
            let keyed = req.split("\r\n\r\n").next().unwrap_or("").lines().any(|l| l.to_ascii_lowercase() == format!("x-ownwing-internal-key: {PHOTOS_KEY}"));
            let (status, ctype, body): (&str, &str, Vec<u8>) = if !keyed {
                ("403 Forbidden", "application/json", br#"{"error":"forbidden"}"#.to_vec())
            } else if line.starts_with("GET /internal/owner/api/people/7 ") {
                ("200 OK", "application/json", br#"{"id":7,"name":null,"hidden":false,"count":214,"face":4812}"#.to_vec())
            } else if line.starts_with("GET /internal/owner/api/people ") {
                ("200 OK", "application/json", br#"[{"id":7,"name":null,"hidden":false,"count":214,"face":4812},{"id":9,"name":"Jordan","hidden":false,"count":31,"face":951},{"id":8,"name":"Hidden","hidden":true,"count":3,"face":1}]"#.to_vec())
            } else if line.starts_with("GET /internal/owner/api/face/4812?format=jpeg ") {
                ("200 OK", "image/jpeg", vec![0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4])
            } else if line.starts_with("PATCH /internal/owner/api/people/7 ") {
                patched.lock().unwrap().push(req.split("\r\n\r\n").nth(1).unwrap_or("").to_string());
                ("200 OK", "application/json", br#"{"ok":true}"#.to_vec())
            } else {
                ("404 Not Found", "text/plain", b"no".to_vec())
            };
            let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn setup() -> T {
    let dir = std::env::temp_dir().join(format!("contacts-test-{}", crate::store::random_id()));
    std::fs::create_dir_all(dir.join("users")).unwrap();
    let patched = Arc::new(Mutex::new(Vec::new()));
    let cfg = Config {
        bind: "127.0.0.1:0".into(),
        data: dir.join("data"),
        users_root: dir.join("users"),
        web: dir.join("web"),
        locales: dir.join("locales"),
        contacts_url: "https://contacts.example.com".into(),
        secure_cookies: true,
        app_passwords_url: "http://127.0.0.1:1/verify".into(),
        photos_url: fake_photos(patched.clone()),
        photos_public_url: "https://photos.example.com".into(),
        internal_key: stack::ServiceKey::new(INTERNAL_KEY),
        photos_key: stack::ServiceKey::new(PHOTOS_KEY),
    };
    let auth = dav::StaticAuth::default().with("alex", "alex-pw", "owner", &["contacts:write"]).with("sam", "sam-ro", "u_samsamsams", &["contacts:read"]);
    let app = App::new(cfg, Box::new(auth)).unwrap();
    let p = |sub: &str, u: &str, n: &str| Person { sub: sub.into(), username: u.into(), name: n.into(), scopes: vec!["contacts".into(), "shared".into()] };
    let alex = app.sessions.create(&p("owner", "alex", "Alex"), None, None, None).unwrap();
    let sam = app.sessions.create(&p("u_samsamsams", "sam", "Sam"), None, None, None).unwrap();
    let router = api::router(app.clone());
    T { router, alex, sam, dir, patched }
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
        (s, serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into())))
    }
    async fn raw(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> (StatusCode, Vec<u8>, axum::http::HeaderMap) {
        let mut b = Request::builder().method(method).uri(path).header("host", "contacts.example.com");
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let r = self.router.clone().oneshot(b.body(Body::from(body)).unwrap()).await.unwrap();
        let (s, h) = (r.status(), r.headers().clone());
        (s, r.into_body().collect().await.unwrap().to_bytes().to_vec(), h)
    }
    /// An API call with a raw body and the app's header.
    async fn send(&self, method: &str, path: &str, who: &str, body: &[u8]) -> (StatusCode, Vec<u8>, axum::http::HeaderMap) {
        self.raw(method, path, &[("authorization", &format!("Bearer {who}")), ("x-contacts", "1")], body.to_vec()).await
    }
}

fn basic(u: &str, p: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}")))
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into()
}

fn sam_card() -> Value {
    json!({
        "book": "alex/contacts",
        "name": { "given": "Sam", "family": "Rivera", "nickname": "Sammy" },
        "company": "Example Co", "title": "Designer",
        "phones": [{ "label": "mobile", "value": "+1 555 0100" }, { "label": "Cabin", "value": "+1 555 0199" }],
        "emails": [{ "label": "home", "value": "sam@example.com" }],
        "addresses": [{ "label": "home", "street": "12 Main Street", "city": "Springfield", "region": "IL", "postalCode": "62701", "country": "USA" }],
        "urls": [{ "label": "homepage", "value": "https://example.com" }],
        "birthday": "1990-05-17", "dates": [{ "label": "anniversary", "value": "2015-06-20" }],
        "relations": [{ "label": "spouse", "name": "Alex" }], "notes": "Met at the fair.", "groups": ["Family"], "favorite": true,
    })
}

#[tokio::test]
async fn first_use_makes_a_book_and_the_familys() {
    let t = setup();
    let (s, me) = t.req("GET", "/api/me", &t.alex, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!((me["app"].as_str(), me["dav"]["url"].as_str()), (Some("contacts"), Some("https://contacts.example.com/dav/")));
    let (_, b) = t.req("GET", "/api/books", &t.alex, None).await;
    let ids: Vec<&str> = b["books"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["alex/contacts", "_family/family"]);
    assert!(t.dir.join("users/alex/Contacts/contacts/.collection.json").is_file());
    assert_eq!(t.req("GET", "/api/me", "nope", None).await.0, StatusCode::UNAUTHORIZED);
    // writes need the header
    let r = Request::builder().method("POST").uri("/api/books").header("authorization", format!("Bearer {}", t.alex)).header("content-type", "application/json").body(Body::from(r#"{"name":"X"}"#)).unwrap();
    assert_eq!(t.router.clone().oneshot(r).await.unwrap().status(), StatusCode::FORBIDDEN);
    // a settings round trip
    let (_, s) = t.req("PUT", "/api/settings", &t.alex, Some(json!({ "sortBy": "given" }))).await;
    assert_eq!((s["sortBy"].as_str(), s["displayOrder"].as_str()), (Some("given"), Some("given")));
    assert_eq!(t.req("PUT", "/api/settings", &t.alex, Some(json!({ "sortBy": "x" }))).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_contact_is_a_vcf_file_every_field_round_trips() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let (s, c) = t.req("POST", "/api/contacts", &t.alex, Some(sam_card())).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let id = c["id"].as_str().unwrap().to_string();
    assert!(t.dir.join(format!("users/alex/Contacts/contacts/{}.vcf", c["uid"].as_str().unwrap())).is_file());
    assert_eq!(c["displayName"], "Sam Rivera");
    for (k, v) in sam_card().as_object().unwrap() {
        if k != "book" {
            let got = if k == "name" { json!({ "given": c["name"]["given"], "family": c["name"]["family"], "nickname": c["name"]["nickname"] }) } else { c[k].clone() };
            assert_eq!(&got, v, "{k}");
        }
    }
    // the same keys as the fixture (packages/contracts/contacts/contact.json)
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/contracts/contacts/contact.json")).unwrap()).unwrap();
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys(&c), keys(&fixture));
    assert_eq!(keys(&c["name"]), keys(&fixture["name"]));
    // one field changes, the rest stay; a stale etag is refused
    let (s, c2) = t.req("PATCH", &format!("/api/contacts/{id}"), &t.alex, Some(json!({ "title": "Lead", "etag": c["etag"] }))).await;
    assert_eq!((s, c2["title"].as_str(), c2["company"].as_str()), (StatusCode::OK, Some("Lead"), Some("Example Co")));
    assert_eq!(t.req("PATCH", &format!("/api/contacts/{id}"), &t.alex, Some(json!({ "title": "x", "etag": c["etag"] }))).await.0, StatusCode::CONFLICT);
    assert_eq!(t.req("PATCH", &format!("/api/contacts/{id}"), &t.alex, Some(json!({ "birthday": "tomorrow" }))).await.0, StatusCode::BAD_REQUEST);
    // list, favourites, search by words and by digits
    let (_, l) = t.req("GET", "/api/contacts", &t.alex, None).await;
    assert_eq!(l["contacts"].as_array().unwrap().len(), 1);
    for q in ["?favorites=1", "?group=Family", "?q=sammy", "?q=0199", "?q=fair+rivera", "?book=alex%2Fcontacts"] {
        let (_, l) = t.req("GET", &format!("/api/contacts{q}"), &t.alex, None).await;
        assert_eq!(l["contacts"].as_array().unwrap().len(), 1, "{q}");
    }
    for q in ["?q=nobody", "?group=Work", "?book=_family%2Ffamily"] {
        let (_, l) = t.req("GET", &format!("/api/contacts{q}"), &t.alex, None).await;
        assert!(l["contacts"].as_array().unwrap().is_empty(), "{q}");
    }
    let (_, r) = t.req("GET", "/api/search?q=riv", &t.alex, None).await;
    assert_eq!((r["app"].as_str(), r["items"][0]["title"].as_str(), r["items"][0]["subtitle"].as_str()), (Some("contacts"), Some("Sam Rivera"), Some("Example Co")));
    assert_eq!(r["items"][0]["url"], format!("/contact/{id}"));
    // moving it to the family book, then deleting it
    let (s, m) = t.req("PATCH", &format!("/api/contacts/{id}"), &t.alex, Some(json!({ "book": "_family/family" }))).await;
    assert_eq!((s, m["book"].as_str()), (StatusCode::OK, Some("_family/family")));
    assert!(!t.dir.join(format!("users/alex/Contacts/contacts/{}.vcf", c["uid"].as_str().unwrap())).exists());
    let mid = m["id"].as_str().unwrap();
    assert_eq!(t.req("DELETE", &format!("/api/contacts/{mid}"), &t.alex, None).await.0, StatusCode::OK);
    assert_eq!(t.req("GET", &format!("/api/contacts/{mid}"), &t.alex, None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn carddav_and_the_api_see_the_same_files() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let auth = basic("alex", "alex-pw");
    let (s, body, _) = t.raw("PROPFIND", "/dav/addressbooks/alex/", &[("authorization", &auth), ("depth", "1")], br#"<A:propfind xmlns:A="DAV:"><A:prop><A:displayname/><A:resourcetype/></A:prop></A:propfind>"#.to_vec()).await;
    let body = text(&body);
    assert_eq!(s, StatusCode::MULTI_STATUS, "{body}");
    assert!(body.contains("/dav/addressbooks/alex/contacts/") && body.contains("/dav/addressbooks/alex/_family~family/"), "{body}");
    // the iPhone writes a card with its own properties
    let vcf = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Lee;Jordan;;;\r\nFN:Jordan Lee\r\nitem1.TEL;type=pref:+1 555 0123\r\nitem1.X-ABLabel:_$!<Mobile>!$_\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-09-02\r\nX-ABUID:ABC\\:ABPerson\r\nUID:AB12-CD34\r\nEND:VCARD\r\n";
    let (s, _, h) = t.raw("PUT", "/dav/addressbooks/alex/contacts/AB12-CD34.vcf", &[("authorization", &auth), ("if-none-match", "*"), ("content-type", "text/vcard")], vcf.as_bytes().to_vec()).await;
    assert_eq!(s, StatusCode::CREATED);
    let etag = h["etag"].to_str().unwrap().to_string();
    let (_, l) = t.req("GET", "/api/contacts", &t.alex, None).await;
    let c = &l["contacts"][0];
    assert_eq!((c["displayName"].as_str(), c["birthday"].as_str(), c["phones"][0]["label"].as_str()), (Some("Jordan Lee"), Some("--09-02"), Some("mobile")));
    // the web edits it; the iPhone's own property survives
    t.req("PATCH", "/api/contacts/alex/contacts/AB12-CD34", &t.alex, Some(json!({ "company": "Acme" }))).await;
    let (_, body, h2) = t.raw("GET", "/dav/addressbooks/alex/contacts/AB12-CD34.vcf", &[("authorization", &auth)], vec![]).await;
    let body = text(&body);
    assert!(body.contains("X-ABUID:ABC\\:ABPerson") && body.contains("ORG:Acme"), "{body}");
    assert_ne!(h2["etag"].to_str().unwrap(), etag);
    // a stale phone write is refused; sync sees the deletion
    let (s, _, _) = t.raw("PUT", "/dav/addressbooks/alex/contacts/AB12-CD34.vcf", &[("authorization", &auth), ("if-match", &etag)], vcf.as_bytes().to_vec()).await;
    assert_eq!(s, StatusCode::PRECONDITION_FAILED);
    let sync = r#"<A:sync-collection xmlns:A="DAV:"><A:sync-token/><A:sync-level>1</A:sync-level><A:prop><A:getetag/></A:prop></A:sync-collection>"#;
    let (_, body, _) = t.raw("REPORT", "/dav/addressbooks/alex/contacts/", &[("authorization", &auth)], sync.as_bytes().to_vec()).await;
    let body = text(&body);
    let tok = body.split("<d:sync-token>").nth(1).unwrap().split('<').next().unwrap().to_string();
    t.req("DELETE", "/api/contacts/alex/contacts/AB12-CD34", &t.alex, None).await;
    let (_, body, _) = t.raw("REPORT", "/dav/addressbooks/alex/contacts/", &[("authorization", &auth)], sync.replace("<A:sync-token/>", &format!("<A:sync-token>{tok}</A:sync-token>")).into_bytes()).await;
    assert!(text(&body).contains("AB12-CD34.vcf</d:href><d:status>HTTP/1.1 404"));
    // a file changed on disk by something else is picked up
    std::fs::write(t.dir.join("users/alex/Contacts/contacts/outside.vcf"), "BEGIN:VCARD\nVERSION:3.0\nN:Outside;Pat;;;\nFN:Pat Outside\nUID:outside\nEND:VCARD\n").unwrap();
    let (_, l) = t.req("GET", "/api/contacts", &t.alex, None).await;
    assert_eq!(l["contacts"][0]["displayName"], "Pat Outside");
    // a read-only app password reads, can't write; a wrong one gets a challenge
    t.req("GET", "/api/me", &t.sam, None).await;
    let (s, _, _) = t.raw("PUT", "/dav/addressbooks/sam/contacts/x.vcf", &[("authorization", &basic("sam", "sam-ro"))], vcf.as_bytes().to_vec()).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, h) = t.raw("PROPFIND", "/dav/", &[("authorization", &basic("alex", "wrong"))], vec![]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(h["www-authenticate"].to_str().unwrap().contains("OwnWing Contacts"));
    let (s, _, h) = t.raw("GET", "/.well-known/carddav", &[], vec![]).await;
    assert_eq!((s, h["location"].to_str().unwrap()), (StatusCode::MOVED_PERMANENTLY, "/dav/"));
}

#[tokio::test]
async fn sharing_and_the_familys_book() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    t.req("GET", "/api/me", &t.sam, None).await;
    let (_, c) = t.req("POST", "/api/contacts", &t.alex, Some(sam_card())).await;
    let id = c["id"].as_str().unwrap().to_string();
    // sam sees nothing of alex's until it is shared
    let (_, l) = t.req("GET", "/api/contacts", &t.sam, None).await;
    assert!(l["contacts"].as_array().unwrap().is_empty());
    assert_eq!(t.req("GET", &format!("/api/contacts/{id}"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    let (s, b) = t.req("PUT", "/api/books/alex/contacts/grants", &t.alex, Some(json!({ "grants": [{ "grantee": { "kind": "person", "sub": "u_samsamsams" }, "role": "viewer" }] }))).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(b["grants"][0]["role"], "viewer");
    let (_, l) = t.req("GET", "/api/contacts", &t.sam, None).await;
    assert_eq!((l["contacts"].as_array().unwrap().len(), l["contacts"][0]["role"].as_str(), l["contacts"][0]["readonly"].as_bool()), (1, Some("viewer"), Some(true)));
    assert_eq!(t.req("PATCH", &format!("/api/contacts/{id}"), &t.sam, Some(json!({ "title": "x" }))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(t.req("PUT", "/api/books/alex/contacts/grants", &t.sam, Some(json!({ "grants": [] }))).await.0, StatusCode::FORBIDDEN);
    // editor: can change; and CardDAV shows the shared book in sam's home
    t.req("PUT", "/api/books/alex/contacts/grants", &t.alex, Some(json!({ "grants": [{ "grantee": { "kind": "person", "sub": "u_samsamsams" }, "role": "editor" }] }))).await;
    assert_eq!(t.req("PATCH", &format!("/api/contacts/{id}"), &t.sam, Some(json!({ "title": "Edited" }))).await.0, StatusCode::OK);
    let (_, body, _) = t.raw("PROPFIND", "/dav/addressbooks/sam/", &[("authorization", &basic("sam", "sam-ro")), ("depth", "1")], br#"<A:propfind xmlns:A="DAV:"><A:prop><A:displayname/></A:prop></A:propfind>"#.to_vec()).await;
    assert!(text(&body).contains("/dav/addressbooks/sam/alex~contacts/"));
    // the family's book: any member writes
    let (s, f) = t.req("POST", "/api/contacts", &t.sam, Some(json!({ "book": "_family/family", "name": { "given": "Grandma" } }))).await;
    assert_eq!(s, StatusCode::OK, "{f}");
    let (_, l) = t.req("GET", "/api/contacts?book=_family%2Ffamily", &t.alex, None).await;
    assert_eq!(l["contacts"][0]["displayName"], "Grandma");
    // sam can't write into alex's other-people's book he has no grant on
    assert_eq!(t.req("POST", "/api/contacts", &t.sam, Some(json!({ "book": "u_nobody/x", "name": {} }))).await.0, StatusCode::NOT_FOUND);
    // a new book and removing it
    let (s, nb) = t.req("POST", "/api/books", &t.alex, Some(json!({ "name": "Work people", "color": "#ff9f0a" }))).await;
    assert_eq!((s, nb["id"].as_str()), (StatusCode::OK, Some("alex/work-people")));
    assert_eq!(t.req("DELETE", "/api/books/alex/work-people", &t.alex, None).await.0, StatusCode::OK);
}

#[tokio::test]
async fn groups_duplicates_and_merging() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let (_, a) = t.req("POST", "/api/contacts", &t.alex, Some(sam_card())).await;
    let (_, b) = t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "_family/family", "name": { "given": "sam", "family": "rivera" }, "emails": [{ "label": "work", "value": "SAM@work.example.com" }], "phones": [{ "label": "", "value": "15550100" }], "groups": ["Friends"], "notes": "Second card" }))).await;
    let (_, other) = t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "alex/contacts", "name": { "given": "Zed" } }))).await;
    let (ia, ib, iz) = (a["id"].as_str().unwrap(), b["id"].as_str().unwrap(), other["id"].as_str().unwrap());
    // groups
    let (_, g) = t.req("GET", "/api/groups", &t.alex, None).await;
    assert_eq!(g["groups"], json!([{ "name": "Family", "count": 1 }, { "name": "Friends", "count": 1 }]));
    t.req("PUT", "/api/groups/members", &t.alex, Some(json!({ "name": "Family", "add": [iz], "remove": [] }))).await;
    t.req("POST", "/api/groups/rename", &t.alex, Some(json!({ "from": "Family", "to": "Relatives" }))).await;
    let (_, l) = t.req("GET", "/api/contacts?group=Relatives", &t.alex, None).await;
    assert_eq!(l["contacts"].as_array().unwrap().len(), 2);
    let (_, r) = t.req("POST", "/api/groups/delete", &t.alex, Some(json!({ "name": "Relatives" }))).await;
    assert_eq!(r["changed"], 2);
    let (_, l) = t.req("GET", "/api/contacts", &t.alex, None).await;
    assert_eq!(l["contacts"].as_array().unwrap().len(), 3, "deleting a group keeps the contacts");
    // duplicates: same name (any case) in two books, and the same phone
    let (_, d) = t.req("GET", "/api/duplicates", &t.alex, None).await;
    assert_eq!(d["groups"].as_array().unwrap().len(), 1);
    assert_eq!(d["groups"][0]["contacts"].as_array().unwrap().len(), 2);
    // merge b into a
    let (s, m) = t.req("POST", "/api/duplicates/merge", &t.alex, Some(json!({ "ids": [ia, ib], "keep": ia }))).await;
    assert_eq!(s, StatusCode::OK, "{m}");
    assert_eq!(m["emails"].as_array().unwrap().len(), 2);
    assert_eq!(m["phones"].as_array().unwrap().len(), 2, "the same number isn't repeated");
    assert_eq!(m["groups"], json!(["Friends"]));
    assert_eq!(m["notes"], "Met at the fair.\nSecond card");
    assert_eq!(t.req("GET", &format!("/api/contacts/{ib}"), &t.alex, None).await.0, StatusCode::NOT_FOUND);
    let (_, d) = t.req("GET", "/api/duplicates", &t.alex, None).await;
    assert!(d["groups"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn import_and_export() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let vcf = "BEGIN:VCARD\nVERSION:2.1\nN:Dupont;Zo\u{e9};;;\nTEL;CELL:0102030405\nEND:VCARD\nBEGIN:VCARD\nVERSION:4.0\nFN:Pat Quinn\nEMAIL;TYPE=work:pat@example.org\nUID:pat-1\nEND:VCARD\n";
    let (s, b, _) = t.send("POST", "/api/books/alex/contacts/import?format=auto", &t.alex, vcf.as_bytes()).await;
    assert_eq!(s, StatusCode::OK, "{}", text(&b));
    let r: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!((r["imported"].as_u64(), r["merged"].as_u64(), r["skipped"].as_u64()), (Some(2), Some(0), Some(0)));
    // the same file again replaces the one with a UID, and adds the one without (a new UID is made)
    let (_, b, _) = t.send("POST", "/api/books/alex/contacts/import", &t.alex, vcf.as_bytes()).await;
    let r: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!((r["imported"].as_u64(), r["merged"].as_u64()), (Some(1), Some(1)));
    let google = "First Name,Last Name,Organization Name,Birthday,Labels,E-mail 1 - Label,E-mail 1 - Value,Phone 1 - Label,Phone 1 - Value\nSam,Rivera,Example Co,1990-05-17,Family ::: Work,Home,sam@example.com,Mobile,+1 555 0100\n";
    let (_, b, _) = t.send("POST", "/api/books/alex/contacts/import?format=google", &t.alex, google.as_bytes()).await;
    assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["imported"], 1);
    let outlook = "First Name,Last Name,E-mail Address,Mobile Phone,Birthday\nJordan,Lee,jordan@example.com,555 0123,5/17/1985\n";
    let (_, b, _) = t.send("POST", "/api/books/alex/contacts/import?format=auto", &t.alex, outlook.as_bytes()).await;
    assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["imported"], 1);
    assert_eq!(t.send("POST", "/api/books/alex/contacts/import", &t.alex, b"hello").await.0, StatusCode::BAD_REQUEST);
    let (_, l) = t.req("GET", "/api/contacts?q=zo%C3%A9", &t.alex, None).await;
    assert_eq!((l["contacts"][0]["name"]["given"].as_str(), l["contacts"][0]["phones"][0]["label"].as_str()), (Some("Zo\u{e9}"), Some("mobile")));
    let (_, l) = t.req("GET", "/api/contacts?group=Work", &t.alex, None).await;
    assert_eq!((l["contacts"][0]["birthday"].as_str(), l["contacts"][0]["groups"].clone()), (Some("1990-05-17"), json!(["Family", "Work"])));
    // export: all as vCard and CSV, one card, and CSV reads back
    let (s, body, h) = t.send("GET", "/api/contacts/export?format=vcard", &t.alex, b"").await;
    assert_eq!(s, StatusCode::OK);
    assert!(h["content-type"].to_str().unwrap().starts_with("text/vcard") && h["content-disposition"].to_str().unwrap().contains(".vcf"));
    assert_eq!(text(&body).matches("BEGIN:VCARD").count(), 5);
    let (_, csv, h) = t.send("GET", "/api/contacts/export?format=csv", &t.alex, b"").await;
    assert!(h["content-type"].to_str().unwrap().starts_with("text/csv"));
    let again = crate::csv::import(&text(&csv), None).unwrap();
    assert_eq!(again.len(), 5);
    let (_, l) = t.req("GET", "/api/contacts?q=sam", &t.alex, None).await;
    let id = l["contacts"][0]["id"].as_str().unwrap();
    let (_, one, _) = t.send("GET", &format!("/api/contacts/{id}/export?format=vcard"), &t.alex, b"").await;
    assert_eq!(text(&one).matches("BEGIN:VCARD").count(), 1);
    let (_, book, _) = t.send("GET", "/api/books/alex/contacts/export?format=csv", &t.alex, b"").await;
    assert!(text(&book).starts_with("First Name,"));
    assert_eq!(t.send("GET", "/api/contacts/export?format=docx", &t.alex, b"").await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn photos_upload_and_a_photos_person_link() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let (_, c) = t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "alex/contacts", "name": { "given": "Sam", "family": "Rivera" } }))).await;
    let id = c["id"].as_str().unwrap().to_string();
    let png = [&[0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[1, 2, 3, 4, 5]].concat();
    assert_eq!(t.send("PUT", &format!("/api/contacts/{id}/photo"), &t.alex, b"not an image").await.0, StatusCode::BAD_REQUEST);
    let (s, b, _) = t.send("PUT", &format!("/api/contacts/{id}/photo"), &t.alex, &png).await;
    let v: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!((s, v["hasPhoto"].as_bool()), (StatusCode::OK, Some(true)));
    assert!(!v["photoTag"].as_str().unwrap().is_empty());
    let (s, got, h) = t.send("GET", &format!("/api/contacts/{id}/photo"), &t.alex, b"").await;
    assert_eq!((s, got, h["content-type"].to_str().unwrap()), (StatusCode::OK, png.clone(), "image/png"));
    assert_eq!((h["content-security-policy"].to_str().unwrap(), h["x-content-type-options"].to_str().unwrap()), ("sandbox; default-src 'none'", "nosniff"));
    let (_, b, _) = t.send("DELETE", &format!("/api/contacts/{id}/photo"), &t.alex, b"").await;
    assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["hasPhoto"], false);
    assert_eq!(t.send("GET", &format!("/api/contacts/{id}/photo"), &t.alex, b"").await.0, StatusCode::NOT_FOUND);
    // Photos' people (named first, hidden ones left out) and a face
    let (_, p) = t.req("GET", "/api/photos/people", &t.alex, None).await;
    assert_eq!((p["available"].as_bool(), p["people"].as_array().unwrap().len(), p["people"][0]["name"].as_str()), (Some(true), 2, Some("Jordan")));
    assert_eq!(p["url"], "https://photos.example.com");
    let (s, face, h) = t.send("GET", "/api/photos/faces/4812", &t.alex, b"").await;
    assert_eq!((s, face.len(), h["content-type"].to_str().unwrap()), (StatusCode::OK, 8, "image/jpeg"));
    // linking: the face becomes the photo, the unnamed Photos person gets the contact's name
    let (s, l) = t.req("POST", &format!("/api/contacts/{id}/photos-link"), &t.alex, Some(json!({ "personId": 7 }))).await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert_eq!((l["hasPhoto"].as_bool(), l["photosPerson"].clone()), (Some(true), json!({ "id": 7, "name": "Sam Rivera" })));
    assert_eq!(t.patched.lock().unwrap().as_slice(), [r#"{"name":"Sam Rivera"}"#]);
    let (_, got, _) = t.send("GET", &format!("/api/contacts/{id}/photo"), &t.alex, b"").await;
    assert_eq!(got, vec![0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4]);
    // a person Photos doesn't know; unlinking
    assert_eq!(t.req("POST", &format!("/api/contacts/{id}/photos-link"), &t.alex, Some(json!({ "personId": 99 }))).await.0, StatusCode::NOT_FOUND);
    let (_, l) = t.req("POST", &format!("/api/contacts/{id}/photos-link"), &t.alex, Some(json!({ "personId": null }))).await;
    assert!(l["photosPerson"].is_null());
}

/// A card can name any type for its photo (`PHOTO:data:text/html;…`): the bytes decide, and what
/// isn't an image is a sandboxed download, never a page or a script on Contacts' origin.
#[tokio::test]
async fn a_photo_that_isnt_an_image_is_never_served_as_a_page_or_a_script() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let b64 = |s: &[u8]| base64::engine::general_purpose::STANDARD.encode(s);
    let vcf = format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Page\r\nUID:page-1\r\nPHOTO:data:text/html;base64,{}\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nFN:Script\r\nUID:script-1\r\nPHOTO;ENCODING=b;TYPE=text/javascript:{}\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nFN:Jpeg\r\nUID:jpeg-1\r\nPHOTO:data:text/html;base64,{}\r\nEND:VCARD\r\n",
        b64(b"<script src=\"/api/contacts/alex/contacts/script-1/photo\"></script>"),
        b64(b"alert(document.cookie)"),
        b64(&[0xff, 0xd8, 0xff, 0xe0, 9, 9]),
    );
    let (s, b, _) = t.send("POST", "/api/books/alex/contacts/import", &t.alex, vcf.as_bytes()).await;
    assert_eq!(s, StatusCode::OK, "{}", text(&b));
    for (who, want) in [("Page", "application/octet-stream"), ("Script", "application/octet-stream"), ("Jpeg", "image/jpeg")] {
        let (_, l) = t.req("GET", &format!("/api/contacts?q={who}"), &t.alex, None).await;
        let id = l["contacts"][0]["id"].as_str().unwrap();
        let (s, _, h) = t.send("GET", &format!("/api/contacts/{id}/photo"), &t.alex, b"").await;
        assert_eq!((s, h["content-type"].to_str().unwrap()), (StatusCode::OK, want), "{who}");
        assert_eq!(h["content-security-policy"].to_str().unwrap(), "sandbox; default-src 'none'", "{who}");
        assert_eq!(h["x-content-type-options"].to_str().unwrap(), "nosniff", "{who}");
        assert_eq!(h.get("content-disposition").is_some(), want == "application/octet-stream", "{who}");
    }
}

#[tokio::test]
async fn birthdays_for_calendar_stay_on_the_service_network() {
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    t.req("POST", "/api/contacts", &t.alex, Some(sam_card())).await;
    t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "_family/family", "name": { "given": "Jordan", "family": "Lee" }, "birthday": "--09-02" }))).await;
    t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "alex/contacts", "name": { "given": "No", "family": "Birthday" } }))).await;
    let key = [(stack::service::HEADER, INTERNAL_KEY)];
    let (s, b, _) = t.raw("GET", "/internal/birthdays?sub=owner&username=alex", &key, vec![]).await;
    assert_eq!(s, StatusCode::OK);
    let v: Value = serde_json::from_slice(&b).unwrap();
    let mut got: Vec<(String, String)> = v["birthdays"].as_array().unwrap().iter().map(|x| (x["name"].as_str().unwrap().into(), x["date"].as_str().unwrap().into())).collect();
    got.sort();
    assert_eq!(got, [("Jordan Lee".to_string(), "--09-02".to_string()), ("Sam Rivera".to_string(), "1990-05-17".to_string())]);
    // someone else sees the family's only
    let (_, b, _) = t.raw("GET", "/internal/birthdays?sub=u_samsamsams&username=sam", &key, vec![]).await;
    let v: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(v["birthdays"].as_array().unwrap().len(), 1);
    // without the key (an extension on the stack's network), or with another: refused
    for h in [&[][..], &[(stack::service::HEADER, PHOTOS_KEY)][..], &[(stack::service::HEADER, &INTERNAL_KEY[1..])][..]] {
        let (s, b, _) = t.raw("GET", "/internal/birthdays?sub=owner&username=alex", h, vec![]).await;
        assert_eq!((s, String::from_utf8_lossy(&b).to_string()), (StatusCode::FORBIDDEN, r#"{"error":"forbidden"}"#.to_string()), "{h:?}");
    }
}

/// Someone who can make links in their own folder (over SMB) can't reach another person's cards
/// through one: a linked book, a linked `.vcf` or a linked `Contacts` folder isn't there, and
/// deleting a book with a link in it never deletes what the link points to.
#[tokio::test]
async fn links_in_a_persons_folder_never_lead_to_someone_elses() {
    use std::os::unix::fs::symlink;
    let t = setup();
    t.req("GET", "/api/me", &t.alex, None).await;
    let (s, c) = t.req("POST", "/api/contacts", &t.alex, Some(json!({ "book": "alex/contacts", "name": { "given": "Secret", "family": "Person" } }))).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let name = c["id"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    t.req("GET", "/api/me", &t.sam, None).await;
    let (users, alex_book) = (t.dir.join("users"), t.dir.join("users/alex/Contacts/contacts"));
    symlink(&alex_book, users.join("sam/Contacts/stolen")).unwrap();
    symlink(alex_book.join(format!("{name}.vcf")), users.join("sam/Contacts/family-copy.vcf")).unwrap();
    let (_, b) = t.req("POST", "/api/books", &t.sam, Some(json!({ "name": "Mine" }))).await;
    let mine = b["id"].as_str().unwrap_or("sam/mine").to_string();
    symlink(alex_book.join(format!("{name}.vcf")), users.join(format!("{mine}/peek.vcf").replacen("sam/", "sam/Contacts/", 1))).unwrap();
    symlink(&alex_book, users.join(format!("{mine}/inner").replacen("sam/", "sam/Contacts/", 1))).unwrap();
    let sees = |v: &Value| v.to_string().contains("Secret") || v.to_string().contains("stolen");
    let (_, l) = t.req("GET", "/api/books", &t.sam, None).await;
    assert!(!sees(&l), "{l}");
    let (_, l) = t.req("GET", "/api/contacts", &t.sam, None).await;
    assert!(!sees(&l), "{l}");
    assert_eq!(t.req("GET", &format!("/api/contacts/sam/stolen/{name}"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(t.req("GET", &format!("/api/contacts/{mine}/peek"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    // deleting the book removes the links, never Alex's card
    let (s, d) = t.req("DELETE", &format!("/api/books/{mine}"), &t.sam, None).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert!(alex_book.join(format!("{name}.vcf")).is_file());
    // the whole folder swapped for a link to Alex's
    std::fs::remove_dir_all(users.join("sam/Contacts")).unwrap();
    symlink(users.join("alex/Contacts"), users.join("sam/Contacts")).unwrap();
    let (_, l) = t.req("GET", "/api/contacts", &t.sam, None).await;
    assert!(!sees(&l), "{l}");
    assert_eq!(t.req("GET", &format!("/api/contacts/sam/contacts/{name}"), &t.sam, None).await.0, StatusCode::NOT_FOUND);
    let (_, l) = t.req("GET", "/api/contacts", &t.alex, None).await;
    assert!(l.to_string().contains("Secret"));
}

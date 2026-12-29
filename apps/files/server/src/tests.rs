//! End-to-end tests through the real router, on scratch folders: two people kept apart, names and
//! symlinks that try to leave a drive, resumable uploads, the trash, outside changes, CSRF, ranges,
//! ZIPs and the OwnWing sign-in.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

use crate::api::{self, App};
use crate::config::Config;
use crate::ownwing_id::tests::TestIssuer;
use crate::ownwing_id::{OwnWingId, Pending};
use crate::session::Person;

// P2: grants, the family space, links, activity and live changes, on this harness
mod sharing;
// P3: versions, comments, tags, the words inside documents, Office previews, the Vault
mod p3;
// MCP: Files' own server at /mcp, driven by a real client
mod mcp;
// WebDAV at /OwnWing/: Finder, Windows Explorer and rclone's requests
mod webdav;
// earlier days of a folder, from the filesystem's snapshots
mod snapshots;
// P4: the AI features with a deterministic stand-in for the models
mod p4;
// OwnWing's notifications: what Files posts and its own Notifications page
mod notices;

const SARA: &str = "u_abcdefgh23";
/// The tests' proxy (`Config::scratch`): every request comes from it unless a test says otherwise,
/// so the `X-Real-IP` the tests send is believed.
pub const PROXY: &str = "192.0.2.254";

struct T {
    app: Arc<App>,
    router: Router,
    root: PathBuf,
    issuer: TestIssuer,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl T {
    fn new() -> T {
        T::with(|_| {})
    }

    /// A test server whose config `tweak` changes first.
    fn with(tweak: impl FnOnce(&mut Config)) -> T {
        T::serving(tweak, |i| i.ownwing_id())
    }

    /// A test server that redeems sign-in codes at a fake OwnWing token endpoint.
    async fn signing_in() -> (T, FakeTokens) {
        let fake = FakeTokens::default();
        let url = fake.start().await;
        (T::serving(|_| {}, |i| i.ownwing_id().with_token_url(&url)), fake)
    }

    fn serving(tweak: impl FnOnce(&mut Config), ownwing_id: impl FnOnce(&TestIssuer) -> OwnWingId) -> T {
        let _ = tracing_subscriber::fmt().with_test_writer().with_env_filter("warn").try_init();
        let root = std::env::temp_dir().join(format!("files-test-{}", crate::session::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("users")).unwrap();
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/index.html"), "<!doctype html><title>Files</title>").unwrap();
        let issuer = TestIssuer::new();
        let mut cfg = Config::scratch(&root);
        tweak(&mut cfg);
        // app passwords: alex (owner) may write, sam reads, nobody else (WebDAV, tests/webdav.rs)
        let auth = dav::StaticAuth::default().with("alex", "alex-pw", "owner", &["files:write"]).with("alex", "alex-ro", "owner", &["files:read"]).with("sam", "sam-pw", SARA, &["files:write"]);
        let app = App::with_dav_auth(cfg, ownwing_id(&issuer), Box::new(auth)).unwrap();
        T { router: api::router(app.clone()), app, root, issuer }
    }

    fn session(&self, sub: &str, usr: &str, scopes: &str) -> String {
        let p = Person { sub: sub.into(), username: usr.into(), name: usr.into(), scopes: scopes.split(' ').map(str::to_string).collect() };
        self.app.sessions.create(&p, None, None, None, None).unwrap()
    }
    fn owner(&self) -> String {
        self.session("owner", "alex", "files share links shared")
    }
    fn sara(&self) -> String {
        self.session(SARA, "sara", "files share links shared")
    }

    async fn send(&self, r: Request<Body>) -> axum::response::Response {
        if r.extensions().get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().is_some() {
            return self.router.clone().oneshot(r).await.unwrap();
        }
        self.send_from(PROXY, r).await
    }

    /// A request over a connection from `peer` (the proxy, or another container on the network).
    async fn send_from(&self, peer: &str, mut r: Request<Body>) -> axum::response::Response {
        r.extensions_mut().insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(peer.parse().unwrap(), 40000)));
        self.router.clone().oneshot(r).await.unwrap()
    }

    async fn call(&self, method: &str, uri: &str, who: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(uri).header(header::COOKIE, format!("files_session={who}")).header("x-files", "1");
        let body = match body {
            Some(v) => {
                b = b.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let r = self.send(b.body(body).unwrap()).await;
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn bytes(&self, uri: &str, who: &str, range: Option<&str>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut b = Request::builder().uri(uri).header(header::COOKIE, format!("files_session={who}"));
        if let Some(r) = range {
            b = b.header(header::RANGE, r);
        }
        let r = self.send(b.body(Body::empty()).unwrap()).await;
        let (s, h) = (r.status(), r.headers().clone());
        (s, h, r.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn chunk(&self, who: &str, id: &str, n: i64, data: &[u8], digest: Option<&[u8]>) -> (StatusCode, Value) {
        let d = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(digest.unwrap_or(data)));
        let r = self
            .send(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/uploads/{id}/{n}"))
                    .header(header::COOKIE, format!("files_session={who}"))
                    .header("x-files", "1")
                    .header("content-digest", format!("sha-256=:{d}:"))
                    .body(Body::from(data.to_vec()))
                    .unwrap(),
            )
            .await;
        let s = r.status();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    /// Uploads `data` as `name` into `parent`; returns the new node.
    async fn put(&self, who: &str, parent: i64, name: &str, data: &[u8], extra: Value) -> Value {
        let mut body = json!({ "parent": parent, "name": name, "size": data.len() });
        if let Value::Object(m) = extra {
            for (k, v) in m {
                body[k] = v;
            }
        }
        let (s, up) = self.call("POST", "/api/uploads", who, Some(body)).await;
        assert_eq!(s, 200, "{up}");
        let id = up["id"].as_str().unwrap().to_string();
        let chunk = up["chunk"].as_i64().unwrap() as usize;
        let mut last = Value::Null;
        if data.is_empty() {
            last = self.chunk(who, &id, 0, &[], None).await.1;
        }
        for (n, part) in data.chunks(chunk).enumerate() {
            let (s, v) = self.chunk(who, &id, n as i64, part, None).await;
            assert_eq!(s, 200, "{v}");
            last = v;
        }
        assert_eq!(last["done"], true, "{last}");
        last["node"].clone()
    }

    async fn names(&self, who: &str, folder: &str) -> Vec<String> {
        let (s, v) = self.call("GET", &format!("/api/nodes/{folder}/children"), who, None).await;
        assert_eq!(s, 200, "{v}");
        v["items"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).collect()
    }

    fn files(&self, usr: &str) -> PathBuf {
        self.root.join("users").join(usr)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_people_are_kept_apart() {
    let t = T::new();
    let (owner, sara) = (t.owner(), t.sara());
    let (s, taxes) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Taxes" }))).await;
    assert_eq!(s, 200, "{taxes}");
    let taxes_id = taxes["node"]["id"].as_i64().unwrap();
    let secret = t.put(&owner, taxes_id, "secret.txt", b"the owner's secret", json!({})).await;
    let secret_id = secret["id"].as_i64().unwrap();
    // the files are where people expect them, as plain files
    assert_eq!(std::fs::read(t.files("alex").join("Taxes/secret.txt")).unwrap(), b"the owner's secret");

    // Sara sees an empty drive of her own
    assert!(t.names(&sara, "root").await.is_empty());
    let mine = t.put(&sara, 1, "mine.txt", b"sara's own", json!({})).await;
    assert!(t.files("sara").join("mine.txt").exists());
    assert!(!t.files("alex").join("mine.txt").exists());

    // the owner's ids mean nothing in Sara's space
    for uri in [format!("/api/nodes/{taxes_id}/children"), format!("/api/nodes/{secret_id}"), format!("/api/files/{secret_id}"), format!("/t/{secret_id}/s")] {
        let (s, _, body) = t.bytes(&uri, &sara, None).await;
        assert!(s == 404 || s == 400, "{uri}: {s}");
        assert!(!String::from_utf8_lossy(&body).contains("secret"), "{uri}");
    }
    // an id both have is each one's own
    let mine_id = mine["id"].as_i64().unwrap();
    let (_, _, b) = t.bytes(&format!("/api/files/{mine_id}"), &sara, None).await;
    assert_eq!(b, b"sara's own");
    let (s, _, b) = t.bytes(&format!("/api/files/{mine_id}"), &owner, None).await;
    assert_ne!(b, b"sara's own", "{s}");
    // search, recent, starred and ZIPs only ever see one's own drive
    let (_, v) = t.call("GET", "/api/search?q=secret", &sara, None).await;
    assert!(v["items"].as_array().unwrap().is_empty(), "{v}");
    let (_, v) = t.call("GET", "/api/recent", &sara, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    let (_, _, zip) = t.bytes("/api/zip?ids=root", &sara, None).await;
    assert!(!String::from_utf8_lossy(&zip).contains("secret"));
    // Sara can't move or trash the owner's things through ids either
    let (s, _) = t.call("POST", "/api/nodes/trash", &sara, Some(json!({ "ids": [secret_id] }))).await;
    assert_eq!(s, 404);
    assert!(t.files("alex").join("Taxes/secret.txt").exists());

    // a person with only "shared" has no drive of their own
    let guest = t.session("u_guestguest", "guest", "shared");
    let (s, _) = t.call("GET", "/api/nodes/root/children", &guest, None).await;
    assert_eq!(s, 403);
    let (s, v) = t.call("GET", "/api/me", &guest, None).await;
    assert_eq!((s.as_u16(), v["drive"].as_bool()), (200, Some(false)));
    assert!(!t.root.join("users/guest").exists(), "no folder is made for a guest");
    // no session, no drive
    let (s, _) = t.call("GET", "/api/nodes/root/children", "nope", None).await;
    assert_eq!(s, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn names_that_leave_the_drive_are_refused() {
    let t = T::new();
    let owner = t.owner();
    for bad in ["..", ".", "a/b", "../x", "x\u{0}y", "tab\there", ""] {
        let (s, v) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": bad }))).await;
        assert_eq!(s, 400, "{bad:?}: {v}");
    }
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "name": "../escape.txt", "size": 1 }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "dirs": ["..", "sara"], "name": "x.txt", "size": 1 }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "dirs": ["a/../../b"], "name": "x.txt", "size": 1 }))).await;
    assert_eq!(s, 400);
    let f = t.put(&owner, 1, "note.txt", b"hi", json!({})).await;
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", f["id"]), &owner, Some(json!({ "name": "../sara/note.txt" }))).await;
    assert_eq!(s, 400);
    // folders made one inside the other (a dropped folder's empty subfolders) are reused, and checked
    let (s1, a) = t.call("POST", "/api/nodes", &owner, Some(json!({ "dirs": ["Trip", "Day 1"] }))).await;
    let (_, b) = t.call("POST", "/api/nodes", &owner, Some(json!({ "dirs": ["Trip", "Day 1"] }))).await;
    assert_eq!((s1.as_u16(), &a["node"]["id"]), (200, &b["node"]["id"]));
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "dirs": ["Trip", "..", "..", "sara"] }))).await;
    assert_eq!(s, 400);
    // nothing landed outside the owner's folder
    let users: Vec<_> = std::fs::read_dir(t.root.join("users")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(users, ["alex"]);
    assert!(!t.root.join("users/escape.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn symlinks_never_lead_out() {
    let t = T::new();
    let (owner, sara) = (t.owner(), t.sara());
    t.put(&sara, 1, "a.txt", b"SARA-PRIVATE", json!({})).await;
    // the owner's drive gets a real folder, then (outside Files) symlinks pointing out
    let (_, docs) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "docs" }))).await;
    let docs_id = docs["node"]["id"].as_i64().unwrap();
    let a = t.put(&owner, docs_id, "a.txt", b"owner's a", json!({})).await;
    let fs = t.files("alex");
    std::os::unix::fs::symlink(t.files("sara"), fs.join("sara-link")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", fs.join("passwd")).unwrap();
    std::os::unix::fs::symlink("../sara/a.txt", fs.join("rel-link.txt")).unwrap();
    let names = t.names(&owner, "root").await;
    assert_eq!(names, ["docs"], "symlinks are never listed");

    // the indexed folder is swapped for a symlink to Sara's drive: the old ids must not follow it
    std::fs::rename(fs.join("docs"), fs.join("docs-real")).unwrap();
    std::os::unix::fs::symlink(t.files("sara"), fs.join("docs")).unwrap();
    let (s, _, body) = t.bytes(&format!("/api/files/{}", a["id"]), &owner, None).await;
    assert_ne!(s, 200);
    assert!(!String::from_utf8_lossy(&body).contains("SARA-PRIVATE"));
    let (s, v) = t.call("GET", &format!("/api/nodes/{docs_id}/children"), &owner, None).await;
    assert_ne!(s, 200, "{v}");
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": docs_id, "name": "planted" }))).await;
    assert_ne!(s, 200);
    assert!(!t.files("sara").join("planted").exists());
    // a ZIP of the whole drive skips every symlink
    let (s, _, zip) = t.bytes("/api/zip?ids=root", &owner, None).await;
    assert_eq!(s, 200);
    let text = String::from_utf8_lossy(&zip);
    assert!(!text.contains("SARA-PRIVATE") && !text.contains("root:x:0"), "a symlink was followed");
    assert!(text.contains("owner's a"));
}

#[tokio::test(flavor = "multi_thread")]
async fn uploads_resume_and_never_overwrite() {
    let t = T::new();
    let owner = t.owner();
    let data: Vec<u8> = (0..150_000u32).map(|i| (i % 251) as u8).collect();
    let (s, up) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "name": "big.bin", "size": data.len(), "mtime": 1_700_000_000_000i64 }))).await;
    assert_eq!(s, 200, "{up}");
    let id = up["id"].as_str().unwrap().to_string();
    let chunk = up["chunk"].as_u64().unwrap() as usize;
    assert_eq!(up["chunks"], 3);
    let parts: Vec<&[u8]> = data.chunks(chunk).collect();
    // out of order, then the connection "drops"
    assert_eq!(t.chunk(&owner, &id, 2, parts[2], None).await.1["done"], false);
    assert_eq!(t.chunk(&owner, &id, 0, parts[0], None).await.1["done"], false);
    let (_, st) = t.call("GET", &format!("/api/uploads/{id}"), &owner, None).await;
    assert_eq!(st["received"], json!([0, 2]));
    // a damaged chunk is refused, a wrong-sized one too
    assert_eq!(t.chunk(&owner, &id, 1, parts[1], Some(b"other bytes")).await.0, 400);
    assert_eq!(t.chunk(&owner, &id, 1, &parts[1][..10], None).await.0, 400);
    assert!(!t.files("alex").join("big.bin").exists(), "nothing is placed before the last chunk");
    let (s, done) = t.chunk(&owner, &id, 1, parts[1], None).await;
    assert_eq!((s.as_u16(), done["done"].as_bool()), (200, Some(true)), "{done}");
    assert_eq!(std::fs::read(t.files("alex").join("big.bin")).unwrap(), data);
    assert_eq!(done["node"]["mtime"], 1_700_000_000_000i64, "the file keeps its own date");
    // the staging folder is empty again
    assert_eq!(std::fs::read_dir(t.root.join("users/alex/.files/uploads")).unwrap().count(), 0);

    // the same name again: keep both
    let second = t.put(&owner, 1, "big.bin", b"second", json!({})).await;
    assert_eq!(second["name"], "big (2).bin");
    // replace: the file keeps its id and the old content is an earlier version, never lost (P3)
    let third = t.put(&owner, 1, "big.bin", b"third", json!({ "conflict": "replace" })).await;
    assert_eq!(third["name"], "big.bin");
    assert_eq!(third["id"], done["node"]["id"]);
    assert_eq!(std::fs::read(t.files("alex").join("big.bin")).unwrap(), b"third");
    let (_, versions) = t.call("GET", &format!("/api/nodes/{}/versions", third["id"]), &owner, None).await;
    assert_eq!(versions["items"][0]["size"], data.len());
    // a folder upload makes its folders, and reuses them
    let a = t.put(&owner, 1, "a.txt", b"a", json!({ "dirs": ["Trip", "Day 1"] })).await;
    let b = t.put(&owner, 1, "b.txt", b"b", json!({ "dirs": ["Trip", "Day 1"] })).await;
    assert_eq!(a["parent"], b["parent"]);
    assert!(t.files("alex").join("Trip/Day 1/b.txt").exists());
    // empty files work
    t.put(&owner, 1, "empty.txt", b"", json!({})).await;
    assert_eq!(std::fs::read(t.files("alex").join("empty.txt")).unwrap(), b"");
}

#[tokio::test(flavor = "multi_thread")]
async fn trash_restore_and_delete_for_good() {
    let t = T::new();
    let owner = t.owner();
    let (_, a) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Old" }))).await;
    let a_id = a["node"]["id"].as_i64().unwrap();
    let inner = t.put(&owner, a_id, "inside.txt", b"inside", json!({})).await;
    let (s, _) = t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [a_id] }))).await;
    assert_eq!(s, 200);
    assert!(t.names(&owner, "root").await.is_empty());
    assert!(t.root.join(format!("users/alex/.files/trash/{a_id}/inside.txt")).exists());
    // what is inside a trashed folder is out of search, but can still be previewed
    let (_, v) = t.call("GET", "/api/search?q=inside", &owner, None).await;
    assert!(v["items"].as_array().unwrap().is_empty());
    let (_, _, b) = t.bytes(&format!("/api/files/{}", inner["id"]), &owner, None).await;
    assert_eq!(b, b"inside");
    // something new took the name meanwhile: restoring keeps both
    t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Old" }))).await;
    let (_, r) = t.call("POST", "/api/trash/restore", &owner, Some(json!({ "ids": [a_id] }))).await;
    assert_eq!(r["items"][0]["name"], "Old (2)");
    assert!(t.files("alex").join("Old (2)/inside.txt").exists());
    // trash again, delete for good
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [a_id] }))).await;
    let (s, _) = t.call("DELETE", &format!("/api/trash/{a_id}"), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(std::fs::read_dir(t.root.join("users/alex/.files/trash")).unwrap().count(), 0);
    let (s, _) = t.call("GET", &format!("/api/nodes/{}", inner["id"]), &owner, None).await;
    assert_eq!(s, 404);
    // only trashed items can be deleted for good
    let f = t.put(&owner, 1, "keep.txt", b"k", json!({})).await;
    let (s, _) = t.call("DELETE", &format!("/api/trash/{}", f["id"]), &owner, None).await;
    assert_eq!(s, 409);
    // auto-empty takes what is older than the limit only
    let g = t.put(&owner, 1, "old.txt", b"o", json!({})).await;
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [f["id"], g["id"]] }))).await;
    let space = t.app.space(&Person { sub: "owner".into(), username: "alex".into(), name: "a".into(), scopes: vec![] }).unwrap();
    {
        let c = space.db.lock().unwrap();
        c.execute("UPDATE node SET trashed_at=1 WHERE id=?1", [g["id"].as_i64().unwrap()]).unwrap();
        assert_eq!(crate::ops::empty_trash(&space, &c, Some(crate::space::now_ms() - 30 * 86_400_000)).unwrap(), 1);
    }
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!(trash["items"].as_array().unwrap().len(), 1);
    assert_eq!(trash["items"][0]["name"], "keep.txt");
    // it says the folder it was in, until that folder is trashed too
    let (_, letters) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Letters" }))).await;
    let h = t.put(&owner, letters["node"]["id"].as_i64().unwrap(), "to sara.txt", b"s", json!({})).await;
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [h["id"]] }))).await;
    let from = |trash: &serde_json::Value| trash["items"].as_array().unwrap().iter().map(|n| (n["name"].as_str().unwrap().to_string(), n["folderName"].clone())).collect::<std::collections::HashMap<_, _>>();
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!((&from(&trash)["to sara.txt"], &from(&trash)["keep.txt"]), (&json!("Letters"), &json!("My Drive")));
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [letters["node"]["id"]] }))).await;
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!((&from(&trash)["to sara.txt"], &from(&trash)["Letters"]), (&json!(null), &json!("My Drive")));
}

#[tokio::test(flavor = "multi_thread")]
async fn moves_copies_and_renames() {
    let t = T::new();
    let owner = t.owner();
    let (_, a) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "A" }))).await;
    let a_id = a["node"]["id"].as_i64().unwrap();
    let (_, b) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": a_id, "name": "B" }))).await;
    let b_id = b["node"]["id"].as_i64().unwrap();
    // never inside itself
    let (s, _) = t.call("POST", "/api/nodes/move", &owner, Some(json!({ "ids": [a_id], "parent": b_id }))).await;
    assert_eq!(s, 400);
    // a name taken (in any case) is refused for a rename and kept-both for a move
    let x = t.put(&owner, 1, "Report.pdf", b"1", json!({})).await;
    t.put(&owner, a_id, "report.pdf", b"2", json!({})).await;
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "a" }))).await;
    assert_eq!(s, 409, "names differ only by case");
    let (_, m) = t.call("POST", "/api/nodes/move", &owner, Some(json!({ "ids": [x["id"]], "parent": a_id }))).await;
    assert_eq!(m["items"][0]["name"], "Report (2).pdf");
    assert_eq!(m["items"][0]["id"], x["id"], "a move keeps the id");
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", x["id"]), &owner, Some(json!({ "name": "REPORT.pdf" }))).await;
    assert_eq!(s, 409);
    let (s, r) = t.call("PATCH", &format!("/api/nodes/{}", x["id"]), &owner, Some(json!({ "name": "Q4.pdf", "starred": true, "color": "iris", "emoji": "📈" }))).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!((r["node"]["name"].as_str(), r["node"]["starred"].as_bool(), r["node"]["color"].as_str()), (Some("Q4.pdf"), Some(true), Some("iris")));
    assert!(t.files("alex").join("A/Q4.pdf").exists());
    // a copy of a folder brings its contents, indexed
    let (_, c) = t.call("POST", "/api/nodes/copy", &owner, Some(json!({ "ids": [a_id], "parent": 1 }))).await;
    assert_eq!(c["items"][0]["name"], "A (2)");
    let copy_id = c["items"][0]["id"].as_i64().unwrap();
    let mut names = t.names(&owner, &copy_id.to_string()).await;
    names.sort();
    assert_eq!(names, ["B", "Q4.pdf", "report.pdf"]);
    assert_eq!(std::fs::read(t.files("alex").join("A (2)/Q4.pdf")).unwrap(), b"1");
    let (_, st) = t.call("GET", "/api/starred", &owner, None).await;
    assert_eq!(st["items"].as_array().unwrap().len(), 1, "a copy isn't starred");
    // details: where it is, what a folder holds
    let (_, d) = t.call("GET", &format!("/api/nodes/{a_id}"), &owner, None).await;
    assert_eq!(d["where"], "/users/alex/A");
    assert_eq!(d["contents"]["files"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_made_outside_files_are_seen() {
    let t = T::new();
    let owner = t.owner();
    assert!(t.names(&owner, "root").await.is_empty());
    let fs = t.files("alex");
    std::fs::create_dir(fs.join("Scans")).unwrap();
    std::fs::write(fs.join("from-smb.txt"), b"hello").unwrap();
    std::fs::write(fs.join(".DS_Store"), b"junk").unwrap();
    let mut names = t.names(&owner, "root").await;
    names.sort();
    assert_eq!(names, ["Scans", "from-smb.txt"]);
    let (_, list) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    let f = list["items"].as_array().unwrap().iter().find(|n| n["name"] == "from-smb.txt").unwrap().clone();
    t.call("PATCH", &format!("/api/nodes/{}", f["id"]), &owner, Some(json!({ "starred": true }))).await;
    // renamed and moved outside Files: the same item, still starred
    std::fs::rename(fs.join("from-smb.txt"), fs.join("Scans/renamed.txt")).unwrap();
    let space = t.app.space(&Person { sub: "owner".into(), username: "alex".into(), name: "a".into(), scopes: vec![] }).unwrap();
    let s2 = space.clone();
    tokio::task::spawn_blocking(move || crate::scan::full(&s2).unwrap()).await.unwrap();
    let (_, st) = t.call("GET", "/api/starred", &owner, None).await;
    assert_eq!(st["items"][0]["id"], f["id"]);
    assert_eq!(st["items"][0]["name"], "renamed.txt");
    assert_eq!(st["items"][0]["folderName"], "Scans");
    // deleted outside Files: gone after a full scan
    std::fs::remove_file(fs.join("Scans/renamed.txt")).unwrap();
    let s3 = space.clone();
    tokio::task::spawn_blocking(move || crate::scan::full(&s3).unwrap()).await.unwrap();
    let (_, st) = t.call("GET", "/api/starred", &owner, None).await;
    assert!(st["items"].as_array().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cross_site_requests_are_refused() {
    let t = T::new();
    let owner = t.owner();
    let req = |headers: &[(&str, &str)]| {
        let mut b = Request::builder().method("POST").uri("/api/nodes").header(header::COOKIE, format!("files_session={owner}")).header(header::CONTENT_TYPE, "application/json");
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        b.body(Body::from(json!({ "name": "x", "keep": true }).to_string())).unwrap()
    };
    assert_eq!(t.send(req(&[])).await.status(), 403, "no X-Files");
    assert_eq!(t.send(req(&[("x-files", "1"), ("origin", "https://evil.example")])).await.status(), 403);
    assert_eq!(t.send(req(&[("x-files", "1"), ("origin", "https://files.ownwing.localhost")])).await.status(), 200);
    assert_eq!(t.send(req(&[("x-files", "1")])).await.status(), 200);
    // the Host the browser used stands for Files' origin only on a development server
    assert_eq!(t.send(req(&[("x-files", "1"), ("origin", "http://evil.example"), ("host", "evil.example")])).await.status(), 403);
    assert_eq!(t.send(req(&[("x-files", "1"), ("origin", "https://evil.example"), ("host", "evil.example")])).await.status(), 403);
    let dev = T::with(|c| c.secure_cookies = false);
    let devs = dev.owner();
    let r = Request::builder()
        .method("POST")
        .uri("/api/nodes")
        .header(header::COOKIE, format!("files_session={devs}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-files", "1")
        .header("origin", "http://127.0.0.1:8099")
        .header("host", "127.0.0.1:8099")
        .body(Body::from(json!({ "name": "x" }).to_string()))
        .unwrap();
    assert_eq!(dev.send(r).await.status(), 200, "a dev server takes its own Host");
    // the app's pages carry a strict CSP
    let r = t.send(Request::builder().uri("/drive/1").body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-security-policy"].to_str().unwrap().contains("script-src 'self'"));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_ranges_and_zips() {
    let t = T::new();
    let owner = t.owner();
    let f = t.put(&owner, 1, "page.html", b"<script>alert(1)</script>", json!({})).await;
    let (s, h, b) = t.bytes(&format!("/api/files/{}", f["id"]), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(h["content-type"], "text/plain; charset=utf-8", "HTML is shown as text");
    assert!(h["content-security-policy"].to_str().unwrap().starts_with("sandbox"));
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(b, b"<script>alert(1)</script>");
    let svg = t.put(&owner, 1, "logo.svg", b"<svg onload='x'/>", json!({})).await;
    let (_, h, _) = t.bytes(&format!("/api/files/{}", svg["id"]), &owner, None).await;
    assert_ne!(h["content-type"], "image/svg+xml");
    let bin = t.put(&owner, 1, "data.bin", b"0123456789", json!({})).await;
    let (_, h, _) = t.bytes(&format!("/api/files/{}", bin["id"]), &owner, None).await;
    assert!(h["content-disposition"].to_str().unwrap().starts_with("attachment"));
    let (s, h, b) = t.bytes(&format!("/api/files/{}", bin["id"]), &owner, Some("bytes=2-5")).await;
    assert_eq!((s.as_u16(), b.as_slice()), (206, &b"2345"[..]));
    assert_eq!(h["content-range"], "bytes 2-5/10");
    let (_, _, b) = t.bytes(&format!("/api/files/{}", bin["id"]), &owner, Some("bytes=-3")).await;
    assert_eq!(b, b"789");
    let (s, _, _) = t.bytes(&format!("/api/files/{}", bin["id"]), &owner, Some("bytes=50-")).await;
    assert_eq!(s, 416);
    let (s, h, _) = t.bytes(&format!("/api/files/{}", bin["id"]), &owner, None).await;
    assert_eq!(s, 200);
    let etag = h["etag"].to_str().unwrap().to_string();
    let r = t.send(Request::builder().uri(format!("/api/files/{}", bin["id"])).header(header::COOKIE, format!("files_session={owner}")).header(header::IF_NONE_MATCH, etag).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 304);

    // a folder as a ZIP: every file, its folders, its names in UTF-8
    let (_, d) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Été" }))).await;
    let d_id = d["node"]["id"].as_i64().unwrap();
    t.put(&owner, d_id, "notes.md", b"# hello", json!({ "dirs": ["sub"] })).await;
    t.put(&owner, d_id, "photo.jpg", &[0xFF, 0xD8, 0xFF, 1, 2, 3], json!({})).await;
    let (s, h, zip) = t.bytes(&format!("/api/zip?ids={d_id},{}", bin["id"]), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(h["content-type"], "application/zip");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
    names.sort();
    assert_eq!(names, ["data.bin", "Été/", "Été/photo.jpg", "Été/sub/", "Été/sub/notes.md"]);
    let mut out = String::new();
    std::io::Read::read_to_string(&mut z.by_name("Été/sub/notes.md").unwrap(), &mut out).unwrap();
    assert_eq!(out, "# hello");
}

// ---------- the browser's sign-in: OpenID Connect, code + PKCE (packages/contracts/auth) ----------

const ISS: &str = "https%3A%2F%2Fownwing.ownwing.localhost";
const REDIRECT: &str = "https://files.ownwing.localhost/auth/callback";

/// OwnWing's token endpoint, faked on a local port: it knows the codes it was told about (each
/// with its PKCE challenge and the ID token it answers), checks the request like the real one and
/// keeps the forms it got. Codes are single use.
#[derive(Clone, Default)]
struct FakeTokens {
    codes: Arc<Mutex<HashMap<String, (String, String)>>>,
    forms: Arc<Mutex<Vec<HashMap<String, String>>>>,
}

async fn token_endpoint(axum::extract::State(f): axum::extract::State<FakeTokens>, axum::Form(p): axum::Form<HashMap<String, String>>) -> axum::response::Response {
    use axum::response::IntoResponse;
    f.forms.lock().unwrap().push(p.clone());
    let bad = |d: &str| (StatusCode::BAD_REQUEST, axum::Json(json!({"error": "invalid_grant", "error_description": d}))).into_response();
    if p.get("grant_type").map(String::as_str) != Some("authorization_code") || p.get("client_id").map(String::as_str) != Some("files") {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({"error": "invalid_request"}))).into_response();
    }
    if p.get("redirect_uri").map(String::as_str) != Some(REDIRECT) {
        return bad("redirect_uri");
    }
    let Some((challenge, id_token)) = p.get("code").and_then(|c| f.codes.lock().unwrap().remove(c)) else { return bad("This code was already used.") };
    let verifier = p.get("code_verifier").cloned().unwrap_or_default();
    if base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())) != challenge {
        return bad("The PKCE code_verifier doesn't match.");
    }
    axum::Json(json!({"access_token": "hat_x", "token_type": "Bearer", "expires_in": 600, "id_token": id_token, "scope": "openid profile"})).into_response()
}

impl FakeTokens {
    async fn start(&self) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/oauth/token", l.local_addr().unwrap());
        let app = Router::new().route("/oauth/token", axum::routing::post(token_endpoint)).with_state(self.clone());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        url
    }
    /// OwnWing approves a sign-in: a code for this challenge that answers `id_token`.
    fn approve(&self, challenge: &str, id_token: String) -> String {
        let code = format!("hac_{}", crate::session::random_token(12));
        self.codes.lock().unwrap().insert(code.clone(), (challenge.to_string(), id_token));
        code
    }
}

/// `/auth/login…`: the authorize URL's query, the sign-in this browser keeps, and its cookie.
async fn login(t: &T, uri: &str) -> (HashMap<String, String>, Pending, String) {
    let r = t.send(Request::builder().uri(uri).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 302);
    let loc = r.headers()[header::LOCATION].to_str().unwrap();
    assert!(loc.starts_with("https://ownwing.ownwing.localhost/oauth/authorize?"), "{loc}");
    let q = loc.split_once('?').unwrap().1.split('&').map(|kv| kv.split_once('=').unwrap()).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let set = r.headers()[header::SET_COOKIE].to_str().unwrap().to_string();
    assert!(set.ends_with("; Path=/auth; HttpOnly; SameSite=Lax; Max-Age=600; Secure"), "{set}");
    let cookie = set.split(';').next().unwrap().to_string();
    let p = Pending::from_cookie(cookie.strip_prefix("ow_state=").unwrap()).unwrap();
    (q, p, cookie)
}

/// `/auth/callback?<query>` with these cookies.
async fn callback(t: &T, query: &str, cookie: &str) -> axum::response::Response {
    t.send(Request::builder().uri(format!("/auth/callback?{query}")).header(header::COOKIE, cookie).body(Body::empty()).unwrap()).await
}

fn set_cookies(r: &axum::response::Response) -> Vec<String> {
    r.headers().get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_string()).collect()
}

/// The web app's links to OwnWing go through the server, which knows its address.
#[tokio::test(flavor = "multi_thread")]
async fn account_and_sign_out_lead_to_ownwing_id() {
    let (t, _) = T::signing_in().await;
    let r = t.send(Request::builder().uri("/auth/account").body(Body::empty()).unwrap()).await;
    assert_eq!((r.status().as_u16(), r.headers()[header::LOCATION].to_str().unwrap()), (302, "https://ownwing.ownwing.localhost/account"));
    let r = t.send(Request::builder().uri("/auth/apps").body(Body::empty()).unwrap()).await;
    assert_eq!((r.status().as_u16(), r.headers()[header::LOCATION].to_str().unwrap()), (302, "https://ownwing.ownwing.localhost/"));
    let r = t.send(Request::builder().uri("/auth/logout").body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 302);
    assert_eq!(
        r.headers()[header::LOCATION],
        "https://ownwing.ownwing.localhost/oauth/logout?client_id=files&post_logout_redirect_uri=https%3A%2F%2Ffiles.ownwing.localhost&state=signedout"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn login_asks_for_a_code_with_pkce() {
    let (t, _) = T::signing_in().await;
    let (q, p, _) = login(&t, "/auth/login?next=%2Fdrive%2F1").await;
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["client_id"], "files");
    assert_eq!(q["redirect_uri"], "https%3A%2F%2Ffiles.ownwing.localhost%2Fauth%2Fcallback");
    assert_eq!(q["scope"], "openid%20profile");
    assert_eq!(q["code_challenge_method"], "S256");
    // the state and nonce are this browser's; the challenge is its verifier's SHA-256
    assert_eq!((q["state"].as_str(), q["nonce"].as_str()), (p.state.as_str(), p.nonce.as_str()));
    assert_ne!(p.state, p.nonce);
    assert!((43..=128).contains(&p.verifier.len()));
    assert_eq!(q["code_challenge"], base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(p.verifier.as_bytes())));
    assert!(!q.contains_key("prompt") && !q.contains_key("max_age"));
    assert_eq!(p.next, "/drive/1");
    // a fresh sign-in passes prompt and max_age through; unknown values don't
    let (q, _, _) = login(&t, "/auth/login?prompt=login&max_age=60").await;
    assert_eq!((q["prompt"].as_str(), q["max_age"].as_str()), ("login", "60"));
    let (q, _, _) = login(&t, "/auth/login?prompt=select_account&max_age=soon").await;
    assert!(!q.contains_key("prompt") && !q.contains_key("max_age"));
}

#[tokio::test(flavor = "multi_thread")]
async fn callback_refuses_what_is_not_this_sign_in() {
    let (t, fake) = T::signing_in().await;
    let now = crate::session::now();
    let (q, p, cookie) = login(&t, "/auth/login?next=%2Fdrive%2F1").await;
    let state = q["state"].clone();
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files", &p.nonce, now));
    // no cookie, an older cookie, a wrong state, a wrong or missing issuer: refused before any code is spent
    for (query, c) in [
        (format!("code={code}&state={state}&iss={ISS}"), "x=y".to_string()),
        (format!("code={code}&state={state}&iss={ISS}"), "ow_state=v2state.Lw".to_string()),
        (format!("code={code}&state=someone-elses&iss={ISS}"), cookie.clone()),
        (format!("code={code}&state={state}&iss=https%3A%2F%2Fevil.example"), cookie.clone()),
        (format!("code={code}&state={state}"), cookie.clone()),
    ] {
        let r = callback(&t, &query, &c).await;
        assert_eq!(r.status(), 400, "{query} {c}");
        assert!(set_cookies(&r).iter().any(|c| c.starts_with("ow_state=;") && c.contains("Max-Age=0")), "the state is cleared");
    }
    assert!(fake.forms.lock().unwrap().is_empty(), "no code went to OwnWing");
    // OwnWing's errors: shown, or (login_required and the like) a sign-in for real
    assert_eq!(callback(&t, &format!("error=access_denied&state={state}&iss={ISS}"), &cookie).await.status(), 403);
    assert_eq!(callback(&t, &format!("error=invalid_request&error_description=x&state={state}&iss={ISS}"), &cookie).await.status(), 400);
    for e in ["login_required", "consent_required", "interaction_required"] {
        let r = callback(&t, &format!("error={e}&state={state}&iss={ISS}"), &cookie).await;
        assert_eq!((r.status(), r.headers()[header::LOCATION].to_str().unwrap()), (StatusCode::FOUND, "/auth/login?next=%2Fdrive%2F1"), "{e}");
    }
    assert_eq!(callback(&t, &format!("error=login_required&state=other&iss={ISS}"), &cookie).await.status(), 400, "not ours to act on");
    // an ID token with another nonce (another browser's sign-in) is refused
    let (q, _, cookie) = login(&t, "/auth/login").await;
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files", "another-browsers-nonce", now));
    let r = callback(&t, &format!("code={code}&state={}&iss={ISS}", q["state"]), &cookie).await;
    assert_eq!(r.status(), 401);
    assert!(!set_cookies(&r).iter().any(|c| c.starts_with("files_session=")));
    // a verifier that isn't the one the challenge was made from: OwnWing refuses the code
    let (q, p, _) = login(&t, "/auth/login").await;
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files", &p.nonce, now));
    let forged = Pending { verifier: "x".repeat(64), ..p };
    assert_eq!(callback(&t, &format!("code={code}&state={}&iss={ISS}", q["state"]), &format!("ow_state={}", forged.cookie_value())).await.status(), 401);
    assert_eq!(t.app.sessions.count_for_test(SARA), 0, "nobody signed in");
    // OwnWing out of reach
    let off = T::serving(|_| {}, |i| i.ownwing_id().with_token_url("http://127.0.0.1:9/oauth/token"));
    let (q, _, cookie) = login(&off, "/auth/login").await;
    assert_eq!(callback(&off, &format!("code=hac_x&state={}&iss={ISS}", q["state"]), &cookie).await.status(), 502);
    // a HEAD never spends a code
    let r = t.send(Request::builder().method("HEAD").uri("/auth/callback?code=x&state=y").body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 405);
}

/// A person in a browser who lands on a refused sign-in gets OwnWing's page; the phone and fetch
/// the same status with the JSON.
#[tokio::test(flavor = "multi_thread")]
async fn a_browser_gets_a_page_and_the_api_its_json() {
    let (t, _fake) = T::signing_in().await;
    let ask = |accept: Option<&str>| {
        let mut b = Request::builder().uri(format!("/auth/callback?code=x&state=y&iss={ISS}"));
        if let Some(a) = accept {
            b = b.header(header::ACCEPT, a);
        }
        b.body(Body::empty()).unwrap()
    };
    let r = t.send(ask(Some("text/html,application/xhtml+xml,*/*;q=0.8"))).await;
    assert_eq!((r.status(), r.headers()[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::BAD_REQUEST, "text/html; charset=utf-8"));
    assert!(set_cookies(&r).iter().any(|c| c.starts_with("ow_state=;")), "the state is still cleared");
    let body = String::from_utf8(axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
    assert!(body.contains("This sign-in expired") && body.contains(r#"href="/auth/login?next=%2F""#), "{body}");
    for accept in [None, Some("*/*"), Some("application/json")] {
        let r = t.send(ask(accept)).await;
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        assert!(r.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("application/json"), "{accept:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_through_ownwing_id_and_revoke() {
    let (t, fake) = T::signing_in().await;
    let (q, p, cookie) = login(&t, "/auth/login?next=/drive/1").await;
    let now = crate::session::now();
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files share shared", &p.nonce, now));
    let query = format!("code={code}&state={}&iss={ISS}", q["state"]);
    let r = callback(&t, &query, &cookie).await;
    assert_eq!(r.status(), 302);
    assert_eq!(r.headers()[header::LOCATION], "/drive/1");
    let set = set_cookies(&r);
    let session = set.iter().find(|c| c.starts_with("files_session=")).unwrap();
    assert!(session.contains("HttpOnly") && session.contains("Secure") && session.contains("SameSite=Lax"));
    assert!(session.contains(&format!("Max-Age={}", crate::session::SESSION_SECS)), "the cookie lasts as long as the session: {session}");
    assert!(set.iter().any(|c| c.starts_with("ow_state=;") && c.contains("Max-Age=0")), "{set:?}");
    // the code went server to server, with the verifier, as a public client (no secret)
    let form = fake.forms.lock().unwrap()[0].clone();
    assert_eq!((form["grant_type"].as_str(), form["code"].as_str(), form["redirect_uri"].as_str()), ("authorization_code", code.as_str(), REDIRECT));
    assert_eq!((form["code_verifier"].as_str(), form["client_id"].as_str()), (p.verifier.as_str(), "files"));
    assert!(!form.contains_key("client_secret"));
    let sid = session.split(';').next().unwrap().split_once('=').unwrap().1.to_string();
    let (s, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(s, 200, "{me}");
    assert_eq!(me["person"]["username"], "sara");
    assert_eq!(me["theme"], "system", "a token without a theme is the system's");
    assert!(me.get("sessions").is_none(), "Files keeps no list of sessions: that is OwnWing's");
    assert!(t.files("sara").is_dir(), "her drive is made at her first visit");
    // the same answer twice: the code is spent at OwnWing
    assert_eq!(callback(&t, &query, &cookie).await.status(), 401);
    let event = |ev: String| t.send(Request::builder().method("POST").uri("/auth/events").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({ "token": ev }).to_string())).unwrap());
    // her light or dark: from OwnWing's prefs event, for every session of hers
    assert_eq!(event(t.issuer.event_of(SARA, "prefs", Some("dark"), now)).await.status(), 200);
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(me["theme"], "dark");
    // an event Files doesn't know is ignored: never a revoke
    assert_eq!(event(t.issuer.event_of(SARA, "hello", None, now)).await.status(), 200);
    let (s, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!((s, me["theme"].as_str()), (StatusCode::OK, Some("dark")));
    // a forged event is refused
    assert_eq!(event(TestIssuer::other().event_of(SARA, "prefs", Some("light"), now)).await.status(), 401);
    // a new sign-in on another browser takes the token's theme, for every session of hers
    let other = t.sara();
    let (q2, p2, cookie2) = login(&t, "/auth/login").await;
    let code2 = fake.approve(&q2["code_challenge"], t.issuer.token_with_theme(SARA, "sara", "files share shared", &p2.nonce, "light", now));
    let r = callback(&t, &format!("code={code2}&state={}&iss={ISS}", q2["state"]), &format!("{cookie2}; files_session={other}")).await;
    assert_eq!(r.status(), 302);
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(me["theme"], "light");
    // that browser's day-old session was replaced, not kept beside the new one
    let (s, _) = t.call("GET", "/api/me", &other, None).await;
    assert_eq!(s, 401, "the session a sign-in came with ends");
    assert_eq!(t.app.sessions.count_for_test(SARA), 2, "one session per browser: {sid} and the new one");
    // OwnWing revokes Sara: her sessions end at once
    assert_eq!(event(t.issuer.event(SARA, now)).await.status(), 200);
    let (s, _) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(s, 401);
    // a session ends after a day: OwnWing vouches for the person again
    let old = t.owner();
    t.app.sessions.age_for_test(&old, crate::session::SESSION_SECS + 10);
    let (s, v) = t.call("GET", "/api/me", &old, None).await;
    assert_eq!(s, 401, "{v}");
}

#[tokio::test(flavor = "multi_thread")]
async fn thumbnails_from_the_real_tools() {
    if std::process::Command::new("vipsthumbnail").arg("--help").output().is_err() {
        eprintln!("vipsthumbnail missing: skipped (run in scripts/dev.sh)");
        return;
    }
    let t = T::new();
    let owner = t.owner();
    let dir = t.root.join("gen");
    std::fs::create_dir_all(&dir).unwrap();
    // a picture, a PDF and a video made by the tools themselves
    assert!(std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=1200x800:rate=1", "-frames:v", "1"]).arg(dir.join("p.jpg")).status().unwrap().success());
    assert!(std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=10", "-t", "2", "-pix_fmt", "yuv420p"]).arg(dir.join("v.mp4")).status().unwrap().success());
    let pdf = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj 2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj 3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 400]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";
    // the other picture formats, by libvips (HEIC through libheif) and ffmpeg (BMP)
    let p = dir.join("p.jpg");
    for (to, args) in [("p.png", vec!["copy"]), ("p.webp", vec!["copy"]), ("p.gif", vec!["copy"]), ("p.heic", vec!["heifsave"])] {
        assert!(std::process::Command::new("vips").args(&args).arg(&p).arg(dir.join(to)).status().unwrap().success(), "{to}");
    }
    assert!(std::process::Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&p).arg(dir.join("p.bmp")).status().unwrap().success());
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    for (name, data) in [
        ("photo.jpg", read("p.jpg")),
        ("photo.png", read("p.png")),
        ("photo.webp", read("p.webp")),
        ("anim.gif", read("p.gif")),
        ("IMG_1.heic", read("p.heic")),
        ("scan.bmp", read("p.bmp")),
        ("clip.mp4", read("v.mp4")),
        ("doc.pdf", pdf.to_vec()),
    ] {
        let n = t.put(&owner, 1, name, &data, json!({})).await;
        assert_eq!(n["thumb"], true, "{name}");
        let (s, h, b) = t.bytes(&format!("/t/{}/s", n["id"]), &owner, None).await;
        if name == "doc.pdf" && s == 404 {
            eprintln!("this libvips can't read PDFs: the PDF thumbnail is skipped");
            continue;
        }
        assert_eq!(s, 200, "{name}");
        assert_eq!(h["content-type"], "image/webp");
        assert_eq!(&b[8..12], b"WEBP", "{name}");
    }
    // audit 2026-11-30: no risky decoder behind a picture's name: SVG (librsvg), ImageMagick's
    // MVG and text coders, or a PDF that isn't one
    for (name, data) in [
        ("svg.jpg", &b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10'/></svg>"[..]),
        ("mvg.jpg", &b"push graphic-context\nviewbox 0 0 64 48\nfill 'red'\nrectangle 0 0 10 10\npop graphic-context\n"[..]),
        ("text.png", &b"text:/etc/passwd"[..]),
        ("svg.pdf", &b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'/>"[..]),
    ] {
        let n = t.put(&owner, 1, name, data, json!({})).await;
        let (s, _, _) = t.bytes(&format!("/t/{}/s", n["id"]), &owner, None).await;
        assert_eq!(s, 404, "{name} was decoded");
    }
    // a file without thumbnails says so
    let f = t.put(&owner, 1, "a.txt", b"x", json!({})).await;
    let (s, _, _) = t.bytes(&format!("/t/{}/s", f["id"]), &owner, None).await;
    assert_eq!(s, 404);
}

fn space_of(t: &T, sub: &str, usr: &str) -> Arc<crate::space::Space> {
    t.app.space(&Person { sub: sub.into(), username: usr.into(), name: usr.into(), scopes: vec![] }).unwrap()
}

async fn full_scan(space: Arc<crate::space::Space>) {
    tokio::task::spawn_blocking(move || crate::scan::full(&space).unwrap()).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn my_drive_is_the_home_folder() {
    let t = T::new();
    let owner = t.owner();
    assert!(t.names(&owner, "root").await.is_empty());
    let home = t.files("alex");
    assert_eq!(home, t.root.join("users/alex"));
    assert!(home.join(".files/trash").is_dir() && !home.join("Files").exists(), "no Files level any more");
    // the NAS's and Files' own folders at the top are never shown, scanned or zipped
    for d in [".config", "#recycle", "@eaDir", ".snapshots"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
        std::fs::write(home.join(d).join("inside.txt"), b"SYSTEM-STUFF").unwrap();
    }
    std::fs::write(home.join(".bashrc"), b"SYSTEM-STUFF").unwrap();
    std::fs::create_dir(home.join("Documents")).unwrap();
    std::fs::write(home.join("Documents/.env"), b"KEY=1").unwrap();
    std::fs::write(home.join("Documents/#notes.txt"), b"a note").unwrap();
    // (a change Files makes right after an outside one would hide it until the full scan)
    assert_eq!(t.names(&owner, "root").await, ["Documents"]);
    let trashed = t.put(&owner, 1, "old.txt", b"TRASHED-BYTES", json!({})).await;
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [trashed["id"]] }))).await;
    assert_eq!(t.names(&owner, "root").await, ["Documents"]);
    full_scan(space_of(&t, "owner", "alex")).await;
    assert_eq!(t.names(&owner, "root").await, ["Documents"]);
    let (_, d) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    let docs = d["items"][0]["id"].as_i64().unwrap();
    // below the top, dotfiles are ordinary files
    let mut inside = t.names(&owner, &docs.to_string()).await;
    inside.sort();
    assert_eq!(inside, ["#notes.txt", ".env"]);
    let (_, v) = t.call("GET", "/api/search?q=inside", &owner, None).await;
    assert!(v["items"].as_array().unwrap().is_empty(), "{v}");
    let (_, _, zip) = t.bytes("/api/zip?ids=root", &owner, None).await;
    let text = String::from_utf8_lossy(&zip);
    assert!(!text.contains("SYSTEM-STUFF") && !text.contains("TRASHED-BYTES") && text.contains("KEY=1"));
    // and nothing can be made, renamed or moved to a hidden name at the top
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": ".secret" }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "dirs": ["#recycle", "x"] }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "name": ".files", "size": 1 }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "dirs": [".files", "trash"], "name": "x", "size": 1 }))).await;
    assert_eq!(s, 400);
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{docs}"), &owner, Some(json!({ "name": ".hidden" }))).await;
    assert_eq!(s, 400);
    let env = t.call("GET", &format!("/api/nodes/{docs}/children"), &owner, None).await.1["items"].as_array().unwrap().iter().find(|n| n["name"] == ".env").unwrap()["id"].clone();
    let (s, _) = t.call("POST", "/api/nodes/move", &owner, Some(json!({ "ids": [env], "parent": 1 }))).await;
    assert_eq!(s, 400);
    // a dotfile is fine inside a folder
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": docs, "name": ".git" }))).await;
    assert_eq!(s, 200);
    assert!(home.join(".files").is_dir() && home.join(".config/inside.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_index_from_the_files_folder_days_keeps_its_items() {
    // until 2026-11-30 My Drive was <username>/Files; the owner's folders then moved up a level
    let t = T::new();
    let home = t.root.join("users/alex");
    std::fs::create_dir_all(home.join("Files/Documents")).unwrap();
    std::fs::write(home.join("Files/Documents/tax.pdf"), b"%PDF").unwrap();
    let cfg = Config::scratch(&t.root);
    let (docs, tax) = {
        let s = crate::space::Space::open(&cfg, "owner", "alex").unwrap();
        let c = s.db.lock().unwrap();
        // the index as the old layout left it: the root is Files, Documents starred inside it
        let ino = |p: &str| std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(home.join(p)).unwrap()) as i64;
        c.execute("DELETE FROM node", []).unwrap();
        c.execute("INSERT INTO node(id, parent, name, fold, folder, added, inode) VALUES(1, NULL, '', '', 1, 0, ?1)", [ino("Files")]).unwrap();
        c.execute("INSERT INTO node(id, parent, name, fold, folder, added, inode, starred) VALUES(7, 1, 'Documents', 'documents', 1, 0, ?1, 1)", [ino("Files/Documents")]).unwrap();
        c.execute("INSERT INTO node(id, parent, name, fold, folder, size, added, inode, starred) VALUES(8, 7, 'tax.pdf', 'tax.pdf', 0, 4, 0, ?1, 1)", [ino("Files/Documents/tax.pdf")]).unwrap();
        (7, 8)
    };
    std::fs::rename(home.join("Files/Documents"), home.join("Documents")).unwrap();
    std::fs::remove_dir(home.join("Files")).unwrap();
    let owner = t.owner();
    assert_eq!(t.names(&owner, "root").await, ["Documents"]);
    let (_, st) = t.call("GET", "/api/starred", &owner, None).await;
    let ids: Vec<i64> = st["items"].as_array().unwrap().iter().map(|n| n["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, [docs, tax], "ids and stars survive");
    let (_, _, b) = t.bytes(&format!("/api/files/{tax}"), &owner, None).await;
    assert_eq!(b, b"%PDF");
}

#[tokio::test(flavor = "multi_thread")]
async fn app_folders_from_the_environment_and_photos() {
    // an extension that names its files by path (read-only here), one that doesn't, and a bad entry
    let t = T::with(|cfg| cfg.app_folders = crate::names::AppFolders::parse("sample-notes=Sample Notes:ro,pomodoro=Pomodoro,Bad Entry").0);
    let (owner, sara) = (t.owner(), t.sara());
    t.names(&owner, "root").await;
    let home = t.files("alex");
    // what the apps keep in the owner's folder, made outside Files
    std::fs::create_dir_all(home.join("Sample Notes/Documents/2026")).unwrap();
    std::fs::create_dir_all(home.join("Sample Notes/Inbox")).unwrap();
    std::fs::write(home.join("Sample Notes/Documents/2026/invoice.pdf"), b"%PDF-invoice").unwrap();
    std::fs::create_dir_all(home.join("Pomodoro")).unwrap();
    std::fs::write(home.join("Pomodoro/saved.txt"), b"link").unwrap();
    std::fs::create_dir_all(home.join("Photos/2026")).unwrap();
    std::fs::write(home.join("Photos/2026/IMG_1.jpg"), b"jpeg").unwrap();
    assert_eq!(t.names(&owner, "root").await.len(), 3);
    let mine = t.put(&owner, 1, "mine.txt", b"mine", json!({})).await;
    let (_, root) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    let item = |name: &str| root["items"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap().clone();
    let (notes, photos, pomodoro) = (item("Sample Notes"), item("Photos"), item("Pomodoro"));
    assert_eq!((notes["app"].as_str(), notes["readonly"].as_bool()), (Some("sample-notes"), Some(true)));
    assert_eq!((pomodoro["app"].as_str(), pomodoro["readonly"].as_bool()), (Some("pomodoro"), None));
    assert_eq!((photos["app"].as_str(), photos["readonly"].as_bool()), (Some("photos"), None));
    assert!(item("mine.txt")["app"].is_null());
    let fid = notes["id"].as_i64().unwrap();
    let (_, docs) = t.call("GET", &format!("/api/nodes/{fid}/children"), &owner, None).await;
    assert_eq!(docs["folder"]["readonly"], true);
    let docs_id = docs["items"].as_array().unwrap().iter().find(|n| n["name"] == "Documents").unwrap()["id"].as_i64().unwrap();
    let inbox_id = docs["items"].as_array().unwrap().iter().find(|n| n["name"] == "Inbox").unwrap()["id"].as_i64().unwrap();
    let (_, y) = t.call("GET", &format!("/api/nodes/{docs_id}/children"), &owner, None).await;
    let (_, inv) = t.call("GET", &format!("/api/nodes/{}/children", y["items"][0]["id"]), &owner, None).await;
    let inv = inv["items"][0].clone();
    assert_eq!((inv["name"].as_str(), inv["readonly"].as_bool(), inv["app"].as_str()), (Some("invoice.pdf"), Some(true), Some("sample-notes")));
    let (_, sr) = t.call("GET", "/api/search?q=invoice", &owner, None).await;
    assert_eq!(sr["items"][0]["readonly"], true);

    // reading is fine: open, download, zip, star, copy out
    let (s, _, b) = t.bytes(&format!("/api/files/{}?download=1", inv["id"]), &owner, None).await;
    assert_eq!((s.as_u16(), b.as_slice()), (200, b"%PDF-invoice".as_slice()));
    let (s, _, _) = t.bytes(&format!("/api/zip?ids={fid}"), &owner, None).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", inv["id"]), &owner, Some(json!({ "starred": true }))).await;
    assert_eq!(s, 200);
    let (s, c) = t.call("POST", "/api/nodes/copy", &owner, Some(json!({ "ids": [inv["id"]], "parent": 1 }))).await;
    assert_eq!(s, 200, "{c}");
    assert_eq!(c["items"][0]["readonly"], Value::Null);

    // changing is refused, whatever the way in
    let refused: Vec<(&str, String, Value)> = vec![
        ("POST", "/api/nodes".into(), json!({ "parent": fid, "name": "New" })),
        ("POST", "/api/nodes".into(), json!({ "parent": inbox_id, "dirs": ["a", "b"] })),
        ("POST", "/api/uploads".into(), json!({ "parent": inbox_id, "name": "drop.pdf", "size": 3 })),
        ("PATCH", format!("/api/nodes/{}", inv["id"]), json!({ "name": "renamed.pdf" })),
        ("PATCH", format!("/api/nodes/{fid}"), json!({ "name": "Money" })),
        ("PATCH", format!("/api/nodes/{docs_id}"), json!({ "name": "Docs" })),
        ("POST", "/api/nodes/trash".into(), json!({ "ids": [inv["id"]] })),
        ("POST", "/api/nodes/trash".into(), json!({ "ids": [fid] })),
        ("POST", "/api/nodes/move".into(), json!({ "ids": [inv["id"]], "parent": 1 })),
        ("POST", "/api/nodes/move".into(), json!({ "ids": [fid], "parent": photos["id"] })),
        ("POST", "/api/nodes/move".into(), json!({ "ids": [mine["id"]], "parent": inbox_id })),
        ("POST", "/api/nodes/copy".into(), json!({ "ids": [mine["id"]], "parent": docs_id })),
    ];
    for (m, uri, body) in refused {
        let (s, v) = t.call(m, &uri, &owner, Some(body.clone())).await;
        assert_eq!(s, 403, "{m} {uri} {body}: {v}");
    }
    // nor can a new folder take an app folder's name at the top, whatever the case
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": 1, "dirs": ["sample notes"], "name": "x.pdf", "size": 1 }))).await;
    assert_eq!(s, 409);
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", mine["id"]), &owner, Some(json!({ "name": "SAMPLE NOTES" }))).await;
    assert_eq!(s, 409);
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", mine["id"]), &owner, Some(json!({ "name": "pomodoro" }))).await;
    assert_eq!(s, 409);
    let (s, v) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Bad Entry" }))).await;
    assert_eq!(s, 200, "an entry left out keeps nothing: {v}");
    assert!(home.join("Sample Notes/Documents/2026/invoice.pdf").exists() && std::fs::read_dir(home.join("Sample Notes/Inbox")).unwrap().count() == 0);
    assert_eq!(std::fs::read_dir(home.join("Sample Notes")).unwrap().count(), 2);

    // an app folder that isn't read-only: free inside, but it keeps its name and place
    let (_, l) = t.call("GET", &format!("/api/nodes/{}/children", pomodoro["id"]), &owner, None).await;
    let saved = l["items"][0].clone();
    assert_eq!((saved["app"].as_str(), saved["readonly"].as_bool()), (Some("pomodoro"), None));
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", saved["id"]), &owner, Some(json!({ "name": "kept.txt" }))).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": pomodoro["id"], "name": "Later" }))).await;
    assert_eq!(s, 200);
    for (m, uri, body) in [
        ("PATCH", format!("/api/nodes/{}", pomodoro["id"]), json!({ "name": "Bookmarks" })),
        ("POST", "/api/nodes/trash".into(), json!({ "ids": [pomodoro["id"]] })),
        ("POST", "/api/nodes/move".into(), json!({ "ids": [pomodoro["id"]], "parent": photos["id"] })),
    ] {
        let (s, v) = t.call(m, &uri, &owner, Some(body.clone())).await;
        assert_eq!(s, 403, "{m} {uri} {body}: {v}");
    }
    assert!(home.join("Pomodoro/kept.txt").exists() && home.join("Pomodoro/Later").is_dir());

    // Photos stays fully usable, but the folder itself keeps its name and place (Photos reads it)
    let (_, p) = t.call("GET", &format!("/api/nodes/{}/children", photos["id"]), &owner, None).await;
    let (_, p26) = t.call("GET", &format!("/api/nodes/{}/children", p["items"][0]["id"]), &owner, None).await;
    let img = p26["items"][0].clone();
    assert_eq!((img["app"].as_str(), img["readonly"].as_bool()), (Some("photos"), None));
    let (s, _) = t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [img["id"]] }))).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("POST", "/api/trash/restore", &owner, Some(json!({ "ids": [img["id"]] }))).await;
    assert_eq!(s, 200);
    assert!(home.join("Photos/2026/IMG_1.jpg").exists());
    for body in [json!({ "name": "Pictures" })] {
        let (s, _) = t.call("PATCH", &format!("/api/nodes/{}", photos["id"]), &owner, Some(body)).await;
        assert_eq!(s, 403);
    }
    let (s, _) = t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [photos["id"]] }))).await;
    assert_eq!(s, 403);
    let (s, _) = t.call("POST", "/api/nodes", &owner, Some(json!({ "parent": photos["id"], "name": "2027" }))).await;
    assert_eq!(s, 200);

    // the same rule holds for every person, and an item trashed before its folder became
    // a read-only app folder goes back to My Drive, never into it
    let (_, notes) = t.call("POST", "/api/nodes", &sara, Some(json!({ "name": "Notes" }))).await;
    let n = t.put(&sara, notes["node"]["id"].as_i64().unwrap(), "n.txt", b"sara", json!({})).await;
    t.call("POST", "/api/nodes/trash", &sara, Some(json!({ "ids": [n["id"]] }))).await;
    std::fs::rename(t.files("sara").join("Notes"), t.files("sara").join("Sample Notes")).unwrap();
    full_scan(space_of(&t, SARA, "sara")).await;
    let (s, r) = t.call("POST", "/api/trash/restore", &sara, Some(json!({ "ids": [n["id"]] }))).await;
    assert_eq!((s.as_u16(), r["items"][0]["parent"].as_i64()), (200, Some(1)), "{r}");
    assert!(t.files("sara").join("n.txt").exists() && !t.files("sara").join("Sample Notes/n.txt").exists());
    let (_, sr) = t.call("GET", "/api/search?q=invoice", &sara, None).await;
    assert!(sr["items"].as_array().unwrap().is_empty(), "Sara never sees the owner's app folder");
    let (_, sroot) = t.call("GET", "/api/nodes/root/children", &sara, None).await;
    let sf = sroot["items"].as_array().unwrap().iter().find(|n| n["name"] == "Sample Notes").unwrap().clone();
    assert_eq!(sf["readonly"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_files_folder_is_refused() {
    // audit 2026-11-30: `.files` was opened by path, so a link there reached another person's trash
    let t = T::new();
    let (owner, sara) = (t.owner(), t.sara());
    let f = t.put(&owner, 1, "private.txt", b"ALEX-TRASHED", json!({})).await;
    let id = f["id"].as_i64().unwrap();
    let (s, v) = t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [id] }))).await;
    assert_eq!(s, 200, "{v}");
    let his = t.files("alex").join(format!(".files/trash/{id}"));
    assert!(his.exists());
    // before Sara's space is opened, her `.files` becomes a link to his (made over SSH or SMB)
    std::fs::create_dir_all(t.files("sara")).unwrap();
    std::os::unix::fs::symlink("../alex/.files", t.files("sara").join(".files")).unwrap();
    let (s, v) = t.call("GET", "/api/me", &sara, None).await;
    assert_eq!(s, 409, "{v}");
    assert!(v["error"].as_str().unwrap().contains(".files"), "{v}");
    let (s, _, body) = t.bytes(&format!("/api/files/{id}"), &sara, None).await;
    assert_ne!(s, 200);
    assert!(!String::from_utf8_lossy(&body).contains("ALEX-TRASHED"));
    let (s, _, body) = t.bytes(&format!("/api/zip?ids={id}"), &sara, None).await;
    assert_ne!(s, 200);
    assert!(!String::from_utf8_lossy(&body).contains("ALEX-TRASHED"));
    let (s, _) = t.call("POST", "/api/trash/restore", &sara, Some(json!({ "ids": [id] }))).await;
    assert_ne!(s, 200);
    let (s, _) = t.call("DELETE", &format!("/api/trash/{id}"), &sara, None).await;
    assert_ne!(s, 200);
    let (s, _) = t.call("DELETE", "/api/trash", &sara, None).await;
    assert_ne!(s, 200);
    assert_eq!(std::fs::read(&his).unwrap(), b"ALEX-TRASHED", "his trash is untouched");
    assert!(!t.files("alex").join(".files/uploads").read_dir().unwrap().any(|_| true), "nothing of hers was made in his folder");

    // a link one level down (`trash` or `uploads` in a real `.files`) is refused the same way
    let cfg = Config::scratch(&t.root);
    std::fs::remove_file(t.files("sara").join(".files")).unwrap();
    std::fs::create_dir_all(t.files("sara").join(".files")).unwrap();
    std::os::unix::fs::symlink("../../alex/.files/trash", t.files("sara").join(".files/trash")).unwrap();
    assert!(crate::space::Space::open(&cfg, SARA, "sara").is_err(), "a linked trash");
    std::fs::remove_file(t.files("sara").join(".files/trash")).unwrap();
    std::os::unix::fs::symlink("../../alex/.files/uploads", t.files("sara").join(".files/uploads")).unwrap();
    assert!(crate::space::Space::open(&cfg, SARA, "sara").is_err(), "linked uploads");
    // and a person's folder that is itself a link
    std::fs::remove_dir_all(t.files("sara")).unwrap();
    std::os::unix::fs::symlink("alex", t.files("sara")).unwrap();
    assert!(crate::space::Space::open(&cfg, SARA, "sara").is_err(), "a linked home folder");
    assert!(his.exists());

    // with real folders, her space opens, its folders made (0750) beneath her own
    std::fs::remove_file(t.files("sara")).unwrap();
    let (s, v) = t.call("GET", "/api/me", &sara, None).await;
    assert_eq!(s, 200, "{v}");
    for d in ["", ".files", ".files/trash", ".files/uploads"] {
        let m = std::fs::symlink_metadata(t.files("sara").join(d)).unwrap();
        assert!(m.is_dir(), "{d}");
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o777, 0o750, "{d}");
    }
    let (s, _, _) = t.bytes(&format!("/api/files/{id}"), &sara, None).await;
    assert_eq!(s, 404, "ids are hers alone");
}

#[tokio::test(flavor = "multi_thread")]
async fn zips_are_bounded() {
    let t = T::with(|c| c.zip = crate::serve::ZipLimits { items: 6, bytes: 1000 });
    let owner = t.owner();
    let (_, d) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "big" }))).await;
    let big = d["node"]["id"].as_i64().unwrap();
    for i in 0..6 {
        t.put(&owner, big, &format!("f{i}.txt"), b"0123456789", json!({})).await;
    }
    let small = t.put(&owner, 1, "small.txt", b"small", json!({})).await["id"].as_i64().unwrap();
    // the same id many times is one item (it used to be the whole drive once per copy)
    let many = vec![small.to_string(); 500].join(",");
    let (s, _, zip) = t.bytes(&format!("/api/zip?ids={many}"), &owner, None).await;
    assert_eq!(s, 200);
    let z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    assert_eq!(z.len(), 1);
    // My Drive only on its own: with anything else (itself again included, once deduplicated)
    let (s, v) = t.call("GET", &format!("/api/zip?ids=root,{small}"), &owner, None).await;
    assert_eq!(s, 400, "{v}");
    let (s, v) = t.call("GET", &format!("/api/zip?ids=1,root,{small}"), &owner, None).await;
    assert_eq!(s, 400, "{v}");
    // over the limits (7 files and folders): a 413 with a sentence, before anything is sent
    let (s, v) = t.call("GET", &format!("/api/zip?ids={big}"), &owner, None).await;
    assert_eq!(s, 413, "{v}");
    assert!(v["error"].as_str().unwrap().contains("too much for one ZIP"), "{v}");
    let (s, _) = t.call("GET", &format!("/api/zip?ids={big}&check=1"), &owner, None).await;
    assert_eq!(s, 413, "the check answers what the download would");
    let (s, _) = t.call("GET", "/api/zip?ids=root,root,root", &owner, None).await;
    assert_eq!(s, 413, "My Drive is measured once, and is over too");
    // within them: check=1 measures without sending
    let (s, v) = t.call("GET", &format!("/api/zip?ids={small}&check=1"), &owner, None).await;
    assert_eq!((s, v), (StatusCode::OK, json!({ "items": 1, "bytes": 5 })));
    // bytes count too
    let t = T::with(|c| c.zip = crate::serve::ZipLimits { items: 100, bytes: 25 });
    let owner = t.owner();
    let a = t.put(&owner, 1, "a.bin", &[7u8; 20], json!({})).await["id"].as_i64().unwrap();
    let b = t.put(&owner, 1, "b.bin", &[7u8; 20], json!({})).await["id"].as_i64().unwrap();
    let (s, _, _) = t.bytes(&format!("/api/zip?ids={a}"), &owner, None).await;
    assert_eq!(s, 200);
    let (s, v) = t.call("GET", &format!("/api/zip?ids={a},{b}"), &owner, None).await;
    assert_eq!(s, 413, "{v}");
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_tokens_and_where_they_lead() {
    let (t, fake) = T::signing_in().await;
    let now = crate::session::now();
    let device = |payload: Value| {
        let tok = t.issuer.sign(payload);
        t.send(Request::builder().method("POST").uri("/api/auth/phone").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({ "token": tok }).to_string())).unwrap())
    };
    let base = |jti: &str| json!({"iss": "https://ownwing.ownwing.localhost", "sub": "owner", "aud": "files", "iat": now, "exp": now + 60, "jti": jti, "auth_time": now, "amr": ["device"], "usr": "alex", "scope": "files share links shared"});
    // a token without a scope, or without a username, is refused
    let mut no_scope = base("noscope");
    no_scope.as_object_mut().unwrap().remove("scope");
    assert_eq!(device(no_scope).await.status(), 401);
    let mut nousr = base("nousr");
    nousr.as_object_mut().unwrap().remove("usr");
    assert_ne!(device(nousr).await.status(), 200);
    // the phone's exchange replaces the session it sends (a day old), keeping the answer's shape
    let r = device(base("one")).await;
    assert_eq!(r.status(), 200);
    let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let first = v["token"].as_str().unwrap().to_string();
    assert_eq!(v["person"]["username"], "alex");
    let tok = t.issuer.sign(base("two"));
    let r = t
        .send(
            Request::builder()
                .method("POST")
                .uri("/api/auth/phone")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {first}"))
                .body(Body::from(json!({ "token": tok }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status(), 200);
    let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let second = v["token"].as_str().unwrap();
    assert_eq!(t.call("GET", "/api/me", &first, None).await.0, 401);
    assert_eq!(t.call("GET", "/api/me", second, None).await.0, 200);
    assert_eq!(t.app.sessions.count_for_test("owner"), 1);

    // `next` comes back whole (query included), and never leads off Files
    assert_eq!(sign_in_from(&t, &fake, "%2Fsearch%3Fq%3Da%2Bb%26type%3Dpdf").await, "/search?q=a+b&type=pdf");
    assert_eq!(sign_in_from(&t, &fake, "%2F%3Fsignedout").await, "/?signedout");
    assert_eq!(sign_in_from(&t, &fake, "%2F%2Fevil.example").await, "/");
    assert_eq!(sign_in_from(&t, &fake, "https%3A%2F%2Fevil.example").await, "/");
    // a state cookie whose `next` was changed is checked again on the way back
    let (q, p, _) = login(&t, "/auth/login").await;
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files", &p.nonce, now));
    let forged = Pending { next: "//evil.example".into(), ..p };
    let r = callback(&t, &format!("code={code}&state={}&iss={ISS}", q["state"]), &format!("ow_state={}", forged.cookie_value())).await;
    assert_eq!(r.headers()[header::LOCATION], "/");
}

/// Signs Sara in from `/auth/login?next=<next>` (already percent-encoded); answers where Files sends her.
async fn sign_in_from(t: &T, fake: &FakeTokens, next: &str) -> String {
    let (q, p, cookie) = login(t, &format!("/auth/login?next={next}")).await;
    let code = fake.approve(&q["code_challenge"], t.issuer.token(SARA, "sara", "files", &p.nonce, crate::session::now()));
    let r = callback(t, &format!("code={code}&state={}&iss={ISS}", q["state"]), &cookie).await;
    assert_eq!(r.status(), 302);
    r.headers()[header::LOCATION].to_str().unwrap().to_string()
}

/// The person's language: the token's `locale` claim at sign-in, `prefs` events afterwards; none = automatic.
#[tokio::test(flavor = "multi_thread")]
async fn the_persons_language_follows_ownwing_id() {
    let t = T::new();
    let p = Person { sub: SARA.into(), username: "sara".into(), name: "sara".into(), scopes: vec!["files".into()] };
    let sid = t.app.sessions.create(&p, None, None, crate::ownwing_id::locale_of(Some("fr-CA")), None).unwrap();
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(me["locale"], "fr", "the claim, as the tag OwnWing speaks");
    let event = |ev: String| t.send(Request::builder().method("POST").uri("/auth/events").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({ "token": ev }).to_string())).unwrap());
    let now = crate::session::now();
    assert_eq!(event(t.issuer.prefs_locale(SARA, "ar", now)).await.status(), 200);
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(me["locale"], "ar");
    // an event that doesn't say keeps it; "" is automatic
    assert_eq!(event(t.issuer.event_of(SARA, "prefs", Some("dark"), now)).await.status(), 200);
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert_eq!(me["locale"], "ar");
    assert_eq!(event(t.issuer.prefs_locale(SARA, "", now)).await.status(), 200);
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert!(me["locale"].is_null(), "{me}");
    // a token without the claim is automatic too
    let sid = t.app.sessions.create(&p, None, None, None, None).unwrap();
    let (_, me) = t.call("GET", "/api/me", &sid, None).await;
    assert!(me["locale"].is_null());
}

/// The server's own pages speak the person's language: the session's, else Accept-Language, else English.
#[tokio::test(flavor = "multi_thread")]
async fn the_error_page_speaks_the_persons_language() {
    let t = T::with(|c| {
        std::fs::create_dir_all(&c.locales).unwrap();
        std::fs::write(c.locales.join("fr.json"), r#"{"files.page.expired.title": "Cette connexion a expiré"}"#).unwrap();
    });
    let page = |lang: Option<&str>, cookie: Option<&str>| {
        let mut b = Request::builder().uri("/auth/callback?code=x&state=y").header(header::ACCEPT, "text/html");
        if let Some(l) = lang {
            b = b.header(header::ACCEPT_LANGUAGE, l);
        }
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let r = t.send(b.body(Body::empty()).unwrap());
        async move {
            let r = r.await;
            assert_eq!(r.status(), 400);
            String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
        }
    };
    let fr = page(Some("fr-CA,fr;q=0.9,en;q=0.5"), None).await;
    assert!(fr.contains(r#"<html lang="fr" dir="ltr">"#) && fr.contains("Cette connexion a expiré"), "{fr}");
    let ar = page(Some("ar"), None).await;
    assert!(ar.contains(r#"lang="en" dir="ltr""#) && ar.contains("This sign-in expired"), "no Arabic catalog: an English page, left to right");
    let en = page(None, None).await;
    assert!(en.contains(r#"lang="en" dir="ltr""#) && en.contains("This sign-in expired"));
    // the person's own language (their session's) comes before the browser's
    let p = Person { sub: SARA.into(), username: "sara".into(), name: "sara".into(), scopes: vec!["files".into()] };
    let sid = t.app.sessions.create(&p, None, None, Some("fr"), None).unwrap();
    let own = page(Some("de"), Some(&format!("files_session={sid}"))).await;
    assert!(own.contains(r#"lang="fr""#) && own.contains("Cette connexion a expiré"), "{own}");
}

/// A JSON error speaks the person's language too: their own, else Accept-Language, else English.
#[tokio::test(flavor = "multi_thread")]
async fn api_errors_speak_the_persons_language() {
    let t = T::with(|c| {
        std::fs::create_dir_all(&c.locales).unwrap();
        std::fs::write(
            c.locales.join("fr.json"),
            r#"{"files.err.give_it_a_name": "Donnez-lui un nom.", "files.err.name_taken_here": "Un élément nommé « {name} » est déjà ici."}"#,
        )
        .unwrap();
    });
    let sara = t.sara();
    let ask = |lang: Option<&'static str>, name: &'static str| {
        let mut b = Request::builder().method("POST").uri("/api/nodes").header(header::CONTENT_TYPE, "application/json").header("x-files", "1").header(header::COOKIE, format!("files_session={sara}"));
        if let Some(l) = lang {
            b = b.header(header::ACCEPT_LANGUAGE, l);
        }
        let r = t.send(b.body(Body::from(json!({ "name": name }).to_string())).unwrap());
        async move {
            let r = r.await;
            assert_eq!(r.status(), if name == "Taxes" { 409 } else { 400 });
            let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
            v["error"].as_str().unwrap().to_string()
        }
    };
    assert_eq!(ask(None, "  ").await, "Give it a name.");
    // the work runs on a blocking thread: the language goes along
    assert_eq!(ask(Some("fr-CA,fr;q=0.9,en;q=0.5"), "  ").await, "Donnez-lui un nom.");
    assert_eq!(ask(Some("de"), "  ").await, "Give it a name.", "no German catalog: the English shows");
    // a message with a value in it
    let (s, _) = t.call("POST", "/api/nodes", &sara, Some(json!({ "name": "Taxes" }))).await;
    assert_eq!(s, 200);
    assert_eq!(ask(Some("fr"), "Taxes").await, "Un élément nommé « Taxes » est déjà ici.");
    assert_eq!(ask(None, "Taxes").await, "Something named \"Taxes\" is already here.");
}

/// The search across the apps (packages/contracts/workspace § Search): with `limit`, the shared shape.
#[tokio::test(flavor = "multi_thread")]
async fn search_across_apps() {
    let t = T::new();
    let sara = t.sara();
    let (s, folder) = t.call("POST", "/api/nodes", &sara, Some(json!({ "name": "Taxes 2026" }))).await;
    assert_eq!(s, 200, "{folder}");
    let fid = folder["node"]["id"].as_i64().unwrap();
    let file = t.put(&sara, fid, "Lease 2026.pdf", b"%PDF-1.4 lease", json!({})).await;
    let id = file["id"].as_i64().unwrap();
    let (s, v) = t.call("GET", "/api/search?q=lease&limit=5", &sara, None).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["app"], "files");
    let hit = &v["items"][0];
    assert_eq!((hit["id"].as_str(), hit["title"].as_str(), hit["kind"].as_str()), (Some(id.to_string().as_str()), Some("Lease 2026.pdf"), Some("pdf")), "{v}");
    assert_eq!(hit["url"], format!("/drive/{fid}?open={id}"));
    assert_eq!(hit["subtitle"], "Taxes 2026");
    assert!(hit["date"].as_i64().is_some());
    let (_, v) = t.call("GET", "/api/search?q=taxes&limit=5", &sara, None).await;
    assert_eq!(v["items"][0]["url"], format!("/drive/{fid}"), "{v}");
    // an empty question finds nothing; the limit holds
    let (_, v) = t.call("GET", "/api/search?q=&limit=5", &sara, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 0);
    let (_, v) = t.call("GET", "/api/search?q=2026&limit=1", &sara, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1);
    // without `limit`, Files' own answer as before
    let (_, v) = t.call("GET", "/api/search?q=lease", &sara, None).await;
    assert!(v.get("app").is_none() && v["items"][0]["name"] == "Lease 2026.pdf", "{v}");
}

/// OwnWing's service calls (packages/contracts/workspace § A service call): usage, export, erase.
#[tokio::test(flavor = "multi_thread")]
async fn service_calls() {
    let t = T::new();
    let sara = t.sara();
    t.put(&sara, 1, "notes.txt", b"hello there", json!({})).await;
    std::fs::create_dir_all(t.files("sara").join("Photos")).unwrap();
    std::fs::write(t.files("sara").join("Photos/IMG_1.jpg"), vec![0u8; 5000]).unwrap();
    // her Vault (P3): in no listing, but in the export (her archive), then erased with her drive
    let (s, v) = t.call("POST", "/api/vault", &sara, Some(json!({}))).await;
    assert_eq!(s, 200, "{v}");
    let vault = v["node"]["name"].as_str().unwrap().to_string();
    std::fs::write(t.files("sara").join(&vault).join("diary.txt"), b"the hidden pelican").unwrap();
    // the scan knows it (so the search below could find it, were the Vault not left out)
    let space = space_of(&t, SARA, "sara");
    tokio::task::spawn_blocking(move || crate::vault::internal(|| crate::scan::full(&space).unwrap())).await.unwrap();
    let now = crate::session::now();
    let call = |method: &'static str, uri: &'static str, token: Option<String>| {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(tok) = token {
            b = b.header("x-ownwing-service", tok);
        }
        t.send(b.body(Body::empty()).unwrap())
    };
    async fn json_of(r: axum::response::Response) -> Value {
        serde_json::from_slice::<Value>(&r.into_body().collect().await.unwrap().to_bytes()).unwrap_or(Value::Null)
    }
    // only OwnWing, for this route's evt, once
    assert_eq!(call("GET", "/api/usage", None).await.status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(t.issuer.service(SARA, "erase", now))).await.status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(TestIssuer::other().service(SARA, "usage", now))).await.status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(t.issuer.service(SARA, "usage", now - 3600))).await.status(), 401);
    let tok = t.issuer.service(SARA, "usage", now);
    let r = call("GET", "/api/usage", Some(tok.clone())).await;
    assert_eq!(r.status(), 200);
    let u = json_of(r).await;
    // notes.txt and the Vault's diary (her storage counts the Vault); Photos' folder is Photos' to count
    assert_eq!((u["app"].as_str(), u["items"].as_i64()), (Some("files"), Some(2)), "{u}");
    let bytes = u["bytes"].as_u64().unwrap();
    assert!(bytes >= 11, "{u}");
    assert_eq!(call("GET", "/api/usage", Some(tok)).await.status(), 401, "a token is spent once");
    // the session cookie isn't a service credential
    let r = t.send(Request::builder().uri("/api/usage").header(header::COOKIE, format!("files_session={sara}")).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 401);
    // someone Files never saw
    let r = call("GET", "/api/usage", Some(t.issuer.service("u_zzzzzzzzzz", "usage", now))).await;
    assert_eq!(json_of(r).await["bytes"], 0);
    assert_eq!(call("POST", "/api/export", Some(t.issuer.service("u_zzzzzzzzzz", "export", now))).await.status(), 204);
    // the export: her drive as a ZIP, her Vault in it, without Photos' folder
    let r = call("POST", "/api/export", Some(t.issuer.service(SARA, "export", now))).await;
    assert_eq!(r.status(), 200);
    let zip = r.into_body().collect().await.unwrap().to_bytes().to_vec();
    let mut a = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let names: Vec<String> = (0..a.len()).map(|i| a.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.iter().any(|n| n == "notes.txt"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Photos") || n.starts_with(".files")), "{names:?}");
    // the Vault's files are in the archive, whole: the erase below takes the only other copy
    let diary = format!("{vault}/diary.txt");
    assert!(names.iter().any(|n| *n == diary), "the Vault is in the export: {names:?}");
    let mut text = String::new();
    std::io::Read::read_to_string(&mut a.by_name(&diary).unwrap(), &mut text).unwrap();
    assert_eq!(text, "the hidden pelican");
    // and still in no search or listing: only OwnWing's export reads it
    let (s, v) = t.call("GET", "/api/search?q=diary", &sara, None).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["items"], json!([]), "the Vault stays out of search");
    // the owner is never erased
    assert_eq!(call("POST", "/api/erase", Some(t.issuer.service("owner", "erase", now))).await.status(), 403);
    // erase: her sessions, her home and Files' own folder for her are gone; twice is fine
    let r = call("POST", "/api/erase", Some(t.issuer.service(SARA, "erase", now))).await;
    assert_eq!(r.status(), 200);
    assert_eq!(json_of(r).await, json!({ "app": "files", "erased": true }));
    assert!(!t.files("sara").exists());
    assert_eq!(t.call("GET", "/api/me", &sara, None).await.0, 401);
    assert_eq!(call("POST", "/api/erase", Some(t.issuer.service(SARA, "erase", now))).await.status(), 200);
}

/// A `logout` event ends only the sessions made from that OwnWing session.
#[tokio::test(flavor = "multi_thread")]
async fn logout_one_session() {
    let t = T::new();
    let now = crate::session::now();
    let phone = |sid: &'static str| {
        let tok = t.issuer.phone_token(SARA, "sara", "files share links shared", sid, now);
        t.send(Request::builder().method("POST").uri("/api/auth/phone").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({ "token": tok }).to_string())).unwrap())
    };
    async fn token(r: axum::response::Response) -> String {
        let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
        v["token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
    }
    let a = token(phone("d_one").await).await;
    let b = token(phone("d_two").await).await;
    let event = |ev: String| t.send(Request::builder().method("POST").uri("/auth/events").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({ "token": ev }).to_string())).unwrap());
    assert_eq!(event(t.issuer.logout(SARA, "d_one", now)).await.status(), 200);
    assert_eq!(t.call("GET", "/api/me", &a, None).await.0, 401);
    assert_eq!(t.call("GET", "/api/me", &b, None).await.0, 200, "the other session stays");
    // a logout without its session is ignored, never a revoke
    assert_eq!(event(t.issuer.event_of(SARA, "logout", None, now)).await.status(), 200);
    assert_eq!(t.call("GET", "/api/me", &b, None).await.0, 200);
}

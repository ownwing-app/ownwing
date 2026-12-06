//! WebDAV at `/dav/` through the real router, with the requests macOS Finder, Windows Explorer's
//! WebClient (MiniRedir) and rclone send, on scratch folders: the protocol is `packages/crates/dav`'s own
//! tests; these are about the drive behind it (isolation, the Vault, app folders, the trash,
//! versions, activity, streaming).
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::{Value, json};

use super::T;

fn basic(u: &str, p: &str) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{p}")))
}

/// What `T::dav` answers.
struct D {
    s: StatusCode,
    h: axum::http::HeaderMap,
    b: Vec<u8>,
}

impl D {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.b).to_string()
    }
}

impl T {
    async fn dav_as(&self, who: (&str, &str), method: &str, uri: &str, headers: &[(&str, &str)], body: &[u8]) -> D {
        let mut b = Request::builder().method(method).uri(uri);
        if !who.0.is_empty() {
            b = b.header(header::AUTHORIZATION, basic(who.0, who.1));
        }
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let r = self.send(b.body(Body::from(body.to_vec())).unwrap()).await;
        let (s, h) = (r.status(), r.headers().clone());
        D { s, h, b: r.into_body().collect().await.unwrap().to_bytes().to_vec() }
    }
    /// As alex (the owner) with a read-write password.
    async fn dav(&self, method: &str, uri: &str, headers: &[(&str, &str)], body: &[u8]) -> D {
        self.dav_as(("alex", "alex-pw"), method, uri, headers, body).await
    }
}

const FINDER_PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8"?><A:propfind xmlns:A="DAV:"><A:prop><A:getlastmodified/><A:getcontentlength/><A:creationdate/><A:resourcetype/></A:prop></A:propfind>"#;
const FINDER_QUOTA: &str = r#"<?xml version="1.0" encoding="utf-8"?><D:propfind xmlns:D="DAV:"><D:prop><D:quota-available-bytes/><D:quota-used-bytes/></D:prop></D:propfind>"#;
const FINDER_LOCK: &str = r#"<?xml version="1.0" encoding="utf-8"?><D:lockinfo xmlns:D="DAV:"><D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype><D:owner><D:href>http://www.apple.com/webdav_fs/</D:href></D:owner></D:lockinfo>"#;
const WINDOWS_PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8" ?><D:propfind xmlns:D="DAV:"><D:prop xmlns:Z="urn:schemas-microsoft-com:"><D:resourcetype/><D:getcontentlength/><D:getlastmodified/><Z:Win32CreationTime/><Z:Win32LastAccessTime/><Z:Win32LastModifiedTime/><Z:Win32FileAttributes/><D:displayname/></D:prop></D:propfind>"#;
const WINDOWS_PROPPATCH: &str = r#"<?xml version="1.0" encoding="utf-8" ?><D:propertyupdate xmlns:D="DAV:" xmlns:Z="urn:schemas-microsoft-com:"><D:set><D:prop><Z:Win32CreationTime>Wed, 02 Dec 2026 10:00:00 GMT</Z:Win32CreationTime><Z:Win32LastModifiedTime>Wed, 02 Dec 2026 10:00:00 GMT</Z:Win32LastModifiedTime><Z:Win32FileAttributes>00000020</Z:Win32FileAttributes></D:prop></D:set></D:propertyupdate>"#;
const RCLONE_PROPFIND: &str = r#"<?xml version="1.0" ?><D:propfind xmlns:D="DAV:"><D:prop><D:displayname/><D:getlastmodified/><D:getcontentlength/><D:resourcetype/><D:getcontenttype/><D:getetag/></D:prop></D:propfind>"#;

#[tokio::test(flavor = "multi_thread")]
async fn options_answer_without_signing_in_on_the_root_and_under_dav() {
    let t = T::new();
    for uri in ["/", "/dav/", "/dav/Documents/a.txt"] {
        let r = t.dav_as(("", ""), "OPTIONS", uri, &[], b"").await;
        assert_eq!(r.s, StatusCode::OK, "{uri}");
        assert_eq!(r.h["dav"], "1, 2");
        assert_eq!(r.h["ms-author-via"], "DAV");
    }
    // the web app is still what `/` serves to everything else
    let (s, _, b) = t.bytes("/", "", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(String::from_utf8_lossy(&b).contains("<title>Files</title>"));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_app_password_gets_in() {
    let t = T::new();
    let r = t.dav_as(("", ""), "PROPFIND", "/dav/", &[("depth", "0")], b"").await;
    assert_eq!(r.s, StatusCode::UNAUTHORIZED);
    assert!(r.h["www-authenticate"].to_str().unwrap().starts_with("Basic realm=\"OwnWing Files\""));
    assert_eq!(t.dav_as(("alex", "wrong"), "PROPFIND", "/dav/", &[("depth", "0")], b"").await.s, StatusCode::UNAUTHORIZED);
    // a cookie session is not a way in here
    let cookie = t.owner();
    let r = t.send(Request::builder().method("PROPFIND").uri("/dav/").header(header::COOKIE, format!("files_session={cookie}")).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(t.dav("PROPFIND", "/dav/", &[("depth", "0")], b"").await.s, StatusCode::MULTI_STATUS);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_password_reads_and_changes_nothing() {
    let t = T::new();
    let owner = t.owner();
    t.put(&owner, 1, "a.txt", b"hello", json!({})).await;
    let ro = ("alex", "alex-ro");
    let r = t.dav_as(ro, "PROPFIND", "/dav/", &[("depth", "1")], b"").await;
    assert_eq!((r.s, r.text().contains("/dav/a.txt")), (StatusCode::MULTI_STATUS, true));
    assert_eq!(t.dav_as(ro, "GET", "/dav/a.txt", &[], b"").await.b, b"hello");
    for (m, uri, h) in [("PUT", "/dav/b.txt", vec![]), ("PUT", "/dav/a.txt", vec![]), ("DELETE", "/dav/a.txt", vec![]), ("MKCOL", "/dav/d", vec![]), ("MOVE", "/dav/a.txt", vec![("destination", "/dav/z.txt")]), ("COPY", "/dav/a.txt", vec![("destination", "/dav/z.txt")]), ("LOCK", "/dav/a.txt", vec![])] {
        assert_eq!(t.dav_as(ro, m, uri, &h, FINDER_LOCK.as_bytes()).await.s, StatusCode::FORBIDDEN, "{m}");
    }
    assert_eq!(t.names(&owner, "root").await, ["a.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn finder_session() {
    let t = T::new();
    let owner = t.owner();
    // connect: the volume, then the root
    let r = t.dav("PROPFIND", "/dav/", &[("depth", "0")], FINDER_QUOTA.as_bytes()).await;
    assert_eq!(r.s, StatusCode::MULTI_STATUS);
    assert!(r.text().contains("quota-available-bytes") && r.text().contains("quota-used-bytes"), "{}", r.text());
    // a new folder, a file in it: Finder locks the name first, then PUTs with the token
    assert_eq!(t.dav("MKCOL", "/dav/Trip/", &[], b"").await.s, StatusCode::CREATED);
    let l = t.dav("LOCK", "/dav/Trip/notes.txt", &[("timeout", "Second-3600"), ("depth", "0")], FINDER_LOCK.as_bytes()).await;
    assert_eq!(l.s, StatusCode::CREATED);
    let token = l.h["lock-token"].to_str().unwrap().to_string();
    // someone without the token can't write the name, the lock holder can
    assert_eq!(t.dav("PUT", "/dav/Trip/notes.txt", &[], b"no").await.s, StatusCode::LOCKED);
    let ifh = format!("(<{}>)", token.trim_matches(|c| c == '<' || c == '>'));
    let put = t.dav("PUT", "/dav/Trip/notes.txt", &[("if", &ifh), ("content-type", "text/plain")], b"day one").await;
    assert_eq!(put.s, StatusCode::CREATED, "{}", put.text());
    assert!(put.h.contains_key("etag"));
    assert_eq!(t.dav("UNLOCK", "/dav/Trip/notes.txt", &[("lock-token", &token)], b"").await.s, StatusCode::NO_CONTENT);
    // the window
    let r = t.dav("PROPFIND", "/dav/Trip/", &[("depth", "1")], FINDER_PROPFIND.as_bytes()).await;
    assert!(r.text().contains("<d:href>/dav/Trip/notes.txt</d:href>") && r.text().contains("<d:getcontentlength>7</d:getcontentlength>"), "{}", r.text());
    // it is in the web's drive too
    assert_eq!(t.names(&owner, "root").await, ["Trip"]);
    // a ranged read (QuickLook, video)
    let g = t.dav("GET", "/dav/Trip/notes.txt", &[("range", "bytes=4-6")], b"").await;
    assert_eq!((g.s, g.b.as_slice()), (StatusCode::PARTIAL_CONTENT, &b"one"[..]));
    // Finder's rename is a MOVE with an absolute Destination and Overwrite: F
    let mv = t.dav("MOVE", "/dav/Trip/notes.txt", &[("destination", "https://files.example.com/dav/Trip/Day%20one.txt"), ("overwrite", "F")], b"").await;
    assert_eq!(mv.s, StatusCode::CREATED);
    // a move to another folder, then a copy
    assert_eq!(t.dav("MOVE", "/dav/Trip/Day%20one.txt", &[("destination", "/dav/Day%20one.txt")], b"").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("COPY", "/dav/Day%20one.txt", &[("destination", "/dav/Trip/copy.txt")], b"").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("GET", "/dav/Trip/copy.txt", &[], b"").await.b, b"day one");
    // delete goes to Files' trash, where the web can bring it back
    assert_eq!(t.dav("DELETE", "/dav/Trip/", &[], b"").await.s, StatusCode::NO_CONTENT);
    assert_eq!(t.dav("PROPFIND", "/dav/Trip/", &[("depth", "0")], b"").await.s, StatusCode::NOT_FOUND);
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!(trash["items"][0]["name"], "Trip", "{trash}");
    assert!(t.files("alex").join("Day one.txt").is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn finder_leftovers_are_taken_and_dropped() {
    let t = T::new();
    t.dav("MKCOL", "/dav/Docs/", &[], b"").await;
    for p in ["/dav/Docs/._Report.pdf", "/dav/Docs/.DS_Store", "/dav/._Docs", "/dav/Docs/Thumbs.db"] {
        assert_eq!(t.dav("PUT", p, &[], b"\x00\x05\x16\x07").await.s, StatusCode::CREATED, "{p}");
        assert_eq!(t.dav("GET", p, &[], b"").await.s, StatusCode::NOT_FOUND, "never shown, so never read back: {p}");
    }
    assert!(!t.files("alex").join("Docs/._Report.pdf").exists());
    assert!(!t.files("alex").join("._Docs").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn windows_explorer_session() {
    let t = T::new();
    let owner = t.owner();
    // MiniRedir: OPTIONS on the root, then an unauthenticated PROPFIND to get the challenge
    assert_eq!(t.dav_as(("", ""), "OPTIONS", "/", &[], b"").await.s, StatusCode::OK);
    assert_eq!(t.dav_as(("", ""), "PROPFIND", "/dav/", &[("depth", "0")], WINDOWS_PROPFIND.as_bytes()).await.s, StatusCode::UNAUTHORIZED);
    let r = t.dav("PROPFIND", "/dav/", &[("depth", "0"), ("user-agent", "Microsoft-WebDAV-MiniRedir/10.0.22631"), ("translate", "f")], WINDOWS_PROPFIND.as_bytes()).await;
    assert_eq!(r.s, StatusCode::MULTI_STATUS);
    assert!(r.text().contains("Win32FileAttributes") && r.text().contains("00000010"), "{}", r.text());
    assert_eq!(r.h["ms-author-via"], "DAV");
    // copy a file in, then it sets its times
    assert_eq!(t.dav("PUT", "/dav/Report.docx", &[("content-type", "application/octet-stream")], b"PK\x03\x04 report").await.s, StatusCode::CREATED);
    let p = t.dav("PROPPATCH", "/dav/Report.docx", &[], WINDOWS_PROPPATCH.as_bytes()).await;
    assert_eq!(p.s, StatusCode::MULTI_STATUS);
    assert!(p.text().contains("200 OK"), "{}", p.text());
    let (_, kids) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    assert_eq!(kids["items"][0]["mtime"], 1_796_205_600_000_i64, "the client's modified time stuck");
    // Windows' own leftovers, and a name it can't have on disk, never get in
    assert_eq!(t.dav("PUT", "/dav/Thumbs.db", &[], b"x").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("PUT", "/dav/a%5Cb.txt", &[], b"x").await.s, StatusCode::BAD_REQUEST);
    assert_eq!(t.names(&owner, "root").await, ["Report.docx"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rclone_sync_and_a_replace_keeps_the_old_version() {
    let t = T::new();
    let owner = t.owner();
    // rclone mkdir + copy (vendor nextcloud sends the modified time with the file)
    assert_eq!(t.dav("MKCOL", "/dav/backup/", &[], b"").await.s, StatusCode::CREATED);
    let r = t.dav("PUT", "/dav/backup/a.txt", &[("x-oc-mtime", "1796205600"), ("content-type", "text/plain"), ("if-none-match", "*")], b"first").await;
    assert_eq!(r.s, StatusCode::CREATED);
    assert_eq!(r.h["x-oc-mtime"], "accepted");
    let list = t.dav("PROPFIND", "/dav/backup/", &[("depth", "1")], RCLONE_PROPFIND.as_bytes()).await;
    assert!(list.text().contains("Wed, 02 Dec 2026 10:00:00 GMT") && list.text().contains("<d:getcontenttype>text/plain</d:getcontenttype>"), "{}", list.text());
    let etag = r.h["etag"].to_str().unwrap().to_string();
    // not again with If-None-Match: *
    assert_eq!(t.dav("PUT", "/dav/backup/a.txt", &[("if-none-match", "*")], b"x").await.s, StatusCode::PRECONDITION_FAILED);
    assert_eq!(t.dav("PUT", "/dav/backup/a.txt", &[("if-match", "\"stale\"")], b"x").await.s, StatusCode::PRECONDITION_FAILED);
    // a changed file: the same file, its old content an earlier version
    let (_, kids) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    let folder = kids["items"][0]["id"].as_i64().unwrap();
    let (_, kids) = t.call("GET", &format!("/api/nodes/{folder}/children"), &owner, None).await;
    let id = kids["items"][0]["id"].as_i64().unwrap();
    let r = t.dav("PUT", "/dav/backup/a.txt", &[("if-match", &etag)], b"second, longer").await;
    assert_eq!(r.s, StatusCode::NO_CONTENT);
    assert_eq!(t.dav("GET", "/dav/backup/a.txt", &[], b"").await.b, b"second, longer");
    let (_, v) = t.call("GET", &format!("/api/nodes/{id}/versions"), &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["items"][0]["via"], "WebDAV (alex's device)");
    let vid = v["items"][0]["id"].as_i64().unwrap();
    let (s, _, old) = t.bytes(&format!("/api/nodes/{id}/versions/{vid}/file"), &owner, None).await;
    assert_eq!((s, old.as_slice()), (StatusCode::OK, &b"first"[..]));
    // activity names the way in
    let (_, a) = t.call("GET", &format!("/api/nodes/{id}/activity"), &owner, None).await;
    let who: Vec<String> = a["items"].as_array().unwrap().iter().map(|e| e["who"]["name"].as_str().unwrap().to_string()).collect();
    assert!(who.iter().all(|w| w == "alex, through WebDAV (alex's device)") && who.len() >= 2, "{a}");
    // rclone's server-side move and delete
    assert_eq!(t.dav("MOVE", "/dav/backup/a.txt", &[("destination", "/dav/backup/b.txt"), ("overwrite", "T")], b"").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("DELETE", "/dav/backup/b.txt", &[], b"").await.s, StatusCode::NO_CONTENT);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_upload_streams_without_content_length_and_a_cut_one_leaves_nothing() {
    let t = T::new();
    let big: Vec<u8> = (0..6_000_000u32).map(|i| (i % 251) as u8).collect();
    let parts: Vec<Result<axum::body::Bytes, std::io::Error>> = big.chunks(100_000).map(|c| Ok(axum::body::Bytes::from(c.to_vec()))).collect();
    let r = t
        .send(Request::builder().method("PUT").uri("/dav/big.bin").header(header::AUTHORIZATION, basic("alex", "alex-pw")).body(Body::from_stream(futures_util::stream::iter(parts))).unwrap())
        .await;
    assert_eq!(r.status(), StatusCode::CREATED);
    let got = t.dav("GET", "/dav/big.bin", &[], b"").await.b;
    assert!(got == big, "6 MB back, byte for byte");
    // a body shorter than its Content-Length is refused, and nothing stays in the staging folder
    let r = t.dav("PUT", "/dav/short.bin", &[("content-length", "50")], b"only ten b").await;
    assert!(matches!(r.s, StatusCode::BAD_REQUEST), "{:?}", r.s);
    assert_eq!(t.dav("GET", "/dav/short.bin", &[], b"").await.s, StatusCode::NOT_FOUND);
    let staging = std::fs::read_dir(t.files("alex").join(".files/uploads")).unwrap().count();
    assert_eq!(staging, 0, "no half-written file is left");
    // an empty file
    assert_eq!(t.dav("PUT", "/dav/empty.txt", &[], b"").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("GET", "/dav/empty.txt", &[], b"").await.b, b"");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_quota_stops_a_put() {
    let t = T::with(|c| c.quota = Some(1000));
    let r = t.dav("PUT", "/dav/a.bin", &[("content-length", "5000")], &[0u8; 5000]).await;
    assert_eq!(r.s, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(t.dav("PUT", "/dav/ok.bin", &[], &[0u8; 500]).await.s, StatusCode::CREATED);
    // a body with no length (chunked) is held to the quota as it streams, and leaves nothing behind
    let parts: Vec<Result<axum::body::Bytes, std::io::Error>> = (0..10).map(|_| Ok(axum::body::Bytes::from(vec![1u8; 200]))).collect();
    let r = t
        .send(Request::builder().method("PUT").uri("/dav/chunked.bin").header(header::AUTHORIZATION, basic("alex", "alex-pw")).body(Body::from_stream(futures_util::stream::iter(parts))).unwrap())
        .await;
    assert_eq!(r.status(), StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(t.dav("GET", "/dav/chunked.bin", &[], b"").await.s, StatusCode::NOT_FOUND);
    assert_eq!(std::fs::read_dir(t.files("alex").join(".files/uploads")).unwrap().count(), 0, "the staged part is gone");
    // one that fits the room left (500 of 1000) still lands
    let parts: Vec<Result<axum::body::Bytes, std::io::Error>> = (0..4).map(|_| Ok(axum::body::Bytes::from(vec![1u8; 100]))).collect();
    let r = t
        .send(Request::builder().method("PUT").uri("/dav/fits.bin").header(header::AUTHORIZATION, basic("alex", "alex-pw")).body(Body::from_stream(futures_util::stream::iter(parts))).unwrap())
        .await;
    assert_eq!(r.status(), StatusCode::CREATED);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_reaches_another_drive_or_leaves_their_own() {
    let t = T::new();
    let (owner, sara) = (t.owner(), t.sara());
    t.put(&sara, 1, "private.txt", b"SARA-PRIVATE", json!({})).await;
    t.put(&owner, 1, "mine.txt", b"ALEX", json!({})).await;
    // sam's password opens sara's drive; alex never sees it
    let s = t.dav_as(("sam", "sam-pw"), "PROPFIND", "/dav/", &[("depth", "1")], b"").await.text();
    assert!(s.contains("private.txt") && !s.contains("mine.txt"), "{s}");
    let a = t.dav("PROPFIND", "/dav/", &[("depth", "1")], b"").await.text();
    assert!(a.contains("mine.txt") && !a.contains("private.txt"), "{a}");
    assert_eq!(t.dav("GET", "/dav/private.txt", &[], b"").await.s, StatusCode::NOT_FOUND);
    // ..  in every spelling
    for p in ["/dav/../sara/private.txt", "/dav/%2e%2e/sara/private.txt", "/dav/a/../../sara", "/dav/..%2Fsara", "/dav/%2e%2e%2f%2e%2e%2fetc%2fpasswd", "/dav/.%2e/x"] {
        let r = t.dav("GET", p, &[], b"").await;
        assert!(matches!(r.s, StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND), "{p}: {}", r.s);
        assert!(!r.text().contains("SARA-PRIVATE"));
    }
    // a Destination can't leave the drive either
    for d in ["/dav/../x", "/dav/%2e%2e/sara/x", "/elsewhere/x"] {
        let r = t.dav("MOVE", "/dav/mine.txt", &[("destination", d)], b"").await;
        assert!(r.s.is_client_error() || r.s == StatusCode::BAD_GATEWAY, "{d}: {}", r.s);
    }
    assert!(t.files("alex").join("mine.txt").is_file());
    // a symlink put there outside Files leads nowhere
    std::os::unix::fs::symlink(t.files("sara"), t.files("alex").join("sara-link")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", t.files("alex").join("passwd")).unwrap();
    let a = t.dav("PROPFIND", "/dav/", &[("depth", "1")], b"").await.text();
    assert!(!a.contains("sara-link") && !a.contains("passwd"), "{a}");
    assert_eq!(t.dav("GET", "/dav/passwd", &[], b"").await.s, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn names_the_server_keeps_are_not_there() {
    let t = T::new();
    std::fs::create_dir_all(t.files("alex").join("#recycle")).unwrap();
    std::fs::write(t.files("alex").join("#recycle/x"), "x").unwrap();
    std::fs::create_dir_all(t.files("alex").join("@eaDir")).unwrap();
    std::fs::write(t.files("alex").join(".hidden"), "x").unwrap();
    t.dav("PUT", "/dav/shown.txt", &[], b"x").await;
    let s = t.dav("PROPFIND", "/dav/", &[("depth", "1")], b"").await.text();
    assert!(s.contains("shown.txt"), "{s}");
    for hidden in [".files", "#recycle", "@eaDir", ".hidden"] {
        assert!(!s.contains(hidden), "{hidden} in {s}");
        assert_eq!(t.dav("PROPFIND", &format!("/dav/{}", hidden.replace('#', "%23")), &[("depth", "1")], b"").await.s, StatusCode::NOT_FOUND, "{hidden}");
    }
    assert_eq!(t.dav("GET", "/dav/.files/uploads", &[], b"").await.s, StatusCode::NOT_FOUND);
    for p in ["/dav/.mine", "/dav/%23mine", "/dav/@mine"] {
        assert_eq!(t.dav("PUT", p, &[], b"x").await.s, StatusCode::FORBIDDEN, "{p}");
        assert_eq!(t.dav("MKCOL", p, &[], b"").await.s, StatusCode::FORBIDDEN, "{p}");
    }
    assert_eq!(t.dav("DELETE", "/dav/.files", &[], b"").await.s, StatusCode::NOT_FOUND);
    // names that differ only by case are one name
    assert_eq!(t.dav("PUT", "/dav/SHOWN.txt", &[("if-none-match", "*")], b"y").await.s, StatusCode::PRECONDITION_FAILED);
    // Finder's decomposed name finds the composed one
    t.dav("PUT", "/dav/caf%C3%A9.txt", &[], b"x").await;
    assert_eq!(t.dav("GET", "/dav/cafe%CC%81.txt", &[], b"").await.s, StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_vault_is_not_there_open_or_not() {
    let t = T::new();
    let owner = t.owner();
    let (s, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let vid = v["node"]["id"].as_i64().unwrap();
    let vname = v["node"]["name"].as_str().unwrap().to_string();
    t.put(&owner, 1, "open.txt", b"x", json!({})).await;
    let s = t.dav("PROPFIND", "/dav/", &[("depth", "1")], b"").await.text();
    assert!(s.contains("open.txt") && !s.contains(&vname), "{s}");
    let uri = format!("/dav/{}", vname.replace(' ', "%20"));
    for m in ["PROPFIND", "GET", "DELETE"] {
        assert_eq!(t.dav(m, &uri, &[("depth", "0")], b"").await.s, StatusCode::NOT_FOUND, "{m}");
    }
    assert_eq!(t.dav("PUT", &format!("{uri}/x.txt"), &[], b"x").await.s, StatusCode::CONFLICT, "no folder to put it in");
    assert_eq!(t.dav("MKCOL", &format!("{uri}/d"), &[], b"").await.s, StatusCode::CONFLICT);
    assert_eq!(t.dav("MOVE", "/dav/open.txt", &[("destination", &format!("{uri}/open.txt"))], b"").await.s, StatusCode::CONFLICT);
    assert_eq!(t.dav("MOVE", &uri, &[("destination", "/dav/other")], b"").await.s, StatusCode::NOT_FOUND);
    assert_eq!(t.dav("MKCOL", &uri, &[], b"").await.s, StatusCode::CONFLICT, "a name the Vault holds can't be made again beside it either");
    let (s, _) = t.call("GET", &format!("/api/nodes/{vid}/children"), &owner, None).await;
    assert_eq!(s, StatusCode::LOCKED, "it still is the Vault on the web");
}

#[tokio::test(flavor = "multi_thread")]
async fn managed_app_folders_keep_their_rules() {
    let t = T::with(|c| c.app_folders = crate::names::AppFolders::parse("sample-notes=Sample Notes:ro,pomodoro=Pomodoro").0);
    let owner = t.owner();
    std::fs::create_dir_all(t.files("alex").join("Sample Notes")).unwrap();
    std::fs::write(t.files("alex").join("Sample Notes/n.md"), "# n").unwrap();
    std::fs::create_dir_all(t.files("alex").join("Pomodoro")).unwrap();
    t.put(&owner, 1, "mine.txt", b"x", json!({})).await;
    // readable, never writable (its app's database names its files by path)
    assert_eq!(t.dav("GET", "/dav/Sample%20Notes/n.md", &[], b"").await.b, b"# n");
    assert_eq!(t.dav("PUT", "/dav/Sample%20Notes/new.md", &[], b"x").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("PUT", "/dav/Sample%20Notes/n.md", &[], b"x").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("MKCOL", "/dav/Sample%20Notes/d", &[], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("DELETE", "/dav/Sample%20Notes/n.md", &[], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("MOVE", "/dav/Sample%20Notes/n.md", &[("destination", "/dav/n.md")], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("MOVE", "/dav/mine.txt", &[("destination", "/dav/Sample%20Notes/mine.txt")], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("COPY", "/dav/mine.txt", &[("destination", "/dav/Sample%20Notes/mine.txt")], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(std::fs::read_to_string(t.files("alex").join("Sample Notes/n.md")).unwrap(), "# n");
    // an app's own folder keeps its name and place; what is inside a writable one is free
    assert_eq!(t.dav("MOVE", "/dav/Pomodoro", &[("destination", "/dav/Bookmarks")], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("DELETE", "/dav/Pomodoro", &[], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("PUT", "/dav/Pomodoro/a.url", &[], b"x").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("MKCOL", "/dav/Sample%20Notes/", &[], b"").await.s, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_onto_something_trashes_it_and_a_folder_cannot_enter_itself() {
    let t = T::new();
    let owner = t.owner();
    t.dav("MKCOL", "/dav/A/", &[], b"").await;
    t.dav("PUT", "/dav/A/one.txt", &[], b"one").await;
    t.dav("PUT", "/dav/two.txt", &[], b"two").await;
    assert_eq!(t.dav("MOVE", "/dav/two.txt", &[("destination", "/dav/A/one.txt"), ("overwrite", "F")], b"").await.s, StatusCode::PRECONDITION_FAILED);
    assert_eq!(t.dav("MOVE", "/dav/two.txt", &[("destination", "/dav/A/one.txt")], b"").await.s, StatusCode::NO_CONTENT);
    assert_eq!(t.dav("GET", "/dav/A/one.txt", &[], b"").await.b, b"two");
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!(trash["items"][0]["name"], "one.txt", "what was replaced is in the trash, not gone");
    assert_eq!(t.dav("MOVE", "/dav/A", &[("destination", "/dav/A/B")], b"").await.s, StatusCode::FORBIDDEN);
    assert_eq!(t.dav("COPY", "/dav/A", &[("destination", "/dav/A/B")], b"").await.s, StatusCode::FORBIDDEN);
    // a folder copies whole
    assert_eq!(t.dav("COPY", "/dav/A", &[("destination", "/dav/A2")], b"").await.s, StatusCode::CREATED);
    assert_eq!(t.dav("GET", "/dav/A2/one.txt", &[], b"").await.b, b"two");
    // PROPFIND shows an outside change at once (no waiting for a rescan)
    std::fs::write(t.files("alex").join("A2/outside.txt"), "o").unwrap();
    assert!(t.dav("PROPFIND", "/dav/A2/", &[("depth", "1")], b"").await.text().contains("outside.txt"));
}

#[tokio::test(flavor = "multi_thread")]
async fn locks_hold_across_two_devices_of_one_person() {
    let t = T::new();
    t.dav("PUT", "/dav/doc.txt", &[], b"v1").await;
    let l = t.dav("LOCK", "/dav/doc.txt", &[("timeout", "Second-60")], FINDER_LOCK.as_bytes()).await;
    assert_eq!(l.s, StatusCode::OK);
    // the other device (a second password of the same person) is held out
    let other = ("alex", "alex-pw");
    assert_eq!(t.dav_as(other, "PUT", "/dav/doc.txt", &[], b"v2").await.s, StatusCode::LOCKED);
    assert_eq!(t.dav_as(other, "DELETE", "/dav/doc.txt", &[], b"").await.s, StatusCode::LOCKED);
    assert_eq!(t.dav_as(other, "GET", "/dav/doc.txt", &[], b"").await.b, b"v1", "reading is free");
    let token = l.h["lock-token"].to_str().unwrap().trim_matches(|c| c == '<' || c == '>').to_string();
    assert_eq!(t.dav("PUT", "/dav/doc.txt", &[("if", &format!("(<{token}>)"))], b"v2").await.s, StatusCode::NO_CONTENT);
    assert_eq!(t.dav("UNLOCK", "/dav/doc.txt", &[("lock-token", &format!("<{token}>"))], b"").await.s, StatusCode::NO_CONTENT);
    assert_eq!(t.dav("PUT", "/dav/doc.txt", &[], b"v3").await.s, StatusCode::NO_CONTENT);
    let _ = Value::Null;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_put_over_webdav_is_read_by_the_ai_pass_at_once() {
    let t = T::with(|c| c.ml = Some("fake".into()));
    let owner = t.owner();
    async fn found(t: &T, owner: &str, q: &str, name: &str) -> Value {
        let mut v = Value::Null;
        for _ in 0..200 {
            v = t.call("GET", &format!("/api/search?q={q}"), owner, None).await.1;
            if let Some(hit) = v["items"].as_array().unwrap().iter().find(|n| n["name"] == name) {
                return hit.clone();
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("{name} not found by meaning: {v}")
    }
    // a first file, and every pass done (the space's first one included)
    assert_eq!(t.dav("PUT", "/dav/Boiler.txt", &[], b"Heater label on the wall.").await.s, StatusCode::CREATED);
    found(&t, &owner, "heater", "Boiler.txt").await;
    for _ in 0..200 {
        if t.call("GET", "/api/ai", &owner, None).await.1["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // the next PUT starts a pass itself: no housekeeping round, no space opened, and no status asked
    // for (`GET /api/ai` starts one too)
    let r = t.dav("PUT", "/dav/Home.txt", &[], b"Rental agreement for the apartment on Maple street. The tenant pays each month.").await;
    assert_eq!(r.s, StatusCode::CREATED);
    assert_eq!(found(&t, &owner, "flat%20lease", "Home.txt").await["match"], "meaning");
}

//! WebDAV with the requests Finder, Windows Explorer's WebClient and rclone send.
use http::{HeaderMap, HeaderValue, StatusCode};

use crate::webdav::{MemFs, WebDav, http_date, iso_date, parse_date};
use crate::{Principal, Response};

fn alex() -> Principal {
    Principal { sub: "owner".into(), username: "alex".into(), scopes: vec!["files:write".into()], name: None }
}
fn reader() -> Principal {
    Principal { sub: "owner".into(), username: "alex".into(), scopes: vec!["files:read".into()], name: None }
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
fn drive() -> (WebDav, MemFs) {
    (WebDav::new("/dav"), MemFs::with_files(&[("Documents/Budget 2026.txt", "hello"), ("Photos/a.jpg", "x"), ("Notes.md", "# n")]))
}

/// What Finder asks for a folder (Go > Connect to Server, then each window).
const FINDER_PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8"?><A:propfind xmlns:A="DAV:"><A:prop><A:getlastmodified/><A:getcontentlength/><A:creationdate/><A:resourcetype/></A:prop></A:propfind>"#;
/// And what it asks of the volume (free space for the window's footer).
const FINDER_QUOTA: &str = r#"<?xml version="1.0" encoding="utf-8"?><D:propfind xmlns:D="DAV:"><D:prop><D:quota-available-bytes/><D:quota-used-bytes/><quota-available-bytes xmlns="DAV:"/><quota-used-bytes xmlns="DAV:"/></D:prop></D:propfind>"#;
const FINDER_LOCK: &str = r#"<?xml version="1.0" encoding="utf-8"?><D:lockinfo xmlns:D="DAV:"><D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype><D:owner><D:href>http://www.apple.com/webdav_fs/</D:href></D:owner></D:lockinfo>"#;
/// Windows' WebClient (MiniRedir): resource type, sizes and its own Win32 times.
const WINDOWS_PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8" ?><D:propfind xmlns:D="DAV:"><D:prop xmlns:Z="urn:schemas-microsoft-com:"><D:resourcetype/><D:getcontentlength/><D:getlastmodified/><Z:Win32CreationTime/><Z:Win32LastAccessTime/><Z:Win32LastModifiedTime/><Z:Win32FileAttributes/><D:displayname/></D:prop></D:propfind>"#;
const WINDOWS_PROPPATCH: &str = r#"<?xml version="1.0" encoding="utf-8" ?><D:propertyupdate xmlns:D="DAV:" xmlns:Z="urn:schemas-microsoft-com:"><D:set><D:prop><Z:Win32CreationTime>Wed, 02 Dec 2026 10:00:00 GMT</Z:Win32CreationTime><Z:Win32LastAccessTime>Wed, 02 Dec 2026 10:00:00 GMT</Z:Win32LastAccessTime><Z:Win32LastModifiedTime>Wed, 02 Dec 2026 10:00:00 GMT</Z:Win32LastModifiedTime><Z:Win32FileAttributes>00000020</Z:Win32FileAttributes></D:prop></D:set></D:propertyupdate>"#;
/// rclone (vendor `other`) lists a folder with Depth 1.
const RCLONE_PROPFIND: &str = r#"<?xml version="1.0" ?><D:propfind xmlns:D="DAV:"><D:prop><D:displayname/><D:getlastmodified/><D:getcontentlength/><D:resourcetype/><D:getcontenttype/><D:getetag/></D:prop></D:propfind>"#;

fn run(w: &WebDav, fs: &MemFs, m: &str, path: &str, hd: &[(&str, &str)], b: &str) -> Response {
    w.handle(fs, &alex(), m, path, &h(hd), b.as_bytes())
}

#[test]
fn options_carry_the_dav_classes_and_the_microsoft_hint() {
    let r = WebDav::new("/dav").options();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["dav"], "1, 2");
    assert_eq!(r.headers()["ms-author-via"], "DAV");
    let allow = r.headers()["allow"].to_str().unwrap();
    for m in ["PROPFIND", "PROPPATCH", "MKCOL", "COPY", "MOVE", "LOCK", "UNLOCK", "PUT"] {
        assert!(allow.contains(m), "{allow}");
    }
}

#[test]
fn finder_lists_a_folder() {
    let (w, fs) = drive();
    let r = run(&w, &fs, "PROPFIND", "/dav/Documents/", &[("depth", "1")], FINDER_PROPFIND);
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    let s = body(&r);
    assert!(s.contains("<d:href>/dav/Documents/</d:href>") && s.contains("<d:href>/dav/Documents/Budget%202026.txt</d:href>"), "{s}");
    assert!(s.contains("<d:getcontentlength>5</d:getcontentlength>") && s.contains("<d:collection/>"), "{s}");
    assert!(s.contains("<d:getlastmodified>Wed, 02 Dec 2026 10:00:00 GMT</d:getlastmodified>"), "{s}");
    assert!(!s.contains("Photos"), "only that folder");
    assert_eq!(r.headers()["ms-author-via"], "DAV");
}

#[test]
fn finder_asks_for_the_space_left() {
    let (w, fs) = drive();
    let s = body(&run(&w, &fs, "PROPFIND", "/dav/", &[("depth", "0")], FINDER_QUOTA));
    assert!(s.contains("<d:quota-available-bytes>9000</d:quota-available-bytes>") && s.contains("<d:quota-used-bytes>1000</d:quota-used-bytes>"), "{s}");
}

#[test]
fn windows_gets_its_win32_properties_and_unknown_ones_are_404() {
    let (w, fs) = drive();
    let s = body(&run(&w, &fs, "PROPFIND", "/dav/Notes.md", &[("depth", "0")], WINDOWS_PROPFIND));
    assert!(s.contains("Win32FileAttributes") && s.contains("00000020"), "{s}");
    assert!(s.contains("Win32LastModifiedTime") && s.contains("Wed, 02 Dec 2026 10:00:00 GMT"), "{s}");
    let dir = body(&run(&w, &fs, "PROPFIND", "/dav/Documents", &[("depth", "0")], WINDOWS_PROPFIND));
    assert!(dir.contains("00000010"), "a folder's attributes\n{dir}");
    let odd = r#"<propfind xmlns="DAV:"><prop><foo xmlns="http://example.com/ns"/></prop></propfind>"#;
    let s = body(&run(&w, &fs, "PROPFIND", "/dav/Notes.md", &[("depth", "0")], odd));
    assert!(s.contains("404 Not Found") && s.contains("foo"), "{s}");
}

#[test]
fn windows_sets_times_after_an_upload() {
    let (w, fs) = drive();
    let r = run(&w, &fs, "PROPPATCH", "/dav/Notes.md", &[], WINDOWS_PROPPATCH);
    assert_eq!(r.status(), StatusCode::MULTI_STATUS);
    assert!(body(&r).contains("200 OK"));
    assert_eq!(fs.nodes.lock().unwrap()["Notes.md"].0.modified, parse_date("Wed, 02 Dec 2026 10:00:00 GMT").unwrap());
    // a property nobody can keep fails the lot (403, and 424 for what was fine)
    let both = r#"<D:propertyupdate xmlns:D="DAV:" xmlns:Z="urn:schemas-microsoft-com:"><D:set><D:prop><Z:Win32LastModifiedTime>Wed, 02 Dec 2026 11:00:00 GMT</Z:Win32LastModifiedTime><D:displayname>x</D:displayname></D:prop></D:set></D:propertyupdate>"#;
    let s = body(&run(&w, &fs, "PROPPATCH", "/dav/Notes.md", &[], both));
    assert!(s.contains("403 Forbidden") && s.contains("424 Failed Dependency"), "{s}");
    assert_eq!(fs.nodes.lock().unwrap()["Notes.md"].0.modified, parse_date("Wed, 02 Dec 2026 10:00:00 GMT").unwrap());
}

#[test]
fn rclone_lists_with_depth_one_and_an_empty_body_means_allprop() {
    let (w, fs) = drive();
    let s = body(&run(&w, &fs, "PROPFIND", "/dav", &[("depth", "1")], RCLONE_PROPFIND));
    assert!(s.contains("<d:href>/dav/</d:href>") && s.contains("<d:href>/dav/Notes.md</d:href>") && s.contains("<d:getcontenttype>text/plain</d:getcontenttype>"), "{s}");
    let all = body(&run(&w, &fs, "PROPFIND", "/dav/Notes.md", &[("depth", "0")], ""));
    assert!(all.contains("getetag") && all.contains("supportedlock"), "{all}");
    let names = body(&run(&w, &fs, "PROPFIND", "/dav/Notes.md", &[("depth", "0")], r#"<propfind xmlns="DAV:"><propname/></propfind>"#));
    assert!(names.contains("<d:getetag/>"), "{names}");
}

#[test]
fn infinite_depth_on_a_folder_is_refused_and_a_missing_path_is_404() {
    let (w, fs) = drive();
    let r = run(&w, &fs, "PROPFIND", "/dav/Documents/", &[], "");
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    assert!(body(&r).contains("propfind-finite-depth"));
    assert_eq!(run(&w, &fs, "PROPFIND", "/dav/nothing", &[("depth", "0")], "").status(), StatusCode::NOT_FOUND);
}

#[test]
fn paths_cannot_leave_the_drive() {
    let w = WebDav::new("/dav");
    assert_eq!(w.path("/dav/a/b%20c/").unwrap(), "a/b c");
    assert_eq!(w.path("/dav").unwrap(), "");
    assert_eq!(w.path("/dav/").unwrap(), "");
    for bad in ["/dav/../etc", "/dav/a/%2e%2e/b", "/dav/a/./b", "/dav/a%00b", "/dav/a%5Cb", "/dav/%ZZ", "/dav/%ff"] {
        assert_eq!(w.path(bad).unwrap_err().status(), StatusCode::BAD_REQUEST, "{bad}");
    }
    assert_eq!(w.path("/davx/a").unwrap_err().status(), StatusCode::NOT_FOUND);
    assert_eq!(w.href("a/b c/é", false), "/dav/a/b%20c/%C3%A9");
    assert_eq!(w.href("a", true), "/dav/a/");
    assert_eq!(w.href("", true), "/dav/");
}

#[test]
fn mkcol_delete_copy_and_move() {
    let (w, fs) = drive();
    assert_eq!(run(&w, &fs, "MKCOL", "/dav/New/", &[], "").status(), StatusCode::CREATED);
    assert_eq!(run(&w, &fs, "MKCOL", "/dav/New/", &[], "").status(), StatusCode::METHOD_NOT_ALLOWED, "exists");
    assert_eq!(run(&w, &fs, "MKCOL", "/dav/Nope/Deeper", &[], "").status(), StatusCode::CONFLICT, "no parent");
    assert_eq!(run(&w, &fs, "MKCOL", "/dav/X", &[], "<x/>").status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    // Finder's rename: MOVE with an absolute Destination, Overwrite: F
    let r = run(&w, &fs, "MOVE", "/dav/Notes.md", &[("destination", "https://files.example.com/dav/Notes%20old.md"), ("overwrite", "F")], "");
    assert_eq!(r.status(), StatusCode::CREATED);
    assert!(fs.nodes.lock().unwrap().contains_key("Notes old.md") && !fs.nodes.lock().unwrap().contains_key("Notes.md"));
    // onto something: 412 without Overwrite, 204 with (the old one goes to the trash)
    let to = [("destination", "/dav/Photos/a.jpg")];
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents/Budget%202026.txt", &[("destination", "/dav/Photos/a.jpg"), ("overwrite", "F")], "").status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents/Budget%202026.txt", &to, "").status(), StatusCode::NO_CONTENT);
    assert_eq!(fs.trash.lock().unwrap().as_slice(), ["Photos/a.jpg"]);
    // a folder copies with what is in it, and never into itself
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents", &[("destination", "/dav/Docs2")], "").status(), StatusCode::CREATED);
    assert!(fs.nodes.lock().unwrap().contains_key("Docs2/Budget 2026.txt"));
    assert_eq!(run(&w, &fs, "MOVE", "/dav/Documents", &[("destination", "/dav/Documents/in")], "").status(), StatusCode::FORBIDDEN);
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents", &[("destination", "/dav/Missing/Deep")], "").status(), StatusCode::CONFLICT);
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents", &[("destination", "http://elsewhere/other/x")], "").status(), StatusCode::BAD_GATEWAY);
    assert_eq!(run(&w, &fs, "COPY", "/dav/Documents", &[], "").status(), StatusCode::BAD_REQUEST);
    assert_eq!(run(&w, &fs, "DELETE", "/dav/Docs2/", &[], "").status(), StatusCode::NO_CONTENT);
    assert_eq!(run(&w, &fs, "DELETE", "/dav/Docs2/", &[], "").status(), StatusCode::NOT_FOUND);
    assert_eq!(run(&w, &fs, "DELETE", "/dav/", &[], "").status(), StatusCode::FORBIDDEN, "never the drive itself");
}

#[test]
fn a_read_only_password_changes_nothing() {
    let (w, fs) = drive();
    let ro = reader();
    for (m, hd) in [("MKCOL", vec![]), ("DELETE", vec![]), ("MOVE", vec![("destination", "/dav/x")]), ("COPY", vec![("destination", "/dav/x")]), ("LOCK", vec![]), ("PROPPATCH", vec![])] {
        let r = w.handle(&fs, &ro, m, "/dav/Notes.md", &h(&hd), FINDER_LOCK.as_bytes());
        assert_eq!(r.status(), StatusCode::FORBIDDEN, "{m}");
    }
    assert!(w.check_write(&ro, "Notes.md", &h(&[])).is_err());
    // but it lists
    assert_eq!(w.handle(&fs, &ro, "PROPFIND", "/dav/", &h(&[("depth", "1")]), b"").status(), StatusCode::MULTI_STATUS);
}

#[test]
fn finder_locks_before_it_saves() {
    let (w, fs) = drive();
    let r = run(&w, &fs, "LOCK", "/dav/Notes.md", &[("timeout", "Second-3600"), ("depth", "0")], FINDER_LOCK);
    assert_eq!(r.status(), StatusCode::OK);
    let token = r.headers()["lock-token"].to_str().unwrap().to_string();
    assert!(token.starts_with("<opaquelocktoken:") && token.ends_with('>'));
    let s = body(&r);
    assert!(s.contains("<d:exclusive/>") && s.contains("Second-3600") && s.contains("http://www.apple.com/webdav_fs/") && s.contains("/dav/Notes.md"), "{s}");
    let t = token.trim_matches(|c| c == '<' || c == '>');
    // the lock shows in PROPFIND, and stops a second client and a write without it
    assert!(body(&run(&w, &fs, "PROPFIND", "/dav/Notes.md", &[("depth", "0")], "")).contains(t));
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Notes.md", &[], FINDER_LOCK).status(), StatusCode::LOCKED);
    assert_eq!(w.check_write(&alex(), "Notes.md", &h(&[])).unwrap_err().status(), StatusCode::LOCKED);
    assert_eq!(run(&w, &fs, "DELETE", "/dav/Notes.md", &[], "").status(), StatusCode::LOCKED);
    assert_eq!(run(&w, &fs, "MOVE", "/dav/Notes.md", &[("destination", "/dav/n2")], "").status(), StatusCode::LOCKED);
    // with the token (an If header, the way Finder and Office send it) it goes through
    let ifh = format!("(<{t}>)");
    assert!(w.check_write(&alex(), "Notes.md", &h(&[("if", &ifh)])).is_ok());
    // a refresh: LOCK with no body and the token
    let r = run(&w, &fs, "LOCK", "/dav/Notes.md", &[("if", &ifh), ("timeout", "Second-7200")], "");
    assert_eq!(r.status(), StatusCode::OK);
    assert!(body(&r).contains("Second-7200"));
    // UNLOCK
    assert_eq!(run(&w, &fs, "UNLOCK", "/dav/Notes.md", &[("lock-token", &token)], "").status(), StatusCode::NO_CONTENT);
    assert_eq!(run(&w, &fs, "UNLOCK", "/dav/Notes.md", &[("lock-token", &token)], "").status(), StatusCode::CONFLICT, "already gone");
    assert!(w.check_write(&alex(), "Notes.md", &h(&[])).is_ok());
}

#[test]
fn locks_cover_folders_below_and_belong_to_one_person() {
    let (w, fs) = drive();
    let r = run(&w, &fs, "LOCK", "/dav/Documents/", &[("depth", "infinity")], FINDER_LOCK);
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(w.check_write(&alex(), "Documents/Budget 2026.txt", &h(&[])).unwrap_err().status(), StatusCode::LOCKED, "inside a deep lock");
    assert!(w.check_write(&alex(), "Photos/a.jpg", &h(&[])).is_ok());
    // deleting the folder above a locked file is refused too
    let (w2, fs2) = drive();
    run(&w2, &fs2, "LOCK", "/dav/Documents/Budget%202026.txt", &[], FINDER_LOCK);
    assert_eq!(run(&w2, &fs2, "DELETE", "/dav/Documents/", &[], "").status(), StatusCode::LOCKED);
    // someone else's drive is another lock space
    let sam = Principal { sub: "u_sam".into(), username: "sam".into(), scopes: vec!["files:write".into()], name: None };
    assert!(w2.check_write(&sam, "Documents/Budget 2026.txt", &h(&[])).is_ok());
    // a shared lock lets another shared lock in
    let shared = FINDER_LOCK.replace("<D:exclusive/>", "<D:shared/>");
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Notes.md", &[], &shared).status(), StatusCode::OK);
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Notes.md", &[], &shared).status(), StatusCode::OK);
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Notes.md", &[], FINDER_LOCK).status(), StatusCode::LOCKED);
}

#[test]
fn a_lock_on_a_new_name_answers_201_and_needs_its_folder() {
    let (w, fs) = drive();
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Documents/new.txt", &[], FINDER_LOCK).status(), StatusCode::CREATED);
    assert_eq!(run(&w, &fs, "LOCK", "/dav/Nope/new.txt", &[], FINDER_LOCK).status(), StatusCode::CONFLICT);
}

#[test]
fn timeouts_are_clamped() {
    let (w, fs) = drive();
    let s = body(&run(&w, &fs, "LOCK", "/dav/Notes.md", &[("timeout", "Infinite, Second-4100000000")], FINDER_LOCK));
    assert!(s.contains("Second-86400"), "{s}");
}

#[test]
fn dates_round_trip() {
    let ms = 1_796_205_600_000;
    assert_eq!(http_date(ms), "Wed, 02 Dec 2026 10:00:00 GMT");
    assert_eq!(iso_date(ms), "2026-12-02T10:00:00Z");
    assert_eq!(parse_date("Wed, 02 Dec 2026 10:00:00 GMT"), Some(ms));
    assert_eq!(parse_date("2026-12-02T10:00:00Z"), Some(ms));
    assert_eq!(parse_date("2026-12-02T10:00:00.500Z"), Some(ms + 500));
    assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(parse_date("tomorrow"), None);
}

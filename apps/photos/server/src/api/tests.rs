//! The API's security rules over HTTP, on a throwaway library in the temp folder (never the real
//! share): media types and headers, share links with downloads off, symlinks, roles, share
//! passwords, error messages and where sign-in lives.
use super::*;
use axum::body::Bytes;
use axum::http::HeaderMap;

const TINY: &[u8] = include_bytes!("../../testdata/backup/tiny.jpg");
const MOV: &[u8] = include_bytes!("../../testdata/backup/tiny.mov");
const SECRET: &str = "a-gateway-secret-of-at-least-32-characters";

struct T {
    ctx: Ctx,
    root: std::path::PathBuf,
}
impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// libvips, set up once for the whole test binary the way `main` does (first use from several
/// test threads at once is not safe).
fn vips() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let app = libvips::VipsApp::new("photos-test", false).expect("init libvips");
        app.concurrency_set(1);
        app.cache_set_max(0);
        std::mem::forget(app);
    });
}

fn setup() -> T {
    vips();
    let root = std::env::temp_dir().join(format!("photos-api-test-{}", auth::random_token(9).replace(['-', '_'], "x")));
    let (lib, app, data) = (root.join("photos"), root.join("appdata"), root.join("data"));
    for d in [&lib, &app, &data] {
        std::fs::create_dir_all(d).unwrap();
    }
    let db = crate::db::Db::open(&data.join("catalog.db"), 2).unwrap();
    let exif = crate::exif::ExifPool::new(1).unwrap();
    T { ctx: Ctx { db, exif, library: lib, appdata: app, data, expected: Default::default(), generation: Default::default() }, root }
}

/// The app behind the gateway (`gateway: Some`) or a library on its own with an owner session.
fn app(t: &T, gateway: bool) -> (Router, Option<String>) {
    let st = AppState {
        ctx: t.ctx.clone(),
        throttle: Arc::new(crate::shares::Throttle::new()),
        ownwing_id: Arc::new(crate::ownwing_id::OwnWingId::new(Err("off in tests".into()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "http://localhost")),
        secure_cookies: true,
        gateway: gateway.then(|| Arc::from(SECRET)),
        started: 0,
        wake_jobs: Arc::new(|| {}),
        index: Default::default(),
    };
    let cookie = (!gateway).then(|| format!("photos_session={}", t.ctx.db.write(|c| auth::create_session(c, Some("test"), None)).unwrap()));
    (router(st, t.root.join("web")), cookie)
}

/// Headers the gateway adds for a signed-in person with these scopes.
fn person(scopes: &str) -> Vec<(&'static str, String)> {
    vec![(auth::GATEWAY_SECRET_HEADER, SECRET.into()), (auth::GATEWAY_SUB_HEADER, "u_abcdefgh23".into()), (auth::GATEWAY_SCOPES_HEADER, scopes.into())]
}

async fn call(app: &Router, method: &str, uri: &str, headers: &[(&str, String)], body: Option<Value>) -> (StatusCode, HeaderMap, Bytes) {
    let mut b = axum::http::Request::builder().method(method).uri(uri);
    for (k, v) in headers {
        b = b.header(*k, v);
    }
    let req = match body {
        Some(v) => b.header("content-type", "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let r = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (r.status(), r.headers().clone());
    (status, headers, axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap())
}

fn h(headers: &HeaderMap, name: &str) -> String {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string()
}

/// A file in the library and its catalogue row; `mime` is what exiftool would have said.
fn add(t: &T, rel: &str, bytes: &[u8], kind: &str, mime: &str, codec: Option<&str>) -> i64 {
    let p = t.ctx.library.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    t.ctx.db.write(|c| {
        c.execute(
            "INSERT INTO asset(kind, taken_at, taken_src, width, height, mime, video_codec, thumb_key, created_at, updated_at) VALUES(?1, 0, 'mtime', 1, 1, ?2, ?3, abs(random() % 1000000000) + 1, 0, 0)",
            params![kind, mime, codec],
        )?;
        let id = c.last_insert_rowid();
        c.execute("INSERT INTO file(asset_id, rel_path, folder, size, mtime_ns, ctime_ns, inode, seen_at) VALUES(?1,?2,?3,?4,0,0,?1,0)", params![id, rel, library::folder_of(rel), bytes.len() as i64])?;
        Ok(id)
    })
    .unwrap()
}

fn assert_media_headers(hd: &HeaderMap, what: &str) {
    assert_eq!(h(hd, "x-content-type-options"), "nosniff", "{what}");
    assert_eq!(h(hd, "content-security-policy"), "sandbox; default-src 'none'", "{what}");
}

const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>fetch('/api/timeline')</script></svg>"#;
const HTML: &[u8] = b"<!doctype html><html><body><script>fetch('/api/timeline')</script></body></html>";

/// A web page or an SVG disguised as a photo is served as the photo type its name says (which a
/// browser can't run), never as what exiftool reads in it, and never sniffed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disguised_files_get_their_extension_type() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let svg = add(&t, "Camera/x.png", SVG, "photo", "image/svg+xml", None);
    let html = add(&t, "Camera/y.jpg", HTML, "photo", "text/html", None);
    for (id, ct) in [(svg, "image/png"), (html, "image/jpeg")] {
        for route in ["original", "full"] {
            let (s, hd, body) = call(&app, "GET", &format!("/api/{route}/{id}"), &c, None).await;
            assert_eq!(s, StatusCode::OK, "{route} {id}");
            assert_eq!(h(&hd, "content-type"), ct, "{route} {id}");
            assert_media_headers(&hd, route);
            assert!(!body.is_empty());
        }
    }
    let (_, hd, _) = call(&app, "GET", &format!("/api/original/{svg}"), &c, None).await;
    assert!(h(&hd, "content-disposition").starts_with("inline; filename*=UTF-8''x.png"));
    // a name outside the image and video types: bytes to save, never shown
    let odd = add(&t, "Camera/z.svg", SVG, "photo", "image/svg+xml", None);
    let (s, hd, _) = call(&app, "GET", &format!("/api/original/{odd}"), &c, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h(&hd, "content-type"), "application/octet-stream");
    assert!(h(&hd, "content-disposition").starts_with("attachment;"));
    assert_media_headers(&hd, "odd");
    // every type the library holds has a type of its own
    for ext in library::IMAGE_EXT.iter().chain(library::VIDEO_EXT) {
        let ct = media::content_type(ext).unwrap_or_else(|| panic!("{ext} has no type"));
        assert!(ct.starts_with("image/") || ct.starts_with("video/"));
        assert!(!ct.contains("svg") && !ct.contains("html") && !ct.contains("xml"));
    }
    assert_eq!(media::content_type("svg"), None);
    assert_eq!(media::content_type("html"), None);
}

/// Thumbnails, face crops and the public variants carry the same headers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_media_answer_has_the_headers() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let id = add(&t, "Camera/IMG_1.jpg", TINY, "photo", "image/jpeg", None);
    let key: i64 = t.ctx.db.read(|c| Ok(c.query_row("SELECT thumb_key FROM asset WHERE id=?1", [id], |r| r.get(0))?)).unwrap();
    crate::thumbs::generate(&t.ctx, id).unwrap();
    let k = format!("{:016x}", key as u64);
    let (s, hd, _) = call(&app, "GET", &format!("/t/{k}/s"), &c, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_media_headers(&hd, "thumb");
    let (_, _, b) = call(&app, "POST", "/api/shares", &c, Some(json!({"ids": [id], "allow_download": true}))).await;
    let token = serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string();
    for uri in [format!("/api/public/{token}/t/{k}/s"), format!("/api/public/{token}/full/{id}"), format!("/api/public/{token}/original/{id}")] {
        let (s, hd, _) = call(&app, "GET", &uri, &[], None).await;
        assert_eq!(s, StatusCode::OK, "{uri}");
        assert_media_headers(&hd, &uri);
    }
}

/// With downloads off, a link never gives the original file: the photo is a new JPEG with no
/// metadata, the video only the browser copy.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_with_downloads_off_gives_no_originals() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    assert!(TINY.windows(6).any(|w| w == b"Exif\0\0"), "the test photo carries EXIF");
    let photo = add(&t, "Camera/IMG_1.jpg", TINY, "photo", "image/jpeg", None);
    let clip = add(&t, "Camera/IMG_2.mov", MOV, "video", "video/quicktime", Some("avc1"));
    let link = |dl: bool| {
        let app = app.clone();
        let c = c.clone();
        async move {
            let (s, _, b) = call(&app, "POST", "/api/shares", &c, Some(json!({"ids": [photo, clip], "allow_download": dl}))).await;
            assert_eq!(s, StatusCode::OK);
            serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string()
        }
    };
    let off = link(false).await;
    assert_eq!(call(&app, "GET", &format!("/api/public/{off}/original/{photo}"), &[], None).await.0, StatusCode::FORBIDDEN);
    let (s, hd, body) = call(&app, "GET", &format!("/api/public/{off}/full/{photo}"), &[], None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h(&hd, "content-type"), "image/jpeg");
    assert_media_headers(&hd, "shared full");
    assert!(body.starts_with(&[0xFF, 0xD8]), "a JPEG");
    assert_ne!(&body[..], TINY, "not the original file");
    assert!(!body.windows(6).any(|w| w == b"Exif\0\0"), "no EXIF");
    assert!(!body.windows(11).any(|w| w == b"ICC_PROFILE"), "no ICC profile");
    assert!(!body.windows(19).any(|w| w == b"2026:05:04 10:11:12"), "no date");
    assert!(!body.windows(4).any(|w| w == b"http"), "no XMP");
    // the video: only ever the browser copy (here not made yet: 202), never the file itself
    let (s, _, body) = call(&app, "GET", &format!("/api/public/{off}/video/{clip}"), &[], None).await;
    assert_eq!(s, StatusCode::ACCEPTED);
    assert_ne!(&body[..], MOV);
    let queued: i64 = t.ctx.db.read(|c| Ok(c.query_row("SELECT count(*) FROM job WHERE kind='proxy' AND asset_id=?1", [clip], |r| r.get(0))?)).unwrap();
    assert_eq!(queued, 1);

    // downloads on: the originals, as before
    let on = link(true).await;
    let (s, _, body) = call(&app, "GET", &format!("/api/public/{on}/full/{photo}"), &[], None).await;
    assert_eq!((s, &body[..]), (StatusCode::OK, TINY));
    let (s, _, body) = call(&app, "GET", &format!("/api/public/{on}/video/{clip}"), &[], None).await;
    assert_eq!((s, &body[..]), (StatusCode::OK, MOV));
    let (s, _, body) = call(&app, "GET", &format!("/api/public/{on}/original/{photo}"), &[], None).await;
    assert_eq!((s, &body[..]), (StatusCode::OK, TINY));
}

/// A catalogued photo swapped for a symlink (to someone else's catalogue, say) is not served.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn symlinked_media_is_refused() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let secret = t.root.join("data/someone-else.db");
    std::fs::write(&secret, b"SQLite format 3\0 private").unwrap();
    let photo = add(&t, "Camera/IMG_1.jpg", TINY, "photo", "image/jpeg", None);
    let heic = add(&t, "Camera/IMG_2.heic", TINY, "photo", "image/heic", None);
    let clip = add(&t, "Camera/IMG_3.mov", MOV, "video", "video/quicktime", Some("avc1"));
    for rel in ["Camera/IMG_1.jpg", "Camera/IMG_2.heic", "Camera/IMG_3.mov"] {
        let p = t.ctx.library.join(rel);
        std::fs::remove_file(&p).unwrap();
        std::os::unix::fs::symlink(&secret, &p).unwrap();
    }
    for uri in [format!("/api/original/{photo}"), format!("/api/full/{photo}"), format!("/api/video/{clip}"), format!("/api/original/{clip}")] {
        let (s, _, body) = call(&app, "GET", &uri, &c, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{uri}");
        assert!(!body.windows(7).any(|w| w == b"private"), "{uri}");
    }
    // the derived full JPEG and the video proxy read only through the safe open
    assert!(media::full_jpeg(&t.ctx, "Camera/IMG_2.heic", 1).is_err());
    assert!(media::shared_jpeg(&t.ctx, "Camera/IMG_1.jpg", 2).is_err());
    assert!(media::make_proxy(&t.ctx, clip).is_err());
    // nor are thumbnails made from them (a public link shows thumbnails)
    assert!(crate::thumbs::generate(&t.ctx, photo).is_err());
    assert!(crate::thumbs::generate(&t.ctx, clip).is_err());
    let _ = heic;
}

/// Fewer days in the trash deletes photos for good sooner: it needs the purge role.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lowering_trash_days_needs_the_purge_role() {
    let t = setup();
    let (app, _) = app(&t, true);
    let days = || t.ctx.db.read(|c| Ok(db::setting(c, "trash_days", crate::fileops::TRASH_DAYS, 1, 365))).unwrap();
    let member = person("library links");
    let (s, _, b) = call(&app, "POST", "/api/settings", &member, Some(json!({"trash_days": 1}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{}", String::from_utf8_lossy(&b));
    assert_eq!(days(), 30);
    // nothing else in the same request is applied either
    assert_eq!(call(&app, "POST", "/api/settings", &member, Some(json!({"trash_days": 7, "nightly_hour": 4}))).await.0, StatusCode::FORBIDDEN);
    // keeping or raising it is anyone's
    assert_eq!(call(&app, "POST", "/api/settings", &member, Some(json!({"trash_days": 60}))).await.0, StatusCode::OK);
    assert_eq!(days(), 60);
    assert_eq!(call(&app, "POST", "/api/settings", &member, Some(json!({"nightly_hour": 3}))).await.0, StatusCode::OK);
    // with purge: any value
    assert_eq!(call(&app, "POST", "/api/settings", &person("library purge"), Some(json!({"trash_days": 1}))).await.0, StatusCode::OK);
    assert_eq!(days(), 1);
    // without the gateway's secret: nobody
    let forged = vec![(auth::GATEWAY_SECRET_HEADER, "x".repeat(42)), (auth::GATEWAY_SUB_HEADER, "owner".into()), (auth::GATEWAY_SCOPES_HEADER, "library purge".into())];
    assert_eq!(call(&app, "POST", "/api/settings", &forged, Some(json!({"trash_days": 5}))).await.0, StatusCode::UNAUTHORIZED);
    // emptying the trash and making links keep their roles too
    assert_eq!(call(&app, "POST", "/api/trash/empty", &member, Some(json!({}))).await.0, StatusCode::FORBIDDEN);
}

/// A link's password cookie is the link's alone (`Secure`, its own path); wrong guesses lock out
/// only that client on that link.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn share_passwords_per_link_and_client() {
    let t = setup();
    let (app, _) = app(&t, true);
    let id = add(&t, "Camera/IMG_1.jpg", TINY, "photo", "image/jpeg", None);
    let owner = person("library links");
    let make = |pw: &str| {
        let (app, owner) = (app.clone(), owner.clone());
        let pw = pw.to_string();
        async move {
            let (_, _, b) = call(&app, "POST", "/api/shares", &owner, Some(json!({"ids": [id], "password": pw}))).await;
            serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string()
        }
    };
    let (a, b) = (make("sesame").await, make("sesame").await);
    let from = |ip: &str| vec![(auth::GATEWAY_SECRET_HEADER, SECRET.to_string()), (auth::GATEWAY_CLIENT_HEADER, ip.to_string())];
    let unlock = |token: &str, ip: &str, pw: &str| {
        let (app, token, h, pw) = (app.clone(), token.to_string(), from(ip), pw.to_string());
        async move { call(&app, "POST", &format!("/api/public/{token}/unlock"), &h, Some(json!({"password": pw}))).await }
    };
    for _ in 0..5 {
        assert_eq!(unlock(&a, "10.0.0.9", "guess").await.0, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(unlock(&a, "10.0.0.9", "sesame").await.0, StatusCode::TOO_MANY_REQUESTS, "the guesser waits");
    assert_eq!(unlock(&b, "10.0.0.9", "guess").await.0, StatusCode::UNAUTHORIZED, "other links aren't locked");
    let (s, hd, _) = unlock(&a, "10.0.0.2", "sesame").await;
    assert_eq!(s, StatusCode::OK, "someone else on the same link isn't locked out");
    let cookie = h(&hd, "set-cookie");
    let name = crate::shares::cookie_name(&a);
    assert!(cookie.starts_with(&format!("{name}=")), "{cookie}");
    assert!(cookie.contains(&format!("Path=/api/public/{a};")) && cookie.contains("HttpOnly") && cookie.ends_with("; Secure"), "{cookie}");
    let pair = cookie.split(';').next().unwrap().to_string();
    let (_, _, info) = call(&app, "GET", &format!("/api/public/{a}"), &[("cookie", pair.clone())], None).await;
    assert_eq!(serde_json::from_slice::<Value>(&info).unwrap()["locked"], false);
    // the same cookie doesn't open the other link
    let (_, _, info) = call(&app, "GET", &format!("/api/public/{b}"), &[("cookie", pair)], None).await;
    assert_eq!(serde_json::from_slice::<Value>(&info).unwrap()["locked"], true);
}

/// Internal errors reach the log; the client gets a plain message, without paths.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn internal_errors_say_nothing_inside() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let id = add(&t, "Camera/IMG_1.heic", b"not really a picture", "photo", "image/heic", None);
    let (s, _, b) = call(&app, "POST", "/api/shares", &c, Some(json!({"ids": [id], "allow_download": false}))).await;
    assert_eq!(s, StatusCode::OK);
    let token = serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string();
    for uri in [format!("/api/public/{token}/full/{id}"), format!("/api/full/{id}")] {
        let (s, _, body) = call(&app, "GET", &uri, &c, None).await;
        assert_eq!(s, StatusCode::INTERNAL_SERVER_ERROR, "{uri}");
        let msg = serde_json::from_slice::<Value>(&body).unwrap()["error"].as_str().unwrap().to_string();
        assert!(!msg.contains('/') && !msg.contains("vips") && !msg.contains("heic"), "{msg}");
    }
}

/// Behind the gateway a library has no sign-in of its own; on its own, sign-in takes JSON only.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_in_lives_in_one_place() {
    let t = setup();
    let (behind, _) = app(&t, true);
    for (m, uri) in [("POST", "/api/auth/phone"), ("POST", "/auth/events"), ("GET", "/auth/callback?code=x&state=y&iss=https%3A%2F%2Fownwing.ownwing.localhost")] {
        let (s, hd, _) = call(&behind, m, uri, &[], Some(json!({"token": "x"}))).await;
        assert_ne!(s, StatusCode::OK, "{m} {uri}");
        assert!(hd.get("set-cookie").is_none(), "{m} {uri}");
    }
    let (alone, _) = app(&t, false);
    let req = axum::http::Request::builder().method("POST").uri("/api/auth/phone").header("content-type", "text/plain").body(Body::from(r#"{"token":"x","y":"="}"#)).unwrap();
    assert_eq!(alone.clone().oneshot(req).await.unwrap().status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    // a JSON exchange is looked at (and refused: OwnWing is off in tests)
    let (s, _, _) = call(&alone, "POST", "/api/auth/phone", &[], Some(json!({"token": "x"}))).await;
    assert_eq!(s, StatusCode::INTERNAL_SERVER_ERROR);
    // signing out clears the cookie with the flags it was set with
    let (s, hd, _) = call(&alone, "POST", "/api/logout", &[], None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(h(&hd, "set-cookie").ends_with("Max-Age=0; Secure"), "{}", h(&hd, "set-cookie"));
}

/// The safe open still feeds every reader: libvips through the fd path, ffmpeg through its stdin.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn derived_media_reads_through_the_open_file() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let clip = add(&t, "Camera/IMG_3.mov", MOV, "video", "video/quicktime", Some("avc1"));
    let still = add(&t, "Camera/IMG_4.heic", TINY, "photo", "image/heic", None);
    crate::thumbs::generate(&t.ctx, clip).unwrap();
    crate::thumbs::generate(&t.ctx, still).unwrap();
    media::make_proxy(&t.ctx, clip).unwrap();
    let (s, hd, body) = call(&app, "GET", &format!("/api/full/{still}"), &c, None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "image/jpeg"));
    assert!(body.starts_with(&[0xFF, 0xD8]));
    // downloads off: the video is the proxy just made, not the file
    let (_, _, b) = call(&app, "POST", "/api/shares", &c, Some(json!({"ids": [clip], "allow_download": false}))).await;
    let token = serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string();
    let (s, hd, body) = call(&app, "GET", &format!("/api/public/{token}/video/{clip}"), &[], None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "video/mp4"));
    assert_media_headers(&hd, "proxy");
    assert!(!body.is_empty() && &body[..] != MOV);
}

/// The search every OwnWing app answers (packages/contracts/workspace § Search): with `limit`, the same
/// search as Photos' own as JSON hits; without it, Photos' binary records as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_with_a_limit_answers_the_shared_hits() {
    let t = setup();
    let beach = add(&t, "Trips/beach-day.jpg", TINY, "photo", "image/jpeg", None);
    let clip = add(&t, "Trips/beach-waves.mov", MOV, "video", "video/quicktime", Some("avc1"));
    let _other = add(&t, "Camera/IMG_9.jpg", TINY, "photo", "image/jpeg", None);
    t.ctx.db.write(|c| {
        c.execute("INSERT INTO place(id, name, name_fr, country) VALUES(1, 'Lisbon', 'Lisbonne', 'Portugal')", [])?;
        // 2025-08-15 12:34:56 on the photographer's clock, two hours east of UTC
        c.execute("UPDATE asset SET taken_at=1755261296, tz_offset=120, place_id=1, thumb_key=42 WHERE id=?1", [beach])?;
        c.execute("UPDATE asset SET taken_at=1755261000, thumb_key=43 WHERE id=?1", [clip])?;
        c.execute("INSERT INTO caption(asset_id, text, model) VALUES(?1, 'Waves on a sandy shore.', 'test')", [clip])?;
        for (id, name) in [(beach, "beach-day.jpg"), (clip, "beach-waves.mov")] {
            c.execute("INSERT INTO fts_asset(rowid, name, folder) VALUES(?1, ?2, 'Trips')", params![id, name])?;
        }
        Ok(())
    })
    .unwrap();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let (s, hd, body) = call(&app, "GET", "/api/search?q=beach&limit=5", &c, None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "application/json"));
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["app"], "photos");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{v}");
    let hit = items.iter().find(|i| i["id"] == beach.to_string()).unwrap();
    assert_eq!(
        *hit,
        json!({
            "id": beach.to_string(), "title": "beach-day.jpg", "subtitle": "2025-08-15 · Lisbon, Portugal", "kind": "photo",
            "url": format!("/search?q=beach&photo={beach}"), "date": (1_755_261_296i64 - 7200) * 1000, "thumb": "/t/000000000000002a/s",
        })
    );
    let vid = items.iter().find(|i| i["id"] == clip.to_string()).unwrap();
    assert_eq!((vid["kind"].as_str(), vid["title"].as_str(), vid["thumb"].as_str()), (Some("video"), Some("beach-waves.mov"), Some("/t/000000000000002b/s")));
    assert_eq!(vid["subtitle"], "2025-08-15", "no place: the day only");
    // at most `limit` (1..50); an empty question finds nothing; an unreadable limit is 20
    let (_, _, body) = call(&app, "GET", "/api/search?q=beach&limit=0", &c, None).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["items"].as_array().unwrap().len(), 1);
    let (s, _, body) = call(&app, "GET", "/api/search?q=&limit=10", &c, None).await;
    assert_eq!((s, serde_json::from_slice::<Value>(&body).unwrap()), (StatusCode::OK, json!({"app": "photos", "items": []})));
    let (_, _, body) = call(&app, "GET", "/api/search?q=beach&limit=lots", &c, None).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["items"].as_array().unwrap().len(), 2);
    // in French, the place's French name
    let fr = [c[0].clone(), ("accept-language", "fr".to_string())];
    let (_, _, body) = call(&app, "GET", "/api/search?q=beach&limit=5", &fr, None).await;
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["subtitle"] == "2025-08-15 · Lisbonne, Portugal"), "{v}");
    // without `limit`: Photos' own binary records, untouched
    let (s, hd, body) = call(&app, "GET", "/api/search?q=beach", &c, None).await;
    assert_eq!((s, h(&hd, "content-type").as_str(), h(&hd, "x-search-count").as_str(), body.len()), (StatusCode::OK, "application/octet-stream", "2", 64));
    let (s, _, _) = call(&app, "GET", "/api/search?q=", &c, None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // a private photo stays in Photos' own search, never in the one across the apps
    t.ctx.db.write(|c| { c.execute("UPDATE asset SET private=1 WHERE id=?1", [beach])?; Ok(()) }).unwrap();
    let (_, _, body) = call(&app, "GET", "/api/search?q=beach&limit=5", &c, None).await;
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["items"].as_array().unwrap().iter().map(|i| i["id"].clone()).collect::<Vec<_>>(), vec![json!(clip.to_string())], "{v}");
    let (_, _, body) = call(&app, "GET", "/api/search?q=beach&limit=1", &c, None).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["items"][0]["id"], clip.to_string(), "the limit counts what is shown");
    t.ctx.db.write(|c| { c.execute("UPDATE asset SET private=0 WHERE id=?1", [beach])?; Ok(()) }).unwrap();
    // signed out: nothing
    assert_eq!(call(&app, "GET", "/api/search?q=beach&limit=5", &[], None).await.0, StatusCode::UNAUTHORIZED);
    // behind the gateway, the person's own library answers the same
    let (behind, _) = app_alone_or_behind(&t, true);
    let (s, _, body) = call(&behind, "GET", "/api/search?q=waves&limit=5", &person("library"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["items"][0]["id"], clip.to_string());
}

fn app_alone_or_behind(t: &T, gateway: bool) -> (Router, Option<String>) {
    app(t, gateway)
}

const ISS: &str = "https://ownwing.ownwing.localhost";

fn signed(key: &ed25519_dalek::SigningKey, claims: &Value) -> String {
    use base64::Engine;
    use ed25519_dalek::Signer;
    let e = |b: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
    let (h, p) = (e(br#"{"alg":"EdDSA","typ":"JWT","kid":"t"}"#), e(claims.to_string().as_bytes()));
    format!("{h}.{p}.{}", e(&key.sign(format!("{h}.{p}").as_bytes()).to_bytes()))
}

/// An event token from OwnWing for `sub` (`evt`, plus `extra` claims).
fn event(key: &ed25519_dalek::SigningKey, sub: &str, evt: &str, extra: Value) -> String {
    let n = db::now();
    let mut c = json!({"iss": ISS, "sub": sub, "aud": "photos", "iat": n, "exp": n + 120, "jti": auth::random_token(16), "evt": evt});
    for (k, v) in extra.as_object().unwrap() {
        c[k] = v.clone();
    }
    signed(key, &c)
}

/// A library on its own answers OwnWing's service calls for its owner only: storage, export,
/// and never an erase; anyone else has nothing here. And a `logout` ends only its sessions.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_library_alone_answers_service_calls_for_its_owner() {
    let t = setup();
    let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
    let st = AppState {
        ctx: t.ctx.clone(),
        throttle: Arc::new(crate::shares::Throttle::new()),
        ownwing_id: Arc::new(crate::ownwing_id::OwnWingId::new(Ok(key.verifying_key()), ISS, ISS, "http://localhost")),
        secure_cookies: true,
        gateway: None,
        started: 0,
        wake_jobs: Arc::new(|| {}),
        index: Default::default(),
    };
    let app = router(st, t.root.join("web"));
    add(&t, "Camera/IMG_1.jpg", TINY, "photo", "image/jpeg", None);
    add(&t, "Camera/IMG_2.mov", MOV, "video", "video/quicktime", Some("avc1"));
    std::fs::write(t.ctx.appdata.join("kept"), [0u8; 7]).unwrap();
    let svc = |tok: String| vec![("x-ownwing-service", tok)];
    // nobody else: no header, a forged key, an event of another kind, an expired one
    assert_eq!(call(&app, "GET", "/api/usage", &[], None).await.0, StatusCode::UNAUTHORIZED);
    let forged = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]);
    assert_eq!(call(&app, "GET", "/api/usage", &svc(event(&forged, "owner", "usage", json!({}))), None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, "GET", "/api/usage", &svc(event(&key, "owner", "export", json!({}))), None).await.0, StatusCode::UNAUTHORIZED);
    let n = db::now();
    let old = event(&key, "owner", "usage", json!({"iat": n - 400, "exp": n - 100}));
    assert_eq!(call(&app, "GET", "/api/usage", &svc(old), None).await.0, StatusCode::UNAUTHORIZED);
    // the owner's storage: the library, its data (the catalogue) and app data
    let tok = event(&key, "owner", "usage", json!({}));
    let (s, _, body) = call(&app, "GET", "/api/usage", &svc(tok.clone()), None).await;
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!((s, v["app"].as_str(), v["items"].as_i64()), (StatusCode::OK, Some("photos"), Some(2)), "{v}");
    let files = (TINY.len() + MOV.len() + 7) as i64;
    assert!(v["bytes"].as_i64().unwrap() > files, "the library, app data and the catalogue: {v}");
    // each token once
    assert_eq!(call(&app, "GET", "/api/usage", &svc(tok), None).await.0, StatusCode::UNAUTHORIZED);
    // someone else has nothing in a library on its own
    let (_, _, body) = call(&app, "GET", "/api/usage", &svc(event(&key, "u_abcdefgh23", "usage", json!({}))), None).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"app": "photos", "bytes": 0, "items": 0}));
    assert_eq!(call(&app, "POST", "/api/export", &svc(event(&key, "u_abcdefgh23", "export", json!({}))), None).await.0, StatusCode::NO_CONTENT);
    let (s, _, body) = call(&app, "POST", "/api/erase", &svc(event(&key, "u_abcdefgh23", "erase", json!({}))), None).await;
    assert_eq!((s, serde_json::from_slice::<Value>(&body).unwrap()), (StatusCode::OK, json!({"app": "photos", "erased": true})));
    // the owner's export is their library as it is; the owner is never erased
    let (s, hd, body) = call(&app, "POST", "/api/export", &svc(event(&key, "owner", "export", json!({}))), None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "application/zip"));
    assert!(body.starts_with(b"PK\x03\x04") && body[body.len() - 22..].starts_with(b"PK\x05\x06"));
    let has = |needle: &[u8]| body.windows(needle.len()).any(|w| w == needle);
    assert!(has(b"Photos/Camera/IMG_1.jpg") && has(b"Photos/Camera/IMG_2.mov") && has(TINY), "the files as they are");
    let (s, _, _) = call(&app, "POST", "/api/erase", &svc(event(&key, "owner", "erase", json!({}))), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(t.ctx.library.join("Camera/IMG_1.jpg").is_file());

    // OwnWing's logout of one session ends only the sessions it started
    let (one, two) = t.ctx.db.write(|c| Ok((auth::create_session(c, None, Some("b_one"))?, auth::create_session(c, None, Some("d_two"))?))).unwrap();
    let signed_in = async |tok: &str| {
        let (_, _, b) = call(&app, "GET", "/api/session", &[("cookie", format!("photos_session={tok}"))], None).await;
        serde_json::from_slice::<Value>(&b).unwrap()["signed_in"] == true
    };
    assert!(signed_in(&one).await && signed_in(&two).await);
    // without its session, a logout does nothing (never a revoke)
    assert_eq!(call(&app, "POST", "/auth/events", &[], Some(json!({"token": event(&key, "owner", "logout", json!({}))}))).await.0, StatusCode::OK);
    assert!(signed_in(&one).await && signed_in(&two).await);
    assert_eq!(call(&app, "POST", "/auth/events", &[], Some(json!({"token": event(&key, "owner", "logout", json!({"sid": "b_one"}))}))).await.0, StatusCode::OK);
    assert!(!signed_in(&one).await, "the browser that signed out");
    assert!(signed_in(&two).await, "the phone stays signed in");
}

/// A face crop is a cached WebP; `?format=jpeg` is the same crop as a JPEG (a contact's photo in
/// Contacts: phones don't read WebP), made on the spot and never cached in place of the WebP.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_face_crop_can_be_a_jpeg() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = vec![("cookie", cookie.unwrap())];
    let still = add(&t, "Camera/IMG_5.jpg", TINY, "photo", "image/jpeg", None);
    crate::thumbs::generate(&t.ctx, still).unwrap();
    let face = t
        .ctx
        .db
        .write(|c| {
            c.execute("INSERT INTO person(name, created_at) VALUES('Sample Person', 0)", [])?;
            c.execute("INSERT INTO face(asset_id, person_id, x, y, w, h, score, embedding) VALUES(?1, 1, 0, 0, 1, 1, 0.9, zeroblob(4))", [still])?;
            Ok(c.last_insert_rowid())
        })
        .unwrap();
    let (s, hd, body) = call(&app, "GET", &format!("/api/face/{face}?format=jpeg"), &c, None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "image/jpeg"));
    assert!(body.starts_with(&[0xFF, 0xD8]));
    let (s, hd, body) = call(&app, "GET", &format!("/api/face/{face}"), &c, None).await;
    assert_eq!((s, h(&hd, "content-type").as_str()), (StatusCode::OK, "image/webp"));
    assert!(body.starts_with(b"RIFF"));
    // the cached WebP stays what plain asks get, whichever came first
    let (_, hd, _) = call(&app, "GET", &format!("/api/face/{face}?format=jpeg"), &c, None).await;
    assert_eq!(h(&hd, "content-type"), "image/jpeg");
}

/// The cookie with these headers added.
fn with(cookie: &str, extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut v = vec![("cookie", cookie.to_string())];
    v.extend(extra.iter().map(|(k, x)| (*k, x.to_string())));
    v
}

/// A page of a sibling subdomain is the same site, so SameSite=Lax sends the cookie along: a library
/// on its own (the test servers) takes a browser's write only from its own page with `X-Photos`;
/// the phone (a cookie, no `Origin`) and reads pass. Behind the gateway, the gateway checks.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn writes_come_from_photos_own_pages() {
    let t = setup();
    let (app, cookie) = app(&t, false);
    let c = cookie.unwrap();
    let refused: [&[(&'static str, &str)]; 6] = [
        &[("origin", "https://evil.localhost"), ("sec-fetch-site", "same-site")],
        &[("origin", "https://evil.localhost"), ("x-photos", "1")],
        &[("origin", "null"), ("x-photos", "1")],
        &[("sec-fetch-site", "cross-site"), ("x-photos", "1")],
        &[("origin", "http://localhost"), ("sec-fetch-site", "same-site"), ("x-photos", "1")],
        // Photos' own origin, but not its page's call (a form, or a file opened as a page)
        &[("origin", "http://localhost"), ("sec-fetch-site", "same-origin")],
    ];
    for hs in refused {
        for (m, uri) in [("POST", "/api/trash/empty"), ("POST", "/api/settings/rescan"), ("POST", "/api/asset/1/revert"), ("POST", "/api/logout"), ("DELETE", "/api/shares/1")] {
            let (s, _, body) = call(&app, m, uri, &with(&c, hs), None).await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{m} {uri} {hs:?}: {}", String::from_utf8_lossy(&body));
        }
    }
    // the dev server's own page (PHOTOS_INSECURE_COOKIES only) is refused on a real address
    assert_eq!(call(&app, "POST", "/api/logout", &with(&c, &[("origin", "http://127.0.0.1:5178"), ("x-photos", "1")]), None).await.0, StatusCode::FORBIDDEN);
    // Photos' own page, and the phone
    let own = [("origin", "http://localhost"), ("sec-fetch-site", "same-origin"), ("x-photos", "1")];
    for hs in [&own[..], &[]] {
        assert_ne!(call(&app, "POST", "/api/asset/1/revert", &with(&c, hs), None).await.0, StatusCode::FORBIDDEN, "{hs:?}");
        assert_eq!(call(&app, "POST", "/api/settings/rescan", &with(&c, hs), None).await.0, StatusCode::OK, "{hs:?}");
    }
    // reading is never refused, and every answer says no other site may frame it
    let (s, hd, _) = call(&app, "GET", "/api/settings", &with(&c, &[("origin", "https://evil.localhost"), ("sec-fetch-site", "cross-site")]), None).await;
    assert_eq!((s, h(&hd, "content-security-policy").as_str()), (StatusCode::OK, APP_CSP));
    // behind the gateway the library leaves it to the gateway (its requests carry the secret)
    let (gw_app, _) = self::app(&t, true);
    let mut hs = person("library");
    hs.push(("origin", "https://elsewhere.localhost".into()));
    assert_eq!(call(&gw_app, "POST", "/api/settings/rescan", &hs, None).await.0, StatusCode::OK);
    // the refused sign-outs above ended nothing
    let (_, _, body) = call(&app, "GET", "/api/session", &with(&c, &[]), None).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["signed_in"], json!(true));
}

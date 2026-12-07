//! Sharing (P2), through the real router: grants (a viewer can't write, an editor can, a revoked
//! grant loses access at once), the family space, links (expiry, password, downloads off, file
//! requests, home networks only), activity, live changes, and that a shared view never reaches
//! anything outside the shared item. A child of `tests` (tests.rs), so it shares its harness.
use super::*;
use axum::http::HeaderMap;
use futures_util::StreamExt;

const SAM: &str = "u_samsamsams";
const GUS: &str = "u_gusgusgusg";
const HOME: &str = "192.168.1.20";

impl T {
    /// A signed-in person whose OwnWing account is of `kind` (member, child, guest…).
    fn person(&self, sub: &str, usr: &str, scopes: &str, kind: &str) -> String {
        let s = self.session(sub, usr, scopes);
        self.app.shares.saw(sub, Some(kind));
        s
    }

    async fn req(&self, method: &str, uri: &str, headers: &[(&str, &str)], body: Option<Value>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut b = Request::builder().method(method).uri(uri).header("x-files", "1");
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let body = match body {
            Some(v) => {
                b = b.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let r = self.send(b.body(body).unwrap()).await;
        let (s, h) = (r.status(), r.headers().clone());
        (s, h, r.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    /// The same as `req`, with the answer as JSON.
    async fn pub_json(&self, method: &str, uri: &str, headers: &[(&str, &str)], body: Option<Value>) -> (StatusCode, Value) {
        let (s, _, b) = self.req(method, uri, headers, body).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    /// An upload through `<base>/uploads` (a shared view's or a link's): the manifest, then each
    /// chunk; returns the status of the manifest when it is refused, else the last chunk's answer.
    pub(super) async fn upload_via(&self, base: &str, headers: &[(&str, &str)], body: Value, data: &[u8]) -> (StatusCode, Value) {
        let (s, up) = self.pub_json("POST", &format!("{base}/uploads"), headers, Some(body)).await;
        if s != 200 {
            return (s, up);
        }
        let id = up["id"].as_str().unwrap().to_string();
        let chunk = up["chunk"].as_i64().unwrap() as usize;
        let mut last = (s, Value::Null);
        let parts: Vec<&[u8]> = if data.is_empty() { vec![&[]] } else { data.chunks(chunk).collect() };
        for (n, part) in parts.into_iter().enumerate() {
            let d = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(part));
            let mut b = Request::builder().method("PUT").uri(format!("{base}/uploads/{id}/{n}")).header("x-files", "1").header("content-digest", format!("sha-256=:{d}:"));
            for (k, v) in headers {
                b = b.header(*k, *v);
            }
            let r = self.send(b.body(Body::from(part.to_vec())).unwrap()).await;
            let s = r.status();
            let v = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap_or(Value::Null);
            last = (s, v);
            if s != 200 {
                break;
            }
        }
        last
    }

    pub(super) async fn folder(&self, who: &str, parent: i64, name: &str) -> i64 {
        let (s, v) = self.call("POST", "/api/nodes", who, Some(json!({ "parent": parent, "name": name }))).await;
        assert_eq!(s, 200, "{v}");
        v["node"]["id"].as_i64().unwrap()
    }
}

fn names_of(v: &Value) -> Vec<String> {
    v["items"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn grants_viewers_editors_and_revoking() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let sara = t.person(SARA, "sara", "files share links shared", "member");
    let sam = t.person(SAM, "sam", "files share links shared", "member");
    let trip = t.folder(&alex, 1, "Trip").await;
    let plan = t.put(&alex, trip, "plan.txt", b"day one: the coast", json!({})).await["id"].as_i64().unwrap();
    let private = t.folder(&alex, 1, "Private").await;
    let secret = t.put(&alex, private, "secret.txt", b"ALEX-SECRET", json!({})).await["id"].as_i64().unwrap();

    // the people one can share with: everyone Files knows, but oneself
    let (_, v) = t.call("GET", "/api/people", &alex, None).await;
    let subs: Vec<&str> = v["people"].as_array().unwrap().iter().map(|p| p["sub"].as_str().unwrap()).collect();
    assert!(subs.contains(&SARA) && subs.contains(&SAM) && !subs.contains(&"owner"), "{v}");
    assert_eq!(v["family"], true);

    // the suite's shape: {grantee: {kind, sub}, role}
    let (s, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    assert_eq!(s, 200, "{g}");
    assert_eq!((g["grant"]["grantee"]["kind"].as_str(), g["grant"]["grantee"]["sub"].as_str(), g["grant"]["role"].as_str()), (Some("person"), Some(SARA), Some("viewer")));
    let key = g["grant"]["id"].as_str().unwrap().to_string();
    // no sharing My Drive itself, with oneself, or with a role that isn't one
    for (uri, body) in [
        ("/api/nodes/1/grants".to_string(), json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" })),
        (format!("/api/nodes/{trip}/grants"), json!({ "grantee": { "kind": "person", "sub": "owner" }, "role": "viewer" })),
        (format!("/api/nodes/{trip}/grants"), json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "owner" })),
    ] {
        let (s, v) = t.call("POST", &uri, &alex, Some(body)).await;
        assert_eq!(s, 400, "{uri}: {v}");
    }
    let (_, v) = t.call("GET", &format!("/api/nodes/{trip}/sharing"), &alex, None).await;
    assert_eq!(v["grants"].as_array().unwrap().len(), 1, "{v}");

    // Sara sees it in Shared with me, read-only
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!((v["items"][0]["node"]["name"].as_str(), v["items"][0]["role"].as_str(), v["items"][0]["node"]["readonly"].as_bool()), (Some("Trip"), Some("viewer"), Some(true)));
    let (s, v) = t.call("GET", &format!("/api/shared/{key}/nodes/root/children"), &sara, None).await;
    assert_eq!((s.as_u16(), names_of(&v)), (200, vec!["plan.txt".to_string()]), "{v}");
    assert_eq!(v["path"][0]["name"], "Trip");
    let (s, _, b) = t.bytes(&format!("/api/shared/{key}/files/{plan}"), &sara, None).await;
    assert_eq!((s.as_u16(), b.as_slice()), (200, b"day one: the coast".as_slice()));

    // a viewer can't change anything
    let cookie = format!("files_session={sara}");
    let sh = [("cookie", cookie.as_str())];
    let base = format!("/api/shared/{key}");
    let (s, _) = t.call("POST", &format!("{base}/nodes"), &sara, Some(json!({ "name": "Mine" }))).await;
    assert_eq!(s, 403);
    let (s, _) = t.upload_via(&base, &sh, json!({ "name": "x.txt", "size": 1 }), b"x").await;
    assert_eq!(s, 403);
    let (s, _) = t.call("PATCH", &format!("{base}/nodes/{plan}"), &sara, Some(json!({ "name": "mine.txt" }))).await;
    assert_eq!(s, 403);
    let (s, _) = t.call("POST", &format!("{base}/nodes/trash"), &sara, Some(json!({ "ids": [plan.to_string()] }))).await;
    assert_eq!(s, 403);
    assert!(t.files("alex").join("Trip/plan.txt").exists());

    // nothing outside the shared folder is reachable through it
    for uri in [format!("{base}/files/{secret}"), format!("{base}/nodes/{private}/children"), format!("{base}/nodes/{secret}"), format!("{base}/nodes/1/children"), format!("{base}/zip?ids={secret}"), format!("{base}/t/{secret}/s")] {
        let (s, _, body) = t.bytes(&uri, &sara, None).await;
        assert!(s == 404 || s == 400, "{uri}: {s}");
        assert!(!String::from_utf8_lossy(&body).contains("ALEX-SECRET"), "{uri}");
    }
    // nor by someone it isn't shared with, nor by Sara in her own drive's ids
    let (s, _) = t.call("GET", &format!("{base}/nodes/root/children"), &sam, None).await;
    assert_eq!(s, 404);
    let (s, _) = t.call("PATCH", &format!("/api/grants/{key}"), &sara, Some(json!({ "role": "editor" }))).await;
    assert_eq!(s, 404, "only the owner changes a grant");

    // as an editor she can add, rename and trash inside it (not the shared folder itself)
    let (s, v) = t.call("PATCH", &format!("/api/grants/{key}"), &alex, Some(json!({ "role": "editor" }))).await;
    assert_eq!((s.as_u16(), v["grant"]["role"].as_str()), (200, Some("editor")), "{v}");
    let (s, v) = t.upload_via(&base, &sh, json!({ "name": "notes.txt", "size": 5 }), b"hello").await;
    assert_eq!((s.as_u16(), &v["done"]), (200, &json!(true)), "{v}");
    assert_eq!(std::fs::read(t.files("alex").join("Trip/notes.txt")).unwrap(), b"hello");
    let notes = v["node"]["id"].as_i64().unwrap();
    let (s, v) = t.call("POST", &format!("{base}/nodes"), &sara, Some(json!({ "name": "Maps" }))).await;
    assert_eq!(s, 200, "{v}");
    assert!(t.files("alex").join("Trip/Maps").is_dir());
    let (s, _) = t.call("PATCH", &format!("{base}/nodes/{notes}"), &sara, Some(json!({ "name": "notes-2.txt" }))).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("PATCH", &format!("{base}/nodes/{trip}"), &sara, Some(json!({ "name": "Gone" }))).await;
    assert_eq!(s, 403);
    let (s, _) = t.call("POST", &format!("{base}/nodes/trash"), &sara, Some(json!({ "ids": ["root"] }))).await;
    assert_eq!(s, 403);
    let (s, _) = t.call("POST", &format!("{base}/nodes/trash"), &sara, Some(json!({ "ids": [notes.to_string()] }))).await;
    assert_eq!(s, 200);
    assert!(!t.files("alex").join("Trip/notes-2.txt").exists());
    // an editor still can't reach outside: an upload into the owner's other folder is refused
    let (s, _) = t.upload_via(&base, &sh, json!({ "parent": private.to_string(), "name": "x.txt", "size": 1 }), b"x").await;
    assert_eq!(s, 404);
    let (s, _) = t.call("PATCH", &format!("{base}/nodes/{secret}"), &sara, Some(json!({ "name": "x.txt" }))).await;
    assert_eq!(s, 404);

    // activity: who did what, in the folder and below
    let (_, v) = t.call("GET", &format!("/api/nodes/{trip}/activity"), &alex, None).await;
    let seen: Vec<(String, String)> = v["items"].as_array().unwrap().iter().map(|e| (e["who"]["name"].as_str().unwrap().to_string(), e["what"].as_str().unwrap().to_string())).collect();
    for want in [("sara", "upload"), ("sara", "folder"), ("sara", "rename"), ("sara", "trash"), ("alex", "share")] {
        assert!(seen.iter().any(|(w, x)| w == want.0 && x == want.1), "{want:?} in {seen:?}");
    }
    let (s, v) = t.call("GET", &format!("{base}/nodes/root/activity"), &sara, None).await;
    assert_eq!(s, 200);
    assert!(!v["items"].as_array().unwrap().is_empty());

    // a shortcut to it
    let (s, _) = t.call("PUT", &format!("{base}/shortcut"), &sara, None).await;
    assert_eq!(s, 200);
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert_eq!(v["items"][0]["shortcut"], true);

    // revoked: gone at once, everywhere
    let (s, _) = t.call("DELETE", &format!("/api/grants/{key}"), &alex, None).await;
    assert_eq!(s, 200);
    let (s, _) = t.call("GET", &format!("{base}/nodes/root/children"), &sara, None).await;
    assert_eq!(s, 404);
    let (s, _, _) = t.bytes(&format!("{base}/files/{plan}"), &sara, None).await;
    assert_eq!(s, 404);
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert!(v["items"].as_array().unwrap().is_empty(), "{v}");

    // a role without "share" can't share
    let kid = t.person("u_kidkidkidk", "kid", "files shared", "child");
    let k = t.folder(&kid, 1, "Drawings").await;
    let (s, _) = t.call("POST", &format!("/api/nodes/{k}/grants"), &kid, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    assert_eq!(s, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_symlink_in_a_shared_folder_stays_inside_it() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let sara = t.person(SARA, "sara", "files share links shared", "member");
    let trip = t.folder(&alex, 1, "Trip").await;
    let private = t.folder(&alex, 1, "Private").await;
    t.put(&alex, private, "secret.txt", b"ALEX-SECRET", json!({})).await;
    // links made on the disk, behind Files' back, toward the rest of the owner's drive
    std::os::unix::fs::symlink("../Private/secret.txt", t.files("alex").join("Trip/secret-link.txt")).unwrap();
    std::os::unix::fs::symlink("../Private", t.files("alex").join("Trip/private-link")).unwrap();
    let (_, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "editor" }))).await;
    let key = g["grant"]["id"].as_str().unwrap().to_string();
    let (_, v) = t.call("GET", &format!("/api/shared/{key}/nodes/root/children"), &sara, None).await;
    for item in v["items"].as_array().unwrap() {
        let id = item["id"].as_i64().unwrap();
        let (_, _, body) = t.bytes(&format!("/api/shared/{key}/files/{id}"), &sara, None).await;
        assert!(!String::from_utf8_lossy(&body).contains("ALEX-SECRET"), "{item}");
        let (_, _, body) = t.bytes(&format!("/api/shared/{key}/nodes/{id}/children"), &sara, None).await;
        assert!(!String::from_utf8_lossy(&body).contains("secret"), "{item}");
    }
    let (_, _, zip) = t.bytes(&format!("/api/shared/{key}/zip?ids=root"), &sara, None).await;
    assert!(!String::from_utf8_lossy(&zip).contains("ALEX-SECRET"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_family_space_and_family_grants() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let sara = t.person(SARA, "sara", "files share links shared", "member");
    let gus = t.person(GUS, "gus", "shared", "guest");
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert_eq!(v["family"], true);
    let (_, v) = t.call("GET", "/api/shared", &gus, None).await;
    assert_eq!(v["family"], false);

    // everyone in the family adds to it, and sees what the others put there
    let (s, v) = t.call("POST", "/api/shared/family/nodes", &sara, Some(json!({ "name": "Recipes" }))).await;
    assert_eq!(s, 200, "{v}");
    let recipes = v["node"]["id"].as_i64().unwrap();
    let cookie = format!("files_session={sara}");
    let (s, v) = t.upload_via("/api/shared/family", &[("cookie", cookie.as_str())], json!({ "parent": recipes.to_string(), "name": "soup.txt", "size": 4 }), b"leek").await;
    assert_eq!((s.as_u16(), &v["done"]), (200, &json!(true)), "{v}");
    assert_eq!(std::fs::read(t.root.join("users/_family/Files/Recipes/soup.txt")).unwrap(), b"leek");
    let (s, v) = t.call("GET", &format!("/api/shared/family/nodes/{recipes}/children"), &alex, None).await;
    assert_eq!((s.as_u16(), names_of(&v)), (200, vec!["soup.txt".to_string()]));
    let (_, v) = t.call("GET", "/api/shared/family/nodes/root/children", &alex, None).await;
    assert_eq!(v["path"][0]["name"], "Family");
    // the space's own folder can't be reached or made, and a guest isn't in the family
    let (s, _) = t.call("POST", "/api/shared/family/nodes", &alex, Some(json!({ "name": ".files" }))).await;
    assert_eq!(s, 400);
    for uri in ["/api/shared/family/nodes/root/children".to_string(), format!("/api/shared/family/nodes/{recipes}/children")] {
        let (s, _) = t.call("GET", &uri, &gus, None).await;
        assert_eq!(s, 404, "{uri}");
    }
    // a family space's items don't open from anyone's own drive
    let (s, _) = t.call("GET", &format!("/api/nodes/{recipes}/children"), &sara, None).await;
    assert_ne!(s, 200);

    // a grant to the family: every family member but its owner, never a guest
    let ideas = t.folder(&alex, 1, "Ideas").await;
    let (s, g) = t.call("POST", &format!("/api/nodes/{ideas}/grants"), &alex, Some(json!({ "grantee": { "kind": "family" }, "role": "viewer" }))).await;
    assert_eq!(s, 200, "{g}");
    assert_eq!(g["grant"]["grantee"]["kind"], "family");
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert_eq!((v["items"].as_array().unwrap().len(), &v["items"][0]["viaFamily"]), (1, &json!(true)), "{v}");
    for who in [&gus, &alex] {
        let (_, v) = t.call("GET", "/api/shared", who, None).await;
        assert!(v["items"].as_array().unwrap().is_empty(), "{v}");
    }
    let key = g["grant"]["id"].as_str().unwrap();
    let (s, _) = t.call("GET", &format!("/api/shared/{key}/nodes/root/children"), &gus, None).await;
    assert_eq!(s, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn shared_folders_change_live() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    t.person(SARA, "sara", "files share links shared", "member");
    let trip = t.folder(&alex, 1, "Trip").await;
    let other = t.folder(&alex, 1, "Other").await;
    let (_, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    let key = g["grant"]["id"].as_str().unwrap().to_string();
    let sara = Person { sub: SARA.into(), username: "sara".into(), name: "sara".into(), scopes: vec!["files".into(), "shared".into()] };
    let mut events = futures_util::stream::select_all(crate::share::streams(&t.app, &sara).await);
    // the family space's own first scan may speak first: only the grant's events are looked at
    let mut next = async || loop {
        let e = tokio::time::timeout(std::time::Duration::from_secs(5), events.next()).await.expect("an event").unwrap();
        let e: Value = serde_json::from_str(&e).unwrap();
        if e["shared"] != "family" {
            return e;
        }
    };
    // a change outside the shared folder never reaches her; one inside does, under the grant's key
    t.put(&alex, other, "a.txt", b"a", json!({})).await;
    t.put(&alex, trip, "b.txt", b"b", json!({})).await;
    let e = next().await;
    assert_eq!((e["type"].as_str(), e["shared"].as_str()), (Some("changed"), Some(key.as_str())), "{e}");
    assert_eq!(e["folders"], json!([trip]));
    // a new grant tells her open pages
    let ideas = t.folder(&alex, 1, "Ideas").await;
    t.call("POST", &format!("/api/nodes/{ideas}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    assert_eq!(next().await["type"], "shared");
}

#[test]
fn link_networks_are_home_and_tailnet() {
    let (nets, bad) = crate::links::networks("");
    assert!(bad.is_empty());
    let ok = |ip: &str| nets.iter().any(|n| n.contains(ip.parse().unwrap()));
    for home in ["127.0.0.1", "192.168.1.20", "10.1.2.3", "100.64.0.7", "fd7a:115c:a1e0::1", "::1", "::ffff:192.168.1.9", "169.254.1.1", "fe80::1"] {
        assert!(ok(home), "{home}");
    }
    // Docker's own range is not home: where Caddy sees Docker's gateway, that is every visitor
    for out in ["8.8.8.8", "203.0.113.9", "172.17.0.1", "172.20.0.5", "::ffff:172.17.0.1", "172.32.0.1", "100.128.0.1", "2001:db8::1", "::ffff:8.8.8.8"] {
        assert!(!ok(out), "{out}");
    }
    assert!(crate::links::networks("none").0.is_empty());
    let (n, bad) = crate::links::networks("192.168.5.0/24, 2001:db8::/32, nonsense, 10.0.0.0/40");
    assert_eq!((n.len(), bad.len()), (2, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn links_expire_lock_and_stay_home() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let sara = t.person(SARA, "sara", "files share links shared", "member");
    let share = t.folder(&alex, 1, "Share").await;
    let txt = t.put(&alex, share, "a.txt", b"readable", json!({})).await["id"].as_i64().unwrap();
    let bin = t.put(&alex, share, "b.bin", b"binary", json!({})).await["id"].as_i64().unwrap();
    let private = t.folder(&alex, 1, "Private").await;
    let secret = t.put(&alex, private, "secret.txt", b"ALEX-SECRET", json!({})).await["id"].as_i64().unwrap();

    let (s, v) = t.call("POST", "/api/links", &alex, Some(json!({ "node": share }))).await;
    assert_eq!(s, 200, "{v}");
    let id = v["link"]["id"].as_str().unwrap().to_string();
    let token = v["link"]["token"].as_str().unwrap().to_string();
    assert!(v["link"]["url"].as_str().unwrap().ends_with(&format!("/s/{token}")));
    let home = [("x-real-ip", HOME)];
    let p = format!("/api/public/{token}");

    // home and the tailnet only; no address, no link
    let (s, v) = t.pub_json("GET", &p, &home, None).await;
    assert_eq!((s.as_u16(), v["node"]["name"].as_str(), v["locked"].as_bool()), (200, Some("Share"), Some(false)), "{v}");
    let (s, _) = t.pub_json("GET", &p, &[("x-real-ip", "100.64.0.8")], None).await;
    assert_eq!(s, 200);
    for away in [&[("x-real-ip", "203.0.113.9")][..], &[][..]] {
        let (s, _) = t.pub_json("GET", &p, away, None).await;
        assert_eq!(s, 403, "{away:?}");
    }
    // X-Real-IP counts only from the proxy: anyone else reaching Files is its own address, whatever it says
    let forged = || Request::builder().uri(&p).header("x-real-ip", HOME).body(Body::empty()).unwrap();
    assert_eq!(t.send_from("203.0.113.9", forged()).await.status(), 403, "a home address, forged from away");
    assert_eq!(t.send_from("10.0.0.9", Request::builder().uri(&p).header("x-real-ip", "203.0.113.9").body(Body::empty()).unwrap()).await.status(), 200, "a peer at home is at home");
    // no connection known (never, behind axum's listener): no address, no link
    assert_eq!(t.router.clone().oneshot(forged()).await.unwrap().status(), 403);
    let (s, v) = t.pub_json("GET", &format!("{p}/nodes/root/children"), &home, None).await;
    assert_eq!(names_of(&v), ["a.txt", "b.bin"], "{s} {v}");
    let (s, _, b) = t.req("GET", &format!("{p}/files/{bin}?download=1"), &home, None).await;
    assert_eq!((s.as_u16(), b.as_slice()), (200, b"binary".as_slice()));
    // only what the link shares
    for uri in [format!("{p}/files/{secret}"), format!("{p}/nodes/{private}/children"), format!("{p}/zip?ids={secret}")] {
        let (s, _, b) = t.req("GET", &uri, &home, None).await;
        assert_eq!(s, 404, "{uri}");
        assert!(!String::from_utf8_lossy(&b).contains("ALEX-SECRET"));
    }
    // a link isn't a session: no uploads through a view link
    let (s, _) = t.upload_via(&p, &home, json!({ "name": "x.txt", "size": 1 }), b"x").await;
    assert_eq!(s, 403);

    // downloads off: previews of what a browser shows, nothing else
    let (s, _) = t.call("PATCH", &format!("/api/links/{id}"), &alex, Some(json!({ "downloads": false }))).await;
    assert_eq!(s, 200);
    let (s, _, b) = t.req("GET", &format!("{p}/files/{txt}"), &home, None).await;
    assert_eq!((s.as_u16(), b.as_slice()), (200, b"readable".as_slice()));
    for uri in [format!("{p}/files/{txt}?download=1"), format!("{p}/files/{bin}"), format!("{p}/zip?ids=root")] {
        let (s, _, _) = t.req("GET", &uri, &home, None).await;
        assert_eq!(s, 403, "{uri}");
    }

    // a password: locked until it is given, and guesses are throttled
    let (s, _) = t.call("PATCH", &format!("/api/links/{id}"), &alex, Some(json!({ "password": "hunter22" }))).await;
    assert_eq!(s, 200);
    let (_, v) = t.pub_json("GET", &p, &home, None).await;
    assert_eq!((v["locked"].as_bool(), &v["node"]), (Some(true), &Value::Null), "{v}");
    let (s, _) = t.pub_json("GET", &format!("{p}/nodes/root/children"), &home, None).await;
    assert_eq!(s, 401);
    let (s, _) = t.pub_json("POST", &format!("{p}/unlock"), &home, Some(json!({ "password": "wrong" }))).await;
    assert_eq!(s, 401);
    let (s, h, _) = t.req("POST", &format!("{p}/unlock"), &home, Some(json!({ "password": "hunter22" }))).await;
    assert_eq!(s, 200);
    let cookie = h.get(header::SET_COOKIE).unwrap().to_str().unwrap().split(';').next().unwrap().to_string();
    assert!(h.get(header::SET_COOKIE).unwrap().to_str().unwrap().contains(&format!("Path=/api/public/{token}")));
    let (s, _) = t.pub_json("GET", &format!("{p}/nodes/root/children"), &[("x-real-ip", HOME), ("cookie", cookie.as_str())], None).await;
    assert_eq!(s, 200);
    for _ in 0..5 {
        t.pub_json("POST", &format!("{p}/unlock"), &[("x-real-ip", "192.168.1.66")], Some(json!({ "password": "guess" }))).await;
    }
    let (s, _) = t.pub_json("POST", &format!("{p}/unlock"), &[("x-real-ip", "192.168.1.66")], Some(json!({ "password": "hunter22" }))).await;
    assert_eq!(s, 429, "locked out after five wrong guesses");
    let (s, _) = t.pub_json("POST", &format!("{p}/unlock"), &home, Some(json!({ "password": "hunter22" }))).await;
    assert_eq!(s, 200, "only that client is");
    // a new password locks every browser out again
    t.call("PATCH", &format!("/api/links/{id}"), &alex, Some(json!({ "password": "another1" }))).await;
    let (s, _) = t.pub_json("GET", &format!("{p}/nodes/root/children"), &[("x-real-ip", HOME), ("cookie", cookie.as_str())], None).await;
    assert_eq!(s, 401);

    // expiry: in the future when set, enforced on every request
    let (s, _) = t.call("PATCH", &format!("/api/links/{id}"), &alex, Some(json!({ "expiresAt": 1000 }))).await;
    assert_eq!(s, 400);
    t.app.shares.db().execute("UPDATE share_link SET expires_at=?2 WHERE id=?1", rusqlite::params![id, crate::space::now_ms() - 1]).unwrap();
    let (s, _) = t.pub_json("GET", &p, &home, None).await;
    assert_eq!(s, 410);
    let (_, v) = t.call("GET", "/api/links", &alex, None).await;
    assert_eq!(v["links"][0]["expired"], true, "{v}");

    // only its owner manages it; removed, it's gone
    for (m, b) in [("PATCH", Some(json!({ "downloads": true }))), ("DELETE", None)] {
        let (s, _) = t.call(m, &format!("/api/links/{id}"), &sara, b).await;
        assert_eq!(s, 404);
    }
    let (s, _) = t.call("DELETE", &format!("/api/links/{id}"), &alex, None).await;
    assert_eq!(s, 200);
    t.app.shares.db().execute("UPDATE share_link SET expires_at=NULL", []).unwrap();
    let (s, _) = t.pub_json("GET", &p, &home, None).await;
    assert_eq!(s, 404);

    // a role without "links" makes none
    let kid = t.person("u_kidkidkidk", "kid", "files share shared", "child");
    let k = t.folder(&kid, 1, "Drawings").await;
    let (s, _) = t.call("POST", "/api/links", &kid, Some(json!({ "node": k }))).await;
    assert_eq!(s, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn file_requests_only_take_files() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let inbox = t.folder(&alex, 1, "Inbox").await;
    t.put(&alex, inbox, "already.txt", b"ALEX-OWN", json!({})).await;
    let file = t.put(&alex, 1, "one.txt", b"1", json!({})).await["id"].as_i64().unwrap();
    let (s, _) = t.call("POST", "/api/links", &alex, Some(json!({ "node": file, "kind": "request" }))).await;
    assert_eq!(s, 400, "a request needs a folder");
    let (s, v) = t.call("POST", "/api/links", &alex, Some(json!({ "node": inbox, "kind": "request" }))).await;
    assert_eq!(s, 200, "{v}");
    let token = v["link"]["token"].as_str().unwrap().to_string();
    let p = format!("/api/public/{token}");
    let home = [("x-real-ip", HOME)];
    let (s, v) = t.pub_json("GET", &p, &home, None).await;
    assert_eq!((s.as_u16(), v["link"]["kind"].as_str()), (200, Some("request")));
    // nothing in it can be seen
    let (s, v) = t.pub_json("GET", &format!("{p}/nodes/root/children"), &home, None).await;
    assert_eq!(s, 403, "{v}");
    assert!(!v.to_string().contains("already"));
    // files go in, never over anything, and the sender learns nothing of the folder
    for _ in 0..2 {
        let (s, v) = t.upload_via(&p, &home, json!({ "name": "already.txt", "size": 5, "from": "Sam" }), b"SAM'S").await;
        assert_eq!((s.as_u16(), &v), (200, &json!({ "done": true })), "{v}");
    }
    let names = t.names(&alex, &inbox.to_string()).await;
    assert_eq!(names.len(), 3, "{names:?}");
    assert_eq!(std::fs::read(t.files("alex").join("Inbox/already.txt")).unwrap(), b"ALEX-OWN");
    // names that leave the folder are refused, and from away it's refused
    let (s, _) = t.upload_via(&p, &home, json!({ "name": "../escape.txt", "size": 1 }), b"x").await;
    assert_eq!(s, 400);
    let (s, _) = t.upload_via(&p, &[("x-real-ip", "203.0.113.9")], json!({ "name": "x.txt", "size": 1 }), b"x").await;
    assert_eq!(s, 403);
    // the owner sees who sent what
    let (_, v) = t.call("GET", &format!("/api/nodes/{inbox}/activity"), &alex, None).await;
    let e = v["items"].as_array().unwrap().iter().find(|e| e["what"] == "request").unwrap().clone();
    assert_eq!((e["who"]["name"].as_str(), e["who"]["link"].as_bool()), (Some("Sam"), Some(true)), "{e}");
    let (_, v) = t.call("GET", "/api/links", &alex, None).await;
    assert_eq!(v["links"][0]["uploads"], 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_vault_is_never_shared_or_linked() {
    let t = T::new();
    let alex = t.person("owner", "alex", "files share links shared", "admin");
    let sara = t.person(SARA, "sara", "files share links shared", "member");
    let trip = t.folder(&alex, 1, "Trip").await;
    let (_, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    let key = g["grant"]["id"].as_str().unwrap().to_string();
    let (_, l) = t.call("POST", "/api/links", &alex, Some(json!({ "node": trip }))).await;
    let token = l["link"]["token"].as_str().unwrap().to_string();
    let home = [("x-real-ip", HOME)];
    let (s, v) = t.call("POST", "/api/vault", &alex, Some(json!({}))).await;
    assert_eq!(s, 200, "{v}");
    let vid = v["node"]["id"].as_i64().unwrap();
    // both have just confirmed it's them: Alex's Vault is open for Alex, Sara's own session too
    t.app.sessions.set_fresh(&alex, crate::session::now() - 5);
    t.app.sessions.set_fresh(&sara, crate::session::now() - 5);
    let diary = t.put(&alex, vid, "diary.txt", b"the hidden pelican", json!({})).await["id"].as_i64().unwrap();
    // open or not, nothing in it is shared or linked
    for node in [vid, diary] {
        let (s, v) = t.call("POST", &format!("/api/nodes/{node}/grants"), &alex, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
        assert_eq!(s, 403, "{v}");
        let (s, v) = t.call("POST", "/api/links", &alex, Some(json!({ "node": node }))).await;
        assert_eq!(s, 403, "{v}");
    }
    // its own details still answer while it is open
    for what in ["sharing", "activity"] {
        let (s, v) = t.call("GET", &format!("/api/nodes/{diary}/{what}"), &alex, None).await;
        assert_eq!(s, 200, "{what}: {v}");
    }
    // a shared folder moved into the Vault leaves Shared with me, and its link stops
    let (s, v) = t.call("POST", "/api/nodes/move", &alex, Some(json!({ "ids": [trip], "parent": vid }))).await;
    assert_eq!(s, 200, "{v}");
    let (_, v) = t.call("GET", "/api/shared", &sara, None).await;
    assert!(v["items"].as_array().unwrap().iter().all(|i| i["node"]["name"] != "Trip"), "{v}");
    let (s, _) = t.call("GET", &format!("/api/shared/{key}/nodes/root/children"), &sara, None).await;
    assert_ne!(s, 200);
    let (s, _) = t.pub_json("GET", &format!("/api/public/{token}"), &home, None).await;
    assert_ne!(s, 200);
}

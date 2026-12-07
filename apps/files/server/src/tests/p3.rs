//! Phase 3 through the real router: versions (an overwrite keeps the old content, restore,
//! keep forever, a text saved in place), comments, tags, the words inside a .docx and a .pdf in
//! search, the Office preview JSON, and the Vault's gate.
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};

use super::{SARA, T};
use crate::preview_office::make;

fn id(v: &Value) -> i64 {
    v["id"].as_i64().unwrap_or_else(|| panic!("no id in {v}"))
}

impl T {
    /// A request with a body of raw bytes and extra headers.
    pub(super) async fn raw(&self, method: &str, uri: &str, who: &str, body: &[u8], headers: &[(&str, &str)]) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(uri).header(header::COOKIE, format!("files_session={who}")).header("x-files", "1");
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let r = self.send(b.body(Body::from(body.to_vec())).unwrap()).await;
        let s = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// A phone's step-up token (packages/contracts/auth § Step-up) for `sub`, checked `age` seconds ago.
    pub(super) fn step_up(&self, sub: &str, usr: &str, acr: Option<&str>, age: i64) -> String {
        let now = crate::session::now();
        let mut c = json!({"iss": "https://ownwing.ownwing.localhost", "sub": sub, "aud": "files", "iat": now, "exp": now + 60,
            "jti": crate::session::random_token(8), "auth_time": now - age, "amr": ["device"], "usr": usr, "scope": "files share links shared"});
        if let Some(a) = acr {
            c["acr"] = a.into();
        }
        self.issuer.sign(c)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overwrite_keeps_the_old_version_and_restores_it() {
    let t = T::new();
    let owner = t.owner();
    let first = t.put(&owner, 1, "notes.txt", b"first draft", json!({})).await;
    let fid = id(&first);
    t.call("POST", &format!("/api/nodes/{fid}/opened"), &owner, None).await;
    let (s, _) = t.call("PATCH", &format!("/api/nodes/{fid}"), &owner, Some(json!({ "starred": true }))).await;
    assert_eq!(s, 200);
    // an upload with "Replace" lands in place: same id, star kept, the old text a version
    let second = t.put(&owner, 1, "notes.txt", b"second draft!", json!({ "conflict": "replace" })).await;
    assert_eq!(id(&second), fid, "the file keeps its id");
    assert_eq!(second["starred"], true);
    assert_eq!(std::fs::read(t.files("alex").join("notes.txt")).unwrap(), b"second draft!");
    let (s, v) = t.call("GET", &format!("/api/nodes/{fid}/versions"), &owner, None).await;
    assert_eq!(s, 200, "{v}");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["size"], 11);
    assert_eq!(items[0]["keep"], false);
    assert_eq!(v["keepDays"], 30);
    let v1 = id(&items[0]);
    // kept in .files/versions, never listed, nothing in the trash
    assert!(t.files("alex").join(".files/versions").join(v1.to_string()).is_file());
    assert_eq!(t.names(&owner, "root").await, vec!["notes.txt"]);
    let (_, trash) = t.call("GET", "/api/trash", &owner, None).await;
    assert_eq!(trash["items"].as_array().unwrap().len(), 0);
    let (s, _, bytes) = t.bytes(&format!("/api/nodes/{fid}/versions/{v1}/file"), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(bytes, b"first draft");

    // restore: the version comes back, and what was there becomes a version too
    let (s, r) = t.call("POST", &format!("/api/nodes/{fid}/versions/{v1}/restore"), &owner, None).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(id(&r["node"]), fid);
    assert_eq!(std::fs::read(t.files("alex").join("notes.txt")).unwrap(), b"first draft");
    // the file's activity (P2) says a version came back
    let (_, a) = t.call("GET", &format!("/api/nodes/{fid}/activity"), &owner, None).await;
    assert_eq!(a["items"][0]["what"], "version", "{a}");
    let (_, v) = t.call("GET", &format!("/api/nodes/{fid}/versions"), &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 2);
    assert_eq!(v["items"][0]["size"], 13, "the newest first: the second draft");

    // keep forever, then delete one
    let (s, k) = t.call("PATCH", &format!("/api/nodes/{fid}/versions/{v1}"), &owner, Some(json!({ "keep": true }))).await;
    assert_eq!(s, 200, "{k}");
    assert_eq!(k["version"]["keep"], true);
    let v2 = id(&v["items"][0]);
    let (s, _) = t.call("DELETE", &format!("/api/nodes/{fid}/versions/{v2}"), &owner, None).await;
    assert_eq!(s, 200);
    assert!(!t.files("alex").join(".files/versions").join(v2.to_string()).exists());

    // text edited in place: the editor's version must still be the file's
    let (_, now) = t.call("GET", &format!("/api/nodes/{fid}"), &owner, None).await;
    let ver = now["node"]["ver"].as_str().unwrap().to_string();
    let (s, e) = t.raw("PUT", &format!("/api/nodes/{fid}/content"), &owner, b"# Third\n", &[("if-match", "\"stale\"")]).await;
    assert_eq!(s, 409, "{e}");
    let (s, e) = t.raw("PUT", &format!("/api/nodes/{fid}/content"), &owner, b"# Third\n", &[("if-match", &format!("\"{ver}\""))]).await;
    assert_eq!(s, 200, "{e}");
    assert_eq!(id(&e["node"]), fid);
    assert_eq!(std::fs::read(t.files("alex").join("notes.txt")).unwrap(), b"# Third\n");
    let (_, v) = t.call("GET", &format!("/api/nodes/{fid}/versions"), &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 2, "the restored first draft is a version again; the kept one stays");
    // only text and code are edited here
    let pic = t.put(&owner, 1, "a.png", b"\x89PNG", json!({})).await;
    let (s, _) = t.raw("PUT", &format!("/api/nodes/{}/content", id(&pic)), &owner, b"x", &[]).await;
    assert_eq!(s, 415);
    // another person sees none of it
    let sara = t.sara();
    let (s, _) = t.call("GET", &format!("/api/nodes/{fid}/versions"), &sara, None).await;
    assert_eq!(s, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn comments_tags_and_their_owners() {
    let t = T::new();
    let owner = t.owner();
    let doc = t.put(&owner, 1, "plan.md", b"# Plan", json!({})).await;
    let did = id(&doc);
    let (s, c) = t.call("POST", &format!("/api/nodes/{did}/comments"), &owner, Some(json!({ "body": "  Looks good  " }))).await;
    assert_eq!(s, 200, "{c}");
    assert_eq!(c["comment"]["body"], "Looks good");
    assert_eq!(c["comment"]["mine"], true);
    assert_eq!(c["comment"]["author"]["username"], "alex");
    let (s, _) = t.call("POST", &format!("/api/nodes/{did}/comments"), &owner, Some(json!({ "body": "   " }))).await;
    assert_eq!(s, 400);
    // someone else's comment (sharing, P2) can't be deleted by the owner of the file
    let space = t.app.open_spaces().into_iter().find(|s| s.username == "alex").unwrap();
    space
        .db
        .lock()
        .unwrap()
        .execute("INSERT INTO comment(node, author, name, username, body, created_at) VALUES(?1, ?2, 'Sara', 'sara', 'Me too', 1)", rusqlite::params![did, SARA])
        .unwrap();
    let (_, list) = t.call("GET", &format!("/api/nodes/{did}/comments"), &owner, None).await;
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let theirs = items.iter().find(|x| x["mine"] == false).unwrap();
    let (s, _) = t.call("DELETE", &format!("/api/nodes/{did}/comments/{}", id(theirs)), &owner, None).await;
    assert_eq!(s, 403);
    let (s, _) = t.call("DELETE", &format!("/api/nodes/{did}/comments/{}", id(&c["comment"])), &owner, None).await;
    assert_eq!(s, 200);

    // tags: as typed, one per case, shown on the item and in lists, a search filter
    let (s, n) = t.call("PUT", &format!("/api/nodes/{did}/tags"), &owner, Some(json!({ "tags": ["Taxes", " 2026 ", "taxes"] }))).await;
    assert_eq!(s, 200, "{n}");
    assert_eq!(n["node"]["tags"], json!(["Taxes", "2026"]));
    let (_, kids) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    assert_eq!(kids["items"][0]["tags"], json!(["Taxes", "2026"]));
    let other = t.put(&owner, 1, "other.txt", b"x", json!({})).await;
    t.call("PUT", &format!("/api/nodes/{}/tags", id(&other)), &owner, Some(json!({ "tags": ["taxes"] }))).await;
    let (_, all) = t.call("GET", "/api/tags", &owner, None).await;
    assert_eq!(all["items"], json!([{ "tag": "2026", "count": 1 }, { "tag": "Taxes", "count": 2 }]));
    let (_, found) = t.call("GET", "/api/search?tag=TAXES", &owner, None).await;
    assert_eq!(found["items"].as_array().unwrap().len(), 2);
    let (_, found) = t.call("GET", "/api/search?tag=2026&q=plan", &owner, None).await;
    assert_eq!(found["items"].as_array().unwrap().len(), 1);
    let (s, _) = t.call("PUT", &format!("/api/nodes/{did}/tags"), &owner, Some(json!({ "tags": ["x".repeat(41)] }))).await;
    assert_eq!(s, 400);
    let (s, n) = t.call("PUT", &format!("/api/nodes/{did}/tags"), &owner, Some(json!({ "tags": [] }))).await;
    assert_eq!(s, 200);
    assert!(n["node"].get("tags").is_none(), "no tags, no field");
    // Sara: none of the owner's comments or tags
    let sara = t.sara();
    let (_, mine) = t.call("GET", "/api/tags", &sara, None).await;
    assert_eq!(mine["items"], json!([]));
    let (s, _) = t.call("GET", &format!("/api/nodes/{did}/comments"), &sara, None).await;
    assert_eq!(s, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn search_finds_words_inside_a_docx_and_a_pdf() {
    let t = T::new();
    let owner = t.owner();
    let docx = t.put(&owner, 1, "garden.docx", &make::docx("zucchini"), json!({})).await;
    let pdf = t.put(&owner, 1, "report.pdf", &make::pdf("Quarterly lighthouse report"), json!({})).await;
    t.put(&owner, 1, "readme.md", b"Nothing about vegetables here", json!({})).await;
    let (s, v) = t.call("GET", "/api/search?q=zucchini", &owner, None).await;
    assert_eq!(s, 200, "{v}");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{v}");
    assert_eq!(id(&items[0]), id(&docx));
    let snip = items[0]["snippet"].as_str().unwrap();
    assert!(snip.contains("\u{2}zucchini\u{3}"), "{snip:?}");
    // a prefix finds it too, and so do two words in the PDF
    let (_, v) = t.call("GET", "/api/search?q=lightho", &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().iter().map(id).collect::<Vec<_>>(), vec![id(&pdf)], "{v}");
    let (_, v) = t.call("GET", "/api/search?q=quarterly%20report", &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 1, "{v}");
    // names still match, without a snippet
    let (_, v) = t.call("GET", "/api/search?q=readme", &owner, None).await;
    assert_eq!(v["items"][0]["name"], "readme.md");
    assert!(v["items"][0].get("snippet").is_none());
    // the type chip narrows the words too
    let (_, v) = t.call("GET", "/api/search?q=report&type=doc", &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 0);
    // a new text replaces the old words
    let (_, n) = t.call("GET", "/api/search?q=vegetables", &owner, None).await;
    let md = id(&n["items"][0]);
    let (s, _) = t.raw("PUT", &format!("/api/nodes/{md}/content"), &owner, b"Only fruit now", &[]).await;
    assert_eq!(s, 200);
    let (_, v) = t.call("GET", "/api/search?q=vegetables", &owner, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 0);
    // another person's words are not in anyone else's search
    let sara = t.sara();
    let (_, v) = t.call("GET", "/api/search?q=zucchini", &sara, None).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 0);
    // the scanner's pass reads a file put there from outside
    std::fs::write(t.files("alex").join("outside.txt"), "a marmalade recipe").unwrap();
    let space = t.app.open_spaces().into_iter().find(|s| s.username == "alex").unwrap();
    crate::vault::internal(|| crate::scan::full(&space)).unwrap();
    assert!(crate::textindex::update(&space).unwrap() >= 1);
    let (_, v) = t.call("GET", "/api/search?q=marmalade", &owner, None).await;
    assert_eq!(v["items"][0]["name"], "outside.txt", "{v}");
}

#[tokio::test(flavor = "multi_thread")]
async fn office_previews_as_json() {
    let t = T::new();
    let owner = t.owner();
    let d = t.put(&owner, 1, "Garden plan.docx", &make::docx("basil"), json!({})).await;
    let (s, v) = t.call("GET", &format!("/api/nodes/{}/preview", id(&d)), &owner, None).await;
    assert_eq!(s, 200, "{v}");
    let p = &v["preview"];
    assert_eq!(p["kind"], "doc");
    assert_eq!(p["format"], "docx");
    assert_eq!(p["blocks"][0], json!({ "type": "heading", "level": 1, "runs": [{ "text": "Garden plan" }] }));
    assert_eq!(p["blocks"][2]["runs"][1], json!({ "text": "tomatoes", "bold": true }));
    assert_eq!(p["blocks"][3], json!({ "type": "item", "ordered": false, "level": 0, "runs": [{ "text": "Seeds" }] }));
    assert_eq!(p["blocks"][5]["type"], "table");
    assert_eq!(p["truncated"], false);

    let x = t.put(&owner, 1, "Budget.xlsx", &make::xlsx(), json!({})).await;
    let (_, v) = t.call("GET", &format!("/api/nodes/{}/preview", id(&x)), &owner, None).await;
    assert_eq!(v["preview"]["sheets"][0]["name"], "Budget");
    assert_eq!(v["preview"]["sheets"][0]["rows"][1], json!(["Compost", "12.5", ""]));
    assert_eq!(v["preview"]["sheets"][0]["totalRows"], 3);

    let k = t.put(&owner, 1, "Harvest.pptx", &make::pptx(), json!({})).await;
    let (_, v) = t.call("GET", &format!("/api/nodes/{}/preview", id(&k)), &owner, None).await;
    let slides = v["preview"]["slides"].as_array().unwrap();
    assert_eq!(slides.len(), 2);
    assert_eq!(slides[0]["title"], "Harvest");
    assert_eq!(slides[1]["blocks"][0]["runs"][0], json!({ "text": "Pumpkins", "bold": true }));
    let url = slides[1]["images"][0]["url"].as_str().unwrap().to_string();
    let (s, h, bytes) = t.bytes(&url, &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(h[header::CONTENT_TYPE], "image/png");
    assert!(h["content-security-policy"].to_str().unwrap().starts_with("sandbox"));
    assert!(bytes.starts_with(b"\xc2\x89PNG") || bytes.starts_with(b"\x89PNG"));
    // only pictures come out of the archive, and only Office files have a preview
    let (s, _, _) = t.bytes(&format!("/api/nodes/{}/preview/media?name=ppt%2Fslides%2Fslide1.xml", id(&k)), &owner, None).await;
    assert_eq!(s, 404);
    let txt = t.put(&owner, 1, "a.txt", b"hello", json!({})).await;
    let (s, _) = t.call("GET", &format!("/api/nodes/{}/preview", id(&txt)), &owner, None).await;
    assert_eq!(s, 415);
    let bad = t.put(&owner, 1, "broken.docx", b"not a zip at all", json!({})).await;
    let (s, v) = t.call("GET", &format!("/api/nodes/{}/preview", id(&bad)), &owner, None).await;
    assert_eq!(s, 422, "{v}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_vault_needs_a_fresh_check() {
    let t = T::new();
    let owner = t.owner();
    let (s, v) = t.call("GET", "/api/vault", &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(v["node"], Value::Null);
    let (s, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    assert_eq!(s, 200, "{v}");
    let vid = id(&v["node"]);
    assert_eq!(v["node"]["vault"], true);
    assert_eq!(v["open"], false);
    let (s, _) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    assert_eq!(s, 409, "one Vault");
    // locked: it shows in My Drive, but nothing in it opens
    let (_, kids) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    assert_eq!(kids["items"][0]["vault"], true);
    let (s, e) = t.call("GET", &format!("/api/nodes/{vid}/children"), &owner, None).await;
    assert_eq!(s, 423, "{e}");
    let (s, _) = t.call("POST", "/api/uploads", &owner, Some(json!({ "parent": vid, "name": "x.txt", "size": 1 }))).await;
    assert_eq!(s, 423);

    let unlock = |tok: String, who: String| {
        let t = &t;
        async move { t.raw("POST", "/api/vault/unlock", &who, b"", &[("x-ownwing-step-up", &tok)]).await }
    };
    // a token without a fresh check, too old, or someone else's opens nothing
    assert_eq!(unlock(t.step_up("owner", "alex", None, 0), owner.clone()).await.0, 403);
    assert_eq!(unlock(t.step_up("owner", "alex", Some("bio"), 120), owner.clone()).await.0, 403);
    let sara = t.sara();
    assert_eq!(unlock(t.step_up(SARA, "sara", Some("bio"), 0), owner.clone()).await.0, 403);
    let (s, _) = t.raw("POST", "/api/vault/unlock", &owner, b"", &[]).await;
    assert_eq!(s, 401);
    // Face ID just now: open for ten minutes on this session only
    let (s, v) = unlock(t.step_up("owner", "alex", Some("bio"), 2), owner.clone()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["open"], true);
    assert!(v["until"].as_i64().unwrap() > crate::space::now_ms());
    let secret = t.put(&owner, vid, "diary.txt", b"the hidden pelican", json!({})).await;
    let (s, kids) = t.call("GET", &format!("/api/nodes/{vid}/children"), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(kids["items"][0]["name"], "diary.txt");
    let other = t.owner();
    let (s, _) = t.call("GET", &format!("/api/nodes/{vid}/children"), &other, None).await;
    assert_eq!(s, 423, "another browser's session stays locked");
    // never in Recent, Starred or search, open or not; its words are not indexed
    t.call("PATCH", &format!("/api/nodes/{}", id(&secret)), &owner, Some(json!({ "starred": true }))).await;
    // nor in the search across the apps (packages/contracts/workspace § Search)
    for list in ["/api/recent", "/api/starred", "/api/search?q=diary", "/api/search?q=pelican", "/api/search?q=diary&limit=5", "/api/search?q=pelican&limit=5"] {
        let (_, v) = t.call("GET", list, &owner, None).await;
        assert!(v["items"].as_array().unwrap().iter().all(|n| n["name"] != "diary.txt" && n["title"] != "diary.txt"), "{list}: {v}");
    }
    // the Vault keeps its place
    let (s, _) = t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [vid] }))).await;
    assert_eq!(s, 403);
    // locked again: the file, its thumbnail and a ZIP refuse
    let (s, v) = t.call("POST", "/api/vault/lock", &owner, Some(json!({}))).await;
    assert_eq!(s, 200);
    assert_eq!(v["open"], false);
    let (s, _, _) = t.bytes(&format!("/api/files/{}", id(&secret)), &owner, None).await;
    assert_eq!(s, 423);
    let (s, _, _) = t.bytes(&format!("/api/zip?ids={vid}"), &owner, None).await;
    assert_eq!(s, 423);
    let (s, _) = t.call("GET", &format!("/api/nodes/{}", id(&secret)), &owner, None).await;
    assert_eq!(s, 423);
    // the person's other files are untouched by the gate; Sara has no Vault
    let (s, _) = t.call("GET", "/api/nodes/root/children", &owner, None).await;
    assert_eq!(s, 200);
    let (_, v) = t.call("GET", "/api/vault", &sara, None).await;
    assert_eq!(v["node"], Value::Null);
    // a web sign-in records its auth_time: a fresh one opens it
    t.app.sessions.set_fresh(&owner, crate::session::now() - 5);
    let (s, _) = t.call("GET", &format!("/api/nodes/{vid}/children"), &owner, None).await;
    assert_eq!(s, 200);
    t.app.sessions.set_fresh(&owner, crate::session::now() - 3600);
    let (s, _) = t.call("GET", &format!("/api/nodes/{vid}/children"), &owner, None).await;
    assert_eq!(s, 423);
}

/// The P3 fixtures in packages/contracts/files/ come from here (`FIXTURE <file> <json>` lines):
/// `scripts/dev.sh cargo test --release dump_p3_fixtures -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn dump_p3_fixtures() {
    let t = T::new();
    let owner = t.owner();
    let out = |name: &str, v: &Value| println!("FIXTURE {name} {}", serde_json::to_string(v).unwrap());
    let d = t.put(&owner, 1, "Garden plan.docx", &make::docx("basil"), json!({})).await;
    out("preview-docx.json", &t.call("GET", &format!("/api/nodes/{}/preview", id(&d)), &owner, None).await.1);
    let x = t.put(&owner, 1, "Budget.xlsx", &make::xlsx(), json!({})).await;
    out("preview-xlsx.json", &t.call("GET", &format!("/api/nodes/{}/preview", id(&x)), &owner, None).await.1);
    let k = t.put(&owner, 1, "Harvest.pptx", &make::pptx(), json!({})).await;
    out("preview-pptx.json", &t.call("GET", &format!("/api/nodes/{}/preview", id(&k)), &owner, None).await.1);
    let n = t.put(&owner, 1, "Notes.md", b"# Notes\n\nFirst draft", json!({})).await;
    t.put(&owner, 1, "Notes.md", b"# Notes\n\nSecond draft, longer", json!({ "conflict": "replace" })).await;
    let nid = id(&n);
    let (_, vs) = t.call("GET", &format!("/api/nodes/{nid}/versions"), &owner, None).await;
    t.call("PATCH", &format!("/api/nodes/{nid}/versions/{}", id(&vs["items"][0])), &owner, Some(json!({ "keep": true }))).await;
    t.put(&owner, 1, "Notes.md", b"# Notes\n\nThird draft", json!({ "conflict": "replace" })).await;
    out("versions.json", &t.call("GET", &format!("/api/nodes/{nid}/versions"), &owner, None).await.1);
    t.call("POST", &format!("/api/nodes/{nid}/comments"), &owner, Some(json!({ "body": "Send this to the gardener on Friday." }))).await;
    out("comments.json", &t.call("GET", &format!("/api/nodes/{nid}/comments"), &owner, None).await.1);
    t.call("PUT", &format!("/api/nodes/{nid}/tags"), &owner, Some(json!({ "tags": ["Garden", "2026"] }))).await;
    t.call("PUT", &format!("/api/nodes/{}/tags", id(&d)), &owner, Some(json!({ "tags": ["Garden"] }))).await;
    out("tags.json", &t.call("GET", "/api/tags", &owner, None).await.1);
    out("search-content.json", &t.call("GET", "/api/search?q=basil", &owner, None).await.1);
    t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    out("vault.json", &t.call("GET", "/api/vault", &owner, None).await.1);
}

/// The names inside a ZIP the server answered.
fn zip_names(b: Vec<u8>) -> Vec<String> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
    let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_zip_leaves_a_locked_vault_out() {
    let t = T::new();
    let owner = t.owner();
    t.put(&owner, 1, "open.txt", b"for everyone", json!({})).await;
    let (_, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    let vid = id(&v["node"]);
    t.app.sessions.set_fresh(&owner, crate::session::now() - 5);
    t.put(&owner, vid, "diary.txt", b"the hidden pelican", json!({})).await;
    // open on this session: My Drive's ZIP holds it
    let (s, _, b) = t.bytes("/api/zip?ids=1", &owner, None).await;
    assert_eq!(s, 200);
    assert!(zip_names(b).contains(&"Vault/diary.txt".to_string()));
    // locked: My Drive's ZIP (and its measure) leaves the Vault out, as its own ZIP refuses
    t.app.sessions.set_fresh(&owner, 0);
    let (s, _, b) = t.bytes("/api/zip?ids=1", &owner, None).await;
    assert_eq!(s, 200);
    assert!(!b.windows(7).any(|w| w == b"pelican"), "the Vault's content is not in it");
    assert_eq!(zip_names(b), vec!["open.txt".to_string()]);
    let (s, v) = t.call("GET", "/api/zip?ids=1&check=1", &owner, None).await;
    assert_eq!((s, v), (StatusCode::OK, json!({ "items": 1, "bytes": 12 })));
    let (s, _, _) = t.bytes(&format!("/api/zip?ids={vid}"), &owner, None).await;
    assert_eq!(s, 423);

    // moved on the disk, outside Files, into a folder shared with Sara: the walk still knows it
    let (_, d) = t.call("POST", "/api/nodes", &owner, Some(json!({ "name": "Trip" }))).await;
    let trip = id(&d["node"]);
    std::fs::rename(t.files("alex").join("Vault"), t.files("alex").join("Trip/Vault")).unwrap();
    let space = super::space_of(&t, "owner", "alex");
    tokio::task::spawn_blocking(move || crate::vault::internal(|| crate::scan::full(&space)).unwrap()).await.unwrap();
    let (_, v) = t.call("GET", "/api/vault", &owner, None).await;
    assert_eq!(id(&v["node"]), vid, "the Vault is the same folder");
    let (s, _, b) = t.bytes(&format!("/api/zip?ids={trip}"), &owner, None).await;
    assert_eq!(s, 200);
    assert_eq!(zip_names(b), vec!["Trip/".to_string()]);
    let sara = t.sara();
    t.call("GET", "/api/me", &sara, None).await;
    let (s, g) = t.call("POST", &format!("/api/nodes/{trip}/grants"), &owner, Some(json!({ "grantee": { "kind": "person", "sub": SARA }, "role": "viewer" }))).await;
    assert_eq!(s, 200, "{g}");
    let key = g["grant"]["id"].as_str().unwrap().to_string();
    let (_, v) = t.call("GET", &format!("/api/shared/{key}/nodes/root/children"), &sara, None).await;
    assert_eq!(v["items"], json!([]), "{v}");
    let (s, _, b) = t.bytes(&format!("/api/shared/{key}/zip?ids=root"), &sara, None).await;
    assert_eq!(s, 200);
    assert_eq!(zip_names(b), vec!["Trip/".to_string()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hostile_document_is_read_once_and_takes_nothing_down() {
    let t = T::new();
    let owner = t.owner();
    // nested far past any reader's patience: arrays, dictionaries, strings
    let mut deep = b"%PDF-1.4\n1 0 obj\n".to_vec();
    for (open, close) in [(&b"["[..], &b"]"[..]), (b"<</A ", b">>"), (b"(", b")")] {
        deep.extend(open.repeat(100_000));
        deep.extend(close.repeat(100_000));
        deep.push(b'\n');
    }
    deep.extend_from_slice(b"endobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
    // a Word file nested deep, with a tag of many attributes (quick-xml's RUSTSEC-2026-0194)
    let mut xml = b"<w:document><w:p".to_vec();
    for i in 0..20_000 {
        xml.extend(format!(" a{i}=\"x\"").as_bytes());
    }
    xml.extend(b">");
    xml.extend(b"<a>".repeat(100_000));
    let docx = {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&xml).unwrap();
        z.finish().unwrap();
        buf.into_inner()
    };
    for (name, body) in [("deep.pdf", deep), ("broken.pdf", b"%PDF-1.7\n1 0 obj << /Kids [".to_vec()), ("deep.docx", docx), ("broken.docx", b"PK\x03\x04 not really".to_vec())] {
        // read when it lands (small files are indexed at once)
        let n = t.put(&owner, 1, name, &body, json!({})).await;
        assert!(n["id"].as_i64().is_some(), "{name}: {n}");
    }
    // each was marked read, words or not: the scanner's next pass reads none of them again
    let space = super::space_of(&t, "owner", "alex");
    let again = tokio::task::spawn_blocking(move || crate::textindex::update(&space).unwrap()).await.unwrap();
    assert_eq!(again, 0);
    let (s, _) = t.call("GET", "/api/search?q=deep", &owner, None).await;
    assert_eq!(s, 200, "the server is still here");
}

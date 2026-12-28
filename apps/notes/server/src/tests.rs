//! The server's rules end to end, through the real router on scratch folders: notes and folders,
//! the Yjs merge of concurrent edits (live, HTTP and the phone's blocks), sharing, locked notes,
//! search, versions, import and export, and the CSRF guard.
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use yrs::{GetString, ReadTxn, Text, Transact, XmlFragment, XmlOut};

use crate::api::{self, App};
use crate::config::Config;
use crate::doc::{self, Block, Run};
use crate::ownwing_id::tests::TestIssuer;
use crate::session::Person;

// OwnWing's notifications: what Notes posts and its own Notifications page
mod notices;

const ALICE: &str = "u_abcdefgh23";
const SAM: &str = "u_zyxwvuts76";
const KIM: &str = "u_mnopqrst45";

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
        let _ = tracing_subscriber::fmt().with_test_writer().with_env_filter("warn").try_init();
        let root = std::env::temp_dir().join(format!("notes-test-{}", crate::session::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/index.html"), "<!doctype html><title>Notes</title>").unwrap();
        let issuer = TestIssuer::new();
        let app = App::new(Config::scratch(&root), issuer.ownwing_id()).unwrap();
        T { router: api::router(app.clone()), app, root, issuer }
    }

    fn session(&self, sub: &str, usr: &str, scopes: &str) -> String {
        let p = Person { sub: sub.into(), username: usr.into(), name: usr.into(), scopes: scopes.split(' ').map(str::to_string).collect() };
        self.app.sessions.create(&p, None, None, None, 0).unwrap()
    }

    async fn call(&self, method: &str, uri: &str, tok: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut r = Request::builder().method(method).uri(uri).header(header::AUTHORIZATION, format!("Bearer {tok}")).header("x-notes", "1");
        let b = match body {
            Some(v) => {
                r = r.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let res = self.router.clone().oneshot(r.body(b).unwrap()).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn raw(&self, method: &str, uri: &str, tok: &str, ctype: &str, body: Vec<u8>) -> (StatusCode, Vec<u8>, String) {
        let r = Request::builder().method(method).uri(uri).header(header::AUTHORIZATION, format!("Bearer {tok}")).header("x-notes", "1").header(header::CONTENT_TYPE, ctype);
        let res = self.router.clone().oneshot(r.body(Body::from(body)).unwrap()).await.unwrap();
        let status = res.status();
        let ct = res.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        (status, res.into_body().collect().await.unwrap().to_bytes().to_vec(), ct)
    }

    async fn new_note(&self, tok: &str, blocks: Vec<Block>) -> String {
        let (s, v) = self.call("POST", "/api/notes", tok, Some(json!({ "blocks": blocks }))).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        v["note"]["id"].as_str().unwrap().to_string()
    }
}

fn texts(v: &Value) -> Vec<String> {
    serde_json::from_value::<Vec<Block>>(v["blocks"].clone()).unwrap().iter().map(Block::plain).collect()
}

fn sample() -> Vec<Block> {
    let n: Value = serde_json::from_str(include_str!("../../../../packages/contracts/notes/note.json")).unwrap();
    serde_json::from_value(n["blocks"].clone()).unwrap()
}

// ---------- the document ----------

#[test]
fn blocks_round_trip_through_the_yjs_document() {
    let mut blocks = sample();
    blocks.push(Block::of("bullet", vec![Run::plain("parent")]));
    blocks.push(Block { indent: Some(1), ..Block::of("bullet", vec![Run::plain("nested")]) });
    blocks.push(Block::of("ordered", vec![Run::plain("one")]));
    blocks.push(Block::of("ordered", vec![Run::plain("two"), Run { text: " bold".into(), bold: true, ..Default::default() }]));
    blocks.push(Block::of("paragraph", vec![Run::plain("line one\nline two")]));
    let d = doc::from_blocks(&blocks);
    assert_eq!(doc::blocks(&d), blocks);
    // and again from the stored state, as another process would read it
    let again = doc::load(&doc::state(&d)).unwrap();
    assert_eq!(doc::blocks(&again), blocks);
    // the tree is TipTap's: a heading element with its level, a task list with checked items
    let f = again.get_or_insert_xml_fragment(doc::FRAGMENT);
    let t = again.transact();
    let tags: Vec<String> = f.children(&t).filter_map(|c| if let XmlOut::Element(e) = c { Some(e.tag().to_string()) } else { None }).collect();
    assert_eq!(&tags[..6], ["heading", "paragraph", "taskList", "bulletList", "blockquote", "codeBlock"]);
}

#[test]
fn digest_titles_tags_and_words() {
    let dg = doc::digest(&sample());
    assert_eq!(dg.title, "Lemon tart");
    assert!(dg.snippet.starts_with("Preheat the oven to 180°C."));
    assert_eq!(dg.tags, ["baking", "dessert"]);
    assert_eq!(dg.thumb.as_deref(), Some("a_m3n6p9r2t5"));
    assert_eq!(doc::tags("a#notatag #ok #123 (#yes) #Été-2"), ["ok", "yes", "été-2"]);
}

/// Two people edit the same note at once, each from the same state: Yjs merges both edits.
#[test]
fn an_edit_that_only_deletes_is_an_update() {
    let mine = doc::from_blocks(&["Milk and eggs", "Bread"].map(|x| Block::of("paragraph", vec![Run::plain(x)])));
    let theirs = doc::load(&doc::state(&mine)).unwrap();
    let server = doc::load(&doc::state(&mine)).unwrap();
    // a word taken out by an editor
    {
        let f = mine.get_or_insert_xml_fragment(doc::FRAGMENT);
        let mut t = mine.transact_mut();
        let Some(XmlOut::Element(p)) = f.get(&t, 0) else { panic!() };
        let Some(XmlOut::Text(x)) = p.get(&t, 0) else { panic!() };
        x.remove_range(&mut t, 4, 9);
    }
    let update = doc::apply_update(&server, &doc::state(&mine)).unwrap();
    assert!(!update.is_empty(), "a deletion is something new");
    doc::apply_update(&theirs, &update).unwrap();
    assert_eq!(doc::blocks(&theirs).iter().map(Block::plain).collect::<Vec<_>>(), ["Milk", "Bread"]);
    assert!(doc::apply_update(&server, &update).unwrap().is_empty(), "the same again adds nothing");
    // a paragraph taken out as blocks
    let base = doc::blocks(&server);
    let update = doc::apply_blocks(&server, Some(&base), &base[..1]);
    assert!(!update.is_empty());
    doc::apply_update(&theirs, &update).unwrap();
    assert_eq!(doc::blocks(&theirs).iter().map(Block::plain).collect::<Vec<_>>(), ["Milk"]);
}

#[test]
fn two_concurrent_edits_merge() {
    let start = doc::from_blocks(&[Block::paragraph("Shopping"), Block::paragraph("Milk")]);
    let state = doc::state(&start);
    let a = doc::load(&state).unwrap();
    let b = doc::load(&state).unwrap();
    // each types into a different place, as two editors would
    let edit = |d: &yrs::Doc, para: u32, at: u32, s: &str| {
        let f = d.get_or_insert_xml_fragment(doc::FRAGMENT);
        let mut t = d.transact_mut();
        let Some(XmlOut::Element(p)) = f.get(&t, para) else { panic!() };
        let Some(XmlOut::Text(x)) = p.get(&t, 0) else { panic!() };
        x.insert(&mut t, at, s);
    };
    edit(&a, 0, 8, " list");
    edit(&b, 1, 4, " and eggs");
    edit(&b, 1, 0, "Oat ");
    let ua = doc::state(&a);
    let ub = doc::state(&b);
    doc::apply_update(&a, &ub).unwrap();
    doc::apply_update(&b, &ua).unwrap();
    let want = vec!["Shopping list".to_string(), "Oat Milk and eggs".to_string()];
    assert_eq!(doc::blocks(&a).iter().map(Block::plain).collect::<Vec<_>>(), want);
    assert_eq!(doc::blocks(&b), doc::blocks(&a), "both sides converge");
    // the same character position typed at once by both: both survive, in a stable order
    let c = doc::load(&state).unwrap();
    let d2 = doc::load(&state).unwrap();
    edit(&c, 1, 4, "!");
    edit(&d2, 1, 4, "?");
    doc::apply_update(&c, &doc::state(&d2)).unwrap();
    doc::apply_update(&d2, &doc::state(&c)).unwrap();
    let f = c.get_or_insert_xml_fragment(doc::FRAGMENT);
    let t = c.transact();
    let Some(XmlOut::Element(p)) = f.get(&t, 1) else { panic!() };
    let got = p.get_string(&t);
    assert!(got.contains("Milk!?") || got.contains("Milk?!"), "{got}");
    drop(t);
    assert_eq!(doc::blocks(&c), doc::blocks(&d2));
}

/// The phone's three-way merge: its change lands where its base item is now, others' stay.
#[test]
fn the_phones_blocks_merge_with_others_changes() {
    let base = vec![Block::heading(1, "Trip"), Block::paragraph("Day one"), Block::paragraph("Day two"), Block::check("Tickets", false)];
    let d = doc::from_blocks(&base);
    // meanwhile on the web: a paragraph added at the top, "Day two" reworded
    let mut web = base.clone();
    web.insert(1, Block::paragraph("Packing"));
    web[3] = Block::paragraph("Day two: Sintra");
    doc::apply_blocks(&d, None, &web);
    // the phone, offline from `base`: ticked the tickets, added a note at the end, removed day one
    let phone = vec![Block::heading(1, "Trip"), Block::paragraph("Day two"), Block::check("Tickets", true), Block::paragraph("Call the hotel")];
    let update = doc::apply_blocks(&d, Some(&base), &phone);
    assert!(!update.is_empty());
    let got: Vec<String> = doc::blocks(&d).iter().map(|b| format!("{}:{}{}", b.kind, b.plain(), if b.checked == Some(true) { "✓" } else { "" })).collect();
    assert_eq!(got, ["heading:Trip", "paragraph:Packing", "paragraph:Day two: Sintra", "check:Tickets✓", "paragraph:Call the hotel"]);
    // the same blocks again change nothing
    assert!(doc::apply_blocks(&d, None, &doc::blocks(&d)).is_empty());
}

#[test]
fn markdown_in_and_out() {
    let md = "# Title\n\nSome **bold** and *it* with [a link](https://example.com) and `code`.\n\n- one\n  - two\n- [x] done\n- [ ] todo\n\n1. first\n2. second\n\n> quoted\n\n```rust\nfn main() {}\n```\n\n---\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    let b = crate::md::from_markdown(md);
    let kinds: Vec<&str> = b.iter().map(|x| x.kind.as_str()).collect();
    assert_eq!(kinds, ["heading", "paragraph", "bullet", "bullet", "check", "check", "ordered", "ordered", "quote", "code", "divider", "table"]);
    assert_eq!(b[3].indent, Some(1));
    assert_eq!(b[4].checked, Some(true));
    let runs = b[1].runs.as_ref().unwrap();
    assert!(runs.iter().any(|r| r.bold && r.text == "bold") && runs.iter().any(|r| r.link.as_deref() == Some("https://example.com")) && runs.iter().any(|r| r.code));
    let out = crate::md::to_markdown(&b, &mut |a, _| a.to_string());
    let back = crate::md::from_markdown(&out);
    assert_eq!(back.iter().map(Block::plain).collect::<Vec<_>>(), b.iter().map(Block::plain).collect::<Vec<_>>(), "{out}");
}

// ---------- the API ----------

#[tokio::test]
async fn notes_and_folders() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let (s, f) = t.call("POST", "/api/folders", &alice, Some(json!({"name": "Home"}))).await;
    assert_eq!(s, StatusCode::OK, "{f}");
    let home = f["folder"]["id"].as_str().unwrap().to_string();
    let (_, f) = t.call("POST", "/api/folders", &alice, Some(json!({"name": "Recipes", "parent": home}))).await;
    let recipes = f["folder"]["id"].as_str().unwrap().to_string();
    assert_eq!(t.call("PATCH", &format!("/api/folders/{home}"), &alice, Some(json!({"parent": recipes}))).await.0, StatusCode::BAD_REQUEST, "not inside itself");

    let (s, n) = t.call("POST", "/api/notes", &alice, Some(json!({"folder": recipes, "markdown": "# Lemon tart\n\nPreheat. #baking"}))).await;
    assert_eq!(s, StatusCode::OK, "{n}");
    let id = n["note"]["id"].as_str().unwrap().to_string();
    assert_eq!((n["note"]["title"].as_str(), n["note"]["role"].as_str()), (Some("Lemon tart"), Some("owner")));
    assert!(!n["note"]["doc"].as_str().unwrap().is_empty() && !n["note"]["version"].as_str().unwrap().is_empty());

    let (_, l) = t.call("GET", &format!("/api/notes?folder={recipes}"), &alice, None).await;
    assert_eq!(l["notes"].as_array().unwrap().len(), 1);
    let (_, l) = t.call("GET", "/api/folders", &alice, None).await;
    assert_eq!(l["folders"].as_array().unwrap().iter().find(|f| f["id"] == recipes.as_str()).unwrap()["count"], 1);

    let (s, p) = t.call("PATCH", &format!("/api/notes/{id}"), &alice, Some(json!({"pinned": true, "folder": null}))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!((p["note"]["pinned"].as_bool(), p["note"]["folder"].is_null()), (Some(true), true));
    let (_, l) = t.call("GET", "/api/notes?view=pinned", &alice, None).await;
    assert_eq!(l["notes"][0]["id"], id.as_str());
    let (_, l) = t.call("GET", "/api/notes?tag=baking", &alice, None).await;
    assert_eq!(l["notes"].as_array().unwrap().len(), 1);
    let (_, tg) = t.call("GET", "/api/tags", &alice, None).await;
    assert_eq!(tg["tags"], json!([{"tag": "baking", "count": 1}]));

    // the trash: out of the lists, back, then gone for good
    assert_eq!(t.call("POST", &format!("/api/notes/{id}/trash"), &alice, None).await.0, StatusCode::OK);
    assert_eq!(t.call("GET", "/api/notes", &alice, None).await.1["notes"].as_array().unwrap().len(), 0);
    assert_eq!(t.call("GET", "/api/notes?view=trash", &alice, None).await.1["notes"][0]["id"], id.as_str());
    assert_eq!(t.call("POST", &format!("/api/notes/{id}/restore"), &alice, None).await.0, StatusCode::OK);
    assert_eq!(t.call("GET", "/api/notes", &alice, None).await.1["notes"].as_array().unwrap().len(), 1);
    t.call("POST", &format!("/api/notes/{id}/trash"), &alice, None).await;
    let (_, e) = t.call("DELETE", "/api/trash", &alice, None).await;
    assert_eq!(e["deleted"], 1);
    assert_eq!(t.call("GET", &format!("/api/notes/{id}"), &alice, None).await.0, StatusCode::NOT_FOUND);

    // a folder deleted: its notes go to the trash, its folders with it
    let n2 = {
        let (_, n) = t.call("POST", "/api/notes", &alice, Some(json!({"folder": recipes}))).await;
        n["note"]["id"].as_str().unwrap().to_string()
    };
    assert_eq!(t.call("DELETE", &format!("/api/folders/{home}"), &alice, None).await.0, StatusCode::OK);
    assert_eq!(t.call("GET", "/api/folders", &alice, None).await.1["folders"].as_array().unwrap().len(), 0);
    assert_eq!(t.call("GET", "/api/notes?view=trash", &alice, None).await.1["notes"][0]["id"], n2.as_str());

    // storage counts the notes
    let (_, me) = t.call("GET", "/api/me", &alice, None).await;
    assert!(me["storage"]["notes"].as_i64().unwrap() > 0, "{me}");
    // writes need the header
    let r = Request::builder().method("POST").uri("/api/notes").header(header::AUTHORIZATION, format!("Bearer {alice}")).header(header::CONTENT_TYPE, "application/json").body(Body::from("{}")).unwrap();
    assert_eq!(t.router.clone().oneshot(r).await.unwrap().status(), StatusCode::FORBIDDEN);
    // and a person
    assert_eq!(t.call("GET", "/api/notes", "nobody", None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn edits_over_http_and_from_the_phone_merge() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let base = vec![Block::heading(1, "Groceries"), Block::paragraph("Milk"), Block::paragraph("Bread")];
    let id = t.new_note(&alice, base.clone()).await;
    let (_, n) = t.call("GET", &format!("/api/notes/{id}"), &alice, None).await;
    // a web client (a Yjs doc of its own) types into "Milk" and sends its update over HTTP
    let web = doc::load(&B64.decode(n["doc"].as_str().unwrap()).unwrap()).unwrap();
    let before = web.transact().state_vector();
    {
        let f = web.get_or_insert_xml_fragment(doc::FRAGMENT);
        let mut tx = web.transact_mut();
        let Some(XmlOut::Element(p)) = f.get(&tx, 1) else { panic!() };
        let Some(XmlOut::Text(x)) = p.get(&tx, 0) else { panic!() };
        x.insert(&mut tx, 4, " (oat)");
    }
    let update = web.transact().encode_state_as_update_v1(&before);
    let (s, _, _) = t.raw("POST", &format!("/api/notes/{id}/update"), &alice, "application/octet-stream", update).await;
    assert_eq!(s, StatusCode::OK);
    // the phone, offline from the first version, changes "Bread" and adds a line
    let phone = vec![Block::heading(1, "Groceries"), Block::paragraph("Milk"), Block::paragraph("Sourdough"), Block::check("Eggs", false)];
    let (s, n) = t.call("PUT", &format!("/api/notes/{id}/blocks"), &alice, Some(json!({"base": base, "blocks": phone}))).await;
    assert_eq!(s, StatusCode::OK, "{n}");
    assert_eq!(texts(&n), ["Groceries", "Milk (oat)", "Sourdough", "Eggs"]);
    // a broken update is refused
    assert_eq!(t.raw("POST", &format!("/api/notes/{id}/update"), &alice, "application/octet-stream", vec![9, 9, 9]).await.0, StatusCode::BAD_REQUEST);

    // versions: one kept on the first save; keep one now, change, restore the earlier one
    let (_, v) = t.call("POST", &format!("/api/notes/{id}/versions"), &alice, None).await;
    let kept = v["version"]["id"].as_str().unwrap().to_string();
    t.call("PUT", &format!("/api/notes/{id}/blocks"), &alice, Some(json!({"blocks": [Block::paragraph("Gone")]}))).await;
    let (_, vs) = t.call("GET", &format!("/api/notes/{id}/versions"), &alice, None).await;
    assert!(vs["versions"].as_array().unwrap().len() >= 2);
    let (_, one) = t.call("GET", &format!("/api/notes/{id}/versions/{kept}"), &alice, None).await;
    assert_eq!(texts(&one), ["Groceries", "Milk (oat)", "Sourdough", "Eggs"]);
    let (s, n) = t.call("POST", &format!("/api/notes/{id}/versions/{kept}/restore"), &alice, None).await;
    assert_eq!(s, StatusCode::OK, "{n}");
    assert_eq!(texts(&n), ["Groceries", "Milk (oat)", "Sourdough", "Eggs"]);
    let (_, vs) = t.call("GET", &format!("/api/notes/{id}/versions"), &alice, None).await;
    assert!(vs["versions"].as_array().unwrap().iter().any(|v| v["title"] == "Gone"), "the text before the restore is kept");
}

#[tokio::test]
async fn sharing_with_a_person_a_folder_and_the_family() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let sam = t.session(SAM, "sam", "notes share shared");
    let kim = t.session(KIM, "kim", "shared");
    let id = t.new_note(&alice, vec![Block::paragraph("Door code 1234")]).await;
    // not shared: not there for anyone else
    assert_eq!(t.call("GET", &format!("/api/notes/{id}"), &sam, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(t.call("GET", &format!("/api/shares/note/{id}"), &sam, None).await.0, StatusCode::NOT_FOUND);
    // the share sheet lists the people who use Notes
    let (_, sh) = t.call("GET", &format!("/api/shares/note/{id}"), &alice, None).await;
    assert!(sh["people"].as_array().unwrap().iter().any(|p| p["sub"] == SAM) && !sh["people"].as_array().unwrap().iter().any(|p| p["sub"] == ALICE));
    // a viewer reads, never writes
    let g = json!({"grants": [{"grantee": {"kind": "person", "sub": SAM}, "role": "viewer"}]});
    assert_eq!(t.call("PUT", &format!("/api/shares/note/{id}"), &alice, Some(g)).await.0, StatusCode::OK);
    let (s, n) = t.call("GET", &format!("/api/notes/{id}"), &sam, None).await;
    assert_eq!((s, n["role"].as_str(), n["owner"]["sub"].as_str()), (StatusCode::OK, Some("viewer"), Some(ALICE)));
    assert_eq!(t.call("PUT", &format!("/api/notes/{id}/blocks"), &sam, Some(json!({"blocks": []}))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(t.call("GET", "/api/notes?view=shared", &sam, None).await.1["notes"][0]["id"], id.as_str());
    assert_eq!(t.call("PUT", &format!("/api/shares/note/{id}"), &sam, Some(json!({"grants": []}))).await.0, StatusCode::FORBIDDEN, "only the owner shares");
    // an editor writes
    let g = json!({"grants": [{"grantee": {"kind": "person", "sub": SAM}, "role": "editor"}]});
    t.call("PUT", &format!("/api/shares/note/{id}"), &alice, Some(g)).await;
    let (s, n) = t.call("PUT", &format!("/api/notes/{id}/blocks"), &sam, Some(json!({"blocks": [Block::paragraph("Door code 5678")]}))).await;
    assert_eq!((s, texts(&n)), (StatusCode::OK, vec!["Door code 5678".to_string()]));
    // bad grants are refused
    for bad in [json!({"grantee": {"kind": "person", "sub": ALICE}, "role": "viewer"}), json!({"grantee": {"kind": "family", "sub": "x"}, "role": "viewer"}), json!({"grantee": {"kind": "person", "sub": SAM}, "role": "owner"})] {
        assert_eq!(t.call("PUT", &format!("/api/shares/note/{id}"), &alice, Some(json!({"grants": [bad]}))).await.0, StatusCode::BAD_REQUEST);
    }
    // a folder shared with the family: every note inside, for everyone in the household
    let (_, f) = t.call("POST", "/api/folders", &alice, Some(json!({"name": "Family"}))).await;
    let fid = f["folder"]["id"].as_str().unwrap().to_string();
    let (_, n) = t.call("POST", "/api/notes", &alice, Some(json!({"folder": fid, "markdown": "Bins on Tuesday"}))).await;
    let inner = n["note"]["id"].as_str().unwrap().to_string();
    assert_eq!(t.call("GET", &format!("/api/notes/{inner}"), &kim, None).await.0, StatusCode::NOT_FOUND);
    t.call("PUT", &format!("/api/shares/folder/{fid}"), &alice, Some(json!({"grants": [{"grantee": {"kind": "family", "sub": "family"}, "role": "editor"}]}))).await;
    let (s, n) = t.call("GET", &format!("/api/notes/{inner}"), &kim, None).await;
    assert_eq!((s, n["role"].as_str()), (StatusCode::OK, Some("editor")));
    let (_, fs) = t.call("GET", "/api/folders", &kim, None).await;
    assert_eq!(fs["folders"][0]["id"], fid.as_str());
    assert_eq!(fs["folders"][0]["owner"]["sub"], ALICE);
    // Sam adds a note into Alice's shared folder: it is Alice's, and Sam may edit it
    let (s, n) = t.call("POST", "/api/notes", &sam, Some(json!({"folder": fid, "markdown": "Recycling too"}))).await;
    assert_eq!((s, n["note"]["owner"]["sub"].as_str()), (StatusCode::OK, Some(ALICE)), "{n}");
    // search finds shared notes too
    let (_, r) = t.call("GET", "/api/search?q=bins", &kim, None).await;
    assert_eq!(r["items"][0]["id"], inner.as_str());
    // Kim has no notes of her own
    assert_eq!(t.call("POST", "/api/notes", &kim, Some(json!({}))).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn locked_notes_need_a_fresh_check() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let id = t.new_note(&alice, vec![Block::paragraph("Safe combination 12-34-56 #secret")]).await;
    let (s, _) = t.call("PATCH", &format!("/api/notes/{id}"), &alice, Some(json!({"locked": true}))).await;
    assert_eq!(s, StatusCode::OK);
    // the list hides its words
    let (_, l) = t.call("GET", "/api/notes", &alice, None).await;
    assert_eq!((l["notes"][0]["snippet"].as_str(), l["notes"][0]["tags"].as_array().map(Vec::len)), (Some(""), Some(0)));
    let (s, e) = t.call("GET", &format!("/api/notes/{id}"), &alice, None).await;
    assert_eq!((s, e["stepUp"].as_bool()), (StatusCode::FORBIDDEN, Some(true)));
    assert_eq!(t.call("GET", &format!("/api/notes/{id}/export?format=md"), &alice, None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(t.call("PATCH", &format!("/api/notes/{id}"), &alice, Some(json!({"locked": false}))).await.0, StatusCode::FORBIDDEN, "unlocking for good needs the check too");
    assert!(t.call("GET", "/api/search?q=combination", &alice, None).await.1["items"].as_array().unwrap().is_empty(), "search never shows it");
    // no check: still locked
    assert_eq!(t.call("POST", "/api/unlock", &alice, None).await.0, StatusCode::FORBIDDEN);
    // a module token (no acr) isn't a check
    let now = crate::session::now();
    let module = t.issuer.sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": ALICE, "aud": "notes", "iat": now, "exp": now + 60, "jti": "m1", "auth_time": now, "amr": ["device"], "usr": "alice", "scope": "notes"}));
    let unlock = |tok: String| Request::builder().method("POST").uri("/api/unlock").header(header::AUTHORIZATION, format!("Bearer {alice}")).header("x-notes", "1").header("x-ownwing-step-up", tok).body(Body::empty()).unwrap();
    assert_eq!(t.router.clone().oneshot(unlock(module)).await.unwrap().status(), StatusCode::FORBIDDEN);
    // someone else's step-up isn't either
    let other = t.issuer.sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": SAM, "aud": "notes", "iat": now, "exp": now + 60, "jti": "s1", "auth_time": now, "amr": ["device"], "acr": "bio", "usr": "sam", "scope": "notes"}));
    assert_eq!(t.router.clone().oneshot(unlock(other)).await.unwrap().status(), StatusCode::FORBIDDEN);
    // Face ID on the phone: a step-up token for Notes
    let bio = t.issuer.sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": ALICE, "aud": "notes", "iat": now, "exp": now + 60, "jti": "b1", "auth_time": now, "amr": ["device"], "acr": "bio", "usr": "alice", "scope": "notes"}));
    assert_eq!(t.router.clone().oneshot(unlock(bio)).await.unwrap().status(), StatusCode::OK);
    let (s, n) = t.call("GET", &format!("/api/notes/{id}"), &alice, None).await;
    assert_eq!((s, texts(&n)), (StatusCode::OK, vec!["Safe combination 12-34-56 #secret".to_string()]));
    // a fresh web sign-in unlocks too; an old one doesn't
    let p = Person { sub: ALICE.into(), username: "alice".into(), name: "alice".into(), scopes: vec!["notes".into()] };
    let fresh = t.app.sessions.create(&p, None, None, None, now).unwrap();
    let stale = t.app.sessions.create(&p, None, None, None, now - 3600).unwrap();
    assert_eq!(t.call("POST", "/api/unlock", &stale, None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(t.call("POST", "/api/unlock", &fresh, None).await.0, StatusCode::OK);
    assert_eq!(t.call("PATCH", &format!("/api/notes/{id}"), &fresh, Some(json!({"locked": false}))).await.0, StatusCode::OK);
}

#[tokio::test]
async fn search_attachments_and_export() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let sam = t.session(SAM, "sam", "notes share shared");
    let id = t.new_note(&alice, vec![Block::heading(1, "Lemon tart"), Block::paragraph("Preheat the oven. Crème fraîche.")]).await;
    t.new_note(&alice, vec![Block::paragraph("Bike repairs")]).await;
    let (_, r) = t.call("GET", "/api/search?q=preh&limit=5", &alice, None).await;
    assert_eq!((r["app"].as_str(), r["items"].as_array().unwrap().len()), (Some("notes"), 1));
    assert_eq!(r["items"][0]["url"], format!("https://notes.ownwing.localhost/note/{id}"));
    assert_eq!(t.call("GET", "/api/search?q=creme", &alice, None).await.1["items"][0]["id"], id.as_str(), "accents don't matter");
    assert!(t.call("GET", "/api/search?q=lemon", &sam, None).await.1["items"].as_array().unwrap().is_empty(), "not someone else's");

    let (s, a, _) = t.raw("POST", &format!("/api/attachments?note={id}"), &alice, "image/png", b"\x89PNG fake".to_vec()).await;
    assert_eq!(s, StatusCode::OK);
    let a: Value = serde_json::from_slice(&a).unwrap();
    let aid = a["attachment"]["id"].as_str().unwrap().to_string();
    let (s, bytes, ct) = t.raw("GET", &format!("/api/attachments/{aid}"), &alice, "", vec![]).await;
    assert_eq!((s, bytes.as_slice(), ct.as_str()), (StatusCode::OK, b"\x89PNG fake".as_slice(), "image/png"));
    assert_eq!(t.raw("GET", &format!("/api/attachments/{aid}"), &sam, "", vec![]).await.0, StatusCode::NOT_FOUND);

    let (s, md, ct) = t.raw("GET", &format!("/api/notes/{id}/export?format=md"), &alice, "", vec![]).await;
    assert_eq!((s, ct.as_str()), (StatusCode::OK, "text/markdown; charset=utf-8"));
    assert!(String::from_utf8(md).unwrap().starts_with("# Lemon tart\n"));
    let (s, pdf, ct) = t.raw("GET", &format!("/api/notes/{id}/export?format=pdf"), &alice, "", vec![]).await;
    assert_eq!((s, ct.as_str()), (StatusCode::OK, "application/pdf"));
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    // a folder as a ZIP of Markdown
    let (_, f) = t.call("POST", "/api/folders", &alice, Some(json!({"name": "Cooking"}))).await;
    let fid = f["folder"]["id"].as_str().unwrap().to_string();
    t.call("PATCH", &format!("/api/notes/{id}"), &alice, Some(json!({"folder": fid}))).await;
    let (s, z, ct) = t.raw("GET", &format!("/api/folders/{fid}/export?format=md"), &alice, "", vec![]).await;
    assert_eq!((s, ct.as_str()), (StatusCode::OK, "application/zip"));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
    assert_eq!(zip.by_index(0).unwrap().name().unwrap(), "Cooking/Lemon tart.md");
}

#[tokio::test]
async fn import_keep_evernote_and_markdown() {
    let t = T::new();
    let alice = t.session(ALICE, "alice", "notes share shared");
    // Google Keep: one note's JSON, and a Takeout ZIP with a picture
    let keep = json!({"title": "Garden", "textContent": "Water the tomatoes", "labels": [{"name": "home"}], "isPinned": true, "isTrashed": false,
        "createdTimestampUsec": 1_700_000_000_000_000i64, "userEditedTimestampUsec": 1_700_000_100_000_000i64, "attachments": [{"filePath": "pic.png", "mimetype": "image/png"}]});
    let (s, r, _) = t.raw("POST", "/api/import?format=keep", &alice, "application/json", keep.to_string().into_bytes()).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&r));
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("Takeout/Keep/Garden.json", o).unwrap();
        z.write_all(keep.to_string().as_bytes()).unwrap();
        z.start_file("Takeout/Keep/pic.png", o).unwrap();
        z.write_all(b"png!").unwrap();
        z.start_file("Takeout/Keep/Labels.txt", o).unwrap();
        z.write_all(b"home").unwrap();
        z.finish().unwrap();
    }
    let (s, r, _) = t.raw("POST", "/api/import?format=keep", &alice, "application/zip", buf.into_inner()).await;
    let r: Value = serde_json::from_slice(&r).unwrap();
    assert_eq!((s, r["imported"].as_i64()), (StatusCode::OK, Some(1)), "{r}");
    let id = r["notes"][0].as_str().unwrap();
    let (_, n) = t.call("GET", &format!("/api/notes/{id}"), &alice, None).await;
    assert_eq!((n["title"].as_str(), n["pinned"].as_bool(), n["createdAt"].as_i64()), (Some("Garden"), Some(true), Some(1_700_000_000_000)));
    assert_eq!(n["tags"], json!(["home"]));
    assert!(n["thumb"].as_str().is_some_and(|a| a.starts_with("a_")), "{n}");

    // Evernote
    let enex = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE en-export SYSTEM "http://xml.evernote.com/pub/evernote-export4.dtd">
<en-export><note><title>Packing list</title><content><![CDATA[<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE en-note SYSTEM "http://xml.evernote.com/pub/enml2.dtd"><en-note><div><b>Bring</b> these:</div><ul><li>Passport</li><li>Charger</li></ul><div><en-todo checked="true"/>Book tickets</div><h2>Later</h2><div>Call&nbsp;Sam</div></en-note>]]></content><created>20240105T101500Z</created><tag>travel</tag><resource><data encoding="base64">aGVsbG8=</data><mime>application/pdf</mime><resource-attributes><file-name>ticket.pdf</file-name></resource-attributes></resource></note></en-export>"#;
    let (s, r, _) = t.raw("POST", "/api/import?format=enex", &alice, "application/xml", enex.as_bytes().to_vec()).await;
    let r: Value = serde_json::from_slice(&r).unwrap();
    assert_eq!(s, StatusCode::OK, "{r}");
    let (_, n) = t.call("GET", &format!("/api/notes/{}", r["notes"][0].as_str().unwrap()), &alice, None).await;
    let blocks: Vec<Block> = serde_json::from_value(n["blocks"].clone()).unwrap();
    let got: Vec<String> = blocks.iter().map(|b| format!("{}:{}", b.kind, b.plain())).collect();
    assert_eq!(got, ["heading:Packing list", "paragraph:Bring these:", "bullet:Passport", "bullet:Charger", "check:Book tickets", "heading:Later", "paragraph:Call\u{A0}Sam", "file:ticket.pdf", "paragraph:#travel"]);
    assert_eq!(blocks[4].checked, Some(true));
    assert_eq!(n["createdAt"].as_i64(), Some(1_704_449_700_000));
    assert_eq!(t.raw("POST", "/api/import?format=enex", &alice, "application/xml", b"<html/>".to_vec()).await.0, StatusCode::BAD_REQUEST);

    // Markdown: a folder of folders
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("Vault/Work/Ideas.md", o).unwrap();
        z.write_all(b"- one\n- two\n").unwrap();
        z.start_file("Vault/Diary.md", o).unwrap();
        z.write_all(b"# Monday\n\nRain.").unwrap();
        z.start_file("Vault/.obsidian/app.json", o).unwrap();
        z.write_all(b"{}").unwrap();
        z.finish().unwrap();
    }
    let (s, r, _) = t.raw("POST", "/api/import?format=markdown", &alice, "application/zip", buf.into_inner()).await;
    let r: Value = serde_json::from_slice(&r).unwrap();
    assert_eq!((s, r["imported"].as_i64(), r["folders"].as_i64()), (StatusCode::OK, Some(2), Some(2)), "{r}");
    let (_, fs) = t.call("GET", "/api/folders", &alice, None).await;
    let names: Vec<&str> = fs["folders"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Vault", "Work"]);
    let (s, r, _) = t.raw("POST", "/api/import?format=markdown&name=Shopping.md", &alice, "text/markdown", b"Milk".to_vec()).await;
    let r: Value = serde_json::from_slice(&r).unwrap();
    let (_, n) = t.call("GET", &format!("/api/notes/{}", r["notes"][0].as_str().unwrap()), &alice, None).await;
    assert_eq!((s, texts(&n)), (StatusCode::OK, vec!["Shopping".to_string(), "Milk".to_string()]));
}

#[tokio::test]
async fn phone_sign_in_and_events() {
    let t = T::new();
    let now = crate::session::now();
    let device = t.issuer.sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": ALICE, "aud": "notes", "iat": now, "exp": now + 60, "jti": "d1", "auth_time": now, "amr": ["device"], "usr": "alice", "name": "Alice", "scope": "notes share shared"}));
    let r = Request::builder().method("POST").uri("/api/auth/phone").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({"token": device}).to_string())).unwrap();
    let res = t.router.clone().oneshot(r).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let tok = v["token"].as_str().unwrap().to_string();
    let (s, me) = t.call("GET", "/api/me", &tok, None).await;
    assert_eq!((s, me["person"]["name"].as_str()), (StatusCode::OK, Some("Alice")));
    // OwnWing revokes: the session ends
    let ev = t.issuer.event(ALICE, now);
    let r = Request::builder().method("POST").uri("/auth/events").header(header::CONTENT_TYPE, "application/json").body(Body::from(json!({"token": ev}).to_string())).unwrap();
    assert_eq!(t.router.clone().oneshot(r).await.unwrap().status(), StatusCode::OK);
    assert_eq!(t.call("GET", "/api/me", &tok, None).await.0, StatusCode::UNAUTHORIZED);
}

/// OwnWing's service calls: only with a signed, single-use token for that call.
#[tokio::test]
async fn usage_export_and_erase() {
    let t = T::new();
    let now = crate::session::now();
    let alice = t.session(ALICE, "alice", "notes share shared");
    let sam = t.session(SAM, "sam", "notes share shared");
    let mine = t.new_note(&alice, vec![Block::heading(1, "Lemon tart"), Block::paragraph("Preheat the oven.")]).await;
    let locked = t.new_note(&alice, vec![Block::heading(1, "Diary"), Block::paragraph("the hidden pelican")]).await;
    assert_eq!(t.call("PATCH", &format!("/api/notes/{locked}"), &alice, Some(json!({"locked": true}))).await.0, StatusCode::OK);
    let (s, _, _) = t.raw("POST", &format!("/api/attachments?note={mine}"), &alice, "image/png", b"\x89PNG fake".to_vec()).await;
    assert_eq!(s, StatusCode::OK);
    let sams = t.new_note(&sam, vec![Block::paragraph("Sam's shopping")]).await;
    // Alice shares one of hers with Sam; Sam shares his with Alice
    let share = |item: &str, kind: &str, who: &str| (format!("/api/shares/{kind}/{item}"), json!({"grants": [{"grantee": {"kind": "person", "sub": who}, "role": "editor"}]}));
    let (u, b) = share(&mine, "note", SAM);
    assert_eq!(t.call("PUT", &u, &alice, Some(b)).await.0, StatusCode::OK);
    let (u, b) = share(&sams, "note", ALICE);
    assert_eq!(t.call("PUT", &u, &sam, Some(b)).await.0, StatusCode::OK);
    assert_eq!(t.call("GET", &format!("/api/notes/{sams}"), &alice, None).await.0, StatusCode::OK);

    let call = |method: &'static str, uri: &'static str, token: Option<String>| {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(tok) = token {
            b = b.header("x-ownwing-service", tok);
        }
        t.router.clone().oneshot(b.body(Body::empty()).unwrap())
    };
    // only OwnWing, for this route's evt, once, before it expires
    assert_eq!(call("GET", "/api/usage", None).await.unwrap().status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(t.issuer.service(ALICE, "erase", now))).await.unwrap().status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(crate::ownwing_id::tests::TestIssuer::other().service(ALICE, "usage", now))).await.unwrap().status(), 401);
    assert_eq!(call("GET", "/api/usage", Some(t.issuer.service(ALICE, "usage", now - 3600))).await.unwrap().status(), 401);
    assert_eq!(call("POST", "/api/erase", Some(t.issuer.service(ALICE, "usage", now))).await.unwrap().status(), 401);
    let tok = t.issuer.service(ALICE, "usage", now);
    let r = call("GET", "/api/usage", Some(tok.clone())).await.unwrap();
    assert_eq!(r.status(), 200);
    let u: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!((u["app"].as_str(), u["items"].as_i64()), (Some("notes"), Some(2)), "{u}");
    assert!(u["bytes"].as_i64().unwrap() >= 9, "the attachment's bytes count: {u}");
    assert_eq!(call("GET", "/api/usage", Some(tok)).await.unwrap().status(), 401, "a token is spent once");
    assert_eq!(call("GET", "/api/usage", Some(t.issuer.service("u_zzzzzzzzzz", "usage", now))).await.unwrap().status(), 200);
    assert_eq!(call("POST", "/api/export", Some(t.issuer.service("u_zzzzzzzzzz", "export", now))).await.unwrap().status(), 204);

    // the export: both notes (the locked one too), the blocks, the attachment; not Sam's
    let r = call("POST", "/api/export", Some(t.issuer.service(ALICE, "export", now))).await.unwrap();
    assert_eq!(r.status(), 200);
    let mut a = zip::ZipArchive::new(std::io::Cursor::new(r.into_body().collect().await.unwrap().to_bytes().to_vec())).unwrap();
    let names: Vec<String> = (0..a.len()).map(|i| a.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.contains(&"Lemon tart.md".into()) && names.contains(&"Lemon tart.json".into()), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with("attachments/a")), "{names:?}");
    let mut diary = String::new();
    std::io::Read::read_to_string(&mut a.by_name("Diary.md").unwrap(), &mut diary).unwrap();
    assert!(diary.contains("the hidden pelican"), "{diary}");
    assert!(!names.iter().any(|n| n.contains("shopping")), "{names:?}");

    // the owner is never erased
    assert_eq!(call("POST", "/api/erase", Some(t.issuer.service("owner", "erase", now))).await.unwrap().status(), 403);
    // erase Alice: her library, sessions and grants go; Sam's notes stay, without her grant
    let r = call("POST", "/api/erase", Some(t.issuer.service(ALICE, "erase", now))).await.unwrap();
    assert_eq!(r.status(), 200);
    let v: Value = serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v, json!({ "app": "notes", "erased": true }));
    assert!(!t.root.join("people").join(ALICE).exists());
    assert_eq!(t.call("GET", "/api/me", &alice, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(t.call("GET", &format!("/api/notes/{mine}"), &sam, None).await.0, StatusCode::NOT_FOUND, "her note is gone for Sam too");
    assert_eq!(t.call("GET", &format!("/api/notes/{sams}"), &sam, None).await.0, StatusCode::OK, "Sam's note stays");
    assert!(t.app.dir.grants(&sams).is_empty(), "the grant naming her is gone");
    assert!(t.app.dir.owner(&mine).is_none());
    assert_eq!(call("POST", "/api/erase", Some(t.issuer.service(ALICE, "erase", now))).await.unwrap().status(), 200, "twice is fine");
}

/// `/new` opens a new note in the web app (the hub's quick note): the page itself is the app's.
#[tokio::test]
async fn new_is_a_page_of_the_app() {
    let t = T::new();
    let r = t.router.clone().oneshot(Request::builder().uri("/new").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
}

//! The engine against the fake OwnWing ID and Files (`fake.rs`), and a real folder (`FolderMirror`).
use std::fs;
use std::sync::Arc;

use serde_json::json;

use crate::Error;
use crate::app::{Client, Config};
use crate::auth::{self, Account, MemoryStore, REFRESH_KEY, SecretStore};
use crate::db::{Db, Synced};
use crate::engine::{Engine, LocalSide};
use crate::fake::{FILES, Fake, ID};
use crate::files::{Event, Files, NewUpload, Node, ROOT, parse_event};
use crate::mirror::FolderMirror;
use crate::planner::{Action, LocalEntry, RemoteItem, conflict_name, plan};

const DEVICE: &str = "Alex's MacBook";
const TEMPLATE: &str = "{name} ({device})";

struct World {
    fake: Arc<Fake>,
    store: Arc<MemoryStore>,
    account: Arc<Account>,
}

fn signed_in() -> World {
    let fake = Arc::new(Fake::new());
    let store = Arc::new(MemoryStore::default());
    let account = Arc::new(Account::new(ID, fake.clone(), store.clone()));
    let s = auth::begin(ID, auth::MAC_REDIRECT);
    let cb = fake.authorize(&s.url);
    account.finish(&s, &cb, DEVICE, "mac").unwrap();
    World { fake, store, account }
}

fn engine(w: &World) -> Engine {
    let files = Files::new(FILES, "files", w.account.clone(), w.fake.clone(), DEVICE);
    Engine::new(files, Db::memory().unwrap(), DEVICE, TEMPLATE)
}

fn read(dir: &std::path::Path, p: &str) -> String {
    fs::read_to_string(dir.join(p)).unwrap()
}

// --- sign-in ---

#[test]
fn pkce_matches_rfc_7636() {
    assert_eq!(auth::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    let s = auth::begin("https://id.example.com/", auth::MAC_REDIRECT);
    assert!(s.url.starts_with("https://id.example.com/oauth/authorize?response_type=code&client_id=ownwing-desktop&redirect_uri=ownwing-desktop%3A%2F%2Fauth%2Fcallback"));
    assert!(s.url.contains("code_challenge_method=S256") && s.url.contains("scope=openid+offline_access"));
    assert_eq!(s.verifier.len(), 43);
    assert_ne!(auth::begin(ID, auth::MAC_REDIRECT).state, s.state, "a fresh state each time");
    assert_eq!(auth::loopback_redirect(53682), "http://127.0.0.1:53682/auth/callback");
}

#[test]
fn sign_in_keeps_the_refresh_token_in_the_store_and_names_the_device() {
    let w = signed_in();
    assert!(w.account.signed_in());
    assert_eq!(w.store.get(REFRESH_KEY), w.fake.refresh_token());
    assert_eq!(w.fake.devices(), vec![(DEVICE.to_string(), "mac".to_string())]);
    assert_eq!(w.account.apps().unwrap()[0].url, FILES);
}

#[test]
fn a_callback_from_another_sign_in_is_refused() {
    let fake = Fake::new();
    let s = auth::begin(ID, auth::MAC_REDIRECT);
    let cb = fake.authorize(&s.url);
    let other = auth::begin(ID, auth::MAC_REDIRECT);
    assert!(matches!(other.code(&cb), Err(Error::SignIn(_))), "wrong state");
    assert!(s.code(&cb.replace("iss=https%3A%2F%2Fid.test", "iss=https%3A%2F%2Fevil.test")).is_err(), "wrong issuer");
    let denied = format!("{}?error=access_denied&error_description=No&state={}", auth::MAC_REDIRECT, s.state);
    assert!(matches!(s.code(&denied), Err(Error::SignIn(m)) if m == "No"));
    assert!(s.code(&cb).unwrap().starts_with("hac_"));
}

#[test]
fn refresh_rotates_and_a_refused_token_signs_out() {
    let w = signed_in();
    let first = w.store.get(REFRESH_KEY).unwrap();
    w.account.invalidate();
    w.account.access_token().unwrap();
    let second = w.store.get(REFRESH_KEY).unwrap();
    assert_ne!(first, second, "rotated and kept");
    // the server forgets the family (revoked from the account page)
    w.fake.drop_access();
    w.account.invalidate();
    w.store.set(REFRESH_KEY, "hrt_unknown").unwrap();
    assert!(matches!(w.account.access_token(), Err(Error::SignedOut)));
    assert!(!w.account.signed_in(), "the dead token left the store");
}

#[test]
fn a_restart_of_ownwing_id_costs_one_refresh() {
    let w = signed_in();
    w.fake.drop_access();
    // the access token in memory is dead at OwnWing ID: the exchange refreshes once and goes on
    assert!(w.account.module_token("files").unwrap().starts_with("ot_"));
}

#[test]
fn sign_out_gives_the_token_back() {
    let w = signed_in();
    w.account.sign_out().unwrap();
    assert!(w.fake.refresh_token().is_none());
    assert!(!w.account.signed_in());
}

#[test]
fn the_client_finds_files_in_the_launcher_and_signs_out_cleanly() {
    let fake = Arc::new(Fake::new());
    let dir = tempfile::tempdir().unwrap();
    let cfg: Config = serde_json::from_value(json!({ "idUrl": ID, "dbPath": dir.path().join("state/sync.db"), "deviceName": DEVICE, "deviceKind": "mac" })).unwrap();
    let c = Client::new(cfg, fake.clone(), Arc::new(MemoryStore::default()));
    assert!(matches!(c.engine(), Err(Error::SignedOut)));
    let url = c.begin(auth::MAC_REDIRECT);
    let e = c.finish(&fake.authorize(&url)).unwrap();
    assert_eq!(e.files.base, FILES);
    assert_eq!(e.db.get("files_url").unwrap().as_deref(), Some(FILES));
    fake.put(ROOT, "a.txt", b"hello");
    let v = crate::ffi::call(&c, "refresh", &json!({})).unwrap();
    assert!(v["changed"].as_u64().unwrap() >= 1);
    let kids = crate::ffi::call(&c, "children", &json!({ "id": 1 })).unwrap();
    assert_eq!(kids[0]["name"], "a.txt");
    let st = crate::ffi::call(&c, "status", &json!({})).unwrap();
    assert_eq!(st["signedIn"], true);
    crate::ffi::call(&c, "signout", &json!({})).unwrap();
    assert!(!dir.path().join("state/sync.db").exists());
    assert_eq!(crate::ffi::call(&c, "refresh", &json!({})).unwrap_err().code(), "signed_out");
}

// --- Files ---

#[test]
fn files_signs_in_by_exchange_and_again_after_a_401() {
    let w = signed_in();
    let e = engine(&w);
    e.files.me().unwrap();
    w.fake.drop_sessions();
    w.fake.clear_log();
    e.files.me().unwrap();
    let log = w.fake.log();
    assert_eq!(log, ["GET files.test/api/me", "POST id.test/oauth/token", "POST files.test/api/auth/phone", "GET files.test/api/me"]);
}

#[test]
fn events_parse() {
    assert_eq!(parse_event(r#"data: {"type":"hello"}"#), Some(Event::Hello));
    assert_eq!(parse_event(r#"data: {"type":"changed","folders":[1,0,7]}"#), Some(Event::Changed(vec![1, 0, 7])));
    assert_eq!(parse_event(": keep-alive"), None);
    assert_eq!(parse_event(r#"data: {"type":"other"}"#), None);
    let w = signed_in();
    let e = engine(&w);
    w.fake.put(ROOT, "x", b"1");
    let mut got = vec![];
    e.files.events(&mut |ev| {
        got.push(ev);
        true
    })
    .unwrap();
    assert_eq!(got, [Event::Hello, Event::Changed(vec![ROOT])]);
}

#[test]
fn listings_use_their_etag() {
    let w = signed_in();
    let e = engine(&w);
    w.fake.put(ROOT, "a", b"1");
    let l = e.files.children(ROOT, None).unwrap().unwrap();
    assert_eq!(l.items.len(), 1);
    assert!(e.files.children(ROOT, l.etag.as_deref()).unwrap().is_none(), "304");
    w.fake.put(ROOT, "b", b"2");
    assert_eq!(e.files.children(ROOT, l.etag.as_deref()).unwrap().unwrap().items.len(), 2);
}

#[test]
fn uploads_go_in_chunks_with_digests_and_resume() {
    let w = signed_in();
    let e = engine(&w);
    let data = b"0123456789".to_vec();
    let mut src = std::io::Cursor::new(data.clone());
    let u = NewUpload { parent: ROOT, name: "ten.bin", size: 10, mtime: Some(5_000), replace: false };
    w.fake.fail_chunk_once(1);
    let mut id = String::new();
    let r = e.files.upload(&u, &mut src, None, &mut |i| id = i.to_string(), &mut |_| {});
    assert!(matches!(r, Err(Error::Http { status: 500, .. })), "the connection dropped at chunk 1");
    w.fake.clear_log();
    let mut sent = vec![];
    let n = e.files.upload(&u, &mut src, Some(&id), &mut |_| {}, &mut |b| sent.push(b)).unwrap();
    let puts: Vec<String> = w.fake.log().into_iter().filter(|l| l.starts_with("PUT")).collect();
    assert_eq!(puts.len(), 2, "only the missing chunks: {puts:?}");
    assert_eq!(sent, [4, 8, 10]);
    assert_eq!((n.name.as_str(), n.size, n.mtime), ("ten.bin", 10, 5_000));
    assert_eq!(w.fake.content(n.id), data);
    // a taken name: kept both, or replaced (the old one to the trash)
    let again = e.files.upload(&u, &mut std::io::Cursor::new(b"x".repeat(10)), None, &mut |_| {}, &mut |_| {}).unwrap();
    assert_eq!(again.name, "ten (2).bin");
    let r = NewUpload { replace: true, ..u };
    let replaced = e.files.upload(&r, &mut std::io::Cursor::new(b"y".repeat(10)), None, &mut |_| {}, &mut |_| {}).unwrap();
    assert_eq!(replaced.name, "ten.bin");
    assert!(w.fake.trashed(n.id));
    // an empty file is one empty chunk
    let empty = e.files.upload(&NewUpload { parent: ROOT, name: "empty", size: 0, mtime: None, replace: false }, &mut std::io::Cursor::new(vec![]), None, &mut |_| {}, &mut |_| {}).unwrap();
    assert_eq!(empty.size, 0);
}

#[test]
fn downloads_take_a_range() {
    let w = signed_in();
    let e = engine(&w);
    let id = w.fake.put(ROOT, "abc", b"abcdefgh");
    let mut all = vec![];
    e.download(id, 0, None, &mut all).unwrap();
    assert_eq!(all, b"abcdefgh");
    let mut part = vec![];
    assert_eq!(e.download(id, 2, Some(3), &mut part).unwrap(), 3);
    assert_eq!(part, b"cde");
    let mut tail = vec![];
    e.download(id, 6, None, &mut tail).unwrap();
    assert_eq!(tail, b"gh");
}

// --- the database ---

fn node(id: i64, parent: i64, name: &str, folder: bool, ver: &str) -> Node {
    Node { id, parent: Some(parent), name: name.into(), folder, size: 1, mtime: 1, ver: ver.into(), readonly: false, app: None }
}

#[test]
fn the_mirror_stamps_changes_for_anchors() {
    let db = Db::memory().unwrap();
    assert!(db.put_remote(&node(2, 1, "Docs", true, "a")).unwrap());
    assert!(db.put_remote(&node(3, 2, "x.txt", false, "a")).unwrap());
    let a1 = db.anchor().unwrap();
    assert!(!db.put_remote(&node(3, 2, "x.txt", false, "a")).unwrap(), "unchanged: no new stamp");
    assert_eq!(db.anchor().unwrap(), a1);
    assert!(db.put_remote(&node(3, 2, "x.txt", false, "b")).unwrap());
    let (changed, gone, a2) = db.changes_since(a1).unwrap();
    assert_eq!((changed.len(), gone.len()), (1, 0));
    assert_eq!(db.remote_path(3).unwrap().as_deref(), Some("Docs/x.txt"));
    assert_eq!(db.remove_remote(2).unwrap().len(), 2, "the folder and what's in it");
    let (changed, gone, _) = db.changes_since(a2).unwrap();
    assert!(changed.is_empty());
    assert_eq!(gone.len(), 2);
    assert!(db.remote(3).unwrap().is_none());
}

#[test]
fn synced_paths_follow_a_folder_move() {
    let db = Db::memory().unwrap();
    let s = |id, path: &str, folder| Synced { id, path: path.into(), folder, ver: "v".into(), size: 0, local_mtime: 0, local_size: 0 };
    db.put_synced(&s(2, "A", true)).unwrap();
    db.put_synced(&s(3, "A/x", false)).unwrap();
    db.put_synced(&s(4, "AB", false)).unwrap();
    db.move_synced("A", "B/A").unwrap();
    assert_eq!(db.synced(3).unwrap().unwrap().path, "B/A/x");
    assert_eq!(db.synced(4).unwrap().unwrap().path, "AB", "a sibling with the same prefix stays");
    db.remove_synced(2).unwrap();
    assert!(db.synced(3).unwrap().is_none());
    db.set_excluded(&[7, 8]).unwrap();
    assert_eq!(db.excluded().unwrap(), [7, 8]);
    db.set_paused(true).unwrap();
    assert!(db.paused().unwrap());
}

// --- the planner ---

fn r(id: i64, path: &str, folder: bool, ver: &str) -> RemoteItem {
    let name = path.rsplit('/').next().unwrap();
    RemoteItem { node: Node { size: 5, mtime: 1000, ..node(id, 1, name, folder, ver) }, path: path.into() }
}
fn s(id: i64, path: &str, folder: bool, ver: &str) -> Synced {
    Synced { id, path: path.into(), folder, ver: ver.into(), size: 5, local_mtime: 1000, local_size: 5 }
}
fn l(path: &str, folder: bool) -> LocalEntry {
    LocalEntry { path: path.into(), folder, size: if folder { 0 } else { 5 }, mtime: if folder { 0 } else { 1000 }, placeholder: false }
}
fn p(remote: &[RemoteItem], synced: &[Synced], local: &[LocalEntry]) -> Vec<Action> {
    plan(remote, synced, local, &[], DEVICE, TEMPLATE)
}

#[test]
fn conflict_names_keep_the_extension() {
    assert_eq!(conflict_name("Report.pdf", DEVICE, TEMPLATE), "Report (Alex's MacBook).pdf");
    assert_eq!(conflict_name("Makefile", "PC", TEMPLATE), "Makefile (PC)");
    assert_eq!(conflict_name(".env", "PC", TEMPLATE), ".env (PC)");
    assert_eq!(conflict_name("a.tar.gz", "PC", "{name} — {device}"), "a.tar — PC.gz");
}

#[test]
fn plan_new_on_the_server_comes_down_or_is_adopted() {
    let a = p(&[r(2, "Docs", true, "a"), r(3, "Docs/x", false, "a"), r(4, "y", false, "a")], &[], &[l("Docs", true), l("y", false)]);
    assert!(matches!(&a[0], Action::Adopt { path, .. } if path == "Docs"));
    assert!(matches!(&a[1], Action::CreateLocal { path, .. } if path == "Docs/x"));
    assert!(matches!(&a[2], Action::Adopt { path, .. } if path == "y"), "same size and time");
    assert_eq!(a.len(), 3);
}

#[test]
fn plan_the_same_name_with_other_content_is_a_conflict() {
    let mut other = l("y", false);
    other.size = 9;
    let a = p(&[r(4, "y", false, "a")], &[], &[other]);
    assert_eq!(a, [Action::Conflict { node: r(4, "y", false, "a").node, path: "y".into(), here: "y".into(), copy: "y (Alex's MacBook)".into() }]);
}

#[test]
fn plan_changes_on_one_side_or_both() {
    let mut edited = l("f.txt", false);
    edited.size = 6;
    assert!(matches!(&p(&[r(3, "f.txt", false, "b")], &[s(3, "f.txt", false, "a")], &[l("f.txt", false)])[..], [Action::UpdateLocal { .. }]));
    assert!(matches!(&p(&[r(3, "f.txt", false, "a")], &[s(3, "f.txt", false, "a")], std::slice::from_ref(&edited))[..], [Action::UploadChange { id: 3, .. }]));
    let both = p(&[r(3, "f.txt", false, "b")], &[s(3, "f.txt", false, "a")], &[edited]);
    assert!(matches!(&both[..], [Action::Conflict { copy, .. }] if copy == "f (Alex's MacBook).txt"));
    assert!(p(&[r(3, "f.txt", false, "a")], &[s(3, "f.txt", false, "a")], &[l("f.txt", false)]).is_empty(), "in sync");
    // a placeholder's numbers are never an edit
    let mut ph = l("f.txt", false);
    ph.placeholder = true;
    ph.size = 0;
    assert!(p(&[r(3, "f.txt", false, "a")], &[s(3, "f.txt", false, "a")], &[ph]).is_empty());
}

#[test]
fn plan_a_conflict_copy_name_is_never_taken() {
    let mut edited = l("f.txt", false);
    edited.size = 6;
    let a = p(&[r(3, "f.txt", false, "b")], &[s(3, "f.txt", false, "a")], &[edited, l("f (Alex's MacBook).txt", false)]);
    assert!(a.iter().any(|x| matches!(x, Action::Conflict { copy, .. } if copy == "f (Alex's MacBook 2).txt")), "{a:?}");
}

#[test]
fn plan_renames_and_moves_on_the_server_move_here() {
    let a = p(
        &[r(2, "B", true, "a"), r(5, "B/A", true, "a"), r(6, "B/A/x", false, "a"), r(7, "z", false, "a")],
        &[s(2, "B", true, "a"), s(5, "A", true, "a"), s(6, "A/x", false, "a"), s(7, "y", false, "a")],
        &[l("B", true), l("A", true), l("A/x", false), l("y", false)],
    );
    assert_eq!(a, [Action::MoveLocal { id: 5, from: "A".into(), to: "B/A".into() }, Action::MoveLocal { id: 7, from: "y".into(), to: "z".into() }], "x comes with its folder");
}

#[test]
fn plan_deletes_both_ways() {
    // gone from the server
    assert_eq!(p(&[], &[s(3, "f", false, "a")], &[l("f", false)]), [Action::DeleteLocal { id: 3, path: "f".into(), folder: false }]);
    // gone from the server, edited here: kept and sent up again
    let mut edited = l("f", false);
    edited.mtime = 5;
    assert_eq!(p(&[], &[s(3, "f", false, "a")], &[edited]), [Action::Forget { id: 3 }, Action::UploadNew { path: "f".into() }]);
    // deleted here
    assert_eq!(p(&[r(3, "f", false, "a")], &[s(3, "f", false, "a")], &[]), [Action::TrashRemote { id: 3, path: "f".into() }]);
    // deleted here, changed there: theirs comes back
    assert!(matches!(&p(&[r(3, "f", false, "b")], &[s(3, "f", false, "a")], &[])[..], [Action::CreateLocal { .. }]));
    // deleted on both sides
    assert_eq!(p(&[], &[s(3, "f", false, "a")], &[]), [Action::Forget { id: 3 }]);
}

#[test]
fn plan_folders_deleted() {
    // a folder deleted here, nothing changed inside there: one trash, not one per item
    let a = p(&[r(2, "D", true, "a"), r(3, "D/x", false, "a")], &[s(2, "D", true, "a"), s(3, "D/x", false, "a")], &[]);
    assert_eq!(a, [Action::TrashRemote { id: 2, path: "D".into() }]);
    // a folder gone from the server with something new inside here: kept, and goes up again
    let a = p(&[], &[s(2, "D", true, "a"), s(3, "D/x", false, "a")], &[l("D", true), l("D/x", false), l("D/new", false)]);
    assert_eq!(a, [Action::Forget { id: 2 }, Action::DeleteLocal { id: 3, path: "D/x".into(), folder: false }, Action::CreateRemoteFolder { path: "D".into() }, Action::UploadNew { path: "D/new".into() }]);
    // gone from the server, untouched here: one delete
    let a = p(&[], &[s(2, "D", true, "a"), s(3, "D/x", false, "a")], &[l("D", true), l("D/x", false)]);
    assert_eq!(a, [Action::DeleteLocal { id: 2, path: "D".into(), folder: true }]);
}

#[test]
fn plan_new_here_goes_up_parents_first_and_ignored_stays() {
    let a = plan(&[], &[], &[l("N/b", false), l("N", true), l("Skip/x", false), l("Skip", true)], &["Skip".into()], DEVICE, TEMPLATE);
    assert_eq!(a, [Action::CreateRemoteFolder { path: "N".into() }, Action::UploadNew { path: "N/b".into() }]);
}

// --- the engine, end to end on a real folder ---

fn mirror_world() -> (World, Engine, tempfile::TempDir, FolderMirror) {
    let w = signed_in();
    let e = engine(&w);
    let dir = tempfile::tempdir().unwrap();
    let m = FolderMirror::new(dir.path().join("OwnWing"));
    (w, e, dir, m)
}

#[test]
fn first_sync_brings_the_drive_down() {
    let (w, e, _d, m) = mirror_world();
    let docs = w.fake.mkdir(ROOT, "Docs");
    w.fake.put(docs, "a.txt", b"alpha");
    w.fake.put(ROOT, "b.txt", b"beta");
    let rep = e.sync_once(&m).unwrap();
    assert_eq!((rep.downloaded, rep.errors.len()), (2, 0), "{rep:?}");
    assert_eq!(read(&m.root, "Docs/a.txt"), "alpha");
    assert_eq!(read(&m.root, "b.txt"), "beta");
    // a second pass does nothing (and lists with ETags)
    let rep = e.sync_once(&m).unwrap();
    assert_eq!((rep.downloaded, rep.uploaded), (0, 0));
}

#[test]
fn both_ways_after_the_first_sync() {
    let (w, e, _d, m) = mirror_world();
    let docs = w.fake.mkdir(ROOT, "Docs");
    let a = w.fake.put(docs, "a.txt", b"alpha");
    let gone = w.fake.put(ROOT, "gone.txt", b"bye");
    let mine = w.fake.put(ROOT, "mine.txt", b"one");
    e.sync_once(&m).unwrap();

    // the server: an edit, a delete, a rename
    w.fake.edit(a, b"ALPHA!");
    w.fake.trash(gone);
    w.fake.rename(docs, "Papers");
    // here: a new folder with a file, an edit, a delete
    fs::create_dir(m.root.join("New")).unwrap();
    fs::write(m.root.join("New/n.txt"), "fresh").unwrap();
    fs::write(m.root.join("mine.txt"), "one, longer").unwrap();
    e.note_changed(&[ROOT, docs]);
    let rep = e.sync_once(&m).unwrap();
    assert!(rep.errors.is_empty(), "{rep:?}");
    assert_eq!(read(&m.root, "Papers/a.txt"), "ALPHA!");
    assert!(!m.root.join("Docs").exists() && !m.root.join("gone.txt").exists());
    let new = w.fake.find("New/n.txt").expect("uploaded into its new folder");
    assert_eq!(w.fake.content(new), b"fresh");
    let mine_now = w.fake.find("mine.txt").unwrap();
    assert_ne!(mine_now, mine, "replaced: the old one went to the trash");
    assert!(w.fake.trashed(mine));
    assert_eq!(w.fake.content(mine_now), b"one, longer");

    // deleted here → Files' trash
    fs::remove_file(m.root.join("New/n.txt")).unwrap();
    e.sync_once(&m).unwrap();
    assert!(w.fake.trashed(new));
    assert!(e.sync_once(&m).unwrap().errors.is_empty());
}

#[test]
fn a_conflict_keeps_both_with_the_device_name() {
    let (w, e, _d, m) = mirror_world();
    let id = w.fake.put(ROOT, "plan.md", b"v1");
    e.sync_once(&m).unwrap();
    w.fake.edit(id, b"theirs");
    fs::write(m.root.join("plan.md"), "ours, here").unwrap();
    let rep = e.sync_once(&m).unwrap();
    assert_eq!(rep.conflicts, 1, "{rep:?}");
    assert_eq!(read(&m.root, "plan.md"), "theirs");
    assert_eq!(read(&m.root, "plan (Alex's MacBook).md"), "ours, here");
    let copy = w.fake.find("plan (Alex's MacBook).md").expect("the copy is on the server too");
    assert_eq!(w.fake.content(copy), b"ours, here");
    let rep = e.sync_once(&m).unwrap();
    assert_eq!((rep.conflicts, rep.uploaded, rep.downloaded), (0, 0, 0), "settled");
}

#[test]
fn names_that_differ_only_by_case_are_one_name() {
    let (w, e, _d, m) = mirror_world();
    e.sync_once(&m).unwrap();
    fs::create_dir_all(&m.root).unwrap();
    fs::write(m.root.join("Same.txt"), "mine").unwrap();
    // made there too: on a Mac or a PC the two can't sit side by side, so ours steps aside
    w.fake.put(ROOT, "same.txt", b"theirs!");
    e.note_changed(&[ROOT]);
    let rep = e.sync_once(&m).unwrap();
    assert!(rep.errors.is_empty(), "{rep:?}");
    assert_eq!(rep.conflicts, 1);
    let names = w.fake.names(ROOT);
    assert_eq!(names, ["Same (Alex's MacBook).txt", "same.txt"]);
    assert_eq!(read(&m.root, "Same (Alex's MacBook).txt"), "mine");
    assert_eq!(read(&m.root, "same.txt"), "theirs!");
}

#[test]
fn a_name_taken_on_the_server_while_uploading_follows_here() {
    let (w, e, _d, m) = mirror_world();
    e.sync_once(&m).unwrap();
    fs::write(m.root.join("late.txt"), "mine").unwrap();
    // made there after the listing, before the upload: the server keeps both, "late (2).txt"
    let local = m.scan().unwrap();
    let actions = crate::planner::plan(&e.remote_items().unwrap(), &e.db.synced_all().unwrap(), &local, &[], DEVICE, TEMPLATE);
    w.fake.put(ROOT, "late.txt", b"theirs!");
    let mut rep = crate::engine::Report::default();
    for a in &actions {
        e.execute(a, &m, &mut rep).unwrap();
    }
    assert_eq!(read(&m.root, "late (2).txt"), "mine");
    assert_eq!(e.db.synced_at("late (2).txt").unwrap().unwrap().id, w.fake.find("late (2).txt").unwrap());
    e.note_changed(&[ROOT]);
    e.sync_once(&m).unwrap();
    assert_eq!(read(&m.root, "late.txt"), "theirs!");
}

#[test]
fn pause_stops_and_resume_catches_up() {
    let (w, e, _d, m) = mirror_world();
    e.pause().unwrap();
    w.fake.put(ROOT, "later.txt", b"x");
    let rep = e.sync_once(&m).unwrap();
    assert!(rep.paused);
    assert!(!m.root.join("later.txt").exists());
    e.resume().unwrap();
    e.sync_once(&m).unwrap();
    assert_eq!(read(&m.root, "later.txt"), "x");
}

#[test]
fn folders_left_out_leave_this_computer_and_stay_on_the_server() {
    let (w, e, _d, m) = mirror_world();
    let big = w.fake.mkdir(ROOT, "Big");
    w.fake.put(big, "huge.bin", b"lots");
    w.fake.put(ROOT, "keep.txt", b"k");
    e.sync_once(&m).unwrap();
    assert!(m.root.join("Big/huge.bin").exists());
    e.set_excluded(&[big]).unwrap();
    let rep = e.sync_once(&m).unwrap();
    assert!(rep.errors.is_empty(), "{rep:?}");
    assert!(!m.root.join("Big").exists(), "freed here");
    assert!(w.fake.find("Big/huge.bin").is_some() && !w.fake.trashed(big), "still on the server");
    // something made here under a left-out name isn't sent
    fs::create_dir(m.root.join("Big")).unwrap();
    fs::write(m.root.join("Big/local.txt"), "l").unwrap();
    e.sync_once(&m).unwrap();
    assert!(w.fake.find("Big/local.txt").is_none());
    // back in: it comes down again
    fs::remove_dir_all(m.root.join("Big")).unwrap();
    e.set_excluded(&[]).unwrap();
    e.sync_once(&m).unwrap();
    assert_eq!(read(&m.root, "Big/huge.bin"), "lots");
}

#[test]
fn a_server_move_between_folders_moves_here() {
    let (w, e, _d, m) = mirror_world();
    let a = w.fake.mkdir(ROOT, "A");
    let b = w.fake.mkdir(ROOT, "B");
    let f = w.fake.put(a, "f.txt", b"f");
    e.sync_once(&m).unwrap();
    w.fake.move_to(f, b);
    e.note_changed(&[a, b]);
    let rep = e.sync_once(&m).unwrap();
    assert_eq!((rep.moved, rep.downloaded), (1, 0), "{rep:?}");
    assert_eq!(read(&m.root, "B/f.txt"), "f");
    assert!(!m.root.join("A/f.txt").exists());
}

#[test]
fn signed_out_stops_the_pass() {
    let (w, e, _d, m) = mirror_world();
    w.store.set(REFRESH_KEY, "hrt_dead").unwrap();
    w.account.invalidate();
    w.fake.drop_sessions();
    assert!(matches!(e.sync_once(&m), Err(Error::SignedOut)));
}

// --- item by item (the File Provider) ---

#[test]
fn provider_writes_keep_both_on_a_stale_version() {
    let w = signed_in();
    let e = engine(&w);
    let folder = e.create_item(ROOT, "Inbox", None).unwrap();
    let mut src = std::io::Cursor::new(b"draft".to_vec());
    let n = e.create_item(folder.id, "note.txt", Some((&mut src, 5, 1))).unwrap();
    assert_eq!(w.fake.content(n.id), b"draft");
    // renamed and edited on a fresh version: the server's file is replaced
    let mut v2 = std::io::Cursor::new(b"second".to_vec());
    let n2 = e.modify_item(n.id, &n.ver, Some("note.md"), None, Some((&mut v2, 6, 2))).unwrap();
    assert_eq!((n2.name.as_str(), w.fake.content(n2.id)), ("note.md", b"second".to_vec()));
    // someone edited it meanwhile: ours lands beside it
    w.fake.edit(n2.id, b"theirs");
    let mut v3 = std::io::Cursor::new(b"ours".to_vec());
    let kept = e.modify_item(n2.id, &n2.ver, None, None, Some((&mut v3, 4, 3))).unwrap();
    assert_eq!(w.fake.content(kept.id), b"theirs");
    let copy = w.fake.find("Inbox/note (Alex's MacBook).md").unwrap();
    assert_eq!(w.fake.content(copy), b"ours");
    // a delete on a stale version doesn't throw their change away
    assert!(!e.delete_item(kept.id, Some(&n2.ver)).unwrap());
    assert!(e.delete_item(kept.id, Some(&kept.ver)).unwrap());
    assert!(w.fake.trashed(kept.id));
    // the mirror's anchors see it all
    let (_, gone, _) = e.db.changes_since(0).unwrap();
    assert!(gone.contains(&kept.id));
}

#[test]
fn the_mirror_follows_change_events_only_where_named() {
    let w = signed_in();
    let e = engine(&w);
    let a = w.fake.mkdir(ROOT, "A");
    w.fake.mkdir(ROOT, "B");
    e.refresh_remote().unwrap();
    w.fake.put(a, "new", b"1");
    w.fake.clear_log();
    e.note_changed(&[a]);
    e.refresh_remote().unwrap();
    let lists: Vec<String> = w.fake.log().into_iter().filter(|l| l.contains("/children")).collect();
    assert_eq!(lists, [format!("GET files.test/api/nodes/{a}/children")], "only the folder named");
    assert!(e.db.remote_children(a).unwrap().iter().any(|n| n.name == "new"));
    // a folder deleted on the server: a 404 takes it out of the mirror
    w.fake.trash(a);
    e.note_changed(&[a]);
    e.refresh_remote().unwrap();
    assert!(e.db.remote(a).unwrap().is_none());
}

#[test]
fn local_side_skips_system_files() {
    let dir = tempfile::tempdir().unwrap();
    let m = FolderMirror::new(dir.path());
    fs::write(dir.path().join(".DS_Store"), "x").unwrap();
    fs::write(dir.path().join(".hidden-at-top"), "x").unwrap();
    fs::write(dir.path().join("~$doc.docx"), "x").unwrap();
    fs::create_dir(dir.path().join("D")).unwrap();
    fs::write(dir.path().join("D/.dotfile"), "x").unwrap();
    let paths: Vec<String> = m.scan().unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(paths.contains(&"D".to_string()) && paths.contains(&"D/.dotfile".to_string()));
}

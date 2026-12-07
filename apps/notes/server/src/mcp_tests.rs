//! Notes' MCP server: its tools in process (permissions, locked notes, other people's notes,
//! Markdown, concurrent edits, the actor), and over HTTP with a real MCP client (sign-in, the
//! catalogue, subscriptions). `packages/contracts/mcp/notes.json` must equal the live catalogue.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rmcp::model::*;
use rmcp::service::NotificationContext;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{Map, Value, json};

use crate::api::{self, App, Me};
use crate::config::Config;
use crate::doc::{self, Block};
use crate::mcp::{Caller, NotesMcp, Out};
use crate::ownwing_id::tests::TestIssuer;
use crate::session::Person;

const ALICE: &str = "u_abcdefgh23";
const SAM: &str = "u_zyxwvuts76";

struct T {
    app: Arc<App>,
    root: PathBuf,
    issuer: TestIssuer,
    mcp: NotesMcp,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn person(sub: &str, usr: &str) -> Person {
    Person { sub: sub.into(), username: usr.into(), name: usr.into(), scopes: ["notes", "shared", "share"].map(String::from).to_vec() }
}

impl T {
    fn new() -> T {
        let root = std::env::temp_dir().join(format!("notes-mcp-test-{}", crate::session::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("web")).unwrap();
        std::fs::write(root.join("web/index.html"), "<!doctype html>").unwrap();
        let issuer = TestIssuer::new();
        let app = App::new(Config::scratch(&root), issuer.ownwing_id()).unwrap();
        // everyone who has signed in: the share sheet's people
        for (s, u) in [(ALICE, "alice"), (SAM, "sam")] {
            app.sessions.create(&person(s, u), None, None, None, 0).unwrap();
        }
        T { mcp: NotesMcp::new(app.clone()), app, root, issuer }
    }

    fn who(&self, sub: &str, usr: &str, write: bool) -> Caller {
        Caller::of(Me { person: person(sub, usr), token: String::new() }, "Claude Code", write)
    }

    fn call(&self, who: &Caller, tool: &str, args: Value) -> Result<Out, crate::mcp::Fail> {
        self.mcp.call(who, tool, args.as_object().unwrap())
    }

    fn ok(&self, who: &Caller, tool: &str, args: Value) -> Value {
        match self.call(who, tool, args) {
            Ok(o) => o.value(),
            Err(f) => panic!("{tool}: [{}] {}", f.code, f.message),
        }
    }

    fn err(&self, who: &Caller, tool: &str, args: Value) -> String {
        match self.call(who, tool, args) {
            Ok(o) => panic!("{tool} should have failed: {}", o.value()),
            Err(f) => f.code.to_string(),
        }
    }

    /// A note made the way the web makes one, owned by `sub`.
    fn note(&self, sub: &str, blocks: &[Block]) -> String {
        let lib = self.app.library(sub).unwrap();
        api::create_note(&self.app, &lib, None, blocks, sub).unwrap()
    }

    fn lock(&self, sub: &str, id: &str) {
        self.app.library(sub).unwrap().db.lock().unwrap().execute("UPDATE note SET locked=1 WHERE id=?1", [id]).unwrap();
    }
}

fn titles(v: &Value) -> Vec<String> {
    v["notes"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_snapshot_equals_the_live_catalogue() {
    let live = crate::mcp::catalogue();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/notes.json");
    if std::env::var("UPDATE_MCP_SNAPSHOT").is_ok() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&live).unwrap() + "\n").unwrap();
    }
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("packages/contracts/mcp/notes.json (UPDATE_MCP_SNAPSHOT=1 writes it)")).unwrap();
    assert_eq!(saved, live, "the tool list changed: refresh packages/contracts/mcp/notes.json (UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot) and review it like an API change");
    let tools = live["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 16);
    for t in tools {
        assert!(t["outputSchema"]["type"] == "object" && t["inputSchema"]["type"] == "object", "{}", t["name"]);
        assert!(t["annotations"]["readOnlyHint"].is_boolean() && t["description"].as_str().unwrap().len() > 40, "{}", t["name"]);
    }
}

#[test]
fn a_read_token_cannot_write() {
    let t = T::new();
    let id = t.note(ALICE, &[Block::heading(1, "Plan"), Block::paragraph("body")]);
    let read = t.who(ALICE, "alice", false);
    assert_eq!(titles(&t.ok(&read, "search", json!({"query": "plan"}))), ["Plan"]);
    assert!(t.ok(&read, "get_note", json!({"id": id}))["markdown"].as_str().unwrap().contains("# Plan"));
    for (tool, args) in [
        ("append", json!({"id": id, "markdown": "x"})),
        ("update", json!({"id": id, "markdown": "x"})),
        ("create_note", json!({"markdown": "x"})),
        ("trash", json!({"id": id})),
        ("pin", json!({"id": id})),
        ("move", json!({"id": id})),
        ("tag", json!({"id": id, "tags": ["a"]})),
        ("share", json!({"id": id})),
        ("restore", json!({"id": id})),
        ("restore_version", json!({"id": id, "version": "v_x"})),
    ] {
        assert_eq!(t.err(&read, tool, args), "forbidden", "{tool}");
    }
    // nothing changed
    let write = t.who(ALICE, "alice", true);
    assert_eq!(t.ok(&write, "get_note", json!({"id": id}))["markdown"].as_str().unwrap(), "# Plan\n\nbody\n");
}

#[test]
fn a_locked_note_is_nowhere() {
    let t = T::new();
    t.note(ALICE, &[Block::heading(1, "Open note"), Block::paragraph("secretword #open")]);
    let locked = t.note(ALICE, &[Block::heading(1, "Locked note"), Block::paragraph("secretword #hidden"), Block::check("buy milk", false)]);
    t.lock(ALICE, &locked);
    let a = t.who(ALICE, "alice", true);
    assert_eq!(titles(&t.ok(&a, "search", json!({"query": "secretword"}))), ["Open note"]);
    assert_eq!(titles(&t.ok(&a, "search", json!({"query": ""}))), ["Open note"]);
    assert_eq!(titles(&t.ok(&a, "search", json!({"query": "", "tag": "hidden"}))), Vec::<String>::new());
    assert_eq!(titles(&t.ok(&a, "list_folder", json!({}))), ["Open note"]);
    assert_eq!(titles(&t.ok(&a, "summarize_notes", json!({}))), Vec::<String>::new().into_iter().chain(["Open note".to_string()]).collect::<Vec<_>>());
    assert!(t.ok(&a, "extract_tasks", json!({}))["tasks"].as_array().unwrap().is_empty(), "a locked note's checklist is not read");
    for (tool, args) in [
        ("get_note", json!({"id": locked})),
        ("append", json!({"id": locked, "markdown": "x"})),
        ("update", json!({"id": locked, "markdown": "x"})),
        ("pin", json!({"id": locked})),
        ("move", json!({"id": locked})),
        ("tag", json!({"id": locked, "tags": ["x"]})),
        ("trash", json!({"id": locked})),
        ("restore", json!({"id": locked})),
        ("list_versions", json!({"id": locked})),
        ("share", json!({"id": locked, "grants": [{"person": "sam", "role": "viewer"}]})),
        ("summarize_notes", json!({"ids": [locked]})),
        ("extract_tasks", json!({"ids": [locked]})),
    ] {
        assert_eq!(t.err(&a, tool, args), "not_found", "{tool}");
    }
    // not even a shared locked note reaches the person it was shared with
    let cap = t.app.dir.grants(&locked);
    assert!(cap.is_empty());
    t.app.dir.set_grants(&locked, "note", ALICE, &[crate::store::Grant { grantee: crate::store::Grantee { kind: "person".into(), sub: SAM.into() }, role: "editor".into() }]).unwrap();
    let s = t.who(SAM, "sam", true);
    assert_eq!(t.err(&s, "get_note", json!({"id": locked})), "not_found");
    assert!(titles(&t.ok(&s, "search", json!({"query": ""}))).is_empty());
}

#[test]
fn another_persons_note_is_not_found_unless_shared() {
    let t = T::new();
    let id = t.note(ALICE, &[Block::heading(1, "Alice's list"), Block::paragraph("private")]);
    let sam = t.who(SAM, "sam", true);
    for (tool, args) in [("get_note", json!({"id": id})), ("append", json!({"id": id, "markdown": "x"})), ("trash", json!({"id": id})), ("list_versions", json!({"id": id})), ("share", json!({"id": id}))] {
        assert_eq!(t.err(&sam, tool, args), "not_found", "{tool}");
    }
    assert!(titles(&t.ok(&sam, "search", json!({"query": "private"}))).is_empty());
    let alice = t.who(ALICE, "alice", true);
    // Alice shares it as a viewer, by username: Sam reads, can't write
    let g = t.ok(&alice, "share", json!({"id": id, "grants": [{"person": "sam", "role": "viewer"}]}));
    assert_eq!(g["grants"][0]["grantee"]["sub"], SAM);
    assert_eq!(titles(&t.ok(&sam, "search", json!({"query": "private"}))), ["Alice's list"]);
    assert_eq!(t.ok(&sam, "get_note", json!({"id": id}))["note"]["role"], "viewer");
    assert_eq!(t.err(&sam, "append", json!({"id": id, "markdown": "x"})), "forbidden");
    // as an editor he writes, and the version says who
    t.ok(&alice, "share", json!({"id": id, "grants": [{"person": "sam", "role": "editor"}]}));
    t.ok(&sam, "append", json!({"id": id, "markdown": "from sam"}));
    assert!(t.ok(&alice, "get_note", json!({"id": id}))["markdown"].as_str().unwrap().contains("from sam"));
    // only the owner shares; none stops it
    assert_eq!(t.err(&sam, "share", json!({"id": id, "grants": [{"family": true, "role": "viewer"}]})), "forbidden");
    t.ok(&alice, "share", json!({"id": id, "grants": [{"person": "sam", "role": "none"}]}));
    assert_eq!(t.err(&sam, "get_note", json!({"id": id})), "not_found");
}

#[test]
fn markdown_round_trips_checklists_headings_and_tables() {
    let t = T::new();
    let a = t.who(ALICE, "alice", true);
    let text = "# Meeting\n\n## Agenda\n\n- [ ] send the **report**\n- [x] book the room\n\n| who | what |\n| --- | --- |\n| Sam | slides |\n\n1. first\n2. second\n\n> quoted\n\n```rust\nlet x = 1;\n```\n\nPlain with a [link](https://example.com) and #meeting.\n";
    let made = t.ok(&a, "create_note", json!({"markdown": text}));
    let id = made["note"]["id"].as_str().unwrap();
    assert_eq!(made["note"]["title"], "Meeting");
    let back = t.ok(&a, "get_note", json!({"id": id}));
    // a `#` inside a line is escaped on the way out (it stays a literal #, and a tag)
    assert_eq!(back["markdown"].as_str().unwrap(), text.replace("and #meeting", "and \\#meeting"));
    assert_eq!(back["note"]["tags"], json!(["meeting"]));
    // the stored document has the real blocks, not text
    let lib = t.app.library(ALICE).unwrap();
    let blocks = api::current_blocks(&t.app, &lib, id).unwrap();
    let kinds: Vec<&str> = blocks.iter().map(|b| b.kind.as_str()).collect();
    assert!(kinds.contains(&"heading") && kinds.contains(&"table") && kinds.iter().filter(|k| **k == "check").count() == 2, "{kinds:?}");
    // tasks come out of it
    let tasks = t.ok(&a, "extract_tasks", json!({"ids": [id]}));
    assert_eq!(tasks["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(tasks["tasks"][0]["text"], "send the report");
    assert_eq!(tasks["tasks"][0]["under"], "Agenda");
    assert_eq!(t.ok(&a, "extract_tasks", json!({"ids": [id], "include_done": true}))["count"], 2);
    let sum = t.ok(&a, "summarize_notes", json!({"ids": [id]}));
    assert_eq!(sum["notes"][0]["outline"], json!(["Meeting", "Agenda"]));
    assert_eq!(sum["notes"][0]["checklist"], json!({"open": 1, "done": 1}));
}

/// A person's live edit (a Yjs update from their editor) lands in the note's room.
fn live_edit(t: &T, sub: &str, id: &str, f: impl FnOnce(&mut Vec<Block>)) {
    let lib = t.app.library(sub).unwrap();
    let room = t.app.rooms.get(&lib, id).unwrap();
    let client = doc::load(&doc::state(&room.doc.lock().unwrap())).unwrap();
    let mut blocks = doc::blocks(&client);
    f(&mut blocks);
    let update = doc::apply_blocks(&client, None, &blocks);
    room.change(&lib, (sub, "alice"), "conn-1", |d| doc::apply_update(d, &update)).unwrap();
}

#[test]
fn a_live_edit_and_an_agent_write_both_survive() {
    let t = T::new();
    let a = t.who(ALICE, "alice", true);
    let id = t.note(ALICE, &[Block::heading(1, "Trip"), Block::paragraph("flights"), Block::paragraph("hotel")]);
    // the room is open with a person in it, and listening
    let lib = t.app.library(ALICE).unwrap();
    let room = t.app.rooms.get(&lib, &id).unwrap();
    let mut rx = room.tx.subscribe();
    let read = t.ok(&a, "get_note", json!({"id": id}));
    let rev = read["revision"].as_str().unwrap().to_string();
    // the person types a line while the agent works from what it read
    live_edit(&t, ALICE, &id, |b| b.push(Block::paragraph("typed by a person")));
    let r = t.ok(&a, "update", json!({"id": id, "base_revision": rev, "markdown": "# Trip\n\nflights booked\n\nhotel\n"}));
    assert_eq!(r["merged"], true);
    let md = t.ok(&a, "get_note", json!({"id": id}))["markdown"].as_str().unwrap().to_string();
    assert!(md.contains("typed by a person"), "the person's line survived: {md}");
    assert!(md.contains("flights booked"), "the agent's change landed: {md}");
    // an append next to another live edit
    live_edit(&t, ALICE, &id, |b| b.push(Block::paragraph("second live line")));
    t.ok(&a, "append", json!({"id": id, "markdown": "- [ ] agent task"}));
    let md = t.ok(&a, "get_note", json!({"id": id}))["markdown"].as_str().unwrap().to_string();
    assert!(md.contains("second live line") && md.contains("agent task") && md.contains("typed by a person"), "{md}");
    // the people in the room were told: updates arrived, and the agent was named
    let mut updates = 0;
    let mut named = false;
    while let Ok(f) = rx.try_recv() {
        if f.text.contains("\"type\":\"update\"") {
            updates += 1;
        }
        if f.text.contains("alice, through Claude Code") {
            named = true;
        }
    }
    assert!(updates >= 4 && named, "updates {updates}, named {named}");
    // the rewrite was kept as a version first, and versions say who
    let v = t.ok(&a, "list_versions", json!({"id": id}));
    let names: Vec<&str> = v["versions"].as_array().unwrap().iter().map(|x| x["by"]["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"alice, through Claude Code"), "{names:?}");
    // and the earlier text can come back, live
    let first = v["versions"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
    t.ok(&a, "restore_version", json!({"id": id, "version": first}));
    assert!(t.ok(&a, "get_note", json!({"id": id}))["markdown"].as_str().unwrap().contains("flights\n"));
    // it was stored, not only in memory
    let stored = doc::blocks(&doc::load(&lib.doc_state(&lib.db.lock().unwrap(), &id).unwrap().unwrap()).unwrap());
    assert_eq!(stored, api::current_blocks(&t.app, &lib, &id).unwrap());
}

#[test]
fn organising_and_the_trash() {
    let t = T::new();
    let a = t.who(ALICE, "alice", true);
    let lib = t.app.library(ALICE).unwrap();
    let folder = {
        let me = Me { person: person(ALICE, "alice"), token: String::new() };
        let id = crate::names::new_id("f");
        lib.db.lock().unwrap().execute("INSERT INTO folder(id, parent, name, created_at, updated_at) VALUES(?1,NULL,'Work',1,1)", [&id]).unwrap();
        t.app.dir.set_owner(&id, ALICE).unwrap();
        let _ = me;
        id
    };
    let id = t.ok(&a, "create_note", json!({"markdown": "Idea", "title": "Ideas", "folder": folder}))["note"]["id"].as_str().unwrap().to_string();
    let top = t.ok(&a, "list_folder", json!({}));
    assert_eq!(top["folders"][0]["name"], "Work");
    assert_eq!(top["folders"][0]["count"], 1);
    assert_eq!(titles(&t.ok(&a, "list_folder", json!({"folder": folder}))), ["Ideas"]);
    t.ok(&a, "move", json!({"id": id}));
    assert_eq!(titles(&t.ok(&a, "list_folder", json!({}))), ["Ideas"]);
    assert_eq!(t.ok(&a, "pin", json!({"id": id}))["note"]["pinned"], true);
    assert_eq!(t.ok(&a, "tag", json!({"id": id, "tags": ["#work", "Plans"]}))["note"]["tags"], json!(["plans", "work"]));
    t.ok(&a, "trash", json!({"id": id}));
    assert!(titles(&t.ok(&a, "search", json!({"query": "ideas"}))).is_empty());
    assert_eq!(t.err(&a, "append", json!({"id": id, "markdown": "x"})), "not_found");
    t.ok(&a, "restore", json!({"id": id}));
    assert_eq!(titles(&t.ok(&a, "search", json!({"query": "ideas"}))), ["Ideas"]);
    assert_eq!(t.err(&a, "tag", json!({"id": id, "tags": ["1234"]})), "invalid_arguments");
    // the gateway's call shapes
    assert_eq!(t.ok(&a, "search", json!({"query": "", "modified_after": "2020-01-01T00:00:00Z", "sort": "modified", "limit": 10}))["count"], 1);
    assert_eq!(t.ok(&a, "search", json!({"query": "", "modified_after": "2999-01-01T00:00:00Z"}))["count"], 0);
}

#[test]
fn a_resource_is_cut_at_the_cap_with_ranges() {
    let (a, meta) = crate::mcp::test_slice(&"é".repeat(300_000), 0, usize::MAX);
    assert!(a.len() <= 256 * 1024 && meta["truncated"] == true);
    let (b, meta2) = crate::mcp::test_slice(&"é".repeat(300_000), meta["nextOffset"].as_u64().unwrap() as usize, 10);
    assert_eq!(b.len(), 10);
    assert_eq!(meta2["totalBytes"], 600_000);
}

// ---------------------------------------------------------------------------------- over HTTP

#[derive(Clone, Default)]
struct Seen {
    updated: Arc<std::sync::Mutex<Vec<String>>>,
}

impl ClientHandler for Seen {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
    }
    async fn on_resource_updated(&self, p: ResourceUpdatedNotificationParam, _c: NotificationContext<RoleClient>) {
        self.updated.lock().unwrap().push(p.uri);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn over_http_sign_in_tools_resources_prompts_and_subscriptions() {
    let t = T::new();
    let router = api::router(t.app.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, router).await });
    let url = format!("http://{addr}/mcp");
    let now = crate::session::now();
    let http = |tok: Option<String>| {
        let router = api::router(t.app.clone());
        async move {
            use tower::ServiceExt;
            let mut r = axum::http::Request::builder().method("POST").uri("/mcp").header("content-type", "application/json").header("accept", "application/json, text/event-stream");
            if let Some(tok) = tok {
                r = r.header("authorization", format!("Bearer {tok}"));
            }
            router.oneshot(r.body(axum::body::Body::from("{}")).unwrap()).await.unwrap().status().as_u16()
        }
    };
    // 401: no token, a web sign-in token, an agent token for another app, garbage
    assert_eq!(http(None).await, 401);
    assert_eq!(http(Some("garbage".into())).await, 401);
    assert_eq!(http(Some(t.issuer.token(ALICE, "alice", "notes shared", "n", now))).await, 401);
    let other = t.issuer.sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": ALICE, "aud": "files", "iat": now, "exp": now + 120, "jti": "x1", "auth_time": now, "amr": ["device"], "usr": "alice", "scope": "files", "act": {"sub": "agent:ag_x", "name": "X"}, "access": "read"}));
    assert_eq!(http(Some(other)).await, 401);
    // an agent's token is no sign-in for the web or the phone
    let tok = t.issuer.agent_token(ALICE, "alice", "notes shared share", "write", now);
    assert!(t.app.ownwing_id.check(&tok, None, now).is_err());

    let id = t.note(ALICE, &[Block::heading(1, "Standup"), Block::paragraph("notes here")]);
    let locked = t.note(ALICE, &[Block::heading(1, "Hidden")]);
    t.lock(ALICE, &locked);
    let connect = |token: String, seen: Seen| {
        let cfg = StreamableHttpClientTransportConfig::with_uri(url.clone()).auth_header(token);
        async move { seen.serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects") }
    };
    let seen = Seen::default();
    let c = connect(tok, seen.clone()).await;
    let tools = c.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 16);
    assert!(tools.iter().all(|t| t.output_schema.is_some() && t.annotations.is_some()));
    let call = |name: &'static str, args: Value| {
        let mut p = CallToolRequestParams::new(name);
        p.arguments = args.as_object().cloned();
        p
    };
    let r = c.call_tool(call("get_note", json!({"id": id}))).await.unwrap();
    assert_eq!(r.structured_content.as_ref().unwrap()["note"]["title"], "Standup");
    let hidden = c.call_tool(call("get_note", json!({"id": locked}))).await.unwrap();
    assert_eq!(hidden.is_error, Some(true));
    assert_eq!(hidden.structured_content.unwrap()["error"]["code"], "not_found");
    // resources and prompts
    let uri = format!("ownwing://notes/note/{id}");
    let res = c.read_resource(ReadResourceRequestParams::new(uri.clone())).await.unwrap();
    assert!(serde_json::to_string(&res.contents).unwrap().contains("# Standup"));
    assert!(c.read_resource(ReadResourceRequestParams::new(format!("ownwing://notes/note/{locked}"))).await.is_err());
    let listed = serde_json::to_string(&c.list_all_resources().await.unwrap()).unwrap();
    assert!(listed.contains(&id) && !listed.contains(&locked));
    assert_eq!(c.list_all_prompts().await.unwrap().iter().filter(|p| p.name == "summarize_meeting_notes").count(), 1);
    // a subscription: an edit by someone else is told
    #[allow(deprecated)]
    c.subscribe(SubscribeRequestParams::new(uri.clone())).await.unwrap();
    live_edit(&t, ALICE, &id, |b| b.push(Block::paragraph("a new line")));
    for _ in 0..50 {
        if !seen.updated.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen.updated.lock().unwrap().first(), Some(&uri));
    #[allow(deprecated)]
    let refused = c.subscribe(SubscribeRequestParams::new(format!("ownwing://notes/note/{locked}"))).await;
    assert!(refused.is_err());
    c.cancel().await.ok();

    // a read token reads and can't write
    let read = connect(t.issuer.agent_token(ALICE, "alice", "notes shared", "read", now), Seen::default()).await;
    assert_eq!(read.call_tool(call("search", json!({"query": "standup"}))).await.unwrap().structured_content.unwrap()["count"], 1);
    let w = read.call_tool(call("append", json!({"id": id, "markdown": "no"}))).await.unwrap();
    assert_eq!((w.is_error, w.structured_content.unwrap()["error"]["code"].clone()), (Some(true), json!("forbidden")));
    read.cancel().await.ok();
    let _ = Map::<String, Value>::new();
}

//! Files' MCP server (src/mcp/) through a real MCP client over HTTP, on the same scratch drives the
//! other tests use: the token check, read vs write access, other people's ids, the Vault, the agent
//! named in activity and versions, limits, resources, prompts and the contract snapshot.
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rmcp::model::*;
use rmcp::service::RunningService;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use tower::ServiceExt as _;

use super::T;

type Client = RunningService<RoleClient, ()>;

impl T {
    /// The exchanged token OwnWing gives the gateway for an agent (packages/contracts/auth § The gateway).
    fn agent_token(&self, sub: &str, usr: &str, access: &str, agent: &str) -> String {
        let now = crate::session::now();
        self.issuer.sign(json!({
            "iss": "https://ownwing.ownwing.localhost", "sub": sub, "aud": "files", "iat": now, "exp": now + 120,
            "jti": crate::session::random_token(8), "auth_time": now, "amr": ["device"], "name": usr, "usr": usr,
            "kind": "member", "scope": "files share links shared", "sid": "a_ag_test", "access": access,
            "act": { "sub": "agent:ag_test", "name": agent }
        }))
    }

    /// Serves the router on a port; returns its address.
    async fn serve_mcp(&self) -> std::net::SocketAddr {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let r = self.router.clone();
        tokio::spawn(async move { axum::serve(l, r.into_make_service_with_connect_info::<std::net::SocketAddr>()).await });
        addr
    }

    /// An MCP client on `/mcp` with `token`.
    async fn mcp(&self, token: &str) -> Client {
        let addr = self.serve_mcp().await;
        let cfg = StreamableHttpClientTransportConfig::with_uri(format!("http://{addr}/mcp")).auth_header(token.to_string());
        ().serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the MCP handshake")
    }

    async fn alex(&self, access: &str) -> Client {
        self.mcp(&self.agent_token("owner", "alex", access, "Claude Code")).await
    }
}

async fn tool(c: &Client, name: &str, args: Value) -> CallToolResult {
    let mut p = CallToolRequestParams::new(name.to_string());
    p.arguments = args.as_object().cloned();
    c.call_tool(p).await.unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A tool's structured answer.
fn ok(r: &CallToolResult) -> Value {
    assert_ne!(r.is_error, Some(true), "{:?}", r.structured_content);
    r.structured_content.clone().expect("structured content")
}

/// The stable code of a tool error.
fn code(r: &CallToolResult) -> String {
    assert_eq!(r.is_error, Some(true), "expected an error, got {:?}", r.structured_content);
    r.structured_content.as_ref().unwrap()["error"]["code"].as_str().unwrap().to_string()
}

fn names(v: &Value) -> Vec<String> {
    v["items"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).collect()
}

fn id(v: &Value) -> i64 {
    v["id"].as_i64().unwrap_or_else(|| panic!("no id in {v}"))
}

fn base64_of(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

async fn status(t: &T, auth: Option<&str>) -> StatusCode {
    let mut b = Request::builder().method("POST").uri("/mcp").header("content-type", "application/json").header("accept", "application/json, text/event-stream");
    if let Some(a) = auth {
        b = b.header("authorization", a);
    }
    t.router.clone().oneshot(b.body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)).unwrap()).await.unwrap().status()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_agents_exchanged_token_gets_in() {
    let t = T::new();
    assert_eq!(status(&t, None).await, 401);
    assert_eq!(status(&t, Some("Bearer nonsense")).await, 401);
    // a person's own sign-in token (no `act`) is not an agent's
    let now = crate::session::now();
    let plain = t.issuer.token("owner", "alex", "files", "n1", now);
    assert_eq!(status(&t, Some(&format!("Bearer {plain}"))).await, 401);
    // another app's token, an expired one, and ones without `access` or `act`
    let sign = |f: &dyn Fn(&mut Value)| {
        let mut c = json!({"iss": "https://ownwing.ownwing.localhost", "sub": "owner", "aud": "files", "iat": now, "exp": now + 120, "jti": "x", "auth_time": now, "amr": ["device"], "usr": "alex",
            "scope": "files", "access": "read", "act": {"sub": "agent:ag_test", "name": "Claude Code"}});
        f(&mut c);
        format!("Bearer {}", t.issuer.sign(c))
    };
    assert_eq!(status(&t, Some(&sign(&|c| c["aud"] = "photos".into()))).await, 401);
    assert_eq!(status(&t, Some(&sign(&|c| c["exp"] = (now - 5).into()))).await, 401);
    assert_eq!(status(&t, Some(&sign(&|c| { c.as_object_mut().unwrap().remove("access"); }))).await, 401);
    assert_eq!(status(&t, Some(&sign(&|c| { c.as_object_mut().unwrap().remove("act"); }))).await, 401);
    // someone else's signature
    let other = crate::ownwing_id::tests::TestIssuer::other().sign(json!({"iss": "https://ownwing.ownwing.localhost", "sub": "owner", "aud": "files", "iat": now, "exp": now + 120, "jti": "y", "auth_time": now, "amr": ["device"], "usr": "alex", "scope": "files", "access": "write", "act": {"sub": "agent:ag_test"}}));
    assert_eq!(status(&t, Some(&format!("Bearer {other}"))).await, 401);
    // an agent's token never signs anyone in to the web API
    let agent = t.agent_token("owner", "alex", "write", "Claude Code");
    let (s, _) = t.call("POST", "/api/auth/phone", "", Some(json!({ "token": agent }))).await;
    assert_eq!(s, 401);
    // a good one works, and the same token again (the gateway reuses it for 120 s)
    let good = format!("Bearer {agent}");
    assert_ne!(status(&t, Some(&good)).await, StatusCode::UNAUTHORIZED);
    assert_ne!(status(&t, Some(&good)).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tool_list_is_the_contract() {
    let t = T::new();
    let c = t.alex("write").await;
    let tools = c.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 26);
    for tl in &tools {
        assert!(tl.output_schema.is_some() && tl.annotations.is_some() && tl.description.is_some(), "{}", tl.name);
    }
    let live = crate::mcp::snapshot();
    // packages/contracts/mcp/files.json (scripts/dev.sh mounts the repo's packages/contracts/); MCP_SNAPSHOT_OUT rewrites it
    if let Ok(out) = std::env::var("MCP_SNAPSHOT_OUT") {
        std::fs::write(out, serde_json::to_string_pretty(&live).unwrap() + "\n").unwrap();
        return;
    }
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/files.json");
    let p = if p.exists() { p } else { std::path::PathBuf::from("/contracts/mcp/files.json") };
    let want: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap();
    assert_eq!(live, want, "the tool list differs from packages/contracts/mcp/files.json: change the snapshot on purpose (MCP_SNAPSHOT_OUT, tools/agent/trees/files.md)");
    // what a client sees is what the snapshot says
    assert_eq!(serde_json::to_value(&tools).unwrap(), live["tools"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn read_access_cannot_write() {
    let t = T::new();
    let owner = t.owner();
    let f = t.put(&owner, 1, "plan.txt", b"hello", json!({})).await;
    let c = t.alex("read").await;
    assert_eq!(names(&ok(&tool(&c, "list_folder", json!({})).await)), ["plan.txt"]);
    assert_eq!(ok(&tool(&c, "read_text", json!({ "id": id(&f) })).await)["text"], "hello");
    for (name, args) in [
        ("write_text", json!({ "id": id(&f), "text": "x" })),
        ("upload", json!({ "name": "a.txt", "text": "x" })),
        ("create_folder", json!({ "name": "d" })),
        ("rename", json!({ "id": id(&f), "name": "z.txt" })),
        ("trash", json!({ "ids": [id(&f)] })),
        ("star", json!({ "ids": [id(&f)] })),
        ("share", json!({ "id": id(&f), "with": "family", "role": "viewer" })),
        ("create_link", json!({ "id": id(&f) })),
        ("organize_folder", json!({ "apply": true, "confirm": true })),
    ] {
        assert_eq!(code(&tool(&c, name, args).await), "read_only", "{name}");
    }
    assert_eq!(std::fs::read(t.files("alex").join("plan.txt")).unwrap(), b"hello");
    assert!(!t.files("alex").join("a.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn another_persons_items_are_not_found() {
    let t = T::new();
    let owner = t.owner();
    let sara = t.sara();
    // ids are per drive: give sara's file an id alex's drive doesn't have
    for i in 0..5 {
        t.put(&sara, 1, &format!("s{i}.txt"), b"private", json!({})).await;
    }
    let hers = t.put(&sara, 1, "diary.txt", b"sara's secret", json!({})).await;
    t.put(&owner, 1, "mine.txt", b"mine", json!({})).await;
    let c = t.alex("write").await;
    let hid = id(&hers);
    for (name, args) in [
        ("get_info", json!({ "id": hid })),
        ("read_text", json!({ "id": hid })),
        ("rename", json!({ "id": hid, "name": "x.txt" })),
        ("write_text", json!({ "id": hid, "text": "x" })),
        ("comment", json!({ "id": hid, "text": "x" })),
        ("list_versions", json!({ "id": hid })),
        ("list_folder", json!({ "id": hid + 100 })),
        ("trash", json!({ "ids": [hid] })),
    ] {
        assert_eq!(code(&tool(&c, name, args).await), "not_found", "{name}");
    }
    assert!(t.files("sara").join("diary.txt").exists());
    // search sees only alex's
    assert_eq!(ok(&tool(&c, "search", json!({ "query": "secret" })).await)["total"], 0);
    assert_eq!(names(&ok(&tool(&c, "search", json!({ "query": "txt" })).await)), ["mine.txt"]);
    // until she shares it: then it is listed with her role, and reads through its key
    t.call("GET", "/api/me", &owner, None).await;
    let (s, v) = t.call("POST", &format!("/api/nodes/{hid}/grants"), &sara, Some(json!({ "grantee": { "kind": "person", "sub": "owner" }, "role": "viewer" }))).await;
    assert_eq!(s, 200, "{v}");
    let shared = ok(&tool(&c, "list_shared", json!({})).await);
    let share = &shared["shares"][0];
    assert_eq!(share["role"], "viewer");
    assert_eq!(share["item"]["name"], "diary.txt");
    let key = share["key"].as_str().unwrap();
    assert_eq!(ok(&tool(&c, "read_text", json!({ "id": hid, "shared": key })).await)["text"], "sara's secret");
    // another of her files is not reachable through that key
    let other = t.put(&sara, 1, "other.txt", b"nope", json!({})).await;
    assert_eq!(code(&tool(&c, "read_text", json!({ "id": id(&other), "shared": key })).await), "not_found");
    assert_eq!(code(&tool(&c, "get_info", json!({ "id": hid, "shared": "nonsense" })).await), "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_vault_is_not_there() {
    let t = T::new();
    let owner = t.owner();
    let (_, v) = t.call("POST", "/api/vault", &owner, Some(json!({}))).await;
    let vid = id(&v["node"]);
    let tok = t.step_up("owner", "alex", Some("bio"), 1);
    let (s, _) = t.raw("POST", "/api/vault/unlock", &owner, b"", &[("x-ownwing-step-up", &tok)]).await;
    assert_eq!(s, 200);
    let secret = t.put(&owner, vid, "diary.txt", b"the hidden pelican", json!({})).await;
    t.call("PATCH", &format!("/api/nodes/{}", id(&secret)), &owner, Some(json!({ "starred": true }))).await;
    t.put(&owner, 1, "open.txt", b"a pelican in the open", json!({})).await;
    // the web session has the Vault open right now; the agent still sees nothing of it
    let c = t.alex("write").await;
    assert_eq!(names(&ok(&tool(&c, "list_folder", json!({})).await)), ["open.txt"]);
    for q in ["diary", "pelican", ""] {
        let r = ok(&tool(&c, "search", json!({ "query": q })).await);
        assert!(names(&r).iter().all(|n| n != "diary.txt" && n != "Vault"), "{q}: {r}");
    }
    assert!(names(&ok(&tool(&c, "search", json!({ "query": "", "starred": true })).await)).is_empty());
    // by id: not found, whatever the tool
    for (name, args) in [
        ("get_info", json!({ "id": vid })),
        ("list_folder", json!({ "id": vid })),
        ("get_info", json!({ "id": id(&secret) })),
        ("read_text", json!({ "id": id(&secret) })),
        ("write_text", json!({ "id": id(&secret), "text": "x" })),
        ("rename", json!({ "id": id(&secret), "name": "x.txt" })),
        ("tag", json!({ "id": id(&secret), "tags": ["a"] })),
        ("upload", json!({ "parent": vid, "name": "a.txt", "text": "x" })),
        ("create_folder", json!({ "parent": vid, "name": "d" })),
        ("share", json!({ "id": vid, "with": "family", "role": "viewer" })),
        ("create_link", json!({ "id": id(&secret) })),
        ("summarize_folder", json!({ "id": vid })),
        ("trash", json!({ "ids": [vid] })),
    ] {
        assert_eq!(code(&tool(&c, name, args).await), "not_found", "{name}");
    }
    let open = ok(&tool(&c, "search", json!({ "query": "open" })).await);
    assert_eq!(code(&tool(&c, "move", json!({ "ids": [id(&open["items"][0])], "to": vid })).await), "not_found");
    // summaries leave it out
    let sum = ok(&tool(&c, "summarize_folder", json!({})).await);
    assert_eq!(sum["totals"]["files"], 1, "{sum}");
    assert!(sum["top_level"].as_array().unwrap().iter().all(|n| n["name"] != "Vault"));
    // resources too
    let rs = c.list_all_resources().await.unwrap();
    assert!(rs.iter().all(|r| !r.name.contains("diary") && r.name != "Vault"), "{rs:?}");
    assert!(c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{}", id(&secret)))).await.is_err());
    assert!(c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{vid}"))).await.is_err());
    // a Vault file trashed from the web while open is hidden from the trash search as well
    t.call("POST", "/api/nodes/trash", &owner, Some(json!({ "ids": [id(&secret)] }))).await;
    assert!(names(&ok(&tool(&c, "search", json!({ "query": "", "trashed": true })).await)).is_empty());
    assert_eq!(code(&tool(&c, "restore", json!({ "ids": [id(&secret)] })).await), "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_names_the_agent_in_activity_and_versions() {
    let t = T::new();
    let owner = t.owner();
    let c = t.alex("write").await;
    let made = ok(&tool(&c, "write_text", json!({ "name": "notes.md", "text": "# first" })).await);
    assert_eq!(made["created"], true);
    let fid = id(&made["item"]);
    assert_eq!(std::fs::read(t.files("alex").join("notes.md")).unwrap(), b"# first");
    // replacing keeps the old text as a version, through the agent
    let ver = made["item"]["version"].as_str().unwrap().to_string();
    let w = ok(&tool(&c, "write_text", json!({ "id": fid, "text": "# second", "if_version": ver })).await);
    assert_eq!(w["created"], false);
    assert_eq!(std::fs::read(t.files("alex").join("notes.md")).unwrap(), b"# second");
    // a stale if_version is a conflict
    assert_eq!(code(&tool(&c, "write_text", json!({ "id": fid, "text": "# third", "if_version": ver })).await), "conflict");
    let vs = ok(&tool(&c, "list_versions", json!({ "id": fid })).await);
    assert_eq!(vs["versions"].as_array().unwrap().len(), 1);
    assert_eq!(vs["versions"][0]["via"], "Claude Code");
    // the web's own API shows the same
    let (_, web) = t.call("GET", &format!("/api/nodes/{fid}/versions"), &owner, None).await;
    assert_eq!(web["items"][0]["via"], "Claude Code");
    let (_, act) = t.call("GET", &format!("/api/nodes/{fid}/activity"), &owner, None).await;
    assert!(!act["items"].as_array().unwrap().is_empty());
    assert!(act["items"].as_array().unwrap().iter().all(|a| a["who"]["name"] == "alex, through Claude Code"), "{act}");
    // other writes too
    let d = ok(&tool(&c, "create_folder", json!({ "name": "Taxes" })).await);
    ok(&tool(&c, "rename", json!({ "id": id(&d["item"]), "name": "Taxes 2026" })).await);
    ok(&tool(&c, "move", json!({ "ids": [fid], "to": id(&d["item"]) })).await);
    ok(&tool(&c, "comment", json!({ "id": fid, "text": "checked" })).await);
    let (_, act) = t.call("GET", &format!("/api/nodes/{fid}/activity"), &owner, None).await;
    assert!(act["items"].as_array().unwrap().iter().all(|a| a["who"]["name"] == "alex, through Claude Code"), "{act}");
    let (_, cm) = t.call("GET", &format!("/api/nodes/{fid}/comments"), &owner, None).await;
    assert_eq!(cm["items"][0]["author"]["name"], "alex, through Claude Code");
    // restore the old text from its version
    ok(&tool(&c, "restore_version", json!({ "id": fid, "version": vs["versions"][0]["id"] })).await);
    assert_eq!(std::fs::read(t.files("alex").join("Taxes 2026/notes.md")).unwrap(), b"# first");
}

#[tokio::test(flavor = "multi_thread")]
async fn limits_hold() {
    let t = T::new();
    let owner = t.owner();
    let c = t.alex("write").await;
    // 25 MB per upload, text or base64
    let big = "a".repeat(25 * 1024 * 1024 + 1);
    assert_eq!(code(&tool(&c, "upload", json!({ "name": "big.txt", "text": big })).await), "too_large");
    assert_eq!(code(&tool(&c, "upload", json!({ "name": "big.bin", "base64": base64_of(&vec![1u8; 26 * 1024 * 1024]) })).await), "too_large");
    assert!(!t.files("alex").join("big.bin").exists());
    // a binary goes up as base64, comes back as a download link, never a path
    let up = ok(&tool(&c, "upload", json!({ "name": "pic.bin", "base64": base64_of(&[0, 1, 2, 255]) })).await);
    assert_eq!(std::fs::read(t.files("alex").join("pic.bin")).unwrap(), [0, 1, 2, 255]);
    assert_eq!(code(&tool(&c, "read_text", json!({ "id": id(&up["item"]) })).await), "invalid_arguments");
    let info = ok(&tool(&c, "get_info", json!({ "id": id(&up["item"]) })).await);
    let url = info["download_url"].as_str().unwrap();
    assert!(url.starts_with("https://files.ownwing.localhost/api/mcp/download/"), "{url}");
    assert!(!info.to_string().contains(t.root.to_str().unwrap()), "no server path in answers");
    let path = url.trim_start_matches("https://files.ownwing.localhost");
    let r = t.send(Request::builder().uri(path).extension(axum::extract::ConnectInfo(std::net::SocketAddr::from(([127, 0, 0, 1], 9)))).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.into_body().collect().await.unwrap().to_bytes().as_ref(), [0, 1, 2, 255]);
    // a text over 256 KB comes back in pieces
    let text = "line of text\n".repeat(30_000);
    t.put(&owner, 1, "long.txt", text.as_bytes(), json!({})).await;
    let found = ok(&tool(&c, "search", json!({ "query": "long" })).await);
    let lid = id(&found["items"][0]);
    let first = ok(&tool(&c, "read_text", json!({ "id": lid })).await);
    assert!(first["text"].as_str().unwrap().len() <= 256 * 1024);
    let next = first["next_offset"].as_u64().unwrap();
    let second = ok(&tool(&c, "read_text", json!({ "id": lid, "offset": next })).await);
    assert_eq!(first["text"].as_str().unwrap().len() + second["text"].as_str().unwrap().len(), text.len());
    assert!(second.get("next_offset").is_none());
    // lists are paged
    for i in 0..5 {
        t.put(&owner, 1, &format!("p{i}.txt"), b"x", json!({})).await;
    }
    let p1 = ok(&tool(&c, "list_folder", json!({ "limit": 3 })).await);
    assert_eq!(p1["items"].as_array().unwrap().len(), 3);
    let p2 = ok(&tool(&c, "list_folder", json!({ "limit": 3, "cursor": p1["next_cursor"] })).await);
    assert_eq!(p2["items"].as_array().unwrap().len(), 3);
    assert_eq!(code(&tool(&c, "trash", json!({ "ids": [] })).await), "invalid_arguments");
    assert_eq!(code(&tool(&c, "search", json!({ "modified_after": "yesterday-ish" })).await), "invalid_arguments");
    let s = ok(&tool(&c, "search", json!({ "limit": 2 })).await);
    assert_eq!(s["items"].as_array().unwrap().len(), 2);
    assert_eq!(s["truncated"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gateways_search_and_the_tasks() {
    let t = T::new();
    let owner = t.owner();
    let c = t.alex("write").await;
    // the gateway's ownwing_search and ownwing_today call search with these
    t.put(&owner, 1, "budget.txt", b"the quarterly figures", json!({})).await;
    assert_eq!(names(&ok(&tool(&c, "search", json!({ "query": "budget", "limit": 10 })).await)), ["budget.txt"]);
    let r = ok(&tool(&c, "search", json!({ "query": "", "modified_after": "2020-01-01T00:00:00Z", "sort": "modified", "limit": 10 })).await);
    assert_eq!(names(&r), ["budget.txt"]);
    assert_eq!(ok(&tool(&c, "search", json!({ "query": "", "modified_after": "2999-01-01T00:00:00+02:00", "limit": 10 })).await)["total"], 0);
    // words inside documents, and tags
    let r = ok(&tool(&c, "search", json!({ "query": "quarterly" })).await);
    assert_eq!(names(&r), ["budget.txt"]);
    assert!(r["items"][0]["snippet"].as_str().unwrap().contains("«quarterly»"), "{r}");
    let bid = id(&r["items"][0]);
    ok(&tool(&c, "tag", json!({ "id": bid, "tags": ["Taxes", "2026"] })).await);
    ok(&tool(&c, "tag", json!({ "id": bid, "tags": ["taxes"], "mode": "remove" })).await);
    assert_eq!(names(&ok(&tool(&c, "search", json!({ "tag": "2026" })).await)), ["budget.txt"]);
    assert_eq!(ok(&tool(&c, "search", json!({ "tag": "taxes" })).await)["total"], 0);
    // organize: the suggestion changes nothing, applying needs the confirm flag
    t.put(&owner, 1, "a.png", b"x", json!({})).await;
    t.put(&owner, 1, "b.png", b"x", json!({})).await;
    t.put(&owner, 1, "c.zip", b"x", json!({})).await;
    let plan = ok(&tool(&c, "organize_folder", json!({ "exclude": [bid] })).await);
    assert_eq!(plan["applied"], false);
    assert_eq!(plan["plan"].as_array().unwrap().len(), 2);
    assert!(t.files("alex").join("a.png").exists());
    assert_eq!(code(&tool(&c, "organize_folder", json!({ "apply": true })).await), "conflict");
    let done = ok(&tool(&c, "organize_folder", json!({ "apply": true, "confirm": true, "exclude": [bid] })).await);
    assert_eq!(done["moved"], 3);
    assert!(t.files("alex").join("Images/a.png").exists() && t.files("alex").join("Archives/c.zip").exists());
    assert!(t.files("alex").join("budget.txt").exists());
    // trash and restore
    assert_eq!(ok(&tool(&c, "trash", json!({ "ids": [bid] })).await)["trashed"][0], bid);
    let gone = ok(&tool(&c, "search", json!({ "query": "budget", "trashed": true })).await);
    assert_eq!(gone["items"][0]["trashed"], true);
    ok(&tool(&c, "restore", json!({ "ids": [bid] })).await);
    assert!(t.files("alex").join("budget.txt").exists());
    // summaries and large files
    assert_eq!(ok(&tool(&c, "summarize_folder", json!({})).await)["totals"]["files"], 4);
    let big = ok(&tool(&c, "find_large_files", json!({ "min_size": 1 })).await);
    assert_eq!(big["items"][0]["name"], "budget.txt");
    // sharing and links
    t.call("GET", "/api/me", &owner, None).await;
    let sh = ok(&tool(&c, "share", json!({ "id": bid, "with": "family", "role": "editor" })).await);
    assert_eq!(sh["shared_with"][0]["role"], "editor");
    assert_eq!(ok(&tool(&c, "share", json!({ "id": bid, "with": "family", "role": "none" })).await)["shared_with"].as_array().unwrap().len(), 0);
    let l = ok(&tool(&c, "create_link", json!({ "id": bid, "expires": "2999-01-01" })).await);
    assert!(l["url"].as_str().unwrap().contains("/s/"));
    assert_eq!(code(&tool(&c, "create_link", json!({ "id": bid, "expires": "2001-01-01" })).await), "invalid_arguments");
}

#[tokio::test(flavor = "multi_thread")]
async fn resources_prompts_and_subscriptions() {
    let t = T::new();
    let owner = t.owner();
    let notes = t.put(&owner, 1, "notes.txt", b"hello resource", json!({})).await;
    let c = t.alex("write").await;
    let text = |r: &ReadResourceResult| match &r.contents[0] {
        ResourceContents::TextResourceContents { text, .. } => text.clone(),
        _ => panic!("not text"),
    };
    let r = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{}", id(&notes)))).await.unwrap();
    assert_eq!(text(&r), "hello resource");
    let r = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{}?offset=6&length=3", id(&notes)))).await.unwrap();
    assert_eq!(text(&r), "res");
    let r = c.read_resource(ReadResourceRequestParams::new("ownwing://files/node/root")).await.unwrap();
    assert_eq!(names(&serde_json::from_str::<Value>(&text(&r)).unwrap()), ["notes.txt"]);
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://files/node/99999")).await.is_err());
    assert!(c.read_resource(ReadResourceRequestParams::new("file:///etc/passwd")).await.is_err());
    let rs = c.list_all_resources().await.unwrap();
    assert!(rs.iter().any(|r| r.uri == "ownwing://files/node/root") && rs.iter().any(|r| r.name == "notes.txt"));
    assert_eq!(c.list_all_resource_templates().await.unwrap().len(), 1);
    // an Office file reads as its preview, and its words through read_text
    let docx = t.put(&owner, 1, "memo.docx", &crate::preview_office::make::docx("quarterly words"), json!({})).await;
    let r = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{}", id(&docx)))).await.unwrap();
    assert!(text(&r).contains("quarterly"), "{}", text(&r));
    assert_eq!(ok(&tool(&c, "read_text", json!({ "id": id(&docx) })).await)["source"], "document");
    // a binary: metadata and a link, not bytes
    let bin = t.put(&owner, 1, "blob.bin", &[0u8, 159, 146, 150], json!({})).await;
    let r = c.read_resource(ReadResourceRequestParams::new(format!("ownwing://files/node/{}", id(&bin)))).await.unwrap();
    let v: Value = serde_json::from_str(&text(&r)).unwrap();
    assert!(v["download_url"].as_str().unwrap().contains("/api/mcp/download/"), "{v}");
    // prompts
    let ps = c.list_all_prompts().await.unwrap();
    assert_eq!(ps.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["tidy_my_downloads", "what_changed_this_week"]);
    let mut p = GetPromptRequestParams::new("tidy_my_downloads");
    p.arguments = json!({ "folder": "Inbox" }).as_object().cloned();
    assert!(format!("{:?}", c.get_prompt(p).await.unwrap().messages).contains("Inbox"));

    // a subscription hears the folder change (the drive's own event stream)
    struct H(Arc<tokio::sync::Notify>);
    impl rmcp::ClientHandler for H {
        fn get_info(&self) -> ClientConfig {
            ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
        }
        async fn on_resource_updated(&self, _p: ResourceUpdatedNotificationParam, _c: rmcp::service::NotificationContext<RoleClient>) {
            self.0.notify_one();
        }
    }
    let seen = Arc::new(tokio::sync::Notify::new());
    let addr = t.serve_mcp().await;
    let cfg = StreamableHttpClientTransportConfig::with_uri(format!("http://{addr}/mcp")).auth_header(t.agent_token("owner", "alex", "write", "Claude Code"));
    let c2 = H(seen.clone()).serve(StreamableHttpClientTransport::from_config(cfg)).await.unwrap();
    #[allow(deprecated)]
    c2.subscribe(SubscribeRequestParams::new("ownwing://files/node/root")).await.unwrap();
    tool(&c, "create_folder", json!({ "name": "Fresh" })).await;
    tokio::time::timeout(std::time::Duration::from_secs(10), seen.notified()).await.expect("told about the change");
}

#[tokio::test(flavor = "multi_thread")]
async fn meaning_similar_types_and_ask() {
    let t = T::with(|c| c.ml = Some("fake".into()));
    let owner = t.owner();
    let a = id(&t.put(&owner, 1, "Home.txt", b"Rental agreement for the apartment", json!({})).await);
    let b = id(&t.put(&owner, 1, "Copy.txt", b"Rental agreement for the apartment", json!({})).await);
    t.put(&owner, 1, "Facture.txt", b"Montant du", json!({})).await;
    let s = super::space_of(&t, "owner", "alex");
    let app = t.app.clone();
    tokio::task::spawn_blocking(move || crate::ai::run(&app, &s)).await.unwrap();
    let c = t.alex("read").await;
    let r = ok(&tool(&c, "search", json!({ "query": "flat lease" })).await);
    assert!(r["items"].as_array().unwrap().iter().any(|x| x["name"] == "Home.txt" && x["match"] == "meaning"), "{r}");
    let r = ok(&tool(&c, "search", json!({ "query": "flat lease", "meaning": false })).await);
    assert!(names(&r).is_empty(), "{r}");
    let r = ok(&tool(&c, "find_similar", json!({ "id": a })).await);
    assert_eq!(r["items"][0]["id"], b);
    assert_eq!(r["items"][0]["copy"], true);
    let r = ok(&tool(&c, "document_types", json!({})).await);
    assert_eq!(r["types"], json!([{ "type": "invoice", "count": 1 }]), "{r}");
    let r = ok(&tool(&c, "document_types", json!({ "type": "invoice" })).await);
    assert_eq!(names(&r), ["Facture.txt"]);
    assert_eq!(r["items"][0]["document_type"], "invoice");
    // no GPU: refused, plainly
    assert_eq!(code(&tool(&c, "ask", json!({ "question": "When does my lease end?" })).await), "conflict");
}

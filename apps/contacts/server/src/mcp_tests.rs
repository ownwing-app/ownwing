//! Contacts' MCP server: its tools in process (permissions, other people's books, the actor, the
//! tasks), over HTTP with a real MCP client (sign-in, resources, subscriptions), and OwnWing ID's
//! service calls (usage, export, erase). `packages/contracts/mcp/contacts.json` must equal the live catalogue.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use http_body_util::BodyExt;
use rmcp::model::*;
use rmcp::service::NotificationContext;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{Value, json};
use tower::ServiceExt as _;

use crate::api::{self, App};
use crate::config::Config;
use crate::mcp::{Caller, ContactsMcp, Fail};
use crate::store::Who;

const ALICE: &str = "u_abcdefgh23";
const SAM: &str = "u_zyxwvuts76";
const ISS: &str = "https://id.ownwing.localhost";
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

struct T {
    app: Arc<App>,
    root: PathBuf,
    key: SigningKey,
    mcp: ContactsMcp,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl T {
    fn new() -> T {
        let root = std::env::temp_dir().join(format!("contacts-mcp-test-{}", crate::store::random_id()));
        std::fs::create_dir_all(root.join("users")).unwrap();
        let cfg = Config {
            bind: "127.0.0.1:0".into(),
            data: root.join("data"),
            users_root: root.join("users"),
            web: root.join("web"),
            locales: root.join("locales"),
            contacts_url: "https://contacts.example.com".into(),
            secure_cookies: true,
            app_passwords_url: "http://127.0.0.1:1/verify".into(),
            photos_url: String::new(),
            photos_public_url: String::new(),
            internal_key: stack::ServiceKey::none(),
            photos_key: stack::ServiceKey::none(),
        };
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let public = B64.encode(key.verifying_key().to_bytes());
        let app = App::with_vars(cfg, Box::new(dav::StaticAuth::default()), move |k| (k == "OWNWING_ID_PUBLIC_KEY").then(|| public.clone())).unwrap();
        T { mcp: ContactsMcp::new(app.clone()), app, root, key }
    }

    fn sign(&self, payload: Value) -> String {
        let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
        let p = B64.encode(serde_json::to_vec(&payload).unwrap());
        let sig = self.key.sign(format!("{h}.{p}").as_bytes());
        format!("{h}.{p}.{}", B64.encode(sig.to_bytes()))
    }

    /// What the gateway's exchange makes: a token for `contacts` with `act` and `access`, 120 s.
    fn agent_token(&self, aud: &str, sub: &str, usr: &str, access: &str) -> String {
        let now = crate::session::now();
        self.sign(json!({"iss": ISS, "sub": sub, "aud": aud, "iat": now, "exp": now + 120, "jti": format!("a{now}{sub}{aud}{access}"), "auth_time": now, "amr": ["device"],
            "name": usr, "usr": usr, "kind": "member", "scope": "contacts shared", "act": {"sub": "agent:ag_test", "name": "Claude Code"}, "access": access}))
    }

    /// OwnWing ID's service token (`X-OwnWing-Service`) for `evt` about `sub`.
    fn service(&self, sub: &str, evt: &str) -> String {
        let now = crate::session::now();
        self.sign(json!({"iss": ISS, "sub": sub, "aud": "contacts", "iat": now, "exp": now + 60, "jti": format!("s{}", crate::store::random_id()), "evt": evt}))
    }

    fn who(&self, sub: &str, usr: &str, write: bool) -> Caller {
        Caller::of(Who { sub: sub.into(), username: usr.into(), name: usr[..1].to_uppercase() + &usr[1..], own: true, write }, "Claude Code", write)
    }

    fn call(&self, who: &Caller, tool: &str, args: Value) -> Result<Value, Fail> {
        self.mcp.call(who, tool, args.as_object().unwrap())
    }

    fn ok(&self, who: &Caller, tool: &str, args: Value) -> Value {
        match self.call(who, tool, args) {
            Ok(o) => o,
            Err(f) => panic!("{tool}: [{}] {}", f.code, f.message),
        }
    }

    fn err(&self, who: &Caller, tool: &str, args: Value) -> String {
        match self.call(who, tool, args) {
            Ok(o) => panic!("{tool} should have failed: {o}"),
            Err(f) => f.code.to_string(),
        }
    }

    async fn http(&self, method: &str, path: &str, headers: &[(&str, String)]) -> (u16, Vec<u8>, axum::http::HeaderMap) {
        let mut r = Request::builder().method(method).uri(path).header("host", "contacts.example.com");
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        let resp = api::router(self.app.clone()).oneshot(r.body(Body::empty()).unwrap()).await.unwrap();
        let (s, h) = (resp.status().as_u16(), resp.headers().clone());
        (s, resp.into_body().collect().await.unwrap().to_bytes().to_vec(), h)
    }
}

fn alice(t: &T) -> Caller {
    t.who(ALICE, "alice", true)
}

fn names(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|n| n["displayName"].as_str().or(n["title"].as_str()).unwrap().to_string()).collect()
}


// ---------------------------------------------------------------------------------- the catalogue

#[test]
fn the_snapshot_equals_the_live_catalogue() {
    let live = crate::mcp::catalogue();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/contacts.json");
    if std::env::var("UPDATE_MCP_SNAPSHOT").is_ok() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&live).unwrap() + "\n").unwrap();
    }
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{} (UPDATE_MCP_SNAPSHOT=1 writes it)", path.display()))).unwrap();
    assert_eq!(saved, live, "the tool list changed: refresh packages/contracts/mcp/contacts.json (UPDATE_MCP_SNAPSHOT=1 cargo test the_snapshot) and review it like an API change");
    let tools = live["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 12);
    for t in tools {
        assert!(t["outputSchema"]["type"] == "object" && t["inputSchema"]["type"] == "object", "{}", t["name"]);
        assert!(t["annotations"]["readOnlyHint"].is_boolean() && t["description"].as_str().unwrap().len() > 40, "{}", t["name"]);
    }
    assert_eq!((live["prompts"].as_array().unwrap().len(), live["resourceTemplates"].as_array().unwrap().len()), (1, 2));
}

// ---------------------------------------------------------------------------------- tools

#[test]
fn a_read_token_cannot_write() {
    let t = T::new();
    let write = alice(&t);
    let c = t.ok(&write, "create_contact", json!({"name": {"given": "Sam", "family": "Rivera"}, "emails": [{"label": "home", "value": "sam@example.com"}]}))["contact"].clone();
    let id = c["id"].as_str().unwrap().to_string();
    let read = t.who(ALICE, "alice", false);
    assert_eq!(names(&t.ok(&read, "search", json!({"query": "rivera"})), "items"), ["Sam Rivera"]);
    assert_eq!(t.ok(&read, "get_contact", json!({"id": id}))["contact"]["emails"][0]["value"], "sam@example.com");
    assert_eq!(t.ok(&read, "list_groups", json!({}))["groups"], json!([]));
    assert_eq!(t.ok(&read, "export_vcard", json!({}))["count"], 1);
    for (tool, args) in [
        ("create_contact", json!({"name": {"given": "x"}})),
        ("update_contact", json!({"id": id, "company": "x"})),
        ("delete_contact", json!({"id": id})),
        ("add_to_group", json!({"group": "g", "ids": [id]})),
        ("merge_duplicates", json!({"ids": [id, id]})),
        ("import_vcard", json!({"vcard": "BEGIN:VCARD\nEND:VCARD"})),
    ] {
        assert_eq!(t.err(&read, tool, args), "forbidden", "{tool}");
    }
    assert_eq!(t.ok(&write, "get_contact", json!({"id": id}))["contact"]["displayName"], "Sam Rivera");
    assert_eq!(t.err(&write, "nonsense", json!({})), "not_found");
}

#[test]
fn an_agents_change_is_recorded_and_a_persons_clears_it() {
    let t = T::new();
    let a = alice(&t);
    assert_eq!(t.err(&a, "create_contact", json!({"notes": "no name"})), "invalid_arguments");
    let c = t.ok(&a, "create_contact", json!({"name": {"given": "Jordan", "family": "Lee"}, "company": "Example Co", "phones": [{"label": "mobile", "value": "+1 555 0142"}]}))["contact"].clone();
    assert_eq!((c["updatedBy"].as_str(), c["book"].as_str()), (Some("Alice, through Claude Code"), Some("alice/contacts")));
    assert!(c["uri"].as_str().unwrap().starts_with("ownwing://contacts/contact/alice%2Fcontacts%2F"));
    let id = c["id"].as_str().unwrap();
    let u = t.ok(&a, "update_contact", json!({"id": id, "title": "Designer", "etag": c["etag"]}))["contact"].clone();
    assert_eq!((u["title"].as_str(), u["company"].as_str(), u["updatedBy"].as_str()), (Some("Designer"), Some("Example Co"), Some("Alice, through Claude Code")));
    // a stale etag is a conflict
    assert_eq!(t.err(&a, "update_contact", json!({"id": id, "title": "x", "etag": c["etag"]})), "conflict");
    // the web edits it: the actor is gone (the web's own operation, no agent)
    let w = Who { sub: ALICE.into(), username: "alice".into(), name: "Alice".into(), own: true, write: true };
    let name = id.rsplit('/').next().unwrap();
    api::change_contact_op(&t.app, &w, "alice", "contacts", name, &json!({"company": "By Hand Ltd"}), None).unwrap();
    let after = t.ok(&a, "get_contact", json!({"id": id}))["contact"].clone();
    assert!(after["company"] == "By Hand Ltd" && after.get("updatedBy").is_none(), "{after}");
    assert_eq!(names(&t.ok(&a, "search", json!({"query": "hand"})), "items"), ["Jordan Lee"]);
    assert_eq!(names(&t.ok(&a, "search", json!({"query": "0142"})), "items"), ["Jordan Lee"], "a phone number's digits");
    t.ok(&a, "delete_contact", json!({"id": id}));
    assert_eq!(t.err(&a, "get_contact", json!({"id": id})), "not_found");
    assert_eq!(t.err(&a, "get_contact", json!({"id": "nonsense"})), "invalid_arguments");
}

#[test]
fn other_peoples_books_are_not_found_unless_shared() {
    let t = T::new();
    let (a, sam) = (alice(&t), t.who(SAM, "sam", true));
    t.ok(&sam, "list_groups", json!({}));
    let c = t.ok(&a, "create_contact", json!({"name": {"given": "Private", "family": "Person"}}))["contact"].clone();
    let id = c["id"].as_str().unwrap();
    assert!(names(&t.ok(&sam, "search", json!({"query": "private"})), "items").is_empty());
    for (tool, args) in [("get_contact", json!({"id": id})), ("update_contact", json!({"id": id, "title": "x"})), ("delete_contact", json!({"id": id})), ("create_contact", json!({"name": {"given": "x"}, "book": "alice/contacts"})), ("export_vcard", json!({"ids": [id]})), ("import_vcard", json!({"book": "alice/contacts", "vcard": "BEGIN:VCARD\nFN:x\nEND:VCARD"}))] {
        assert_eq!(t.err(&sam, tool, args), "not_found", "{tool}");
    }
    // shared as a viewer: Sam reads, still can't write
    t.app.store.set_grants("alice", "contacts", &[("person".into(), SAM.into(), "viewer".into())]).unwrap();
    assert_eq!(t.ok(&sam, "get_contact", json!({"id": id}))["contact"]["readonly"], true);
    assert_eq!(names(&t.ok(&sam, "search", json!({"query": "private"})), "items"), ["Private Person"]);
    assert_eq!(t.err(&sam, "update_contact", json!({"id": id, "title": "x"})), "forbidden");
    assert_eq!(t.err(&sam, "delete_contact", json!({"id": id})), "forbidden");
    // an editor writes, and it says who
    t.app.store.set_grants("alice", "contacts", &[("person".into(), SAM.into(), "editor".into())]).unwrap();
    assert_eq!(t.ok(&sam, "update_contact", json!({"id": id, "title": "Edited"}))["contact"]["updatedBy"], "Sam, through Claude Code");
    t.app.store.set_grants("alice", "contacts", &[]).unwrap();
    assert_eq!(t.err(&sam, "get_contact", json!({"id": id})), "not_found");
    // the family's book is everyone's
    let f = t.ok(&a, "create_contact", json!({"book": "_family/family", "name": {"given": "Dentist"}, "company": "Smile Clinic"}))["contact"].clone();
    assert_eq!(t.ok(&sam, "get_contact", json!({"id": f["id"]}))["contact"]["displayName"], "Dentist");
}

#[test]
fn groups_duplicates_merge_import_and_export() {
    let t = T::new();
    let a = alice(&t);
    let mk = |v: Value| t.ok(&a, "create_contact", v)["contact"].clone();
    let sam1 = mk(json!({"name": {"given": "Sam", "family": "Rivera"}, "emails": [{"label": "home", "value": "sam@example.com"}], "notes": "from school"}));
    let sam2 = mk(json!({"name": {"given": "Sam", "family": "Rivera"}, "phones": [{"label": "mobile", "value": "+1 555 0100"}], "company": "Example Co"}));
    let kim = mk(json!({"name": {"given": "Kim", "family": "Ng"}, "emails": [{"value": "kim@example.com"}]}));
    // groups
    let ids = json!([sam1["id"], kim["id"]]);
    assert_eq!(t.ok(&a, "add_to_group", json!({"group": "Friends", "ids": ids}))["changed"], 2);
    assert_eq!(t.ok(&a, "add_to_group", json!({"group": "Friends", "ids": ids}))["changed"], 0, "already in");
    let g = t.ok(&a, "list_groups", json!({}));
    assert_eq!((g["groups"][0]["name"].as_str(), g["groups"][0]["count"].as_i64()), (Some("Friends"), Some(2)));
    assert_eq!(t.ok(&a, "get_contact", json!({"id": kim["id"]}))["contact"]["updatedBy"], "Alice, through Claude Code");
    assert_eq!(t.ok(&a, "add_to_group", json!({"group": "Friends", "ids": [kim["id"]], "remove": true}))["changed"], 1);
    assert_eq!(t.ok(&a, "list_groups", json!({}))["groups"][0]["count"], 1);
    // duplicates: only reads; then merge
    let d = t.ok(&a, "find_duplicates", json!({}));
    assert_eq!((d["count"].as_i64(), d["groups"][0]["reason"].as_str()), (Some(1), Some("name")));
    assert_eq!(d["groups"][0]["contacts"].as_array().unwrap().len(), 2);
    assert_eq!(t.ok(&a, "list_groups", json!({}))["groups"][0]["count"], 1);
    assert_eq!(t.err(&a, "merge_duplicates", json!({"ids": [sam1["id"]]})), "invalid_arguments");
    assert_eq!(t.err(&a, "merge_duplicates", json!({"ids": [sam1["id"], sam2["id"]], "keep": kim["id"]})), "invalid_arguments");
    let m = t.ok(&a, "merge_duplicates", json!({"ids": [sam1["id"], sam2["id"]], "keep": sam1["id"]}))["contact"].clone();
    assert_eq!((m["id"].clone(), m["company"].as_str(), m["notes"].as_str()), (sam1["id"].clone(), Some("Example Co"), Some("from school")));
    assert_eq!((m["emails"].as_array().unwrap().len(), m["phones"].as_array().unwrap().len()), (1, 1));
    assert_eq!(t.ok(&a, "find_duplicates", json!({}))["count"], 0);
    assert_eq!(t.err(&a, "get_contact", json!({"id": sam2["id"]})), "not_found");
    // export, then import into another book of the same person
    let ex = t.ok(&a, "export_vcard", json!({"ids": [sam1["id"]]}));
    let v = ex["vcard"].as_str().unwrap();
    assert!(v.contains("BEGIN:VCARD") && v.contains("FN:Sam Rivera") && v.contains("EMAIL") && !v.contains("PHOTO"), "{v}");
    assert_eq!(t.ok(&a, "export_vcard", json!({}))["count"], 2);
    assert_eq!(t.err(&a, "import_vcard", json!({"vcard": "just text"})), "invalid_arguments");
    let n = t.ok(&a, "import_vcard", json!({"vcard": "BEGIN:VCARD\nVERSION:3.0\nFN:Lee Park\nN:Park;Lee;;;\nBDAY:1990-05-01\nUID:lee-1\nEND:VCARD\n"}));
    assert_eq!((n["imported"].as_i64(), n["merged"].as_i64(), n["skipped"].as_i64()), (Some(1), Some(0), Some(0)));
    assert_eq!(t.ok(&a, "import_vcard", json!({"vcard": "BEGIN:VCARD\nVERSION:3.0\nFN:Lee Park\nN:Park;Lee;;;\nUID:lee-1\nEND:VCARD\n"}))["merged"], 1);
    let lee = t.ok(&a, "search", json!({"query": "park"}));
    assert_eq!(t.ok(&a, "get_contact", json!({"id": lee["items"][0]["id"]}))["contact"]["updatedBy"], "Alice, through Claude Code");
}

#[test]
fn birthdays_coming_by_days_and_by_month() {
    let t = T::new();
    let a = alice(&t);
    let today = crate::model::today();
    let now = crate::model::days_from_civil(today.0, today.1, today.2);
    let on = |days: i64, year: i32| {
        let (_, m, d) = crate::mcp_tools::civil(now + days);
        format!("{year:04}-{m:02}-{d:02}")
    };
    for (n, days, year) in [("Today", 0, 1980), ("Soon", 5, 1990), ("Later", 20, 2000), ("Far", 200, 1970)] {
        t.ok(&a, "create_contact", json!({"name": {"given": n}, "birthday": on(days, year)}));
    }
    let (_, m, d) = crate::mcp_tools::civil(now + 5);
    t.ok(&a, "create_contact", json!({"name": {"given": "No year"}, "birthday": format!("--{m:02}-{d:02}")}));
    t.ok(&a, "create_contact", json!({"name": {"given": "None"}}));
    let b = t.ok(&a, "birthdays_coming", json!({}));
    let got: Vec<(String, i64)> = b["birthdays"].as_array().unwrap().iter().map(|x| (x["contact"]["displayName"].as_str().unwrap().to_string(), x["daysUntil"].as_i64().unwrap())).collect();
    assert_eq!(got[0], ("Today".to_string(), 0));
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(got.contains(&("Soon".to_string(), 5)) && got.contains(&("No year".to_string(), 5)) && got.contains(&("Later".to_string(), 20)));
    let soon = b["birthdays"].as_array().unwrap().iter().find(|x| x["contact"]["displayName"] == "Soon").unwrap();
    assert_eq!(soon["turns"].as_i64(), Some(i64::from(crate::mcp_tools::civil(now + 5).0 - 1990)));
    assert_eq!(t.ok(&a, "birthdays_coming", json!({"days": 3}))["count"], 1);
    let far_month = crate::mcp_tools::civil(now + 200).1;
    let by_month = t.ok(&a, "birthdays_coming", json!({"month": far_month}));
    assert!(by_month["birthdays"].as_array().unwrap().iter().any(|x| x["contact"]["displayName"] == "Far"));
    assert_eq!(t.err(&a, "birthdays_coming", json!({"month": 13})), "invalid_arguments");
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
async fn over_http_resources_prompts_and_subscriptions_work() {
    let t = T::new();
    let router = api::router(t.app.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, router).await });
    let url = format!("http://{addr}/mcp");
    let now = crate::session::now();
    let post = |tok: Option<String>| {
        let t = &t;
        async move {
            let mut h = vec![("content-type", "application/json".to_string()), ("accept", "application/json, text/event-stream".to_string())];
            if let Some(tok) = tok {
                h.push(("authorization", format!("Bearer {tok}")));
            }
            t.http("POST", "/mcp", &h).await.0
        }
    };
    // 401: no token, garbage, a web sign-in token, a token for another app
    assert_eq!(post(None).await, 401);
    assert_eq!(post(Some("garbage".into())).await, 401);
    let web = t.sign(json!({"iss": ISS, "sub": ALICE, "aud": "contacts", "iat": now, "exp": now + 60, "jti": "w1", "auth_time": now, "amr": ["passkey"], "nonce": "n", "usr": "alice", "scope": "contacts shared"}));
    assert_eq!(post(Some(web)).await, 401);
    assert_eq!(post(Some(t.agent_token("calendar", ALICE, "alice", "read"))).await, 401);
    // /mcp is no sign-in for the app: an agent's token never makes a session
    let (s, _, _) = t.http("POST", "/api/auth/phone", &[("content-type", "application/json".into())]).await;
    assert_ne!(s, 200);
    let connect = |token: String, seen: Seen| {
        let cfg = StreamableHttpClientTransportConfig::with_uri(url.clone()).auth_header(token);
        async move { seen.serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects") }
    };
    let call = |name: &'static str, args: Value| {
        let mut p = CallToolRequestParams::new(name);
        p.arguments = args.as_object().cloned();
        p
    };
    let seen = Seen::default();
    let c = connect(t.agent_token("contacts", ALICE, "alice", "write"), seen.clone()).await;
    let names: Vec<String> = c.list_all_tools().await.unwrap().into_iter().map(|t| t.name.to_string()).collect();
    assert!(names.contains(&"search".to_string()) && names.contains(&"birthdays_coming".to_string()) && names.len() == 12, "{names:?}");
    let made = c.call_tool(call("create_contact", json!({"name": {"given": "Over", "family": "Http"}, "groups": ["Friends"]}))).await.unwrap();
    let ct = made.structured_content.unwrap()["contact"].clone();
    assert_eq!(ct["updatedBy"], "alice, through Claude Code");
    let uri = ct["uri"].as_str().unwrap().to_string();
    // the gateway's `search` call: {query, limit}
    let found = c.call_tool(call("search", json!({"query": "over", "limit": 5}))).await.unwrap().structured_content.unwrap();
    assert_eq!((found["app"].as_str(), found["items"][0]["title"].as_str()), (Some("contacts"), Some("Over Http")));
    let res = c.read_resource(ReadResourceRequestParams::new(uri.clone())).await.unwrap();
    assert!(serde_json::to_string(&res.contents).unwrap().contains("Over Http"));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://contacts/contact/alice%2Fcontacts%2Fmissing")).await.is_err());
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://calendar/event/alice%2Fcalendar%2Fx")).await.is_err());
    let group = c.read_resource(ReadResourceRequestParams::new("ownwing://contacts/group/Friends")).await.unwrap();
    assert!(serde_json::to_string(&group.contents).unwrap().contains("Over Http"));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://contacts/group/Nobody")).await.is_err());
    let listed = serde_json::to_string(&c.list_all_resources().await.unwrap()).unwrap();
    assert!(listed.contains("ownwing://contacts/group/Friends"), "{listed}");
    let prompts: Vec<String> = c.list_all_prompts().await.unwrap().into_iter().map(|p| p.name.to_string()).collect();
    assert_eq!(prompts, ["birthdays_this_month"]);
    let p = c.get_prompt(GetPromptRequestParams::new("birthdays_this_month")).await.unwrap();
    assert!(serde_json::to_string(&p.messages).unwrap().contains("birthdays_coming"));
    // a subscription: a change (here by the web's own operation) is told, once the change is made
    #[allow(deprecated)]
    c.subscribe(SubscribeRequestParams::new(uri.clone())).await.unwrap();
    let w = Who { sub: ALICE.into(), username: "alice".into(), name: "Alice".into(), own: true, write: true };
    let name = ct["id"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    api::change_contact_op(&t.app, &w, "alice", "contacts", &name, &json!({"company": "Edited by hand"}), None).unwrap();
    for _ in 0..50 {
        if !seen.updated.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen.updated.lock().unwrap().first(), Some(&uri));
    #[allow(deprecated)]
    let refused = c.subscribe(SubscribeRequestParams::new("ownwing://contacts/contact/bob%2Fcontacts%2Fx")).await;
    assert!(refused.is_err());
    c.cancel().await.ok();

    // a read token reads, can't write
    let rd = connect(t.agent_token("contacts", ALICE, "alice", "read"), Seen::default()).await;
    let w = rd.call_tool(call("create_contact", json!({"name": {"given": "no"}}))).await.unwrap();
    assert_eq!((w.is_error, w.structured_content.unwrap()["error"]["code"].clone()), (Some(true), json!("forbidden")));
    assert_eq!(rd.call_tool(call("find_duplicates", json!({}))).await.unwrap().structured_content.unwrap()["count"], 0);
    rd.cancel().await.ok();
}

// ---------------------------------------------------------------------------------- OwnWing ID's service calls

fn zip_names(bytes: &[u8]) -> Vec<String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect()
}

fn zip_text(bytes: &[u8], name: &str) -> String {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[tokio::test]
async fn usage_export_and_erase_on_the_event_token_scheme() {
    let t = T::new();
    let (a, sam) = (alice(&t), t.who(SAM, "sam", true));
    t.ok(&a, "create_contact", json!({"name": {"given": "Alices", "family": "Friend"}}));
    t.ok(&a, "create_contact", json!({"name": {"given": "Alices", "family": "Dentist"}, "book": "_family/family"}));
    t.ok(&sam, "create_contact", json!({"name": {"given": "Sams", "family": "Friend"}}));
    t.ok(&sam, "create_contact", json!({"name": {"given": "Sams", "family": "Plumber"}, "book": "_family/family"}));
    // Alice shares her book with Sam and Sam shares his with her
    t.app.store.set_grants("alice", "contacts", &[("person".into(), SAM.into(), "viewer".into())]).unwrap();
    t.app.store.set_grants("sam", "contacts", &[("person".into(), ALICE.into(), "editor".into())]).unwrap();
    let svc = |sub: &str, evt: &str| vec![("x-ownwing-service", t.service(sub, evt))];

    // only OwnWing ID: no token, garbage, a token for another evt, a replay
    assert_eq!(t.http("GET", "/api/usage", &[]).await.0, 401);
    assert_eq!(t.http("GET", "/api/usage", &[("x-ownwing-service", "garbage".into())]).await.0, 401);
    assert_eq!(t.http("GET", "/api/usage", &svc(ALICE, "export")).await.0, 401);
    assert_eq!(t.http("POST", "/api/erase", &svc(ALICE, "usage")).await.0, 401);
    let replay = svc(ALICE, "usage");
    let (s, body, _) = t.http("GET", "/api/usage", &replay).await;
    assert_eq!(s, 200);
    let u: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!((u["app"].as_str(), u["items"].as_i64()), (Some("contacts"), Some(1)));
    assert!(u["bytes"].as_i64().unwrap() > 50);
    assert_eq!(t.http("GET", "/api/usage", &replay).await.0, 401, "single use");
    let (_, body, _) = t.http("GET", "/api/usage", &svc("u_nobodynobo", "usage")).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"app": "contacts", "bytes": 0, "items": 0}));
    // the contract's fixture has the same keys
    let load = |f: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/contacts").join(f)).unwrap()).unwrap() };
    let keys = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect() };
    assert_eq!(keys(&load("usage.json")), keys(&u));

    // export: their book, and copies of what they added to the family's; never Sam's
    let (s, zip, h) = t.http("POST", "/api/export", &svc(ALICE, "export")).await;
    assert_eq!((s, h["content-type"].to_str().unwrap()), (200, "application/zip"));
    let names = zip_names(&zip);
    assert_eq!(names, ["Contacts/Contacts.vcf", "Family copies/Family.vcf"], "{names:?}");
    let own = zip_text(&zip, "Contacts/Contacts.vcf");
    assert!(own.contains("FN:Alices Friend") && own.contains("BEGIN:VCARD") && !own.contains("Sams"));
    let fam = zip_text(&zip, "Family copies/Family.vcf");
    assert!(fam.contains("Alices Dentist") && !fam.contains("Sams Plumber"), "{fam}");
    assert_eq!(t.http("POST", "/api/export", &svc("u_nobodynobo", "export")).await.0, 204);

    // erase: theirs go, the family's and Sam's stay; the grants naming them go; idempotent; the owner never
    assert_eq!(t.http("POST", "/api/erase", &svc("owner", "erase")).await.0, 403);
    let (s, body, _) = t.http("POST", "/api/erase", &svc(ALICE, "erase")).await;
    assert_eq!((s, serde_json::from_slice::<Value>(&body).unwrap()), (200, json!({"app": "contacts", "erased": true})));
    assert!(!t.root.join("users/alice/Contacts").exists());
    let mut sams = names_of(&t, &sam);
    sams.sort();
    assert_eq!(sams, ["Alices Dentist", "Sams Friend", "Sams Plumber"]);
    let grants = t.app.store.grants("sam", "contacts").unwrap();
    assert!(grants.is_empty(), "the grant naming Alice is gone: {grants:?}");
    assert!(t.app.store.person_by_sub(ALICE).is_none());
    assert_eq!(t.http("POST", "/api/erase", &svc(ALICE, "erase")).await.0, 200);
    // an event token on another audience's header is refused
    let (s, _, _) = t.http("POST", "/api/erase", &[("x-ownwing-service", t.sign(json!({"iss": ISS, "sub": SAM, "aud": "contacts", "iat": 1, "exp": 2, "jti": "j", "evt": "erase"})))]).await;
    assert_eq!(s, 401);
}

fn names_of(t: &T, who: &Caller) -> Vec<String> {
    api::visible(&t.app, &who.who, None, None, false, None).unwrap().iter().map(|v| v["displayName"].as_str().unwrap().to_string()).collect()
}

/// The gateway's tokens (`act`) are for /mcp alone: posted to the phone's exchange they make no
/// session, while a person's own token for the app does.
#[tokio::test]
async fn an_agents_token_never_signs_a_phone_in() {
    let t = T::new();
    let now = crate::session::now();
    let phone = |tok: String| {
        let app = t.app.clone();
        async move {
            let r = Request::builder().method("POST").uri("/api/auth/phone").header("host", "contacts.example.com").header("content-type", "application/json").body(Body::from(json!({ "token": tok }).to_string())).unwrap();
            api::router(app).oneshot(r).await.unwrap().status().as_u16()
        }
    };
    let claims = |jti: &str, agent: bool| {
        let mut c = json!({"iss": ISS, "sub": ALICE, "aud": "contacts", "iat": now, "exp": now + 120, "jti": jti, "auth_time": now, "amr": ["device"], "name": "alice", "usr": "alice", "kind": "member", "scope": "contacts shared"});
        if agent {
            c["act"] = json!({"sub": "agent:ag_test", "name": "Claude Code"});
            c["access"] = json!("write");
        }
        t.sign(c)
    };
    assert_eq!(phone(claims("agent-1", true)).await, 401);
    assert_eq!(phone(claims("person-1", false)).await, 200);
}

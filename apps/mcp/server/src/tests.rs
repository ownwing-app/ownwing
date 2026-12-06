//! The gateway against fake apps (real `rmcp` servers, one per app, each insisting on its own
//! token) and a fake OwnWing ID (a real HTTP server: the registry, the token exchange, the audit).
use crate::auth::now;
use crate::config::Config;
use crate::core::Core;
use crate::id::HttpId;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signer, SigningKey};
use rmcp::model::*;
use rmcp::service::{NotificationContext, RequestContext, RunningService};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ClientHandler, RoleClient, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const ISSUER: &str = "https://id.test";
/// `mcp:s3cret`, the gateway's client credentials
const BASIC: &str = "Basic bWNwOnMzY3JldA==";

// ---------------------------------------------------------------------------- a fake app

#[derive(Clone)]
struct FakeApp {
    name: &'static str,
    tools: Vec<&'static str>,
}

fn obj(v: Value) -> Arc<JsonObject> {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

impl ServerHandler for FakeApp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().enable_prompts().build())
    }
    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListToolsResult, rmcp::ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools.iter().map(|t| Tool::new(*t, format!("{} {t}", self.name), obj(json!({"type": "object"})))).collect()))
    }
    async fn call_tool(&self, req: CallToolRequestParams, _c: RequestContext<RoleServer>) -> Result<CallToolResponse, rmcp::ErrorData> {
        let args = Value::Object(req.arguments.clone().unwrap_or_default());
        let mut r = match req.name.as_ref() {
            "big" => CallToolResult::success(vec![ContentBlock::text("x".repeat(300 * 1024))]),
            "slow" => {
                tokio::time::sleep(Duration::from_secs(3)).await;
                CallToolResult::success(vec![ContentBlock::text("late")])
            }
            "echo" => CallToolResult::success(vec![ContentBlock::text(format!("{} got {args}", self.name))]),
            other => {
                let mut r = CallToolResult::success(vec![ContentBlock::text(format!("{} {other}", self.name))]);
                r.structured_content = Some(json!({"app": self.name, "tool": other, "args": args}));
                r
            }
        };
        if r.content.is_empty() {
            r.content = vec![ContentBlock::text("")];
        }
        Ok(r.into())
    }
    async fn list_resources(&self, r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListResourcesResult, rmcp::ErrorData> {
        let second = r.and_then(|r| r.cursor).is_some();
        let n = if second { 2 } else { 1 };
        let mut out = ListResourcesResult::with_all_items(vec![Resource::new(format!("ownwing://{}/item/{n}", self.name), format!("item {n}"))]);
        out.next_cursor = (!second).then(|| "p2".to_string());
        Ok(out)
    }
    async fn read_resource(&self, r: ReadResourceRequestParams, _c: RequestContext<RoleServer>) -> Result<ReadResourceResponse, rmcp::ErrorData> {
        Ok(ReadResourceResult::new(vec![ResourceContents::text(format!("{} read {}", self.name, r.uri), r.uri)]).into())
    }
    async fn list_prompts(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListPromptsResult, rmcp::ErrorData> {
        Ok(ListPromptsResult::with_all_items(vec![Prompt::new("plan", Some("plan"), None)]))
    }
    async fn get_prompt(&self, r: GetPromptRequestParams, _c: RequestContext<RoleServer>) -> Result<GetPromptResponse, rmcp::ErrorData> {
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, format!("{} prompt {}", self.name, r.name))]).into())
    }
    #[allow(deprecated)]
    async fn subscribe(&self, r: SubscribeRequestParams, c: RequestContext<RoleServer>) -> Result<(), rmcp::ErrorData> {
        let peer = c.peer;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let _ = peer.notify_resource_updated(ResourceUpdatedNotificationParam::new(r.uri)).await;
        });
        Ok(())
    }
}

/// Serves a fake app that only takes `Bearer tok-<name>`; cancelling the token takes it down.
async fn start_app(name: &'static str, tools: Vec<&'static str>) -> (String, CancellationToken) {
    let ct = CancellationToken::new();
    let app = FakeApp { name, tools };
    let service = StreamableHttpService::new(move || Ok(app.clone()), Arc::new(LocalSessionManager::default()), StreamableHttpServerConfig::default().with_cancellation_token(ct.child_token()));
    let want = format!("Bearer tok-{name}");
    let router = axum::Router::new().route_service("/mcp", service).route_layer(axum::middleware::from_fn(move |req: axum::extract::Request, next: axum::middleware::Next| {
        let want = want.clone();
        async move {
            if req.headers().get("authorization").and_then(|v| v.to_str().ok()) == Some(want.as_str()) {
                next.run(req).await
            } else {
                axum::http::StatusCode::UNAUTHORIZED.into_response()
            }
        }
    }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let c2 = ct.clone();
    tokio::spawn(async move { axum::serve(l, router).with_graceful_shutdown(async move { c2.cancelled_owned().await }).await });
    (format!("http://{addr}/mcp"), ct)
}
use axum::response::IntoResponse;

// ---------------------------------------------------------------------------- a fake OwnWing ID

#[derive(Default)]
struct IdState {
    apps: Vec<Value>,
    exchanges: Vec<HashMap<String, String>>,
    audits: Vec<Value>,
    /// agent tokens OwnWing ID no longer knows, and scopes it gives instead of the token's
    revoked: Vec<String>,
    scopes: Option<String>,
}

async fn start_id(state: Arc<Mutex<IdState>>) -> String {
    use axum::Json;
    use axum::extract::State;
    use axum::routing::{get, post};
    type S = State<Arc<Mutex<IdState>>>;
    let router = axum::Router::new()
        .route("/internal/mcp/apps", get(|State(s): S| async move { Json(json!({"ok": true, "data": {"apps": s.lock().unwrap().apps.clone()}})) }))
        .route(
            "/oauth/token",
            post(|State(s): S, h: axum::http::HeaderMap, axum::Form(mut f): axum::Form<HashMap<String, String>>| async move {
                if h.get("authorization").and_then(|v| v.to_str().ok()) != Some(BASIC) {
                    return (axum::http::StatusCode::UNAUTHORIZED, Json(json!({"error": "invalid_client"})));
                }
                let aud = f.get("audience").cloned().unwrap_or_default();
                f.insert("basic".into(), BASIC.into());
                s.lock().unwrap().exchanges.push(f);
                (axum::http::StatusCode::OK, Json(json!({"access_token": format!("tok-{aud}"), "token_type": "N_A", "expires_in": 120})))
            }),
        )
        .route(
            "/oauth/introspect",
            post(|State(s): S, h: axum::http::HeaderMap, axum::Form(f): axum::Form<HashMap<String, String>>| async move {
                if h.get("authorization").and_then(|v| v.to_str().ok()) != Some(BASIC) {
                    return (axum::http::StatusCode::UNAUTHORIZED, Json(json!({"error": "invalid_client"})));
                }
                let t = f.get("token").cloned().unwrap_or_default();
                let st = s.lock().unwrap();
                if st.revoked.contains(&t) {
                    return (axum::http::StatusCode::OK, Json(json!({"active": false})));
                }
                let payload: Value = t.split('.').nth(1).and_then(|p| B64.decode(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
                let scope = st.scopes.clone().unwrap_or_else(|| payload["scope"].as_str().unwrap_or("").to_string());
                (axum::http::StatusCode::OK, Json(json!({"active": true, "scope": scope, "client_id": payload["client_id"]})))
            }),
        )
        .route("/internal/mcp/audit", post(|State(s): S, Json(v): Json<Value>| async move { s.lock().unwrap().audits.push(v); Json(json!({"ok": true})) }))
        .with_state(state);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, router).await });
    format!("http://{addr}")
}

// ---------------------------------------------------------------------------- the harness

fn signing() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

fn token(aud: &str, scope: &str) -> String {
    let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT"}"#);
    let c = json!({"iss": ISSUER, "sub": "owner", "aud": aud, "iat": now(), "exp": now() + 600, "scope": scope, "name": "Sam", "usr": "sam", "kind": "admin",
        "client_id": "ag_1", "act": {"sub": "agent:ag_1", "name": "Test Agent"}});
    let p = B64.encode(c.to_string());
    let sig = signing().sign(format!("{h}.{p}").as_bytes());
    format!("{h}.{p}.{}", B64.encode(sig.to_bytes()))
}

struct Env {
    url: String,
    id: Arc<Mutex<IdState>>,
    apps: HashMap<&'static str, CancellationToken>,
}

impl Env {
    fn token(&self, scope: &str) -> String {
        token(&self.url, scope)
    }
    async fn connect(&self, scope: &str) -> (RunningService<RoleClient, Seen>, Seen) {
        let seen = Seen::default();
        let cfg = StreamableHttpClientTransportConfig::with_uri(format!("{}/mcp", self.url)).auth_header(self.token(scope));
        let c = seen.clone().serve(StreamableHttpClientTransport::from_config(cfg)).await.expect("the agent connects");
        (c, seen)
    }
    fn audits(&self) -> Vec<Value> {
        self.id.lock().unwrap().audits.clone()
    }
}

#[derive(Clone, Default)]
struct Seen {
    tools_changed: Arc<AtomicUsize>,
    updated: Arc<Mutex<Vec<String>>>,
}

impl ClientHandler for Seen {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
    }
    async fn on_tool_list_changed(&self, _c: NotificationContext<RoleClient>) {
        self.tools_changed.fetch_add(1, Ordering::SeqCst);
    }
    async fn on_resource_updated(&self, p: ResourceUpdatedNotificationParam, _c: NotificationContext<RoleClient>) {
        self.updated.lock().unwrap().push(p.uri);
    }
}

const ALL: &str = "mcp files:write calendar:read notes:read reminders:read id:admin";

async fn start(tweak: impl FnOnce(&mut Config)) -> Env {
    let mut apps = HashMap::new();
    let mut entries = vec![];
    for (name, tools) in [("files", vec!["search", "echo", "big", "slow"]), ("calendar", vec!["list_events", "echo"]), ("notes", vec!["search"]), ("reminders", vec!["list_reminders"]), ("photos", vec!["search"])] {
        let (url, ct) = start_app(name, tools).await;
        entries.push(json!({"id": name, "name": name, "core": name == "files" || name == "photos", "mcp": url}));
        apps.insert(name, ct);
    }
    // OwnWing ID's own tools: its token's audience is `ownwing-id`
    let (url, ct) = start_app("ownwing-id", vec!["whoami"]).await;
    entries.push(json!({"id": "id", "name": "OwnWing ID", "core": true, "mcp": url}));
    apps.insert("id", ct);
    // an app without an MCP server is left out
    entries.push(json!({"id": "legacy", "name": "Legacy", "core": false}));
    let id = Arc::new(Mutex::new(IdState { apps: entries, ..Default::default() }));
    let id_url = start_id(id.clone()).await;
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let mut cfg = Config {
        bind: String::new(),
        public_url: url.clone(),
        issuer: ISSUER.into(),
        key: Some(signing().verifying_key()),
        token_url: format!("{id_url}/oauth/token"),
        registry_url: format!("{id_url}/internal/mcp/apps"),
        audit_url: format!("{id_url}/internal/mcp/audit"),
        client_id: "mcp".into(),
        client_secret: Some("s3cret".into()),
        introspect_url: format!("{id_url}/oauth/introspect"),
        max_text: 256 * 1024,
        max_upload: 25 * 1024 * 1024,
        rate_per_minute: 1000,
        timeout: Duration::from_secs(60),
        registry_ttl: Duration::from_millis(0),
        extra_hosts: vec![],
    };
    tweak(&mut cfg);
    let core = Core::new(cfg.clone(), Arc::new(HttpId::new(cfg)));
    let router = crate::router(core, CancellationToken::new());
    tokio::spawn(async move { axum::serve(l, router).await });
    Env { url, id, apps }
}

fn names(r: &ListToolsResult) -> Vec<String> {
    r.tools.iter().map(|t| t.name.to_string()).collect()
}

fn text_of(r: &CallToolResult) -> String {
    r.content.iter().filter_map(|c| serde_json::to_value(c).ok()).filter_map(|c| c.get("text").and_then(Value::as_str).map(str::to_string)).collect::<Vec<_>>().join("\n")
}

async fn call(c: &RunningService<RoleClient, Seen>, name: &str, args: Value) -> CallToolResult {
    let mut p = CallToolRequestParams::new(name.to_string());
    p.arguments = args.as_object().cloned();
    c.call_tool(p).await.expect("the call is answered")
}

// ---------------------------------------------------------------------------- the tests

#[tokio::test]
async fn unauthenticated_calls_get_the_challenge_and_the_metadata_names_owwing_id() {
    let e = start(|_| {}).await;
    let http = reqwest::Client::new();
    let r = http.post(format!("{}/mcp", e.url)).json(&json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).send().await.unwrap();
    assert_eq!(r.status(), 401);
    let challenge = r.headers()["www-authenticate"].to_str().unwrap().to_string();
    assert_eq!(challenge, format!("Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource\"", e.url));

    let m: Value = http.get(format!("{}/.well-known/oauth-protected-resource", e.url)).send().await.unwrap().json().await.unwrap();
    assert_eq!(m["resource"], e.url);
    assert_eq!(m["authorization_servers"], json!([ISSUER]));

    // a token for another resource, a bad signature and a token without `mcp`
    let other = token("https://elsewhere.test", "mcp");
    let mut forged = e.token("mcp");
    forged.push('A');
    for t in [other, forged] {
        let r = http.post(format!("{}/mcp", e.url)).bearer_auth(t).json(&json!({})).send().await.unwrap();
        assert_eq!(r.status(), 401);
        assert!(r.headers()["www-authenticate"].to_str().unwrap().contains("invalid_token"));
    }
    let r = http.post(format!("{}/mcp", e.url)).bearer_auth(e.token("files:read")).json(&json!({})).send().await.unwrap();
    assert_eq!(r.status(), 403);
}

#[tokio::test]
async fn routes_and_namespaces_every_granted_app_with_its_own_token() {
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;
    let tools = c.list_tools(None).await.unwrap();
    let n = names(&tools);
    for t in ["ownwing_search", "ownwing_today", "ownwing_whoami", "files_search", "files_echo", "calendar_list_events", "notes_search", "reminders_list_reminders"] {
        assert!(n.contains(&t.to_string()), "{t} missing from {n:?}");
    }
    // not granted (no photos scope) and not an MCP app (legacy): absent
    assert!(!n.iter().any(|t| t.starts_with("photos_") || t.starts_with("legacy_")), "{n:?}");

    let r = call(&c, "files_echo", json!({"node_id": "abc", "ids": ["x", "y"], "text": "hi"})).await;
    assert!(text_of(&r).starts_with("files got "), "{}", text_of(&r));
    assert!(text_of(&r).contains("\"text\":\"hi\""));

    // each app got a token of its own, for its own scopes, from the gateway's client, for this agent's token
    let ex = e.id.lock().unwrap().exchanges.clone();
    let files = ex.iter().find(|x| x["audience"] == "files").expect("files token");
    assert_eq!(files["scope"], "files:write");
    // the gateway's own credentials (HTTP Basic mcp:<secret>), never the agent's
    assert_eq!(files["basic"], BASIC);
    assert_eq!(files["subject_token_type"], "urn:ietf:params:oauth:token-type:access_token");
    // the agent's own token, passed on as it came (a token made again here could carry another second)
    let sent = files["subject_token"].as_str().split('.').nth(1).unwrap();
    let sent: Value = serde_json::from_slice(&B64.decode(sent).unwrap()).unwrap();
    assert_eq!((sent["scope"].as_str(), sent["aud"].as_str(), sent["act"]["sub"].as_str()), (Some(ALL), Some(e.url.as_str()), Some("agent:ag_1")));
    assert!(ex.iter().any(|x| x["audience"] == "calendar" && x["scope"] == "calendar:read"));

    // the audit entry: who, which agent, which app and tool, what it touched, how it went
    let a = e.audits();
    let hit = a.iter().find(|a| a["tool"] == "echo").expect("an audit entry");
    assert_eq!(hit["sub"], "owner");
    assert_eq!(hit["agent"], "ag_1");
    assert_eq!(hit["app"], "files");
    let mut tg: Vec<String> = serde_json::from_value(hit["targets"].clone()).unwrap();
    tg.sort();
    assert_eq!(tg, ["abc", "x", "y"]);
    assert_eq!(hit["result"], "ok");

    // OwnWing ID's own tools, through an `ownwing-id` token
    assert!(n.contains(&"id_whoami".to_string()), "{n:?}");
    assert!(ex.iter().any(|x| x["audience"] == "ownwing-id" && x["scope"] == "id:admin"));

    // an app the agent may not use, and an unknown tool: not found
    for name in ["photos_search", "nothing_here"] {
        let r = call(&c, name, json!({})).await;
        assert_eq!(r.is_error, Some(true));
        assert_eq!(r.structured_content.unwrap()["error"]["code"], "not_found");
    }
}

#[tokio::test]
async fn resources_prompts_and_cursors_are_routed_by_app() {
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;
    // pages of every app's list, each cursor passed through to the app that gave it
    let mut uris = vec![];
    let mut cursor = None;
    for _ in 0..20 {
        let r = c.list_resources(Some(PaginatedRequestParams::default().with_cursor(cursor.clone()))).await.unwrap();
        uris.extend(r.resources.iter().map(|r| r.uri.clone()));
        cursor = r.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert!(cursor.is_none());
    for u in ["ownwing://files/item/1", "ownwing://files/item/2", "ownwing://calendar/item/1", "ownwing://calendar/item/2", "ownwing://notes/item/2"] {
        assert!(uris.contains(&u.to_string()), "{u} not in {uris:?}");
    }
    let r = c.read_resource(ReadResourceRequestParams::new("ownwing://calendar/item/1")).await.unwrap();
    assert!(format!("{:?}", r.contents).contains("calendar read ownwing://calendar/item/1"));
    assert!(c.read_resource(ReadResourceRequestParams::new("ownwing://photos/item/1")).await.is_err());

    let prompts: Vec<String> = c.list_prompts(None).await.unwrap().prompts.iter().map(|p| p.name.clone()).collect();
    assert!(prompts.contains(&"files_plan".to_string()) && prompts.contains(&"notes_plan".to_string()), "{prompts:?}");
    let p = c.get_prompt(GetPromptRequestParams::new("calendar_plan")).await.unwrap();
    assert!(format!("{:?}", p.messages).contains("calendar prompt plan"));
}

#[tokio::test]
async fn subscriptions_are_forwarded_and_their_notifications_relayed() {
    let e = start(|_| {}).await;
    let (c, seen) = e.connect(ALL).await;
    #[allow(deprecated)]
    c.subscribe(SubscribeRequestParams::new("ownwing://files/item/1")).await.unwrap();
    for _ in 0..50 {
        if !seen.updated.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(*seen.updated.lock().unwrap(), vec!["ownwing://files/item/1".to_string()]);
}

#[tokio::test]
async fn an_app_that_goes_down_drops_out_and_the_agent_is_told() {
    let e = start(|_| {}).await;
    let (c, seen) = e.connect(ALL).await;
    assert!(names(&c.list_tools(None).await.unwrap()).contains(&"calendar_list_events".to_string()));
    e.apps["calendar"].cancel();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let r = call(&c, "calendar_list_events", json!({})).await;
    assert_eq!(r.is_error, Some(true));
    assert_eq!(r.structured_content.unwrap()["error"]["code"], "app_unavailable");
    for _ in 0..30 {
        if seen.tools_changed.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(seen.tools_changed.load(Ordering::SeqCst) > 0, "tools/list_changed was not sent");
    let n = names(&c.list_tools(None).await.unwrap());
    assert!(!n.iter().any(|t| t.starts_with("calendar_")), "{n:?}");
    assert!(n.contains(&"files_search".to_string()), "the other apps stay: {n:?}");
}

#[tokio::test]
async fn validate_screen_checks_a_screen_document() {
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;
    assert!(names(&c.list_tools(None).await.unwrap()).contains(&"ownwing_validate_screen".to_string()));

    let good = json!({"version": 1, "title": "Hi", "body": {"type": "text", "text": "Hello"}});
    for document in [good.clone(), Value::String(good.to_string())] {
        let r = call(&c, "ownwing_validate_screen", json!({"document": document})).await;
        assert_eq!(r.is_error, Some(false));
        let s = r.structured_content.unwrap();
        assert_eq!((s["ok"].clone(), s["errors"].clone(), s["warnings"].clone()), (json!(true), json!([]), json!([])));
    }

    let bad = json!({"version": 1, "body": {"type": "vstack", "children": [{"type": "text"}, {"type": "text", "text": "=nobody.x", "colour": "red"}]}});
    let r = call(&c, "ownwing_validate_screen", json!({"document": bad})).await;
    assert_ne!(r.is_error, Some(true), "a screen with errors is an answer, not a tool error");
    let s = r.structured_content.clone().unwrap();
    assert_eq!(s["ok"], false);
    let errors = s["errors"].as_array().unwrap();
    assert!(errors.iter().any(|x| x["path"] == "/body/children/0" && x["message"] == "needs text"), "{errors:?}");
    assert!(errors.iter().any(|x| x["path"] == "/body/children/1/colour" && x["message"].as_str().unwrap().contains("isn't a property")), "{errors:?}");
    assert!(s["warnings"].as_array().unwrap().iter().any(|x| x["message"].as_str().unwrap().contains("reads nobody")));
    assert!(text_of(&r).starts_with("Not valid: 2 error(s)"), "{}", text_of(&r));

    // an accessory document (README § 2.1): no title allowed
    let acc = json!({"version": 1, "body": {"type": "text", "text": "Hello"}});
    let r = call(&c, "ownwing_validate_screen", json!({"document": acc, "accessory": true})).await;
    assert_eq!(r.structured_content.unwrap()["ok"], true);
    let r = call(&c, "ownwing_validate_screen", json!({"document": good, "accessory": true})).await;
    assert_eq!(r.structured_content.unwrap()["ok"], false);

    // a live document (README § 2.2)
    let live = json!({"version": 1, "activity": {"id": "r1", "title": "Focus"}});
    let r = call(&c, "ownwing_validate_screen", json!({"document": live, "live": true})).await;
    assert_eq!(r.structured_content.unwrap()["ok"], true);
    let r = call(&c, "ownwing_validate_screen", json!({"document": acc, "live": true})).await;
    assert_eq!(r.structured_content.unwrap()["ok"], false);

    // not a document at all: a tool error an agent can read
    for args in [json!({}), json!({"document": 3}), json!({"document": "{nope"})] {
        let r = call(&c, "ownwing_validate_screen", args).await;
        assert_eq!(r.is_error, Some(true));
        assert_eq!(r.structured_content.unwrap()["error"]["code"], "invalid_arguments");
    }
}

/// `packages/contracts/mcp/gateway.json` is the gateway's own tool list: a change is deliberate and reviewed
/// (rewrite it with `UPDATE_MCP_SNAPSHOT=1 tools/scripts/agent/cargo.sh apps/mcp/server test gateway_tool_list`).
#[test]
fn the_gateway_tool_list_is_the_contract() {
    let live = serde_json::to_string_pretty(&json!({ "tools": crate::tools::defs() })).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/mcp/gateway.json");
    if std::env::var("UPDATE_MCP_SNAPSHOT").is_ok() {
        std::fs::write(&path, &live).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), live, "packages/contracts/mcp/gateway.json is stale: UPDATE_MCP_SNAPSHOT=1 cargo test the_gateway_tool_list");
}

#[tokio::test]
async fn the_gateway_tools_are_built_from_the_apps_tools() {
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;

    let r = call(&c, "ownwing_search", json!({"query": "rent"})).await;
    let s = r.structured_content.clone().unwrap();
    assert_eq!(s["query"], "rent");
    let res = s["results"].as_object().unwrap();
    // grouped by app; only the apps with a search tool (and a grant) take part
    assert_eq!(res["files"]["tool"], "search");
    assert_eq!(res["files"]["args"], json!({"query": "rent", "limit": 10}));
    assert!(res.contains_key("notes") && !res.contains_key("calendar") && !res.contains_key("photos"), "{res:?}");
    assert!(call(&c, "ownwing_search", json!({})).await.is_error == Some(true));

    let r = call(&c, "ownwing_today", json!({})).await;
    let s = r.structured_content.unwrap();
    assert_eq!(s["events"]["tool"], "list_events");
    assert_eq!(s["reminders_due"]["tool"], "list_reminders");
    assert_eq!(s["notes_changed"]["tool"], "search");
    assert_eq!(s["files_changed"]["tool"], "search");

    let r = call(&c, "ownwing_whoami", json!({})).await;
    let s = r.structured_content.unwrap();
    assert_eq!(s["person"]["sub"], "owner");
    assert_eq!(s["person"]["username"], "sam");
    assert_eq!(s["agent"]["client_id"], "ag_1");
    assert_eq!(s["agent"]["name"], "Test Agent");
    let apps = s["apps"].as_array().unwrap();
    let photos = apps.iter().find(|a| a["id"] == "photos").unwrap();
    assert_eq!(photos["granted"], false);
    let files = apps.iter().find(|a| a["id"] == "files").unwrap();
    assert_eq!((files["granted"].clone(), files["scopes"].clone()), (json!(true), json!(["files:write"])));
}

#[tokio::test]
async fn limits_text_uploads_rate_and_time() {
    // 256 KB of text per result
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;
    let r = call(&c, "files_big", json!({})).await;
    let t = text_of(&r);
    assert!(t.len() < 256 * 1024 + 200 && t.contains("OwnWing cut this at 256 KB"), "{}", t.len());

    // an upload argument over the cap
    let e = start(|c| c.max_upload = 1024).await;
    let (c, _) = e.connect(ALL).await;
    let r = call(&c, "files_echo", json!({"base64": "A".repeat(4096)})).await;
    assert_eq!(r.structured_content.unwrap()["error"]["code"], "too_large");
    assert!(call(&c, "files_echo", json!({"base64": "A"})).await.is_error != Some(true));

    // calls per minute and agent
    let e = start(|c| c.rate_per_minute = 3).await;
    let (c, _) = e.connect(ALL).await;
    let mut codes = vec![];
    for _ in 0..4 {
        let r = call(&c, "files_echo", json!({})).await;
        codes.push(r.structured_content.map(|s| s["error"]["code"].as_str().unwrap().to_string()).unwrap_or("ok".into()));
    }
    assert_eq!(codes, ["ok", "ok", "ok", "rate_limited"]);

    // a call that takes too long
    let e = start(|c| c.timeout = Duration::from_secs(1)).await;
    let (c, _) = e.connect(ALL).await;
    let r = call(&c, "files_slow", json!({})).await;
    assert_eq!(r.structured_content.unwrap()["error"]["code"], "timeout");
}

#[tokio::test]
async fn a_disconnected_agent_is_refused_and_edited_scopes_count_at_once() {
    let e = start(|_| {}).await;
    let (c, _) = e.connect(ALL).await;
    assert!(names(&c.list_tools(None).await.unwrap()).contains(&"calendar_list_events".to_string()));
    // the person takes the calendar away: OwnWing ID's introspection says so, the next list has no calendar
    e.id.lock().unwrap().scopes = Some("mcp files:write".into());
    let n = names(&c.list_tools(None).await.unwrap());
    assert!(!n.iter().any(|t| t.starts_with("calendar_")) && n.contains(&"files_search".to_string()), "{n:?}");
    // disconnected: refused with the challenge
    e.id.lock().unwrap().revoked.push(e.token(ALL));
    let r = reqwest::Client::new().post(format!("{}/mcp", e.url)).bearer_auth(e.token(ALL)).json(&json!({})).send().await.unwrap();
    assert_eq!(r.status(), 401);
    assert!(r.headers()["www-authenticate"].to_str().unwrap().contains("invalid_token"));
}

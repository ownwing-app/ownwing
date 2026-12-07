//! An extension's MCP server on `rmcp` with the SDK's helpers, called through the real Streamable HTTP
//! transport by an `rmcp` client, behind a middleware that checks the gateway's token.
#![cfg(feature = "mcp")]
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signer, SigningKey};
use ownwing::agent::{parse_resource_uri, resource_uri, verify_agent_token};
use ownwing::mcp::{Subscriptions, agent_of, authenticate, fail, guard, ok, tool_annotations};
use rmcp::model::*;
use rmcp::service::{NotificationContext, RequestContext};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ClientHandler, RoleClient, RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ISSUER: &str = "https://ownwing.example.com";
const NOW: i64 = 1_800_000_000;

fn key() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

fn sign(claims: Value) -> String {
    let h = B64.encode(br#"{"alg":"EdDSA","typ":"JWT","kid":"test"}"#);
    let p = B64.encode(serde_json::to_vec(&claims).unwrap());
    format!("{h}.{p}.{}", B64.encode(key().sign(format!("{h}.{p}").as_bytes()).to_bytes()))
}

fn agent_token(extra: Value) -> String {
    let mut c = json!({ "iss": ISSUER, "sub": "owner", "aud": "notes", "iat": NOW, "exp": NOW + 120, "jti": "j1", "auth_time": NOW, "amr": ["device"], "scope": "view edit", "usr": "alice",
        "access": "write", "act": { "sub": "agent:ag_abc", "name": "Claude Code" } });
    for (k, v) in extra.as_object().unwrap() {
        if v.is_null() { c.as_object_mut().unwrap().remove(k); } else { c[k] = v.clone(); }
    }
    sign(c)
}

fn now() -> i64 {
    NOW + 5
}

#[test]
fn the_gateways_token() {
    let vk = key().verifying_key();
    let check = |t: &str| verify_agent_token(&vk, ISSUER, "notes", t, now());
    let t = agent_token(json!({ "access": "read" }));
    for _ in 0..3 {
        let c = check(&t).unwrap();
        assert!(!c.can_write && c.has_role("edit") && !c.has_role("purge"));
        assert_eq!((c.agent.id.as_str(), c.agent.name.as_deref(), c.sub.as_str()), ("ag_abc", Some("Claude Code"), "owner"));
    }
    assert!(check(&agent_token(json!({}))).unwrap().can_write);
    for (extra, why) in [
        (json!({ "aud": "other" }), "token is for another app"),
        (json!({ "act": null }), "not a coding agent's token"),
        (json!({ "act": { "sub": "owner" } }), "not a coding agent's token"),
        (json!({ "access": null }), "no access level"),
        (json!({ "access": "admin" }), "no access level"),
        (json!({ "iss": "https://evil.example.com" }), "token issuer is not OwnWing"),
        (json!({ "exp": NOW + 1 }), "token has expired"),
    ] {
        assert_eq!(check(&agent_token(extra)).unwrap_err(), why);
    }
    assert!(verify_agent_token(&SigningKey::from_bytes(&[9u8; 32]).verifying_key(), ISSUER, "notes", &t, now()).is_err());
    assert!(authenticate(&vk, ISSUER, "notes", None, now()).is_err());
    assert!(authenticate(&vk, ISSUER, "notes", Some("Basic abc"), now()).is_err());
    assert!(authenticate(&vk, ISSUER, "notes", Some(&format!("Bearer {t}")), now()).is_ok());
}

#[test]
fn resource_addresses() {
    assert_eq!(resource_uri("notes", "note", "a b"), "ownwing://notes/note/a%20b");
    assert_eq!(parse_resource_uri("ownwing://notes/note/a%20b", "notes"), Some(("note".into(), "a b".into())));
    assert_eq!(parse_resource_uri("ownwing://other/note/1", "notes"), None);
    assert_eq!(parse_resource_uri("ownwing://notes/note/1/2", "notes"), None);
}

#[test]
fn annotations() {
    let r = tool_annotations("Search", false, false, false);
    assert_eq!((r.read_only_hint, r.open_world_hint), (Some(true), Some(false)));
    let w = tool_annotations("Delete", true, true, true);
    assert_eq!((w.read_only_hint, w.destructive_hint, w.idempotent_hint), (Some(false), Some(true), Some(true)));
}

#[derive(Clone)]
struct Notes {
    subs: Arc<Subscriptions>,
}

impl ServerHandler for Notes {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().build())
    }
    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListToolsResult, rmcp::ErrorData> {
        let schema = |v: Value| Arc::new(v.as_object().cloned().unwrap());
        let mut search = Tool::new("search", "Search the notes.", schema(json!({ "type": "object", "properties": { "query": { "type": "string" } } })));
        search.annotations = Some(tool_annotations("Search", false, false, false));
        let mut delete = Tool::new("delete", "Delete a note.", schema(json!({ "type": "object", "properties": { "id": { "type": "string" } } })));
        delete.annotations = Some(tool_annotations("Delete", true, true, true));
        Ok(ListToolsResult::with_all_items(vec![search, delete]))
    }
    async fn call_tool(&self, req: CallToolRequestParams, c: RequestContext<RoleServer>) -> Result<CallToolResponse, rmcp::ErrorData> {
        let ctx = agent_of(&c.extensions).ok_or_else(|| rmcp::ErrorData::invalid_request("not signed in", None))?;
        let args = Value::Object(req.arguments.clone().unwrap_or_default());
        let r = match req.name.as_ref() {
            "search" => ok(json!({ "hits": [args["query"]], "for": ctx.sub })),
            "delete" => match guard(&ctx, true, Some("edit")) {
                Err(e) => e,
                Ok(()) if args["id"] == "missing" => fail("not_found", "No such note."),
                Ok(()) => ok(json!({ "ok": true })),
            },
            _ => fail("not_found", "No such tool."),
        };
        Ok(r.into())
    }
    async fn read_resource(&self, r: ReadResourceRequestParams, _c: RequestContext<RoleServer>) -> Result<ReadResourceResponse, rmcp::ErrorData> {
        Ok(ReadResourceResult::new(vec![ResourceContents::text("hello", r.uri)]).into())
    }
    #[allow(deprecated)]
    async fn subscribe(&self, r: SubscribeRequestParams, c: RequestContext<RoleServer>) -> Result<(), rmcp::ErrorData> {
        let ctx = agent_of(&c.extensions).ok_or_else(|| rmcp::ErrorData::invalid_request("not signed in", None))?;
        self.subs.watch(&ctx.sub, &r.uri, c.peer);
        Ok(())
    }
    #[allow(deprecated)]
    async fn unsubscribe(&self, r: UnsubscribeRequestParams, c: RequestContext<RoleServer>) -> Result<(), rmcp::ErrorData> {
        let ctx = agent_of(&c.extensions).ok_or_else(|| rmcp::ErrorData::invalid_request("not signed in", None))?;
        self.subs.unwatch(&ctx.sub, &r.uri);
        Ok(())
    }
}

async fn serve(subs: Arc<Subscriptions>) -> String {
    let app = Notes { subs };
    let service = StreamableHttpService::new(move || Ok(app.clone()), Arc::new(LocalSessionManager::default()), StreamableHttpServerConfig::default());
    let vk = key().verifying_key();
    let router = axum::Router::new().route_service("/mcp", service).route_layer(axum::middleware::from_fn(move |mut req: axum::extract::Request, next: axum::middleware::Next| async move {
        let h = req.headers().get("authorization").and_then(|v| v.to_str().ok()).map(str::to_string);
        match authenticate(&vk, ISSUER, "notes", h.as_deref(), now()) {
            Ok(ctx) => {
                req.extensions_mut().insert(ctx);
                axum::response::IntoResponse::into_response(next.run(req).await)
            }
            Err(e) => axum::response::IntoResponse::into_response((axum::http::StatusCode::UNAUTHORIZED, e)),
        }
    }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, router).await });
    format!("http://{addr}/mcp")
}

#[derive(Clone, Default)]
struct Seen(Arc<Mutex<Vec<String>>>);

impl ClientHandler for Seen {
    async fn on_resource_updated(&self, p: ResourceUpdatedNotificationParam, _c: NotificationContext<RoleClient>) {
        self.0.lock().unwrap().push(p.uri);
    }
}

async fn connect(url: &str, token: String) -> (rmcp::service::RunningService<RoleClient, Seen>, Seen) {
    let seen = Seen::default();
    let t = StreamableHttpClientTransport::from_config(StreamableHttpClientTransportConfig::with_uri(url.to_string()).auth_header(token));
    (seen.clone().serve(t).await.unwrap(), seen)
}

fn call_args(name: &'static str, args: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(name).with_arguments(args.as_object().cloned().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn tools_errors_and_access() {
    let url = serve(Arc::new(Subscriptions::default())).await;
    let (c, _) = connect(&url, agent_token(json!({}))).await;
    let tools = c.list_tools(None).await.unwrap().tools;
    let by = |n: &str| tools.iter().find(|t| t.name == n).unwrap().annotations.clone().unwrap();
    assert_eq!(by("search").read_only_hint, Some(true));
    assert_eq!(by("delete").destructive_hint, Some(true));
    let r = c.call_tool(call_args("search", json!({ "query": "milk" }))).await.unwrap();
    assert_eq!(r.structured_content.unwrap(), json!({ "hits": ["milk"], "for": "owner" }));
    let r = c.call_tool(call_args("delete", json!({ "id": "1" }))).await.unwrap();
    assert_eq!(r.structured_content.unwrap(), json!({ "ok": true }));
    let r = c.call_tool(call_args("delete", json!({ "id": "missing" }))).await.unwrap();
    assert_eq!((r.is_error, r.structured_content.unwrap()["error"]["code"].clone()), (Some(true), json!("not_found")));
    let _ = c.cancel().await;

    let (c, _) = connect(&url, agent_token(json!({ "access": "read" }))).await;
    let r = c.call_tool(call_args("delete", json!({ "id": "1" }))).await.unwrap();
    assert_eq!((r.is_error, r.structured_content.unwrap()["error"]["code"].clone()), (Some(true), json!("forbidden")), "a read agent can't write");
    assert_eq!(c.call_tool(call_args("search", json!({ "query": "x" }))).await.unwrap().is_error, Some(false));
    let _ = c.cancel().await;

    let (c, _) = connect(&url, agent_token(json!({ "scope": "view" }))).await;
    let r = c.call_tool(call_args("delete", json!({ "id": "1" }))).await.unwrap();
    assert_eq!(r.structured_content.unwrap()["error"]["code"], "forbidden", "a person without the role");
    let _ = c.cancel().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_token_is_refused() {
    let url = serve(Arc::new(Subscriptions::default())).await;
    let http = |auth: Option<String>| {
        let url = url.clone();
        async move {
            let mut r = rmcp_post(&url);
            if let Some(a) = auth {
                r = r.header("authorization", a);
            }
            r.send().await.unwrap().status().as_u16()
        }
    };
    assert_eq!(http(None).await, 401);
    assert_eq!(http(Some("Bearer nonsense".into())).await, 401);
    assert_eq!(http(Some(format!("Bearer {}", agent_token(json!({ "aud": "other" }))))).await, 401);
    assert_eq!(http(Some(format!("Bearer {}", agent_token(json!({ "act": null }))))).await, 401);
}

fn rmcp_post(url: &str) -> reqwest::RequestBuilder {
    reqwest::Client::new().post(url).header("content-type", "application/json").header("accept", "application/json, text/event-stream").body("{}")
}

#[tokio::test(flavor = "multi_thread")]
async fn subscriptions_reach_only_their_person() {
    let subs = Arc::new(Subscriptions::default());
    let url = serve(subs.clone()).await;
    let (alice, a_seen) = connect(&url, agent_token(json!({}))).await;
    let (bob, b_seen) = connect(&url, agent_token(json!({ "sub": "u_abcdefghij", "jti": "j2" }))).await;
    let uri = "ownwing://notes/note/1";
    #[allow(deprecated)]
    {
        alice.subscribe(SubscribeRequestParams::new(uri)).await.unwrap();
        bob.subscribe(SubscribeRequestParams::new(uri)).await.unwrap();
    }
    assert_eq!(subs.len(), 2);
    assert_eq!(subs.publish(uri, Some("owner")).await, 1);
    for _ in 0..30 {
        if !a_seen.0.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(*a_seen.0.lock().unwrap(), vec![uri.to_string()]);
    assert!(b_seen.0.lock().unwrap().is_empty());
    subs.revoked("owner");
    assert_eq!(subs.publish(uri, None).await, 1, "only Bob is left");
    subs.gone(uri);
    assert!(subs.is_empty());
    let _ = alice.cancel().await;
    let _ = bob.cancel().await;
}

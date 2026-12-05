//! Files' own MCP server (tools/agent/design/mcp.md § 4, apps/mcp/AGENTS.md § What each app's `/mcp` must
//! provide): streamable HTTP at `/mcp`, reached only on the stack's network (Caddy refuses `/mcp` on
//! every host). The caller is OwnWing's MCP gateway with the exchanged app token of a coding agent
//! (`aud` files, `act` the agent, `access` read or write, 120 s): `guard` checks it like any OwnWing
//! token and the tools act as that person through the same `Space` and service functions the web
//! API uses. Nothing takes or returns a server path; the Vault is left out of everything.
mod catalogue;
mod resources;
mod tools;

use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{Value, json};

pub use resources::Downloads;

use crate::api::App;
use crate::session::{self, Person};
use crate::space::Refusal;

/// The tools' JSON, as `packages/contracts/mcp/files.json` snapshots it.
pub fn snapshot() -> Value {
    json!({
        "server": "files",
        "tools": serde_json::to_value(catalogue::tools()).unwrap_or_default(),
        "resourceTemplates": serde_json::to_value(resources::templates()).unwrap_or_default(),
        "prompts": serde_json::to_value(resources::prompts()).unwrap_or_default(),
    })
}

/// Who is calling: the person, the agent acting for them and what it may do.
#[derive(Clone)]
pub struct Who {
    pub person: Person,
    /// the agent's name ("Claude Code"), from `act`
    pub agent: String,
    pub write: bool,
}

impl Who {
    /// How activity, comments and versions name the actor: "Alice, through Claude Code".
    pub fn actor(&self) -> String {
        format!("{}, through {}", self.person.name, self.agent)
    }
}

/// Why a call failed, as an agent reads it: a stable code and the words.
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

impl Fail {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Fail { code, message: message.into() }
    }

    pub fn of(e: anyhow::Error) -> Self {
        if let Some(Refusal(status, msg)) = e.downcast_ref::<Refusal>() {
            return match *status {
                // the Vault (locked): it does not exist as far as an agent can tell
                423 | 404 => Fail::new("not_found", if *status == 423 { "No such item.".to_string() } else { msg.clone() }),
                400 | 415 | 422 => Fail::new("invalid_arguments", msg.clone()),
                401 | 403 => Fail::new("forbidden", msg.clone()),
                409 => Fail::new("conflict", msg.clone()),
                413 => Fail::new("too_large", msg.clone()),
                507 => Fail::new("storage_full", msg.clone()),
                _ => Fail::new("app_error", msg.clone()),
            };
        }
        tracing::error!("mcp: {e:#}");
        Fail::new("app_error", "Something went wrong on the server.")
    }

    fn result(&self) -> CallToolResult {
        let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{}] {}", self.code, self.message))]);
        r.structured_content = Some(json!({ "error": { "code": self.code, "message": self.message } }));
        r
    }

    fn rpc(self) -> McpError {
        match self.code {
            "not_found" => McpError::resource_not_found(self.message, None),
            "invalid_arguments" => McpError::invalid_params(self.message, None),
            _ => McpError::internal_error(format!("[{}] {}", self.code, self.message), None),
        }
    }
}

/// Runs blocking work as this request (the Vault stays closed: nothing here opens it).
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Result<T, Fail> {
    tokio::task::spawn_blocking(crate::vault::carry(crate::lang::carry(f)))
        .await
        .map_err(|e| Fail::of(anyhow::anyhow!("task: {e}")))?
        .map_err(Fail::of)
}

#[derive(Clone)]
pub struct FilesMcp {
    app: Arc<App>,
    subs: Arc<std::sync::Mutex<std::collections::HashMap<String, tokio::task::JoinHandle<()>>>>,
}

impl FilesMcp {
    pub fn new(app: Arc<App>) -> Self {
        FilesMcp { app, subs: Default::default() }
    }

    fn who(ctx: &RequestContext<RoleServer>) -> Result<Who, McpError> {
        ctx.extensions.get::<axum::http::request::Parts>().and_then(|p| p.extensions.get::<Who>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))
    }

    pub async fn run(&self, who: &Who, name: &str, args: Value) -> CallToolResult {
        let Some(kind) = catalogue::kind_of(name) else {
            return Fail::new("not_found", format!("There is no tool {name}.")).result();
        };
        if kind.writes() && !who.write {
            return Fail::new("read_only", "This agent was given read access to Files: it can't change anything. The person can allow writing in OwnWing ID's Connected agents.").result();
        }
        let (app, w, n) = (self.app.clone(), who.clone(), name.to_string());
        match blocking(move || tools::call(&app, &w, &n, args)).await {
            Ok(v) => {
                let mut r = CallToolResult::success(vec![ContentBlock::text(serde_json::to_string_pretty(&v).unwrap_or_default())]);
                r.structured_content = Some(v);
                r
            }
            Err(f) => f.result(),
        }
    }
}

impl ServerHandler for FilesMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().enable_prompts().build())
            .with_server_info(Implementation::new("files", env!("CARGO_PKG_VERSION")))
            .with_instructions("OwnWing Files: this person's drive. Items are addressed by id (list_folder or search first). The Vault is never reachable. Nothing is deleted for good: trash can be undone with restore, replaced text is kept as a version.")
    }

    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        Self::who(&ctx)?;
        Ok(ListToolsResult::with_all_items(catalogue::tools()))
    }

    async fn call_tool(&self, req: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let who = Self::who(&ctx)?;
        Ok(self.run(&who, req.name.as_ref(), Value::Object(req.arguments.unwrap_or_default())).await.into())
    }

    async fn list_resources(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let who = Self::who(&ctx)?;
        let items = resources::list(&self.app, &who).await.map_err(Fail::rpc)?;
        Ok(ListResourcesResult::with_all_items(items))
    }

    async fn list_resource_templates(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        Self::who(&ctx)?;
        Ok(ListResourceTemplatesResult::with_all_items(resources::templates()))
    }

    async fn read_resource(&self, r: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let who = Self::who(&ctx)?;
        let contents = resources::read(&self.app, &who, &r.uri).await.map_err(Fail::rpc)?;
        Ok(ReadResourceResult::new(contents).into())
    }

    async fn list_prompts(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListPromptsResult, McpError> {
        Self::who(&ctx)?;
        Ok(ListPromptsResult::with_all_items(resources::prompts()))
    }

    async fn get_prompt(&self, r: GetPromptRequestParams, ctx: RequestContext<RoleServer>) -> Result<GetPromptResponse, McpError> {
        Self::who(&ctx)?;
        let args = r.arguments.unwrap_or_default();
        let text = resources::prompt(r.name.as_ref(), &args).ok_or_else(|| McpError::invalid_params(format!("There is no prompt {}.", r.name), None))?;
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, text)]).into())
    }

    #[allow(deprecated)]
    async fn subscribe(&self, r: SubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let who = Self::who(&ctx)?;
        let task = resources::watch(self.app.clone(), who, r.uri.clone(), ctx.peer.clone()).await.map_err(Fail::rpc)?;
        if let Some(old) = self.subs.lock().unwrap().insert(r.uri, task) {
            old.abort();
        }
        Ok(())
    }

    #[allow(deprecated)]
    async fn unsubscribe(&self, r: UnsubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        Self::who(&ctx)?;
        if let Some(t) = self.subs.lock().unwrap().remove(&r.uri) {
            t.abort();
        }
        Ok(())
    }
}

fn refuse_token(status: StatusCode, why: &str) -> Response {
    let mut r = (status, axum::Json(json!({ "error": "invalid_token", "error_description": why }))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// Every `/mcp` request: the gateway's exchanged token for this app, naming an agent, else 401.
async fn guard(State(app): State<Arc<App>>, mut req: Request, next: Next) -> Response {
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer "))).map(str::trim).map(str::to_string);
    let Some(token) = token else { return refuse_token(StatusCode::UNAUTHORIZED, "Sign in with OwnWing ID.") };
    let claims = match app.ownwing_id.check_agent(&token, session::now()) {
        Ok(c) => c,
        Err(e) => return refuse_token(StatusCode::UNAUTHORIZED, &e),
    };
    let Ok(person) = crate::api::person_of(&claims) else { return refuse_token(StatusCode::UNAUTHORIZED, "The token doesn't say whose drive this is.") };
    app.shares.saw(&person.sub, claims.kind.as_deref());
    let agent = claims.act.as_ref().and_then(|a| a.name.clone()).unwrap_or_else(|| "a coding agent".into());
    let who = Who { person, agent: agent.chars().filter(|c| !c.is_control()).take(60).collect(), write: claims.access.as_deref() == Some("write") };
    req.extensions_mut().insert(who);
    next.run(req).await
}

/// `/mcp` (behind [`guard`]) and the short-lived download links it hands out.
pub fn routes(app: Arc<App>) -> Router<Arc<App>> {
    let a = app.clone();
    let service = StreamableHttpService::new(
        move || Ok(FilesMcp::new(a.clone())),
        Arc::new(LocalSessionManager::default()),
        // only the gateway reaches this address, on the stack's network, with a token: no Host list
        StreamableHttpServerConfig::default().disable_allowed_hosts().with_max_request_body_bytes(40 << 20),
    );
    Router::new()
        .route_service("/mcp", service)
        .route_layer(middleware::from_fn_with_state(app, guard))
        .route("/api/mcp/download/{token}", get(resources::download))
}

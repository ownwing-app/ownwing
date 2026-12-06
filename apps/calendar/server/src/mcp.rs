//! Calendar's and Reminders' own MCP server (tools/agent/design/mcp.md § 4), one endpoint for both apps at
//! `/mcp`, reached by the gateway only (the proxy refuses `/mcp` on every host). The gateway trades the
//! agent's token for a short-lived token for one app (`aud` `calendar` or `reminders`, `act`, `access`
//! read or write, 120 s); `guard` checks it like any OwnWing token and the audience picks the tool
//! set. Every tool goes through the same operations as the JSON API (`api.rs` `*_op`, so roles,
//! validation and the `.ics` files are the web's), and what an agent changes carries
//! "Alice, through Claude Code" (`X-OWNWING-CHANGED-BY`, shown as `updatedBy`).
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{Map, Value, json};

use crate::api::{App, Which};
use crate::mcp_tools::{self as tools, Tools};
use crate::session;
use crate::store::{Refusal, Who};

/// The most text one call or resource read answers (tools/agent/design/mcp.md § 6).
pub const MAX_TEXT: usize = 256 * 1024;

// ---------------------------------------------------------------------------------- signing in

/// Who is calling: the person, the agent acting for them, which of the two apps and whether it may write.
#[derive(Clone)]
pub struct Caller {
    pub who: Who,
    pub agent: String,
    pub write: bool,
    pub which: Which,
}

impl Caller {
    #[cfg(test)]
    pub fn of(who: Who, agent: &str, write: bool, which: Which) -> Caller {
        Caller { who, agent: agent.into(), write, which }
    }
    /// "Alice, through Claude Code": how a change is recorded.
    pub fn actor(&self) -> String {
        format!("{}, through {}", if self.who.name.is_empty() { &self.who.username } else { &self.who.name }, self.agent)
    }
}

fn unauthorized(why: &str) -> Response {
    let mut r = (StatusCode::UNAUTHORIZED, axum::Json(json!({"error": why}))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer realm=\"calendar\""));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// `Authorization: Bearer <app token>`: an OwnWing token for Calendar or Reminders with `act` and
/// `access`; 401 otherwise. The agent's token is no session: nothing is stored.
pub async fn guard(State(app): State<Arc<App>>, mut req: Request, next: Next) -> Response {
    let Some(tok) = ownwing::agent::bearer(req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok())) else {
        return unauthorized("Sign in first.");
    };
    let (c, which) = match app.agent_caller(tok, session::now()) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("mcp token refused: {e}");
            return unauthorized("This token is not an agent's token for Calendar or Reminders.");
        }
    };
    let Some(usr) = c.usr.clone().filter(|u| crate::store::safe_user(u) && u != crate::store::FAMILY) else { return unauthorized("The token doesn't say who the person is.") };
    let own = c.has_role("calendar") || c.has_role("reminders");
    if !own && !c.has_role("shared") {
        return unauthorized("This person has no calendars.");
    }
    let name = c.claims.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| usr.clone());
    let agent: String = c.agent.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "a coding agent".into()).chars().filter(|c| !c.is_control()).take(60).collect();
    let who = Who { sub: c.sub.clone(), username: usr, name, own, write: c.can_write };
    req.extensions_mut().insert(Caller { who, agent, write: c.can_write, which });
    next.run(req).await
}

/// The service, with the one task that turns store changes into subscription notices.
pub fn service(app: Arc<App>) -> StreamableHttpService<CalendarMcp, LocalSessionManager> {
    if let Ok(rt) = tokio::runtime::Handle::try_current() {
        let (a, mut rx) = (app.clone(), app.store.changes.subscribe());
        rt.spawn(async move {
            loop {
                let (owner, slug, name) = match rx.recv().await {
                    Ok(c) => c,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                };
                for (app_id, kind, coll_kind) in [("calendar", "event", "calendar"), ("reminders", "reminder", "list")] {
                    let id = format!("{owner}/{slug}");
                    if !name.is_empty() {
                        a.subs.publish(&ownwing::agent::resource_uri(app_id, kind, &format!("{id}/{name}")), None).await;
                    }
                    a.subs.publish(&ownwing::agent::resource_uri(app_id, coll_kind, &id), None).await;
                }
            }
        });
    }
    StreamableHttpService::new(
        move || Ok(CalendarMcp::new(app.clone())),
        Arc::new(LocalSessionManager::default()),
        // reached by the gateway on the stack's network under the host `calendar`: no DNS-rebinding
        // list (the proxy refuses /mcp on every public host)
        StreamableHttpServerConfig::default().disable_allowed_hosts(),
    )
}

// ---------------------------------------------------------------------------------- results

/// A refusal an agent reads: a stable code and English words.
#[derive(Debug)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

impl Fail {
    pub fn new(code: &'static str, message: impl Into<String>) -> Fail {
        Fail { code, message: message.into() }
    }
    pub fn bad(message: impl Into<String>) -> Fail {
        Fail::new("invalid_arguments", message)
    }
    pub fn not_found() -> Fail {
        Fail::new("not_found", "No such calendar, event, list or reminder, or it isn't shared with you.")
    }
}

impl From<anyhow::Error> for Fail {
    fn from(e: anyhow::Error) -> Fail {
        if let Some(Refusal(code, msg)) = e.downcast_ref::<Refusal>() {
            return match code {
                404 => Fail::not_found(),
                401 | 403 => Fail::new("forbidden", if msg.is_empty() { "Not allowed." } else { msg }),
                409 => Fail::new("conflict", msg.clone()),
                400 | 413 | 422 => Fail::bad(if msg.is_empty() { "Invalid arguments." } else { msg }),
                _ => Fail::new("app_error", msg.clone()),
            };
        }
        tracing::error!("mcp: {e:#}");
        Fail::new("app_error", "Something went wrong in Calendar.")
    }
}

pub type F<T> = Result<T, Fail>;

fn tool_result(r: F<Value>) -> CallToolResult {
    match r {
        Ok(v) => {
            let text = serde_json::to_string_pretty(&v).unwrap_or_default();
            if text.len() > MAX_TEXT {
                return tool_result(Err(Fail::new("too_large", "The answer is longer than 256 KB: ask for a shorter range, fewer calendars or a smaller limit.")));
            }
            let mut r = CallToolResult::success(vec![ContentBlock::text(text)]);
            r.structured_content = Some(v);
            r
        }
        Err(f) => {
            let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{}] {}", f.code, f.message))]);
            r.structured_content = Some(json!({"error": {"code": f.code, "message": f.message}}));
            r
        }
    }
}

// ---------------------------------------------------------------------------------- the handler

#[derive(Clone)]
pub struct CalendarMcp {
    app: Arc<App>,
}

fn caller(ctx: &RequestContext<RoleServer>) -> Result<Caller, McpError> {
    ctx.extensions.get::<axum::http::request::Parts>().and_then(|p| p.extensions.get::<Caller>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))
}

impl CalendarMcp {
    pub fn new(app: Arc<App>) -> CalendarMcp {
        CalendarMcp { app }
    }

    /// Runs a tool: read-only ones with any token, the rest with `access` write.
    pub fn call(&self, who: &Caller, name: &str, args: &Map<String, Value>) -> F<Value> {
        let Some(spec) = tools::specs(who.which).into_iter().find(|s| s.name == name) else { return Err(Fail::new("not_found", format!("There is no tool {name}."))) };
        if !spec.read && !who.write {
            return Err(Fail::new("forbidden", "This agent was given read access: it can't change anything. The person can allow writing in OwnWing ID's Connected agents."));
        }
        // the person's own first calendar and list, and the family's, as the web makes them
        self.app.store.seen(&who.who)?;
        self.app.store.ensure_defaults(&who.who)?;
        Tools { app: &self.app, who }.run(name, args)
    }
}

fn not_found_uri(uri: &str) -> McpError {
    McpError::resource_not_found("There is no such calendar, event, list or reminder, or it isn't shared with you.", Some(json!({"uri": uri})))
}

impl ServerHandler for CalendarMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().enable_prompts().build())
            .with_server_info(Implementation::new("ownwing-calendar", env!("CARGO_PKG_VERSION")))
            .with_instructions("The person's calendars and reminders. Events and reminders are addressed by id (list_events / list_reminders first); times are RFC 3339 in UTC, dates YYYY-MM-DD for all-day items. find_free_time and plan_week gather what you need to suggest times; nothing is created until you call create_event or create_reminder.")
    }

    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        let who = caller(&ctx)?;
        Ok(ListToolsResult::with_all_items(tools::tools(who.which)))
    }

    async fn call_tool(&self, request: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let name = request.name.to_string();
        let args = request.arguments.unwrap_or_default();
        let r = tokio::task::spawn_blocking(move || me.call(&who, &name, &args)).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(tool_result(r).into())
    }

    async fn list_resources(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let items = tokio::task::spawn_blocking(move || tools::list_resources(&me.app, &who)).await.map_err(|e| McpError::internal_error(e.to_string(), None))?.map_err(|f| McpError::internal_error(f.message, None))?;
        Ok(ListResourcesResult::with_all_items(items))
    }

    async fn list_resource_templates(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        let who = caller(&ctx)?;
        Ok(ListResourceTemplatesResult::with_all_items(tools::resource_templates(who.which)))
    }

    async fn read_resource(&self, request: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let uri = request.uri.clone();
        let u = uri.clone();
        let r = tokio::task::spawn_blocking(move || tools::read_resource(&me.app, &who, &u)).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        match r {
            Ok(text) => Ok(ReadResourceResult::new(vec![ResourceContents::text(text, uri).with_mime_type("application/json")]).into()),
            Err(f) if f.code == "not_found" => Err(not_found_uri(&uri)),
            Err(f) => Err(McpError::internal_error(f.message, None)),
        }
    }

    async fn list_prompts(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListPromptsResult, McpError> {
        let who = caller(&ctx)?;
        Ok(ListPromptsResult::with_all_items(tools::prompts(who.which)))
    }

    async fn get_prompt(&self, request: GetPromptRequestParams, ctx: RequestContext<RoleServer>) -> Result<GetPromptResponse, McpError> {
        let who = caller(&ctx)?;
        let arg = |k: &str| request.arguments.as_ref().and_then(|a| a.get(k)).and_then(Value::as_str).map(str::to_string);
        let text = tools::prompt(who.which, &request.name, &arg).ok_or_else(|| McpError::invalid_params(format!("There is no prompt {}.", request.name), None))?;
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(rmcp::model::Role::User, text)]).into())
    }

    #[allow(deprecated)]
    async fn subscribe(&self, request: SubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let who = caller(&ctx)?;
        let (me, w, uri) = (self.clone(), who.clone(), request.uri.clone());
        let ok = tokio::task::spawn_blocking(move || tools::read_resource(&me.app, &w, &uri).is_ok()).await.unwrap_or(false);
        if !ok {
            return Err(not_found_uri(&request.uri));
        }
        self.app.subs.watch(&who.who.sub, &request.uri, ctx.peer.clone());
        Ok(())
    }

    #[allow(deprecated)]
    async fn unsubscribe(&self, request: UnsubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let who = caller(&ctx)?;
        self.app.subs.unwatch(&who.who.sub, &request.uri);
        Ok(())
    }
}

/// The whole catalogue of one app as JSON: what `packages/contracts/mcp/<app>.json` holds.
#[cfg(test)]
pub fn catalogue(which: Which) -> Value {
    json!({
        "app": which.id(),
        "tools": tools::tools(which),
        "resourceTemplates": tools::resource_templates(which),
        "prompts": tools::prompts(which),
    })
}

//! The MCP server an agent talks to: every granted app's tools (as `<app>_<tool>`), resources
//! (`ownwing://<app>/…`, routed by app) and prompts (`<app>_<prompt>`) in one, plus the gateway's
//! own tools (tools.rs). Each call goes to the app that owns it with that app's own token.
use crate::auth::Agent;
use crate::core::{Conn, Core, Fail, Granted, targets};
use crate::limits;
use futures_util::future::{BoxFuture, join_all};
use rmcp::model::*;
use rmcp::service::{RequestContext, ServiceError};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone)]
pub struct Gateway {
    pub core: Arc<Core>,
    registered: Arc<AtomicBool>,
}

/// An error an agent reads: the code and the words, as a tool error with the code in the
/// structured content.
pub fn fail_result(code: &str, message: &str) -> CallToolResult {
    let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{code}] {message}"))]);
    r.structured_content = Some(json!({"error": {"code": code, "message": message}}));
    r
}

/// Calls an app's tool and audits it. The app's own answer, its errors included, comes back as it is.
pub async fn routed_call(core: &Arc<Core>, agent: &Agent, g: &Granted, tool: &str, args: Option<JsonObject>) -> Result<CallToolResult, Fail> {
    let tg = targets(&args);
    let mut p = CallToolRequestParams::new(tool.to_string());
    p.arguments = args;
    let r = core.on_app(agent, g, |c| async move { c.svc.call_tool(p).await }).await;
    let outcome = match &r {
        Ok(v) if v.is_error == Some(true) => "error".to_string(),
        Ok(_) => "ok".to_string(),
        Err(f) => f.code().0.to_string(),
    };
    core.audit(agent, &g.id, tool, tg, &outcome).await;
    r
}

type PageFuture<T> = BoxFuture<'static, Result<(Vec<T>, Option<String>), ServiceError>>;

impl Gateway {
    pub fn new(core: Arc<Core>) -> Self {
        Gateway { core, registered: Arc::new(AtomicBool::new(false)) }
    }

    fn agent(&self, ctx: &RequestContext<RoleServer>) -> Result<Agent, McpError> {
        let agent = ctx.extensions.get::<http::request::Parts>().and_then(|p| p.extensions.get::<Agent>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))?;
        if !self.registered.swap(true, Ordering::Relaxed) {
            self.core.register(&agent.key(), ctx.peer.clone());
        }
        Ok(agent)
    }

    /// `app_tool` → (granted app, `tool`): the longest app id that prefixes the name.
    async fn split(&self, agent: &Agent, name: &str) -> Option<(Granted, String)> {
        let mut best: Option<(Granted, String)> = None;
        for g in self.core.granted(agent).await {
            if let Some(rest) = name.strip_prefix(&format!("{}_", g.id)).filter(|r| !r.is_empty())
                && best.as_ref().is_none_or(|(b, _)| g.id.len() > b.id.len())
            {
                best = Some((g.clone(), rest.to_string()));
            }
        }
        best
    }

    fn limit_call(&self, r: CallToolResult) -> CallToolResult {
        let Ok(mut v) = serde_json::to_value(&r) else { return r };
        if limits::truncate(&mut v, self.core.cfg.max_text) { serde_json::from_value(v).unwrap_or(r) } else { r }
    }

    async fn do_call(&self, agent: &Agent, req: CallToolRequestParams) -> CallToolResult {
        if let Err(wait) = self.core.rate.take(&agent.key()) {
            return fail_result("rate_limited", &format!("Too many calls: try again in {wait} s."));
        }
        let max = self.core.cfg.max_upload;
        if limits::size_of(&req.arguments) > max {
            return fail_result("too_large", &format!("The arguments are over {} MB; send less per call.", max / 1024 / 1024));
        }
        let name = req.name.to_string();
        if let Some(r) = crate::tools::run(&self.core, agent, &name, req.arguments.clone()).await {
            return r;
        }
        let Some((g, tool)) = self.split(agent, &name).await else {
            return fail_result("not_found", &format!("There is no tool {name}: it is not an app this agent may use, or the app is not running."));
        };
        match routed_call(&self.core, agent, &g, &tool, req.arguments).await {
            Ok(r) => r,
            Err(f) => {
                let (code, msg) = f.code();
                fail_result(code, &msg)
            }
        }
    }

    /// One page of an app's list, from the cursor `<app>|<the app's own cursor>`; the next cursor
    /// continues in that app, or starts the next one. An app that is down is passed over.
    async fn page<T: Send + 'static>(&self, agent: &Agent, cursor: Option<String>, fetch: impl Fn(Arc<Conn>, Option<PaginatedRequestParams>) -> PageFuture<T>) -> Result<(String, Vec<T>, Option<String>), McpError> {
        let apps = self.core.granted(agent).await;
        let (mut i, mut up) = (0, None);
        if let Some(c) = cursor {
            let (app, rest) = c.split_once('|').ok_or_else(|| McpError::invalid_params("The cursor is not one this server gave.", None))?;
            i = apps.iter().position(|g| g.id == app).ok_or_else(|| McpError::invalid_params("The cursor names an app that is not available.", None))?;
            up = Some(rest.to_string()).filter(|r| !r.is_empty());
        }
        while let Some(g) = apps.get(i) {
            let p = PaginatedRequestParams::default().with_cursor(up.take());
            let p = Some(p).filter(|p| p.cursor.is_some());
            match self.core.on_app(agent, g, |c| fetch(c, p)).await {
                Ok((items, next)) => {
                    let next = match next {
                        Some(n) => Some(format!("{}|{n}", g.id)),
                        None => apps.get(i + 1).map(|a| format!("{}|", a.id)),
                    };
                    return Ok((g.id.clone(), items, next));
                }
                Err(f) => {
                    tracing::warn!(app = %g.id, error = %f.code().1, "left out of a list");
                    i += 1;
                }
            }
        }
        Ok((String::new(), vec![], None))
    }

    async fn app_of_uri(&self, agent: &Agent, uri: &str) -> Result<Granted, McpError> {
        let app = uri.strip_prefix("ownwing://").and_then(|r| r.split('/').next()).filter(|a| !a.is_empty());
        let Some(app) = app else { return Err(McpError::invalid_params("An OwnWing resource is ownwing://<app>/…", None)) };
        self.core.granted_app(agent, app).await.ok_or_else(|| McpError::resource_not_found("There is no such resource for this agent.", Some(json!({"uri": uri}))))
    }
}

fn from_fail(f: Fail) -> McpError {
    match f {
        Fail::App(e) => e,
        other => McpError::internal_error(format!("[{}] {}", other.code().0, other.code().1), None),
    }
}

impl ServerHandler for Gateway {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .enable_resources()
                .enable_resources_subscribe()
                .enable_resources_list_changed()
                .enable_prompts()
                .enable_prompts_list_changed()
                .build(),
        )
        .with_server_info(Implementation::new("ownwing", env!("CARGO_PKG_VERSION")))
        .with_instructions("OwnWing: the person's own apps. Tools are named <app>_<tool>; ownwing_search searches every app, ownwing_today shows what is next, ownwing_whoami says what this agent may reach.")
    }

    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        // tools and prompts come whole (an app's catalogue is short, and every name needs its
        // app's prefix); an app that is down is left out
        let agent = self.agent(&ctx)?;
        let mut all = crate::tools::defs();
        let apps = self.core.granted(&agent).await;
        let lists = join_all(apps.iter().map(|g| self.core.on_app(&agent, g, |c| async move { c.svc.list_all_tools().await }))).await;
        for (g, l) in apps.iter().zip(lists) {
            match l {
                Ok(tools) => all.extend(tools.into_iter().map(|mut t| { t.name = format!("{}_{}", g.id, t.name).into(); t })),
                Err(f) => tracing::warn!(app = %g.id, error = %f.code().1, "left out of the tools"),
            }
        }
        Ok(ListToolsResult::with_all_items(all))
    }

    async fn call_tool(&self, request: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let agent = self.agent(&ctx)?;
        let r = self.do_call(&agent, request).await;
        Ok(self.limit_call(r).into())
    }

    async fn list_resources(&self, request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let agent = self.agent(&ctx)?;
        let (_, items, next) = self
            .page(&agent, request.and_then(|r| r.cursor), |c, p| Box::pin(async move { let r = c.svc.list_resources(p).await?; Ok((r.resources, r.next_cursor)) }))
            .await?;
        let mut r = ListResourcesResult::with_all_items(items);
        r.next_cursor = next;
        Ok(r)
    }

    async fn list_resource_templates(&self, request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        let agent = self.agent(&ctx)?;
        let (_, items, next) = self
            .page(&agent, request.and_then(|r| r.cursor), |c, p| Box::pin(async move { let r = c.svc.list_resource_templates(p).await?; Ok((r.resource_templates, r.next_cursor)) }))
            .await?;
        let mut r = ListResourceTemplatesResult::with_all_items(items);
        r.next_cursor = next;
        Ok(r)
    }

    async fn read_resource(&self, request: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let agent = self.agent(&ctx)?;
        if let Err(wait) = self.core.rate.take(&agent.key()) {
            return Err(McpError::internal_error(format!("[rate_limited] Too many calls: try again in {wait} s."), None));
        }
        let g = self.app_of_uri(&agent, &request.uri).await?;
        let uri = request.uri.clone();
        let r = self.core.on_app(&agent, &g, |c| async move { c.svc.read_resource(ReadResourceRequestParams::new(uri)).await }).await;
        let outcome = match &r { Ok(_) => "ok".to_string(), Err(f) => f.code().0.to_string() };
        self.core.audit(&agent, &g.id, "resources/read", vec![request.uri.clone()], &outcome).await;
        let r = r.map_err(from_fail)?;
        let mut v = serde_json::to_value(&r).map_err(|e| McpError::internal_error(e.to_string(), None))?;
        limits::truncate(&mut v, self.core.cfg.max_text);
        Ok(serde_json::from_value::<ReadResourceResult>(v).unwrap_or(r).into())
    }

    async fn list_prompts(&self, _request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListPromptsResult, McpError> {
        let agent = self.agent(&ctx)?;
        let apps = self.core.granted(&agent).await;
        let lists = join_all(apps.iter().map(|g| self.core.on_app(&agent, g, |c| async move { c.svc.list_all_prompts().await }))).await;
        let mut all = vec![];
        for (g, l) in apps.iter().zip(lists) {
            match l {
                Ok(ps) => all.extend(ps.into_iter().map(|mut p| { p.name = format!("{}_{}", g.id, p.name); p })),
                Err(f) => tracing::warn!(app = %g.id, error = %f.code().1, "left out of the prompts"),
            }
        }
        Ok(ListPromptsResult::with_all_items(all))
    }

    async fn get_prompt(&self, request: GetPromptRequestParams, ctx: RequestContext<RoleServer>) -> Result<GetPromptResponse, McpError> {
        let agent = self.agent(&ctx)?;
        let Some((g, name)) = self.split(&agent, &request.name).await else {
            return Err(McpError::invalid_params(format!("There is no prompt {}.", request.name), None));
        };
        let mut p = GetPromptRequestParams::new(name.clone());
        p.arguments = request.arguments;
        let r = self.core.on_app(&agent, &g, |c| async move { c.svc.get_prompt(p).await }).await;
        let outcome = match &r { Ok(_) => "ok".to_string(), Err(f) => f.code().0.to_string() };
        self.core.audit(&agent, &g.id, &format!("prompts/{name}"), vec![], &outcome).await;
        Ok(r.map_err(from_fail)?.into())
    }

    #[allow(deprecated)]
    async fn subscribe(&self, request: SubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let agent = self.agent(&ctx)?;
        let g = self.app_of_uri(&agent, &request.uri).await?;
        self.core.subscribe(&agent, &g, &request.uri, ctx.peer.clone()).await.map_err(from_fail)
    }

    #[allow(deprecated)]
    async fn unsubscribe(&self, request: UnsubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let agent = self.agent(&ctx)?;
        let g = self.app_of_uri(&agent, &request.uri).await?;
        self.core.unsubscribe(&agent, &g, &request.uri).await.map_err(from_fail)
    }
}

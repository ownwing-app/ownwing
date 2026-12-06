//! Photos' own MCP server (tools/agent/design/mcp.md § 4; contract `packages/contracts/mcp/photos.json`), served by
//! the gateway at `/mcp` (streamable HTTP, rmcp). The OwnWing MCP gateway (`apps/mcp`) calls it on the
//! stack's network with an app token it got from OwnWing ID's token exchange.
//!
//! **Why here.** Photos' gateway already routes each person's API call to their library process, the
//! family library and the shared albums (`gateway::serve_person`). The MCP server sits in the same
//! place and makes its calls as the web does: it builds the web API's own requests and runs them
//! through that routing, so every rule, scope and validation is the web's and no library process
//! needs MCP of its own. What an agent must not see (private photos, hidden people) is filtered at
//! the library (`agent.rs`), which also records who changed what.
//!
//! **Who may call.** `Authorization: Bearer <app token>`: audience Photos, `act` naming the agent,
//! `access` read or write (a read token can't call a tool that changes anything), 120 s. Anything
//! else is 401.
mod tools;
#[cfg(test)]
mod tests;

use crate::gateway::{Gateway, Person, person_of, serve_person};
use crate::spaces::{FAMILY, FAMILY_BIT, in_family, internal};
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ErrorData as McpError, Peer, RoleServer, ServerHandler};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

tokio::task_local! {
    /// The agent acting for the person in this call ("Claude Code"): the gateway names it to the
    /// libraries (`x-photos-actor`) and keeps it in a shared album's items.
    pub static ACTOR: String;
}

type St = State<Arc<Gateway>>;

/// One coding agent acting for one person, from a verified token.
#[derive(Clone, Debug)]
pub struct Agent {
    pub who: Person,
    /// the agent's display name (`act.name`)
    pub name: String,
    pub write: bool,
}

/// The routes: `/mcp` behind the token check.
pub fn routes(gw: Arc<Gateway>) -> Router<Arc<Gateway>> {
    let g = gw.clone();
    // reachable only on the stack's network (Caddy refuses /mcp on every host), by name or address
    let cfg = StreamableHttpServerConfig::default().disable_allowed_hosts();
    let service = StreamableHttpService::new(move || Ok(Photos::new(g.clone())), Arc::new(LocalSessionManager::default()), cfg);
    Router::new().route_service("/mcp", service).route_layer(axum::middleware::from_fn_with_state(gw, guard))
}

fn unauthorized() -> Response {
    let mut r = (StatusCode::UNAUTHORIZED, axum::Json(json!({"error": "invalid_token"}))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer error=\"invalid_token\""));
    r
}

/// The token check: a coding agent's app token, or 401.
async fn guard(State(gw): St, mut req: Request, next: Next) -> Response {
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim).unwrap_or("").to_string();
    let now = crate::db::now();
    let c = match gw.ownwing_id.check_agent(&token, now) {
        Ok(c) => c,
        Err(e) => {
            tracing::info!("MCP: token refused: {e}");
            return unauthorized();
        }
    };
    let act = c.act.clone().expect("checked");
    let name: String = act.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "an agent".into()).chars().filter(|c| c.is_ascii() && !c.is_control()).take(64).collect();
    let name = if name.trim().is_empty() { "an agent".to_string() } else { name };
    req.extensions_mut().insert(Agent { who: person_of(&c), name, write: c.access.as_deref() == Some("write") });
    next.run(req).await
}

// ---------------------------------------------------------------------------- calling Photos

/// An error an agent reads: a stable code and the words in English.
#[derive(Debug, Clone)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

impl Fail {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Fail { code, message: message.into() }
    }
}

fn fail_result(f: &Fail) -> CallToolResult {
    let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{}] {}", f.code, f.message))]);
    r.structured_content = Some(json!({"error": {"code": f.code, "message": f.message}}));
    r
}

/// Photos for one agent's call: the web API as the person, through the gateway's own routing.
pub struct Api {
    gw: Arc<Gateway>,
    pub agent: Agent,
}

impl Api {
    pub fn new(gw: Arc<Gateway>, agent: Agent) -> Self {
        Api { gw, agent }
    }

    /// The person's own library is running, as the web's first request would make it.
    async fn ready(&self) -> Result<(), Fail> {
        let who = &self.agent.who;
        if !who.can("library") {
            return Ok(());
        }
        self.gw.library(&who.sub, &who.username).await.map(|_| ()).map_err(|e| {
            tracing::warn!("MCP: library: {e:#}");
            Fail::new("app_unavailable", "The person's library isn't answering. Try again in a moment.")
        })
    }

    /// A web API call as the person: the status, headers and body.
    pub async fn bytes(&self, method: Method, uri: &str, body: Option<Value>) -> Result<(StatusCode, HeaderMap, Vec<u8>), Fail> {
        self.ready().await?;
        let mut b = Request::builder().method(method).uri(uri);
        let body = match body {
            Some(v) => {
                b = b.header(header::CONTENT_TYPE, "application/json");
                axum::body::Body::from(v.to_string())
            }
            None => axum::body::Body::empty(),
        };
        let req = b.body(body).map_err(|_| Fail::new("invalid_arguments", "That is not a request Photos can make."))?;
        let res = ACTOR.scope(self.agent.name.clone(), crate::lang::scoped("en", serve_person(&self.gw, &self.agent.who, req, "mcp"))).await;
        let (parts, body) = res.into_parts();
        let bytes = axum::body::to_bytes(body, 32 << 20).await.map_err(|_| Fail::new("app_error", "Photos' answer was too large."))?;
        if !parts.status.is_success() {
            let msg = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or_default();
            return Err(match parts.status {
                StatusCode::NOT_FOUND => Fail::new("not_found", if msg.is_empty() { "Not found.".to_string() } else { msg }),
                StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => Fail::new("forbidden", if msg.is_empty() { "The person's OwnWing role doesn't allow that.".to_string() } else { msg }),
                StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY | StatusCode::UNSUPPORTED_MEDIA_TYPE => Fail::new("invalid_arguments", msg),
                StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT => Fail::new("app_unavailable", "Photos isn't answering. Try again in a moment."),
                _ => Fail::new("app_error", if msg.is_empty() { "Something went wrong in Photos.".to_string() } else { msg }),
            });
        }
        Ok((parts.status, parts.headers, bytes.to_vec()))
    }

    pub async fn json(&self, method: Method, uri: &str, body: Option<Value>) -> Result<Value, Fail> {
        let (_, _, b) = self.bytes(method, uri, body).await?;
        serde_json::from_slice(&b).map_err(|_| Fail::new("app_error", "Photos answered something unexpected."))
    }

    /// What the agent may know of these photos (own and family, in the order asked); a photo that
    /// doesn't exist, isn't the person's, or is private is simply missing from the answer.
    pub async fn visible(&self, ids: &[u64], detail: bool) -> Result<Vec<Value>, Fail> {
        self.ready().await?;
        let who = &self.agent.who;
        let (fam, mine): (Vec<u64>, Vec<u64>) = ids.iter().copied().filter(|i| *i <= u32::MAX as u64).partition(|i| i & FAMILY_BIT != 0);
        let mut by_id: HashMap<u64, Value> = HashMap::new();
        let ask = |lib: String, part: Vec<u64>, family: bool| {
            let gw = self.gw.clone();
            async move {
                if part.is_empty() {
                    return Ok::<_, Fail>(vec![]);
                }
                let part: Vec<u64> = part.into_iter().map(|i| i & !FAMILY_BIT).collect();
                let v = ACTOR.scope(String::new(), async { internal(&gw, &lib, Method::POST, "/api/internal/agent/photos", json!({"ids": part, "detail": detail})).await })
                    .await
                    .map_err(|e| {
                        tracing::warn!("MCP: photos of {lib}: {e:#}");
                        Fail::new("app_unavailable", "Photos isn't answering. Try again in a moment.")
                    })?;
                Ok(v["photos"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|mut p| {
                        if family {
                            p["id"] = json!(p["id"].as_u64().unwrap_or(0) | FAMILY_BIT);
                            p["family"] = json!(true);
                        } else {
                            p["family"] = json!(false);
                        }
                        p
                    })
                    .collect())
            }
        };
        if who.can("library") {
            for p in ask(who.sub.clone(), mine, false).await? {
                by_id.insert(p["id"].as_u64().unwrap_or(0), p);
            }
            if in_family(who) {
                for p in ask(FAMILY.to_string(), fam, true).await? {
                    by_id.insert(p["id"].as_u64().unwrap_or(0), p);
                }
            }
        }
        Ok(ids.iter().filter_map(|i| by_id.get(i).cloned()).collect())
    }
}

// ---------------------------------------------------------------------------- the server

/// What watches the library for an agent that subscribed: stopped with the session.
struct Watch(tokio::task::JoinHandle<()>);

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Clone)]
pub struct Photos {
    gw: Arc<Gateway>,
    subs: Arc<Mutex<HashSet<String>>>,
    watch: Arc<Mutex<Option<Watch>>>,
}

fn agent_of(ctx: &RequestContext<RoleServer>) -> Result<Agent, McpError> {
    ctx.extensions.get::<axum::http::request::Parts>().and_then(|p| p.extensions.get::<Agent>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))
}

fn not_found(uri: &str) -> McpError {
    McpError::resource_not_found("There is no such resource for this agent.", Some(json!({"uri": uri})))
}

const PHOTO_URI: &str = "ownwing://photos/photo/";
const ALBUM_URI: &str = "ownwing://photos/album/";
const SHARED_URI: &str = "ownwing://photos/shared_album/";
const PERSON_URI: &str = "ownwing://photos/person/";
/// Photo ids an album or person resource lists.
const LISTED: usize = 500;

impl Photos {
    pub fn new(gw: Arc<Gateway>) -> Self {
        Photos { gw, subs: Default::default(), watch: Default::default() }
    }

    fn api(&self, agent: Agent) -> Api {
        Api::new(self.gw.clone(), agent)
    }

    fn json_content(uri: &str, v: &Value) -> ResourceContents {
        ResourceContents::text(serde_json::to_string_pretty(v).unwrap_or_default(), uri.to_string()).with_mime_type("application/json")
    }

    /// A photo's short-lived thumbnail: the image itself, as a resource of its own (an agent only
    /// reaches Photos through MCP, so there is no address to hand out, and never a path).
    async fn thumbnail(&self, api: &Api, key: &str, uri: &str) -> Option<ResourceContents> {
        if key.len() != 16 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        for size in ["m", "s"] {
            let Ok((_, h, bytes)) = api.bytes(Method::GET, &format!("/t/{key}/{size}"), None).await else { return None };
            if bytes.len() > 400 * 1024 && size == "m" {
                continue;
            }
            let mime = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("image/webp").to_string();
            return Some(ResourceContents::blob(base64::engine::general_purpose::STANDARD.encode(bytes), uri.to_string()).with_mime_type(mime));
        }
        None
    }

    async fn read(&self, agent: Agent, uri: &str) -> Result<Vec<ResourceContents>, McpError> {
        let api = self.api(agent);
        let gone = |_: Fail| not_found(uri);
        if let Some(rest) = uri.strip_prefix(PHOTO_URI) {
            let (id, thumb) = match rest.split_once('/') {
                Some((id, "thumbnail")) => (id, true),
                Some(_) => return Err(not_found(uri)),
                None => (rest, false),
            };
            let id: u64 = id.parse().map_err(|_| not_found(uri))?;
            let p = api.visible(&[id], true).await.map_err(gone)?.into_iter().next().ok_or_else(|| not_found(uri))?;
            let turi = format!("{PHOTO_URI}{id}/thumbnail");
            let t = self.thumbnail(&api, p["thumbnail_key"].as_str().unwrap_or(""), &turi).await;
            if thumb {
                return t.map(|t| vec![t]).ok_or_else(|| not_found(uri));
            }
            let mut meta = p.clone();
            meta["thumbnail"] = if t.is_some() { json!(turi) } else { Value::Null };
            meta.as_object_mut().map(|o| o.remove("thumbnail_key"));
            let mut out = vec![Self::json_content(uri, &meta)];
            out.extend(t);
            return Ok(out);
        }
        if let Some(id) = uri.strip_prefix(ALBUM_URI) {
            let id: i64 = id.parse().map_err(|_| not_found(uri))?;
            let al = api.json(Method::GET, &format!("/api/albums/{id}"), None).await.map_err(gone)?;
            let ids = api.timeline_ids(&format!("view=album&album={id}"), LISTED + 1).await.map_err(gone)?;
            let more = ids.len() > LISTED;
            let ids: Vec<u64> = ids.into_iter().take(LISTED).collect();
            let v = json!({"id": id, "name": al["name"], "description": al["description"], "photo_ids": ids, "truncated": more});
            return Ok(vec![Self::json_content(uri, &v)]);
        }
        if let Some(id) = uri.strip_prefix(SHARED_URI) {
            let id: i64 = id.parse().map_err(|_| not_found(uri))?;
            let r = api.json(Method::GET, &format!("/api/shared-albums/{id}"), None).await.map_err(gone)?;
            let mut v = tools::shared_out(&r, r["role"] == "owner");
            let name_of = |sub: &str| r["names"][sub].as_str().map(str::to_string);
            // an item's id belongs to the album's own store: it says who added it and, when a
            // coding agent did, which one ("added by Alice, through Claude Code")
            v["items"] = json!(r["items"].as_array().cloned().unwrap_or_default().iter().take(LISTED).map(|i| json!({"item": i["id"], "added_by": name_of(i["added_by"].as_str().unwrap_or("")), "added_via": i["via"], "added_at": i["added_at"]})).collect::<Vec<_>>());
            return Ok(vec![Self::json_content(uri, &v)]);
        }
        if let Some(id) = uri.strip_prefix(PERSON_URI) {
            let id: i64 = id.parse().map_err(|_| not_found(uri))?;
            let p = api.person(id).await.map_err(gone)?;
            let ids = api.timeline_ids(&format!("view=person&person={id}"), LISTED + 1).await.map_err(gone)?;
            let more = ids.len() > LISTED;
            let ids: Vec<u64> = ids.into_iter().take(LISTED).collect();
            let v = json!({"id": id, "name": p["name"], "photo_count": p["count"], "photo_ids": ids, "truncated": more});
            return Ok(vec![Self::json_content(uri, &v)]);
        }
        Err(not_found(uri))
    }

    /// Watches the person's own library for changes (Photos' event stream, `/api/events`) and tells
    /// the agent which resources it subscribed to, once per change.
    fn start_watch(&self, agent: Agent, peer: Peer<RoleServer>) {
        let mut w = self.watch.lock().unwrap();
        if w.is_some() {
            return;
        }
        let (gw, subs) = (self.gw.clone(), self.subs.clone());
        *w = Some(Watch(tokio::spawn(async move {
            use futures_util::StreamExt;
            let Ok(()) = Api::new(gw.clone(), agent.clone()).ready().await else { return };
            let req = Request::builder().method(Method::GET).uri("/api/events").body(axum::body::Body::empty()).expect("request");
            let res = crate::lang::scoped("en", serve_person(&gw, &agent.who, req, "mcp")).await;
            if !res.status().is_success() {
                return;
            }
            let mut stream = res.into_body().into_data_stream();
            let mut first = true;
            let mut text = String::new();
            while let Some(Ok(chunk)) = stream.next().await {
                text.push_str(&String::from_utf8_lossy(&chunk));
                while let Some(end) = text.find("\n\n") {
                    let ev: String = text.drain(..end + 2).collect();
                    if !ev.contains("event: change") {
                        continue;
                    }
                    // the first one is how things are now, sent at once
                    if std::mem::take(&mut first) {
                        continue;
                    }
                    let uris: Vec<String> = subs.lock().unwrap().iter().cloned().collect();
                    for u in uris {
                        if peer.notify_resource_updated(ResourceUpdatedNotificationParam::new(u)).await.is_err() {
                            return;
                        }
                    }
                }
            }
        })));
    }
}

fn prompt_text(name: &str, args: &Option<JsonObject>) -> Option<(String, String)> {
    let arg = |k: &str| args.as_ref().and_then(|a| a.get(k)).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    match name {
        "make_album_of_last_summer" => {
            let when = arg("when").unwrap_or_else(|| "last summer".into());
            let text = format!(
                "Make a photo album of {when} from my Photos library.\n\n1. Call search with the words \"{when}\" and look at the first results (name, place, date, people) to check they really are what I mean; refine the words, or use taken_from and taken_to dates, if not.\n2. Call make_album_from_search with a short, nice name for the album (for example the place and the season) and the same words.\n3. Tell me the album's name, how many photos went in, and the date range they cover. Don't trash, move or change any photo."
            );
            Some((format!("An album of {when}"), text))
        }
        "who_is_in_these_photos" => {
            let ids = arg("photo_ids").unwrap_or_default();
            let text = format!(
                "Tell me who is in these photos from my Photos library: {}.\n\n1. Call get_photo for each id and note the people Photos already recognised.\n2. Call list_people to see who has no name yet. For an unnamed person who appears with named ones in several photos, say who they might be, but ask me before you call name_person.\n3. Answer photo by photo: the people named, and the faces still unnamed.",
                if ids.is_empty() { "the ones I mention (ask me for the photo ids if I haven't)" } else { &ids }
            );
            Some(("Who is in these photos".into(), text))
        }
        _ => None,
    }
}

fn prompts() -> Vec<Prompt> {
    vec![
        Prompt::new(
            "make_album_of_last_summer",
            Some("Make an album of a stretch of time, 'last summer' by default"),
            Some(vec![PromptArgument::new("when").with_description("In words, like 'last summer', 'Christmas 2023', 'Morocco trip'").with_required(false)]),
        ),
        Prompt::new(
            "who_is_in_these_photos",
            Some("Say who is in some photos and offer to name the unnamed people"),
            Some(vec![PromptArgument::new("photo_ids").with_description("The photos' ids, separated by commas").with_required(true)]),
        ),
    ]
}

impl ServerHandler for Photos {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().enable_prompts().build())
            .with_server_info(Implementation::new("ownwing-photos", env!("CARGO_PKG_VERSION")))
            .with_instructions("Photos: the person's own photo library, the family library and the albums shared with them. search finds photos by words, people, places and dates; ids from its results go to get_photo and every action. Nothing is ever deleted for good: trash can be undone with restore. Private photos (ID documents, cards) are never reachable.")
    }

    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tools::tools()))
    }

    async fn call_tool(&self, req: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let agent = agent_of(&ctx)?;
        let name = req.name.to_string();
        let Some(d) = tools::defs().into_iter().find(|d| d.name == name) else {
            return Ok(fail_result(&Fail::new("invalid_arguments", format!("There is no tool {name}."))).into());
        };
        if d.write && !agent.write {
            return Ok(fail_result(&Fail::new("forbidden", "This agent was given read access to Photos only: it can't change anything. The person can allow read and write in OwnWing ID, Connected agents.")).into());
        }
        let api = self.api(agent);
        let args = req.arguments.unwrap_or_default();
        Ok(match api.run(&name, &args).await {
            Ok(v) => {
                let mut r = CallToolResult::success(vec![ContentBlock::text(serde_json::to_string(&v).unwrap_or_default())]);
                r.structured_content = Some(v);
                r
            }
            Err(f) => fail_result(&f),
        }
        .into())
    }

    async fn list_resources(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let api = self.api(agent_of(&ctx)?);
        let mut out = vec![];
        if let Ok(v) = api.json(Method::GET, "/api/albums", None).await {
            for al in v.as_array().cloned().unwrap_or_default().iter().take(100) {
                if let (Some(id), Some(n)) = (al["id"].as_i64(), al["name"].as_str()) {
                    out.push(Resource::new(format!("{ALBUM_URI}{id}"), n.to_string()).with_description("An album: its photo ids").with_mime_type("application/json"));
                }
            }
        }
        if let Ok(v) = api.json(Method::GET, "/api/people", None).await {
            for p in v.as_array().cloned().unwrap_or_default().iter().filter(|p| p["hidden"] != true && !p["name"].is_null()).take(100) {
                if let (Some(id), Some(n)) = (p["id"].as_i64(), p["name"].as_str()) {
                    out.push(Resource::new(format!("{PERSON_URI}{id}"), n.to_string()).with_description("A person: their photo ids").with_mime_type("application/json"));
                }
            }
        }
        Ok(ListResourcesResult::with_all_items(out))
    }

    async fn list_resource_templates(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        Ok(ListResourceTemplatesResult::with_all_items(vec![
            ResourceTemplate::new(format!("{PHOTO_URI}{{id}}"), "A photo").with_description("A photo's details and a small thumbnail image (also at …/{id}/thumbnail)").with_mime_type("application/json"),
            ResourceTemplate::new(format!("{ALBUM_URI}{{id}}"), "An album").with_description("An own album: its name and photo ids").with_mime_type("application/json"),
            ResourceTemplate::new(format!("{SHARED_URI}{{id}}"), "A shared album").with_description("A shared album: who it is shared with and who added what, through which agent").with_mime_type("application/json"),
            ResourceTemplate::new(format!("{PERSON_URI}{{id}}"), "A person").with_description("A recognised person: their name and photo ids").with_mime_type("application/json"),
        ]))
    }

    async fn read_resource(&self, req: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let agent = agent_of(&ctx)?;
        Ok(ReadResourceResult::new(self.read(agent, &req.uri).await?).into())
    }

    async fn list_prompts(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListPromptsResult, McpError> {
        Ok(ListPromptsResult::with_all_items(prompts()))
    }

    async fn get_prompt(&self, req: GetPromptRequestParams, _c: RequestContext<RoleServer>) -> Result<GetPromptResponse, McpError> {
        let (description, text) = prompt_text(&req.name, &req.arguments).ok_or_else(|| McpError::invalid_params(format!("There is no prompt {}.", req.name), None))?;
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, text)]).with_description(description).into())
    }

    #[allow(deprecated)]
    async fn subscribe(&self, req: SubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let agent = agent_of(&ctx)?;
        // a resource that exists for this agent, and no other
        self.read(agent.clone(), &req.uri).await?;
        self.subs.lock().unwrap().insert(req.uri);
        self.start_watch(agent, ctx.peer.clone());
        Ok(())
    }

    #[allow(deprecated)]
    async fn unsubscribe(&self, req: UnsubscribeRequestParams, _c: RequestContext<RoleServer>) -> Result<(), McpError> {
        self.subs.lock().unwrap().remove(&req.uri);
        Ok(())
    }
}

//! OwnWing ID's own MCP server (tools/agent/design/mcp.md § 4; packages/contracts/mcp/id.json), at `/mcp` on the
//! stack's network only (the gateway reaches it as `id`; Caddy answers 404 and so does this server
//! for anything that came through a proxy). A coding agent never calls it directly: the MCP gateway
//! trades the agent's token for an OwnWing token with `aud` `ownwing-id`, `act` (the agent) and
//! `access` (`read` or `write`), and sends that as the Bearer.
//!
//! Who may do what: every connected agent has `whoami` and `list_apps`; the admin tools need the
//! `admin` scope (the consent's "Administer OwnWing ID" switch) AND the person being an admin now,
//! checked against the live agent and person, not only the token. A change needs `access` `write`
//! and, as the web's admin pages do, a fresh sign-in (the consent was one, so it counts for
//! half an hour); otherwise the tool refuses and says to confirm it in OwnWing ID. Every tool goes
//! through the functions the web admin pages call (`admin.rs`), so validation, events and the audit
//! are the same, and the audit entry reads "<person>, through <agent>". Never reachable: passcodes,
//! passkeys, two-step secrets, tokens, hashes.
use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::admin::{self, Edit, Via};
use crate::env::now_s;
use crate::users::{Kind, Status, User};

const SCOPE_ACCOUNT: &str = "account";
/// The resource every admin can read: `ownwing://id/person/<sub>`.
const PERSON_URI: &str = "ownwing://id/person/";

/// Who is calling: the live person and agent behind a verified token.
#[derive(Clone)]
pub struct Who {
    pub user: User,
    pub agent_id: String,
    pub agent_name: String,
    /// the agent holds `id:admin` now and the person is an admin now
    pub admin: bool,
    /// the token's `access` is `write`
    pub write: bool,
    pub auth_time: i64,
}

fn unauthorized(st: &AppState, why: &str) -> Response {
    let mut r = (StatusCode::UNAUTHORIZED, axum::Json(json!({ "error": "invalid_token", "error_description": why }))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_str(&format!("Bearer realm=\"{}\", error=\"invalid_token\"", st.env.issuer)).unwrap_or(HeaderValue::from_static("Bearer")));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// Every `/mcp` request: the exchanged OwnWing token of a connected agent (`aud` `ownwing-id`,
/// `act`), its agent and person both live; else 404 (through a proxy), 401 or 403.
async fn guard(State(st): State<Arc<AppState>>, mut req: Request, next: Next) -> Response {
    if crate::session::from_outside(req.extensions()) {
        return (StatusCode::NOT_FOUND, axum::Json(json!({ "error": "not_found" }))).into_response();
    }
    let Some(tok) = crate::oidc::bearer(req.headers()).map(str::to_string) else { return unauthorized(&st, "Send the OwnWing token the MCP gateway exchanged, as a Bearer.") };
    let want = crate::token::Expect { issuer: &st.env.issuer, audience: crate::flows::OWNWING_ID_AUDIENCE, nonce: None, now: now_s() };
    let c = match crate::token::verify(&st.key.verifying_key(), &tok, &want) {
        Ok(c) => c,
        Err(e) => return unauthorized(&st, &e),
    };
    let Some(agent_id) = c.act.as_ref().and_then(|a| a.sub.strip_prefix("agent:")).map(str::to_string) else {
        return (StatusCode::FORBIDDEN, axum::Json(json!({ "error": "forbidden", "error_description": "This server is for coding agents connected through the MCP gateway." }))).into_response();
    };
    let scopes = crate::token::scopes(&c).unwrap_or_default();
    if !scopes.iter().any(|s| s == SCOPE_ACCOUNT) {
        return (StatusCode::FORBIDDEN, axum::Json(json!({ "error": "insufficient_scope", "error_description": "The token has no account scope." }))).into_response();
    }
    // the agent still connected to this person, and the person still able to sign in
    let Some(agent) = st.agents.get(&agent_id).filter(|a| a.sub.as_deref() == Some(c.sub.as_str())) else { return unauthorized(&st, "This agent was disconnected.") };
    let Some(user) = crate::oidc::active(&st, &c.sub) else { return unauthorized(&st, "This account can't sign in.") };
    let admin = scopes.iter().any(|s| s == "admin") && agent.admin && user.kind == Kind::Admin;
    req.extensions_mut().insert(Who { user, agent_id, agent_name: agent.name.clone(), admin, write: c.access.as_deref() == Some("write"), auth_time: c.auth_time });
    next.run(req).await
}

/// `/mcp`, streamable HTTP behind `guard`.
pub fn routes(st: Arc<AppState>) -> Router<Arc<AppState>> {
    // the Host values the gateway reaches it by: the internal address, and loopback
    let internal = st.env.seed.internal.split_once("://").map(|(_, r)| r).unwrap_or(&st.env.seed.internal).split('/').next().unwrap_or("").to_string();
    let mut hosts = vec!["localhost".to_string(), "127.0.0.1".into(), "::1".into()];
    if let Some((host, _)) = internal.rsplit_once(':') {
        hosts.push(host.to_string());
    }
    hosts.push(internal);
    let s2 = st.clone();
    let service = StreamableHttpService::new(move || Ok(IdServer { st: s2.clone() }), Arc::new(LocalSessionManager::default()), StreamableHttpServerConfig::default().with_allowed_hosts(hosts));
    Router::new().route_service("/mcp", service).route_layer(axum::middleware::from_fn_with_state(st, guard))
}

// --- the tools ---------------------------------------------------------------------------------

type Schema = Arc<JsonObject>;

fn obj(v: Value) -> Schema {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

fn person_schema() -> Value {
    json!({
        "type": "object",
        "description": "A person as admins see them: never a passcode, passkey, two-step secret or token.",
        "properties": {
            "sub": { "type": "string", "description": "Their id: `owner` or `u_` and ten characters" },
            "username": { "type": "string" },
            "name": { "type": "string" },
            "kind": { "type": "string", "enum": ["admin", "member", "child", "guest"] },
            "status": { "type": "string", "enum": ["invited", "active", "suspended", "removed"] },
            "apps": { "type": "object", "description": "App id to role id", "additionalProperties": { "type": "string" } },
            "access": { "type": "array", "description": "The apps they can open now, with their scopes", "items": { "type": "object" } },
            "groups": { "type": "array", "items": { "type": "string" } },
            "createdAt": { "type": "integer", "description": "Unix ms" },
            "updatedAt": { "type": "integer", "description": "Unix ms" },
            "quotaBytes": { "type": ["integer", "null"] },
            "hasPasscode": { "type": "boolean" },
            "passkeys": { "type": "integer", "description": "How many they have (never the keys)" },
            "devices": { "type": "integer", "description": "Browsers and phones signed in" },
            "owner": { "type": "boolean" },
            "mfa": { "type": "boolean", "description": "Two-step codes are on" },
            "setup": { "type": "object", "description": "An invite or reset waiting for them: its purpose and when it ends" }
        },
        "required": ["sub", "username", "name", "kind", "status"]
    })
}

fn app_password_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string" },
            "name": { "type": "string", "description": "The device it is for" },
            "apps": { "type": "object", "description": "App id to read or write", "additionalProperties": { "type": "string", "enum": ["read", "write"] } },
            "createdAt": { "type": "integer" },
            "lastUsedAt": { "type": ["integer", "null"] },
            "lastAddress": { "type": ["string", "null"] }
        },
        "required": ["id", "name", "apps"]
    })
}

fn sub_prop() -> Value {
    json!({ "type": "string", "description": "The person's id from list_people (`owner` or `u_…`)" })
}

fn empty_in() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

/// One tool: its definition, and whether it is for admins.
struct Def {
    tool: Tool,
    admin: bool,
}

fn def(name: &'static str, description: &str, input: Value, output: Value, admin: bool, hints: ToolAnnotations) -> Def {
    Def { tool: Tool::new(name, description.to_string(), obj(input)).with_raw_output_schema(obj(output)).with_annotations(hints), admin }
}

fn read_only() -> ToolAnnotations {
    ToolAnnotations::new().read_only(true).destructive(false).idempotent(true).open_world(false)
}

fn change(destructive: bool, idempotent: bool) -> ToolAnnotations {
    ToolAnnotations::new().read_only(false).destructive(destructive).idempotent(idempotent).open_world(false)
}

const ADMIN_NOTE: &str = "Admin tool: only for an admin's agent that was given the \"Administer OwnWing ID\" switch.";
const CHANGE_NOTE: &str = "A change: it needs write access and a recent confirmation (sign-in) in OwnWing ID, like the web's admin pages; if it says to confirm, ask the person to do that in OwnWing ID (Settings, Connected agents) and try again. It is recorded in the audit log as the person, through this agent.";

fn defs() -> Vec<Def> {
    vec![
        def(
            "whoami",
            "Who this agent acts for in OwnWing ID (the person, their kind) and what the agent may do here: whether it can administer OwnWing ID and whether it can make changes. Call it first when unsure what is allowed.",
            empty_in(),
            json!({
                "type": "object",
                "properties": {
                    "person": { "type": "object", "properties": { "sub": { "type": "string" }, "username": { "type": "string" }, "name": { "type": "string" }, "kind": { "type": "string" } }, "required": ["sub", "username", "name", "kind"] },
                    "agent": { "type": "object", "properties": { "id": { "type": "string" }, "name": { "type": "string" }, "admin": { "type": "boolean", "description": "The admin tools are available" }, "write": { "type": "boolean", "description": "Changes are allowed (otherwise read only)" } }, "required": ["id", "name", "admin", "write"] }
                },
                "required": ["person", "agent"]
            }),
            false,
            read_only(),
        ),
        def(
            "list_apps",
            "The OwnWing apps this person can open (Photos, Files, extensions...), each with its address and what the person may do there. This is the person's own access, not what this agent was granted.",
            empty_in(),
            json!({
                "type": "object",
                "properties": { "apps": { "type": "array", "items": { "type": "object", "properties": {
                    "id": { "type": "string" }, "name": { "type": "string" }, "detail": { "type": "string" }, "url": { "type": "string" },
                    "scopes": { "type": "array", "items": { "type": "string" } }
                }, "required": ["id", "name", "scopes"] } } },
                "required": ["apps"]
            }),
            false,
            read_only(),
        ),
        def(
            "list_people",
            &format!("Everyone with an account (not removed): kind, status, the apps and roles each has, how many passkeys and devices (never secrets). {ADMIN_NOTE}"),
            empty_in(),
            json!({ "type": "object", "properties": { "people": { "type": "array", "items": person_schema() } }, "required": ["people"] }),
            true,
            read_only(),
        ),
        def(
            "invite_person",
            &format!("Invite someone: creates their account and returns the invite link they open to choose a passcode (shown once, valid a short while; hand it to them, do not post it anywhere public). Without `apps` they get the default role of their kind in each app. {ADMIN_NOTE} {CHANGE_NOTE}"),
            json!({
                "type": "object",
                "properties": {
                    "username": { "type": "string", "description": "2-24 lowercase letters, digits or hyphens, starting with a letter; never reused" },
                    "name": { "type": "string", "description": "Their display name" },
                    "kind": { "type": "string", "enum": ["admin", "member", "child", "guest"], "description": "Default member" },
                    "apps": { "type": "object", "description": "App id to role id; the roles are listed in OwnWing ID's People page", "additionalProperties": { "type": "string" } }
                },
                "required": ["username", "name"],
                "additionalProperties": false
            }),
            json!({
                "type": "object",
                "properties": { "person": person_schema(), "setupLink": { "type": "string", "description": "The one-time invite link" }, "expiresAt": { "type": "integer", "description": "Unix ms" } },
                "required": ["person", "setupLink", "expiresAt"]
            }),
            true,
            change(false, false),
        ),
        def(
            "set_roles",
            &format!("Change a person's kind and/or their role in each app. `apps` is the complete map of app id to role id and replaces what they had (read it with list_people first and send it whole); a change of kind or apps signs them in again in every app so it applies at once. The owner always stays an admin. {ADMIN_NOTE} {CHANGE_NOTE}"),
            json!({
                "type": "object",
                "properties": {
                    "sub": sub_prop(),
                    "kind": { "type": "string", "enum": ["admin", "member", "child", "guest"] },
                    "apps": { "type": "object", "description": "The complete app id to role id map", "additionalProperties": { "type": "string" } }
                },
                "required": ["sub"],
                "additionalProperties": false
            }),
            json!({ "type": "object", "properties": { "person": person_schema() }, "required": ["person"] }),
            true,
            change(false, true),
        ),
        def(
            "pause_person",
            &format!("Pause a person: they cannot sign in, every browser, phone, app password and connected agent of theirs is signed out at once; their data stays. Not for your own account or the owner. Resuming, resetting a sign-in and removing a person are done in OwnWing ID itself, with a step-up. {ADMIN_NOTE} {CHANGE_NOTE}"),
            json!({ "type": "object", "properties": { "sub": sub_prop() }, "required": ["sub"], "additionalProperties": false }),
            json!({ "type": "object", "properties": { "person": person_schema() }, "required": ["person"] }),
            true,
            change(true, true),
        ),
        def(
            "list_app_passwords",
            &format!("The app passwords a person has made for sync clients (their device name, apps and when last used). The passwords themselves are never available: they are shown once, to the person. {ADMIN_NOTE}"),
            json!({ "type": "object", "properties": { "sub": sub_prop() }, "required": ["sub"], "additionalProperties": false }),
            json!({ "type": "object", "properties": { "sub": { "type": "string" }, "passwords": { "type": "array", "items": app_password_schema() } }, "required": ["sub", "passwords"] }),
            true,
            read_only(),
        ),
        def(
            "revoke_app_password",
            &format!("Revoke one of a person's app passwords (a lost device): the client holding it stops working at once. {ADMIN_NOTE} {CHANGE_NOTE}"),
            json!({ "type": "object", "properties": { "sub": sub_prop(), "id": { "type": "string", "description": "The app password's id from list_app_passwords" } }, "required": ["sub", "id"], "additionalProperties": false }),
            json!({ "type": "object", "properties": { "revoked": { "type": "boolean" }, "id": { "type": "string" } }, "required": ["revoked", "id"] }),
            true,
            change(true, true),
        ),
        def(
            "audit_log",
            &format!("What happened in OwnWing ID, newest first: sign-ins (refused ones too), admin changes, agents' calls. Each entry has `at` (Unix ms), `event`, `actor` and `subject` (people ids), and for what an agent did, `detail.by` reading \"<person>, through <agent>\". Page back with `before`. {ADMIN_NOTE}"),
            json!({
                "type": "object",
                "properties": {
                    "sub": { "type": "string", "description": "Only what this person did or had done to them" },
                    "before": { "type": "integer", "description": "Only entries older than this Unix ms (the `at` of the last one you have)" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "Default 50" }
                },
                "additionalProperties": false
            }),
            json!({
                "type": "object",
                "properties": { "events": { "type": "array", "items": { "type": "object", "properties": {
                    "at": { "type": "integer" }, "event": { "type": "string" }, "actor": { "type": "string" }, "subject": { "type": "string" }, "ip": { "type": "string" }, "detail": { "type": "object" }
                }, "required": ["at", "event"] } } },
                "required": ["events"]
            }),
            true,
            read_only(),
        ),
    ]
}

/// Every tool, as an agent that may administer sees the list (`packages/contracts/mcp/id.json`).
pub fn catalogue() -> Value {
    serde_json::to_value(defs().into_iter().map(|d| d.tool).collect::<Vec<_>>()).unwrap_or_default()
}

// --- answers -----------------------------------------------------------------------------------

/// A refusal an agent reads: a tool error with a stable code in `structuredContent.error.code`.
struct Fail {
    code: &'static str,
    message: String,
}

fn fail(code: &'static str, message: impl Into<String>) -> Fail {
    Fail { code, message: message.into() }
}

fn failed(f: Fail) -> CallToolResult {
    let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{}] {}", f.code, f.message))]);
    r.structured_content = Some(json!({ "error": { "code": f.code, "message": f.message } }));
    r
}

fn answered(v: Value) -> CallToolResult {
    let mut r = CallToolResult::success(vec![ContentBlock::text(serde_json::to_string_pretty(&v).unwrap_or_default())]);
    r.structured_content = Some(v);
    r
}

fn invalid(e: impl std::fmt::Display) -> Fail {
    fail("invalid_arguments", e.to_string())
}

fn args<T: for<'de> Deserialize<'de>>(a: Option<JsonObject>) -> Result<T, Fail> {
    serde_json::from_value(Value::Object(a.unwrap_or_default())).map_err(invalid)
}

#[derive(Deserialize)]
struct SubArg {
    sub: String,
}

#[derive(Deserialize)]
struct InviteArgs {
    username: String,
    name: String,
    kind: Option<String>,
    apps: Option<std::collections::BTreeMap<String, String>>,
}

#[derive(Deserialize)]
struct RolesArgs {
    sub: String,
    kind: Option<String>,
    apps: Option<std::collections::BTreeMap<String, String>>,
}

#[derive(Deserialize)]
struct RevokeArgs {
    sub: String,
    id: String,
}

#[derive(Deserialize)]
struct AuditArgs {
    sub: Option<String>,
    before: Option<u64>,
    limit: Option<usize>,
}

fn kind_of(k: &str) -> Result<Kind, Fail> {
    Kind::parse(k).ok_or_else(|| invalid("kind is admin, member, child or guest."))
}

/// Keys whose values must never leave OwnWing ID, whatever an audit entry holds.
fn scrub(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|k, _| {
                let k = k.to_lowercase();
                !["token", "secret", "hash", "passcode", "password", "code", "link"].iter().any(|bad| k.contains(bad))
            });
            m.values_mut().for_each(scrub);
        }
        Value::Array(a) => a.iter_mut().for_each(scrub),
        _ => {}
    }
}

// --- the server --------------------------------------------------------------------------------

#[derive(Clone)]
pub struct IdServer {
    pub st: Arc<AppState>,
}

fn who(ctx: &RequestContext<RoleServer>) -> Result<Who, McpError> {
    ctx.extensions.get::<axum::http::request::Parts>().and_then(|p| p.extensions.get::<Who>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))
}

impl IdServer {
    /// A person who exists and is not removed.
    fn found(&self, sub: &str) -> Result<User, Fail> {
        self.st.users.get(sub).filter(|u| u.status != Status::Removed).ok_or_else(|| fail("not_found", "There is no such person."))
    }

    fn via(who: &Who) -> Via {
        Via { ip: None, agent: Some((who.agent_id.clone(), who.agent_name.clone())) }
    }

    /// An admin tool: the agent was given administration and the person is an admin now.
    fn admin(who: &Who) -> Result<(), Fail> {
        if who.admin {
            return Ok(());
        }
        Err(fail("forbidden", "This is an admin tool. It needs an admin's agent that was given \"Administer OwnWing ID\" when it was connected (OwnWing ID, Settings, Connected agents), and the person must be an admin."))
    }

    /// A change: write access, and the confirmation the web asks of admin changes.
    fn changes(who: &Who) -> Result<(), Fail> {
        if !who.write {
            return Err(fail("read_only", "This agent has read-only access to OwnWing ID. Ask the person to give it write access in OwnWing ID (Settings, Connected agents)."));
        }
        if now_s() - who.auth_time > crate::api::FRESH_S {
            return Err(fail("step_up_required", "This change needs the person to confirm it is them. Ask them to do it in OwnWing ID (disconnect and reconnect this agent in Settings, Connected agents, which asks them to confirm), then try again."));
        }
        Ok(())
    }

    fn run(&self, who: &Who, name: &str, a: Option<JsonObject>) -> Result<Value, Fail> {
        let st = &*self.st;
        let tool = defs().into_iter().find(|d| d.tool.name == name).ok_or_else(|| fail("not_found", format!("There is no tool {name}.")))?;
        if tool.admin {
            Self::admin(who)?;
        }
        match name {
            "whoami" => Ok(json!({
                "person": { "sub": who.user.sub, "username": who.user.username, "name": who.user.name, "kind": who.user.kind.as_str() },
                "agent": { "id": who.agent_id, "name": who.agent_name, "admin": who.admin, "write": who.write },
            })),
            "list_apps" => Ok(json!({ "apps": crate::api::apps_for(st, &who.user) })),
            "list_people" => Ok(json!({ "people": st.users.all().iter().filter(|u| u.status != Status::Removed).map(|u| admin::person(st, u)).collect::<Vec<_>>() })),
            "invite_person" => {
                Self::changes(who)?;
                let b: InviteArgs = args(a)?;
                let kind = b.kind.as_deref().map(kind_of).transpose()?.unwrap_or(Kind::Member);
                let (u, link, exp) = admin::invite(st, &who.user, &Self::via(who), &b.username, &b.name, kind, b.apps).map_err(invalid)?;
                Ok(json!({ "person": admin::person(st, &u), "setupLink": link, "expiresAt": exp }))
            }
            "set_roles" => {
                Self::changes(who)?;
                let b: RolesArgs = args(a)?;
                if b.kind.is_none() && b.apps.is_none() {
                    return Err(invalid("Give kind, apps, or both."));
                }
                self.found(&b.sub)?;
                let e = Edit { kind: b.kind.as_deref().map(kind_of).transpose()?, apps: b.apps, ..Edit::default() };
                let u = admin::edit_person(st, &who.user, &Self::via(who), &b.sub, e).map_err(invalid)?;
                Ok(json!({ "person": admin::person(st, &u) }))
            }
            "pause_person" => {
                Self::changes(who)?;
                let b: SubArg = args(a)?;
                self.found(&b.sub)?;
                let u = admin::pause(st, &who.user, &Self::via(who), &b.sub).map_err(invalid)?;
                Ok(json!({ "person": admin::person(st, &u) }))
            }
            "list_app_passwords" => {
                let b: SubArg = args(a)?;
                self.found(&b.sub)?;
                Ok(json!({ "sub": b.sub, "passwords": st.app_passwords.list(&b.sub).iter().map(|p| p.public()).collect::<Vec<_>>() }))
            }
            "revoke_app_password" => {
                Self::changes(who)?;
                let b: RevokeArgs = args(a)?;
                self.found(&b.sub)?;
                match st.app_passwords.revoke(&b.sub, &b.id) {
                    Ok(true) => {
                        admin::log_as(st, &Self::via(who), "admin.apppassword.revoke", &who.user, &b.sub, json!({ "id": b.id }));
                        Ok(json!({ "revoked": true, "id": b.id }))
                    }
                    Ok(false) => Err(fail("not_found", "That person has no such app password.")),
                    Err(e) => Err(fail("app_error", e.to_string())),
                }
            }
            "audit_log" => {
                let b: AuditArgs = args(a)?;
                let mut events = st.audit.recent(b.sub.as_deref(), b.before, b.limit.unwrap_or(50).clamp(1, 200));
                events.iter_mut().for_each(scrub);
                Ok(json!({ "events": events }))
            }
            _ => Err(fail("not_found", format!("There is no tool {name}."))),
        }
    }
}

impl ServerHandler for IdServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().build())
            .with_server_info(Implementation::new("ownwing-id", env!("CARGO_PKG_VERSION")))
            .with_instructions("OwnWing ID: who this agent acts for and the apps they can open; for an admin's agent that was given administration, the people, invites, roles, pausing, app passwords and the audit log. Changes are recorded as the person, through this agent. Secrets (passcodes, passkeys, tokens) are never available.")
    }

    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        let who = who(&ctx)?;
        Ok(ListToolsResult::with_all_items(defs().into_iter().filter(|d| !d.admin || who.admin).map(|d| d.tool).collect()))
    }

    async fn call_tool(&self, request: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let who = who(&ctx)?;
        Ok(match self.run(&who, &request.name, request.arguments) {
            Ok(v) => answered(v),
            Err(f) => failed(f),
        }
        .into())
    }

    async fn list_resources(&self, _request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let who = who(&ctx)?;
        if !who.admin {
            return Ok(ListResourcesResult::with_all_items(vec![]));
        }
        let items = self.st.users.all().into_iter().filter(|u| u.status != Status::Removed).map(|u| Resource::new(format!("{PERSON_URI}{}", u.sub), u.name)).collect();
        Ok(ListResourcesResult::with_all_items(items))
    }

    async fn list_resource_templates(&self, _request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        let who = who(&ctx)?;
        let items = if who.admin { vec![ResourceTemplate::new(format!("{PERSON_URI}{{sub}}"), "person")] } else { vec![] };
        Ok(ListResourceTemplatesResult::with_all_items(items))
    }

    async fn read_resource(&self, request: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let who = who(&ctx)?;
        let not_found = || McpError::resource_not_found("There is no such resource for this agent.", Some(json!({ "uri": request.uri })));
        let sub = request.uri.strip_prefix(PERSON_URI).filter(|_| who.admin).ok_or_else(not_found)?;
        let u = self.found(sub).map_err(|_| not_found())?;
        let text = serde_json::to_string_pretty(&admin::person(&self.st, &u)).unwrap_or_default();
        let mut c = ResourceContents::text(text, request.uri.clone());
        if let ResourceContents::TextResourceContents { mime_type, .. } = &mut c {
            *mime_type = Some("application/json".into());
        }
        Ok(ReadResourceResult::new(vec![c]).into())
    }
}

//! Coding agents (tools/agent/design/mcp.md § 2 and § 6; packages/contracts/auth/README.md § Coding agents): OwnWing
//! ID as the OAuth authorization server of the MCP gateway (`mcp.<domain>`).
//!
//! - **Dynamic client registration** (RFC 7591, `POST /oauth/register`): an agent (Claude Code, any
//!   MCP client) registers itself, a public client with PKCE, its redirect addresses on this
//!   computer's loopback (`http://127.0.0.1:<port>`, `http://localhost:<port>`), its own
//!   reverse-domain scheme (`valid_redirect`), or OwnWing's own code page (`CODE_PAGE`): for an agent
//!   on another computer than the browser, the page shows the code and the person pastes it. It
//!   stays **pending** until a person consents; registrations unused for 30 days are removed; the
//!   registrations from one address are limited.
//! - **Resource indicators** (RFC 8707): the authorization request names `resource=https://mcp.<domain>`
//!   (the token requests too, or nothing); no other resource is accepted for an agent. Its access
//!   token is a JWS for the gateway (`aud` its address), kept live here too (`/oauth/introspect`);
//!   its refresh tokens rotate like the phone's (`grants.rs`).
//! - **Consent** (`/agent` in the web app, `GET/POST /api/agents/consent`): which apps, read or read
//!   and write, and for admins "Administer OwnWing"; behind a fresh sign-in; the page shows the
//!   exact address the code goes to, and the agent keeps only that one. The agent is then
//!   **connected** to that one person: its scopes are `mcp`, `<app>:read` / `<app>:write`, `id:admin`.
//! - **Token exchange** (RFC 8693) by the gateway (the confidential client `mcp`): the agent's access
//!   token → an OwnWing token for one app (`audience`) with the person's scopes there, `access`
//!   ("read" or "write", what the agent was given) and `act` `{sub:"agent:<client id>", name}`.
//! - **Connected agents** (`/api/account/agents`): listed, edited, disconnected (its tokens end at
//!   once); pausing or removing a person disconnects theirs (`api::sign_out_everywhere`).
//! - **The gateway's registry** (`GET /internal/mcp/apps`) and **audit** (`POST /internal/mcp/audit`),
//!   the stack's network only: which apps the agent may reach and their MCP endpoints; what an agent
//!   did, recorded by an app or the gateway, in the audit log and on the agent's row.
//!
//! `data/agents.json` (mode 600) holds the registrations; access tokens and codes are in memory
//! (`oidc.rs`) like every other client's.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, patch, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{self, St, body_json, caller, err, j, not_fresh, ok, signed_out};
use crate::app_passwords::Access;
use crate::applications::Application;
use crate::audit::Entry;
use crate::env::{now_ms, now_s};
use crate::lang::t;
use crate::oidc::{self, AuthQ, Code, oauth_err, oauth_ok, with_query};
use crate::session as s;
use crate::token::{Act, Claims, random_b64, sign};
use crate::users::{Kind, User, sha256_hex};

/// The MCP gateway's client id (its application, seeded like a core app's: `applications::gateway`).
pub const GATEWAY: &str = "mcp";
/// Every agent's client id starts with it.
pub const PREFIX: &str = "ag_";
/// The scope every connected agent holds: it may use the gateway.
pub const SCOPE_MCP: &str = "mcp";
/// OwnWing's own administration, for an admin's agent that was given it.
pub const SCOPE_ADMIN: &str = "id:admin";
/// OwnWing's own entry in the gateway's apps (`/internal/mcp/apps`, `audience=id`).
pub const ID_APP: &str = "id";
const DAY_MS: u64 = 86_400_000;
/// A registration nobody used for this long is removed, connected or not.
pub const UNUSED_MS: u64 = 30 * DAY_MS;
/// Registrations one address may make per hour.
pub const REGISTRATIONS_PER_ADDRESS: usize = 10;
const REGISTRATION_WINDOW_MS: u64 = 3_600_000;
/// Pending registrations kept at most (the oldest go first).
pub const MAX_PENDING: usize = 200;
/// An agent's access token (opaque, for the gateway).
pub const ACCESS_SECONDS: i64 = 3600;
/// Its refresh tokens: idle 30 days (as the registration), 180 at most.
const REFRESH_IDLE_DAYS: u32 = 30;
const REFRESH_MAX_DAYS: u32 = 180;
/// The OwnWing token the gateway gets for one app.
pub const EXCHANGE_SECONDS: i64 = 120;
/// How long after it was signed an app may still record an action with the agent's token.
const AUDIT_LATE_S: i64 = 600;
/// OwnWing's page that shows an agent its code to copy (`/agent/code` in the web app), the one https
/// address an agent may register: for an agent whose loopback the browser can't reach (it runs over
/// SSH, on a server). Exactly `<issuer>/agent/code`.
pub const CODE_PAGE: &str = "/agent/code";
/// A code sent to the code page lives this long: a person copies it by hand.
pub const CODE_PAGE_MS: u64 = 5 * 60_000;

pub fn code_page(issuer: &str) -> String {
    format!("{}{CODE_PAGE}", issuer.trim_end_matches('/'))
}

/// A consent is a step-up: a sign-in this recent (the web asks again otherwise).
pub const CONSENT_FRESH_S: i64 = 5 * 60;

pub fn is_agent(client_id: &str) -> bool {
    client_id.starts_with(PREFIX)
}

/// What the agent did last (`POST /internal/mcp/audit`), shown on its row.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastAction {
    pub at: u64,
    pub app: String,
    pub tool: String,
    #[serde(default)]
    pub targets: Vec<String>,
    pub result: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub client_id: String,
    /// what it called itself (`client_name`), "Claude Code"
    pub name: String,
    pub redirect_uris: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_uri: Option<String>,
    /// `software_id` and `software_version`, as it said
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub software: Option<String>,
    pub created_at: u64,
    /// the person it is connected to; none: pending
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    /// app id → read or write
    #[serde(default)]
    pub apps: BTreeMap<String, Access>,
    /// OwnWing's administration (an admin's agent, when they turned it on)
    #[serde(default)]
    pub admin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_action: Option<LastAction>,
}

impl Agent {
    /// Its "session" in OwnWing's terms (codes, refresh families, access tokens hang off it).
    pub fn sid(&self) -> String {
        format!("a_{}", self.client_id)
    }

    /// What its tokens carry: `mcp`, then `<app>:read` / `<app>:write`, then `id:admin`.
    pub fn scopes(&self) -> Vec<String> {
        let mut v = vec![SCOPE_MCP.to_string()];
        v.extend(self.apps.iter().map(|(a, x)| format!("{a}:{}", x.as_str())));
        if self.admin {
            v.push(SCOPE_ADMIN.into());
        }
        v
    }

    /// One of its redirect addresses, exactly; a loopback one on any port (RFC 8252 § 7.3: the
    /// agent listens where it can).
    pub fn redirect_ok(&self, uri: &str) -> bool {
        self.redirect_uris.iter().any(|r| r == uri || loopback_key(r).is_some_and(|k| loopback_key(uri).as_ref() == Some(&k)))
    }

    /// Where it runs, as its list row says it: the host or scheme of its redirect address (after a
    /// consent, the one address the person approved: `grant`).
    pub fn host(&self) -> String {
        place(self.redirect_uris.first().map(String::as_str).unwrap_or("")).0
    }

    pub fn loopback(&self) -> bool {
        place(self.redirect_uris.first().map(String::as_str).unwrap_or("")).1
    }

    /// Whether it signs in through the code page (it runs on another computer than the browser).
    pub fn remote(&self) -> bool {
        self.redirect_uris.first().is_some_and(|u| is_code_page(u))
    }

    fn last_seen(&self) -> u64 {
        [Some(self.created_at), self.connected_at, self.last_used_at, self.last_action.as_ref().map(|a| a.at)].into_iter().flatten().max().unwrap_or(0)
    }

    /// What its person sees (web and iPhone, `packages/contracts/auth/agents.json`).
    pub fn public(&self) -> Value {
        json!({
            "id": self.client_id, "name": self.name, "host": self.host(), "loopback": self.loopback(), "remote": self.remote(), "clientUri": self.client_uri,
            "apps": self.apps.iter().map(|(a, x)| (a.clone(), json!(x.as_str()))).collect::<serde_json::Map<_, _>>(),
            "admin": self.admin, "scopes": self.scopes(), "createdAt": self.created_at, "connectedAt": self.connected_at,
            "lastUsedAt": self.last_used_at, "lastAction": self.last_action,
        })
    }
}

/// A loopback address without its port: (host, everything after the port).
fn loopback_key(uri: &str) -> Option<(String, String)> {
    let rest = uri.strip_prefix("http://")?;
    let (hostport, path) = rest.find(['/', '?']).map_or((rest, ""), |i| (&rest[..i], &rest[i..]));
    let host = if let Some(h) = hostport.strip_prefix("[::1]") {
        if !(h.is_empty() || h.starts_with(':')) {
            return None;
        }
        "[::1]"
    } else {
        hostport.split(':').next()?
    };
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return None;
    }
    let port = &hostport[host.len()..];
    if !(port.is_empty() || (port.len() <= 6 && port[1..].bytes().all(|b| b.is_ascii_digit()) && port.len() > 1)) {
        return None;
    }
    Some((host.to_string(), path.to_string()))
}

/// The code page: the only https address `register` lets an agent have.
fn is_code_page(uri: &str) -> bool {
    uri.starts_with("https://") && uri.ends_with(CODE_PAGE)
}

/// Where a redirect address leads, as the consent screen says it: (the loopback host, true), (the
/// code page's host, false), or (its scheme with ":", false).
fn place(uri: &str) -> (String, bool) {
    if let Some(rest) = uri.strip_prefix("https://") {
        return (rest.split(['/', '?']).next().unwrap_or("").to_string(), false);
    }
    match uri.strip_prefix("http://") {
        Some(rest) => {
            let h = rest.split(['/', '?']).next().unwrap_or("");
            (if h.starts_with('[') { h.split(']').next().map(|x| format!("{x}]")).unwrap_or_default() } else { h.split(':').next().unwrap_or("").to_string() }, true)
        }
        None => (uri.split(':').next().map(|s| format!("{s}:")).unwrap_or_default(), false),
    }
}

/// Schemes of supported agents that aren't reverse domain names, each named exactly (never a
/// pattern): `cursor`, Cursor's MCP sign-in (`cursor://anysphere.cursor-mcp/oauth/callback`).
/// Claude Code, Codex, Gemini CLI, opencode, VS Code's Copilot and the `npx ownwing mcp` bridge
/// listen on the loopback.
const AGENT_SCHEMES: [&str; 1] = ["cursor"];

/// A redirect address an agent may register (RFC 8252): http on this computer's loopback (any port,
/// § 7.3), or a private-use scheme that is a reverse domain name (`com.example.agent:/callback`,
/// § 7.1) or one of `AGENT_SCHEMES`. Nothing else: a scheme without a dot may be one a browser
/// answers (`microsoft-edge:https://…`) and would carry the code to any site. No fragment.
pub fn valid_redirect(uri: &str) -> bool {
    if uri.is_empty() || uri.len() > 512 || uri.contains('#') || uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if uri.starts_with("http://") {
        return loopback_key(uri).is_some();
    }
    let Some((scheme, rest)) = uri.split_once(':') else { return false };
    let reverse_domain = scheme.starts_with(|c: char| c.is_ascii_lowercase())
        && scheme.split('.').count() >= 2
        && scheme.split('.').all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    !rest.is_empty() && (reverse_domain || AGENT_SCHEMES.contains(&scheme))
}

#[derive(Serialize, Deserialize, Default)]
struct AgentsFile {
    agents: Vec<Agent>,
}

pub struct Agents {
    file: PathBuf,
    lock: Mutex<()>,
    /// address → when it registered lately
    registrations: Mutex<HashMap<String, Vec<u64>>>,
}

fn new_id() -> String {
    const A: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut b = [0u8; 20];
    rand::fill(&mut b);
    format!("{PREFIX}{}", b.iter().map(|x| A[(*x as usize) % A.len()] as char).collect::<String>())
}

impl Agents {
    pub fn new(dir: &str) -> Self {
        Agents { file: PathBuf::from(dir).join("agents.json"), lock: Mutex::new(()), registrations: Mutex::default() }
    }

    /// Every registration still used in the last 30 days.
    fn load(&self) -> Vec<Agent> {
        let now = now_ms();
        let f: AgentsFile = std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        f.agents.into_iter().filter(|a| a.last_seen() + UNUSED_MS > now).collect()
    }

    fn save(&self, agents: Vec<Agent>) -> anyhow::Result<()> {
        crate::users::write_private(&self.file, &serde_json::to_string_pretty(&AgentsFile { agents })?)
    }

    fn change<T>(&self, f: impl FnOnce(&mut Vec<Agent>) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let _g = self.lock.lock().unwrap();
        let mut all = self.load();
        let out = f(&mut all)?;
        self.save(all)?;
        Ok(out)
    }

    pub fn get(&self, id: &str) -> Option<Agent> {
        is_agent(id).then(|| self.load().into_iter().find(|a| a.client_id == id)).flatten()
    }

    /// This person's connected agents, the last used first.
    pub fn list(&self, sub: &str) -> Vec<Agent> {
        let mut v: Vec<Agent> = self.load().into_iter().filter(|a| a.sub.as_deref() == Some(sub)).collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.last_seen()));
        v
    }

    /// Whether this address registered too often lately; else counts this one.
    pub fn limited(&self, address: &str) -> bool {
        let now = now_ms();
        let mut m = self.registrations.lock().unwrap();
        m.retain(|_, v| {
            v.retain(|&t| t + REGISTRATION_WINDOW_MS > now);
            !v.is_empty()
        });
        let v = m.entry(address.to_string()).or_default();
        if v.len() >= REGISTRATIONS_PER_ADDRESS {
            return true;
        }
        v.push(now);
        false
    }

    /// A new pending registration (the oldest pending ones go past `MAX_PENDING`).
    pub fn register(&self, name: &str, redirect_uris: Vec<String>, client_uri: Option<String>, software: Option<String>) -> anyhow::Result<Agent> {
        self.change(|all| {
            let pending = all.iter().filter(|a| a.sub.is_none()).count();
            if pending >= MAX_PENDING {
                let mut olds: Vec<(u64, String)> = all.iter().filter(|a| a.sub.is_none()).map(|a| (a.created_at, a.client_id.clone())).collect();
                olds.sort();
                let drop: Vec<String> = olds.into_iter().take(pending + 1 - MAX_PENDING).map(|(_, id)| id).collect();
                all.retain(|a| !drop.contains(&a.client_id));
            }
            let a = Agent { client_id: new_id(), name: name.into(), redirect_uris, client_uri, software, created_at: now_ms(), sub: None, apps: BTreeMap::new(), admin: false, connected_at: None, last_used_at: None, last_action: None };
            all.push(a.clone());
            Ok(a)
        })
    }

    /// Connects it to `sub` with these apps (or changes what it may do); never someone else's.
    /// `bind`: the redirect address of the request the person approved on the consent page, from
    /// then on its only one (a loopback one still on any port), so a code never goes to another
    /// address it registered.
    pub fn grant(&self, id: &str, sub: &str, apps: BTreeMap<String, Access>, admin: bool, bind: Option<&str>) -> anyhow::Result<Agent> {
        self.change(|all| {
            let a = all.iter_mut().find(|a| a.client_id == id).ok_or_else(|| anyhow::anyhow!(t("err.no_such_agent", "No such agent.", &[])))?;
            anyhow::ensure!(a.sub.as_deref().is_none_or(|s| s == sub), t("err.agent_someone_elses", "This agent is connected to someone else's account. Connect it again from your own computer.", &[]));
            if a.sub.is_none() {
                a.connected_at = Some(now_ms());
            }
            if let Some(uri) = bind {
                anyhow::ensure!(a.redirect_ok(uri), "That address isn't one of this agent's.");
                a.redirect_uris = vec![uri.to_string()];
            }
            a.sub = Some(sub.into());
            a.apps = apps;
            a.admin = admin;
            Ok(a.clone())
        })
    }

    /// Removes it; what it was.
    fn remove_where(&self, pick: impl Fn(&Agent) -> bool) -> Vec<Agent> {
        self.change(|all| {
            let (gone, keep): (Vec<Agent>, Vec<Agent>) = std::mem::take(all).into_iter().partition(|a| pick(a));
            *all = keep;
            Ok(gone)
        })
        .unwrap_or_default()
    }

    /// It was used just now (a token, an exchange): kept at most once a minute.
    pub fn touch(&self, id: &str) {
        let now = now_ms();
        if self.get(id).is_some_and(|a| a.last_used_at.is_some_and(|t| now - t < 60_000)) {
            return;
        }
        let _ = self.change(|all| {
            if let Some(a) = all.iter_mut().find(|a| a.client_id == id) {
                a.last_used_at = Some(now);
            }
            Ok(())
        });
    }

    fn record(&self, id: &str, action: LastAction) {
        let _ = self.change(|all| {
            if let Some(a) = all.iter_mut().find(|a| a.client_id == id) {
                a.last_used_at = Some(action.at);
                a.last_action = Some(action);
            }
            Ok(())
        });
    }
}

/// Ends everything an agent holds: its refresh families and its access tokens.
fn end_tokens(st: &AppState, a: &Agent, why: &str) {
    st.grants.revoke_session(&a.sid(), why);
    st.oidc.drop_session(&a.sid());
}

/// Disconnects every agent of a person (paused, removed, signed out everywhere).
pub fn disconnect_all(st: &AppState, sub: &str, why: &str) {
    for a in st.agents.remove_where(|a| a.sub.as_deref() == Some(sub)) {
        end_tokens(st, &a, why);
    }
}

/// The resource agents' tokens are for: the gateway's public origin, while it is on.
pub fn resource(st: &AppState) -> Option<String> {
    st.apps.enabled(GATEWAY).map(|a| a.home_url()).filter(|u| !u.is_empty())
}

/// `resource` names the gateway (its origin, with or without `/` or `/mcp`).
fn resource_ok(st: &AppState, r: &str) -> bool {
    let r = r.trim_end_matches('/');
    let r = r.strip_suffix("/mcp").unwrap_or(r);
    resource(st).is_some_and(|g| g == r)
}

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/oauth/register", post(register))
        .route("/oauth/introspect", post(introspect))
        .route("/api/agents/consent", get(consent_info).post(consent_give))
        .route("/api/account/agents", get(list))
        .route("/api/account/agents/{id}", patch(edit).delete(disconnect))
        .route("/internal/mcp/apps", get(mcp_apps))
        .route("/internal/mcp/audit", post(audit))
}

// --- registration (RFC 7591) -------------------------------------------------------------------

fn reg_err(error: &str, desc: &str) -> Response {
    oauth_err(StatusCode::BAD_REQUEST, error, desc)
}

/// `POST /oauth/register {client_name, redirect_uris, …}`: 201 with the client's id. Open to anyone,
/// like every MCP client expects; what it gets is nothing until a person connects it.
async fn register(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let b = body_json(&body);
    let ip = s::client_ip(&headers);
    if st.agents.limited(&ip) {
        let mut r = oauth_err(StatusCode::TOO_MANY_REQUESTS, "too_many_requests", "Too many registrations from this address; try again in an hour.");
        r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(3600));
        return r;
    }
    let strings = |k: &str| -> Option<Vec<String>> { b.get(k).map(|v| v.as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()) };
    let Some(redirects) = strings("redirect_uris").filter(|r| !r.is_empty() && r.len() <= 5) else { return reg_err("invalid_redirect_uri", "redirect_uris: one to five addresses.") };
    let page = code_page(&st.env.issuer);
    if let Some(bad) = redirects.iter().find(|r| !valid_redirect(r) && **r != page) {
        return reg_err("invalid_redirect_uri", &format!("{bad} isn't a loopback address (http://127.0.0.1:<port>/…, http://localhost:<port>/…), a scheme of the agent's own named as a reverse domain (com.example.agent:/callback) or OwnWing's code page ({page})."));
    }
    if b.get("token_endpoint_auth_method").and_then(Value::as_str).is_some_and(|m| m != "none") {
        return reg_err("invalid_client_metadata", "An agent is a public client: token_endpoint_auth_method none, PKCE.");
    }
    if strings("grant_types").is_some_and(|g| g.iter().any(|x| x != "authorization_code" && x != "refresh_token")) {
        return reg_err("invalid_client_metadata", "grant_types: authorization_code and refresh_token.");
    }
    if strings("response_types").is_some_and(|r| r.iter().any(|x| x != "code")) {
        return reg_err("invalid_client_metadata", "response_types: code.");
    }
    let clean = |k: &str, max: usize| b.get(k).and_then(Value::as_str).map(|v| v.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()).filter(|v| !v.is_empty());
    let name = clean("client_name", 60).unwrap_or_else(|| "Coding agent".into());
    let client_uri = clean("client_uri", 200).filter(|u| u.starts_with("https://") || u.starts_with("http://"));
    let software = match (clean("software_id", 60), clean("software_version", 30)) {
        (Some(id), Some(v)) => Some(format!("{id} {v}")),
        (id, _) => id,
    };
    match st.agents.register(&name, redirects, client_uri, software) {
        Ok(a) => {
            st.audit.log(Entry { event: "agent.register", actor: None, subject: None, ip: Some(&ip), detail: json!({ "agent": a.client_id, "name": a.name, "host": a.host() }) });
            let mut r = (
                StatusCode::CREATED,
                axum::Json(json!({
                    "client_id": a.client_id, "client_id_issued_at": a.created_at / 1000, "client_name": a.name,
                    "redirect_uris": a.redirect_uris, "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
                    "token_endpoint_auth_method": "none", "scope": SCOPE_MCP,
                })),
            )
                .into_response();
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r
        }
        Err(e) => oauth_err(StatusCode::INTERNAL_SERVER_ERROR, "server_error", &e.to_string()),
    }
}

// --- authorize ---------------------------------------------------------------------------------

/// `/oauth/authorize` for an agent: code + PKCE, bound to the gateway (`resource`); the consent page
/// until it is connected to this person.
pub fn authorize(st: &AppState, headers: &HeaderMap, q: &AuthQ) -> Response {
    let Some(agent) = q.client_id.as_deref().and_then(|c| st.agents.get(c)) else {
        return oidc::page_err(headers, "Unknown agent.", &t("page.agent_unknown_title", "This agent isn't known here", &[]), &t("page.agent_unknown_text", "OwnWing doesn't know the agent that sent you, or it went unused for a month. Connect it again from the agent.", &[]));
    };
    let Some(redirect) = q.redirect_uri.clone().filter(|r| agent.redirect_ok(r)) else {
        return oidc::page_err(headers, "That address isn't one of this agent's.", &t("page.redirect_title", "Can't go back to {app}", &[("app", agent.name.as_str().into())]), &t("page.agent_redirect_text", "The agent asked to send you back to an address it didn't register, so OwnWing stopped here.", &[]));
    };
    let iss = st.env.issuer.clone();
    let state = q.state.clone().unwrap_or_default();
    let back = |error: &str, desc: &str| -> Response {
        let mut pairs = vec![("error", error), ("error_description", desc)];
        if !state.is_empty() {
            pairs.push(("state", state.as_str()));
        }
        pairs.push(("iss", iss.as_str()));
        Redirect::to(&with_query(&redirect, &pairs)).into_response()
    };
    if q.response_type.as_deref() != Some("code") {
        return back("unsupported_response_type", "Only response_type=code.");
    }
    if !oidc::valid_state(&state) {
        return back("invalid_request", "state is required (8 to 256 URL-safe characters).");
    }
    if q.code_challenge_method.as_deref() != Some("S256") || !q.code_challenge.as_deref().is_some_and(oidc::valid_challenge) {
        return back("invalid_request", "PKCE is required: code_challenge with code_challenge_method=S256.");
    }
    if resource(st).is_none() {
        return back("invalid_target", "The MCP gateway is turned off.");
    }
    if !q.resource.as_deref().is_some_and(|r| resource_ok(st, r)) {
        return back("invalid_target", "resource must be the MCP gateway (RFC 8707).");
    }
    let prompt: Vec<&str> = q.prompt.as_deref().unwrap_or("").split(' ').filter(|p| !p.is_empty()).collect();
    let none = prompt.contains(&"none");
    let e = |v: &str| urlencoding::encode(v).into_owned();
    let Some((sess, user)) = api::session(st, headers) else {
        return if none { back("login_required", "Not signed in.") } else { Redirect::to(&format!("/signin?return={}", e(&q.again(None)))).into_response() };
    };
    if agent.sub.as_deref().is_some_and(|s| s != user.sub) {
        return back("access_denied", "This agent is connected to someone else.");
    }
    if agent.sub.is_none() || prompt.contains(&"consent") {
        if none {
            return back("consent_required", "Connect this agent first.");
        }
        return Redirect::to(&format!("/agent?client={}&return={}", e(&agent.client_id), e(&q.again(None)))).into_response();
    }
    let mut c = Code::new(&agent.client_id, &redirect, q.code_challenge.as_deref().unwrap_or(""), &user.sub, &agent.sid(), sess.auth_time, &sess.amr, None, agent.scopes());
    if is_code_page(&redirect) {
        c.exp_ms = now_ms() + CODE_PAGE_MS; // copied by hand
    }
    let code = st.oidc.issue_code(c);
    st.agents.touch(&agent.client_id);
    st.audit.log(Entry { event: "agent.signin", actor: Some(&user.sub), subject: None, ip: Some(&s::client_ip(headers)), detail: json!({ "agent": agent.client_id, "name": agent.name }) });
    Redirect::to(&with_query(&redirect, &[("code", &code), ("state", &state), ("iss", &st.env.issuer)])).into_response()
}

// --- token, revoke, introspect -----------------------------------------------------------------

/// Whether a token or revoke request comes from an agent (its `client_id`, or HTTP Basic naming it).
pub fn from_agent(headers: &HeaderMap, p: &HashMap<String, String>) -> bool {
    p.get("client_id").is_some_and(|c| is_agent(c)) || basic(headers).is_some_and(|(id, _)| is_agent(&id))
}

fn basic(headers: &HeaderMap) -> Option<(String, String)> {
    let b = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Basic ")?;
    let s = String::from_utf8(STANDARD.decode(b.trim()).ok()?).ok()?;
    let (id, secret) = s.split_once(':')?;
    Some((urlencoding::decode(id).ok()?.into_owned(), urlencoding::decode(secret).ok()?.into_owned()))
}

/// The agent calling, a public client: its id, and no secret.
fn the_agent(st: &AppState, headers: &HeaderMap, p: &HashMap<String, String>) -> Result<Agent, Response> {
    let basic = basic(headers);
    let id = match (&basic, p.get("client_id")) {
        (Some((a, _)), Some(b)) if a != b => return Err(oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "Two different client ids.")),
        (Some((a, _)), _) => a.clone(),
        (None, Some(b)) => b.clone(),
        (None, None) => return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "Send client_id.")),
    };
    if basic.is_some_and(|(_, s)| !s.is_empty()) || p.get("client_secret").is_some_and(|s| !s.is_empty()) {
        return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "An agent is a public client: PKCE, no secret."));
    }
    st.agents.get(&id).ok_or_else(|| oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "Unknown agent: register again."))
}

/// `/oauth/token` for an agent: `authorization_code` (PKCE) or `refresh_token` (rotating).
pub fn token(st: &AppState, headers: &HeaderMap, p: &HashMap<String, String>) -> Response {
    let agent = match the_agent(st, headers, p) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if resource(st).is_none() {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_target", "The MCP gateway is turned off.");
    }
    if p.get("resource").is_some_and(|r| !resource_ok(st, r)) {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_target", "resource must be the MCP gateway (RFC 8707).");
    }
    let bad = |d: &str| oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", d);
    let (sub, auth_time, amr, family, rt) = match p.get("grant_type").map(String::as_str) {
        Some("authorization_code") => {
            let Some(code) = p.get("code") else { return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "code is required.") };
            let (c, user) = match oidc::spend_code(st, headers, &agent.client_id, code, p.get("redirect_uri").map(String::as_str), p.get("code_verifier").map(String::as_str)) {
                Ok(x) => x,
                Err(why) => return bad(why),
            };
            let (f, rt) = match st.grants.create(&agent.client_id, &user.sub, &agent.sid(), c.auth_time, &c.amr, &agent.scopes(), REFRESH_IDLE_DAYS, REFRESH_MAX_DAYS) {
                Ok(x) => x,
                Err(e) => return oauth_err(StatusCode::INTERNAL_SERVER_ERROR, "server_error", &e.to_string()),
            };
            let (sub, at, amr) = (user.sub, c.auth_time, c.amr);
            let access = issue(st, &agent, &sub, at, &amr, &f.id);
            st.oidc.redeemed(code, Some(f.id.clone()), sha256_hex(&access));
            return answer(st, &agent, access, rt);
        }
        Some("refresh_token") => {
            let Some(rt) = p.get("refresh_token") else { return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "refresh_token is required.") };
            match st.grants.rotate(rt, &agent.client_id) {
                crate::grants::Rotate::Ok(f, next) => (f.sub.clone(), f.auth_time, f.amr.clone(), f.id.clone(), next),
                crate::grants::Rotate::Reuse(f) => {
                    end_tokens(st, &agent, "reuse");
                    st.audit.log(Entry { event: "token.reuse", actor: None, subject: Some(&f.sub), ip: Some(&s::client_ip(headers)), detail: json!({ "client": agent.client_id, "what": "refresh" }) });
                    return bad("This refresh token was already used. Connect the agent again.");
                }
                crate::grants::Rotate::Invalid => return bad("Unknown, expired or revoked refresh token."),
            }
        }
        _ => return oauth_err(StatusCode::BAD_REQUEST, "unsupported_grant_type", "grant_type is authorization_code or refresh_token."),
    };
    if !oidc::active(st, &sub).is_some_and(|u| oidc::session_alive(st, &agent.sid(), &u.sub)) {
        st.grants.revoke(&family, "disconnected");
        return bad("This agent is no longer connected.");
    }
    st.oidc.drop_family(&family);
    let access = issue(st, &agent, &sub, auth_time, &amr, &family);
    answer(st, &agent, access, rt)
}

/// The agent's access token: signed by OwnWing for the gateway (`aud` its address), so the gateway
/// can read it without a call; kept here too, so it is dead the moment the agent is disconnected
/// (introspection, the exchange and the apps list check that). Never an OwnWing token: no `amr`, a
/// lifetime past 300 s and `:` in its scope make every app's verifier refuse it.
fn issue(st: &AppState, agent: &Agent, sub: &str, auth_time: i64, amr: &str, family: &str) -> String {
    let now = now_s();
    let user = st.users.get(sub);
    let token = crate::token::sign_value(
        &st.key,
        &json!({
            "iss": st.env.issuer, "sub": sub, "aud": resource(st).unwrap_or_default(), "iat": now, "exp": now + ACCESS_SECONDS,
            "jti": random_b64(16), "client_id": agent.client_id, "scope": agent.scopes().join(" "),
            "act": { "sub": format!("agent:{}", agent.client_id), "name": agent.name },
            "name": user.as_ref().map(|u| u.name.clone()), "usr": user.as_ref().map(|u| u.username.clone()), "auth_time": auth_time,
        }),
    );
    st.oidc.keep_access(&token, oidc::Access {
        client: agent.client_id.clone(),
        sub: sub.into(),
        sid: agent.sid(),
        auth_time,
        amr: amr.into(),
        scope: agent.scopes(),
        exp_ms: now_ms() + ACCESS_SECONDS as u64 * 1000,
        family: Some(family.into()),
    });
    token
}

fn answer(st: &AppState, agent: &Agent, access: String, refresh: String) -> Response {
    st.agents.touch(&agent.client_id);
    oauth_ok(json!({ "access_token": access, "token_type": "Bearer", "expires_in": ACCESS_SECONDS, "refresh_token": refresh, "scope": agent.scopes().join(" ") }))
}

/// RFC 7009 for an agent: its refresh token (the family ends) or an access token. Always 200.
pub fn revoke_token(st: &AppState, headers: &HeaderMap, p: &HashMap<String, String>) -> Response {
    let agent = match the_agent(st, headers, p) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let tok = p.get("token").map(String::as_str).unwrap_or("");
    if let Some(f) = st.grants.family_of(tok).filter(|f| f.client == agent.client_id && f.revoked_at.is_none()) {
        st.grants.revoke(&f.id, "revoked");
        st.oidc.drop_family(&f.id);
    } else {
        st.oidc.drop_token(tok, &agent.client_id);
    }
    oauth_ok(json!({}))
}

/// The gateway, by its client secret (a confidential client), or an answer to send.
fn the_gateway(st: &AppState, headers: &HeaderMap, p: &HashMap<String, String>) -> Result<Application, Response> {
    let app = oidc::client(st, headers, p)?;
    if app.id != GATEWAY || app.secret_hash.is_none() {
        return Err(oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "Only the MCP gateway, with its client secret."));
    }
    Ok(app)
}

/// The live agent access token's record, its agent and its person.
fn live(st: &AppState, token: &str) -> Option<(oidc::Access, Agent, User)> {
    let acc = st.oidc.access(token).filter(|a| is_agent(&a.client))?;
    let agent = st.agents.get(&acc.client).filter(|a| a.sub.as_deref() == Some(acc.sub.as_str()))?;
    let user = oidc::active(st, &acc.sub)?;
    Some((acc, agent, user))
}

/// RFC 7662, for the gateway: is this agent's access token live, whose, which agent, what scopes
/// (the agent's grant now, so an edit counts at once).
async fn introspect(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let p = oidc::params(&headers, &body);
    if let Err(r) = the_gateway(&st, &headers, &p) {
        return r;
    }
    let Some((acc, agent, user)) = p.get("token").and_then(|t| live(&st, t)) else { return oauth_ok(json!({ "active": false })) };
    oauth_ok(json!({
        "active": true, "token_type": "Bearer", "client_id": agent.client_id, "sub": user.sub, "username": user.username, "name": user.name,
        "scope": agent.scopes().join(" "), "aud": resource(&st), "iss": st.env.issuer, "exp": acc.exp_ms / 1000, "auth_time": acc.auth_time,
        "act": { "sub": format!("agent:{}", agent.client_id), "name": agent.name },
    }))
}

/// Token exchange by the gateway (RFC 8693): the agent's access token → an OwnWing token for one app
/// (`audience`, or `ownwing-id` for OwnWing's own tools) with `act` and `access`.
pub fn exchange(st: &AppState, app: &Application, p: &HashMap<String, String>) -> Response {
    if app.secret_hash.is_none() {
        return oauth_err(StatusCode::UNAUTHORIZED, "invalid_client", "The gateway signs in with its client secret.");
    }
    if p.get("subject_token_type").map(String::as_str) != Some(oidc::TYPE_ACCESS) {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_request", "subject_token_type must be an access token.");
    }
    let Some((acc, agent, user)) = p.get("subject_token").and_then(|t| live(st, t)) else {
        return oauth_err(StatusCode::BAD_REQUEST, "invalid_grant", "Unknown or expired agent token, or the agent was disconnected.");
    };
    let Some(aud) = p.get("audience").map(String::as_str) else { return oauth_err(StatusCode::BAD_REQUEST, "invalid_target", "audience: the app.") };
    // the gateway names OwnWing itself `id` (its tools are `id_…`); its tokens' audience is `ownwing-id`
    let aud = if aud == ID_APP { crate::flows::OWNWING_ID_AUDIENCE } else { aud };
    let own = aud == crate::flows::OWNWING_ID_AUDIENCE;
    // `scope` (the agent's `<app>:read` / `<app>:write` words), when sent, may only narrow what it was given
    let wants_write = p.get("scope").is_none_or(|s| s.split(' ').any(|x| x == format!("{}:write", if own { ID_APP } else { aud }) || (own && x == SCOPE_ADMIN)));
    let (scopes, access) = if aud == crate::flows::OWNWING_ID_AUDIENCE {
        let admin = agent.admin && user.kind == Kind::Admin;
        (if admin { vec!["account".to_string(), "admin".into()] } else { vec!["account".to_string()] }, if admin { Access::Write } else { Access::Read })
    } else {
        let Some(access) = agent.apps.get(aud).copied() else {
            return oauth_err(StatusCode::FORBIDDEN, "access_denied", &format!("This agent wasn't given {aud}."));
        };
        match api::may_use(st, &user, aud) {
            Ok(s) => (s, access),
            Err(_) => return oauth_err(StatusCode::FORBIDDEN, "access_denied", &t("err.you_dont_have_this_app", "You don't have this app.", &[])),
        }
    };
    let access = if wants_write { access } else { Access::Read };
    st.agents.touch(&agent.client_id);
    oauth_ok(json!({
        "access_token": mint(st, &user, aud, &scopes, acc.auth_time, &agent, access),
        "issued_token_type": oidc::TYPE_JWT, "token_type": "N_A", "expires_in": EXCHANGE_SECONDS, "scope": scopes.join(" "),
    }))
}

/// An app's OwnWing token for what the agent does there: a device token (no nonce) with `act`.
fn mint(st: &AppState, user: &User, aud: &str, scopes: &[String], auth_time: i64, agent: &Agent, access: Access) -> String {
    let now = now_s();
    sign(
        &st.key,
        &Claims {
            iss: st.env.issuer.clone(),
            sub: user.sub.clone(),
            aud: aud.into(),
            iat: now,
            exp: now + EXCHANGE_SECONDS,
            jti: random_b64(16),
            auth_time,
            amr: vec!["device".into()],
            nonce: None,
            name: Some(user.name.clone()),
            usr: Some(user.username.clone()),
            kind: Some(user.kind.as_str().into()),
            scope: Some(scopes.join(" ")),
            theme: Some(user.theme().into()),
            locale: user.locale().map(Into::into),
            sid: Some(agent.sid()),
            acr: None,
            act: Some(Act { sub: format!("agent:{}", agent.client_id), name: Some(agent.name.clone()) }),
            access: Some(access.as_str().into()),
        },
    )
}

// --- consent -----------------------------------------------------------------------------------

#[derive(Deserialize)]
struct ConsentQ {
    client: Option<String>,
    /// the `redirect_uri` of the authorization request being approved
    redirect: Option<String>,
}

const NOT_ITS_ADDRESS: &str = "That address isn't one of this agent's.";

/// The apps this person may give an agent: the web apps they can open (core and extensions), with
/// their launcher tile.
fn grantable(st: &AppState, user: &User) -> Vec<Value> {
    api::apps_for(st, user)
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| {
            let id = a["id"].as_str()?.to_string();
            if st.env.seed.apps.iter().any(|s| s.extension && s.id == id && s.mcp.is_none()) || crate::users::core(&id).is_some_and(|c| !c.mcp) {
                return None; // an app without an MCP server has nothing to give an agent
            }
            let tile = st.apps.get(&id)?.launcher(&st.env.issuer, st.users.extension(&id));
            Some(json!({ "id": id, "name": a["name"], "detail": a["detail"], "icon": tile["icon"], "color": tile["color"] }))
        })
        .collect()
}

/// `GET /api/agents/consent?client=&redirect=`: the agent, where the request being approved sends
/// the code (`redirect`, exactly, and the agent's `host` and `loopback` from it), the apps they may
/// give it, whether they may give it OwnWing's administration, and what it has now (connected)
/// or not (pending).
async fn consent_info(State(st): St, headers: HeaderMap, Query(q): Query<ConsentQ>) -> Response {
    let Some((sess, user)) = api::session(&st, &headers) else { return signed_out() };
    let Some(a) = q.client.as_deref().and_then(|c| st.agents.get(c)) else { return err(StatusCode::NOT_FOUND, &t("err.no_such_agent", "No such agent.", &[])) };
    if a.sub.as_deref().is_some_and(|s| s != user.sub) {
        return err(StatusCode::FORBIDDEN, &t("err.agent_someone_elses", "This agent is connected to someone else's account. Connect it again from your own computer.", &[]));
    }
    let Some(redirect) = q.redirect.as_deref().filter(|r| a.redirect_ok(r)) else { return err(StatusCode::BAD_REQUEST, NOT_ITS_ADDRESS) };
    let mut agent = a.public();
    let (host, loopback) = place(redirect);
    agent["host"] = json!(host);
    agent["loopback"] = json!(loopback);
    agent["remote"] = json!(is_code_page(redirect));
    ok(json!({
        "agent": agent, "redirect": redirect, "software": a.software, "apps": grantable(&st, &user), "canAdmin": user.kind == Kind::Admin,
        "connected": a.sub.is_some(), "fresh": now_s() - sess.auth_time <= CONSENT_FRESH_S,
    }))
}

/// `{apps:{<id>:"read"|"write"}, admin}` checked against what this person may give.
fn parse_grant(st: &AppState, user: &User, b: &Value) -> Result<(BTreeMap<String, Access>, bool), Response> {
    let mine: Vec<String> = grantable(st, user).iter().filter_map(|a| a["id"].as_str().map(str::to_string)).collect();
    let mut apps = BTreeMap::new();
    for (app, access) in b.get("apps").and_then(Value::as_object).into_iter().flatten() {
        let Some(access) = access.as_str().and_then(Access::parse) else { return Err(err(StatusCode::BAD_REQUEST, "Each app is \"read\" or \"write\".")) };
        if !mine.contains(app) {
            return Err(err(StatusCode::BAD_REQUEST, &t("err.app_password_app_not_yours", "You don't have {app}.", &[("app", app.as_str().into())])));
        }
        apps.insert(app.clone(), access);
    }
    let admin = b.get("admin").and_then(Value::as_bool).unwrap_or(false);
    if admin && user.kind != Kind::Admin {
        return Err(err(StatusCode::FORBIDDEN, &t("err.admins_only", "Only an admin can do this.", &[])));
    }
    Ok((apps, admin))
}

/// `POST /api/agents/consent`: `{client, redirectUri, apps, admin}` connects it to them (a sign-in in
/// the last five minutes: a step-up), bound to the redirect address of the request they approved;
/// `{client, deny:true, redirectUri, state}` answers where to send the browser.
async fn consent_give(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let Some((sess, user)) = api::session(&st, &headers) else { return signed_out() };
    let b = body_json(&body);
    let Some(a) = b.get("client").and_then(Value::as_str).and_then(|c| st.agents.get(c)) else { return err(StatusCode::NOT_FOUND, &t("err.no_such_agent", "No such agent.", &[])) };
    let ip = s::client_ip(&headers);
    if b.get("deny").and_then(Value::as_bool) == Some(true) {
        let Some(uri) = b.get("redirectUri").and_then(Value::as_str).filter(|u| a.redirect_ok(u)) else { return err(StatusCode::BAD_REQUEST, NOT_ITS_ADDRESS) };
        let mut pairs = vec![("error", "access_denied"), ("error_description", "The person didn't connect this agent.")];
        let state = b.get("state").and_then(Value::as_str).filter(|s| oidc::valid_state(s)).unwrap_or("");
        if !state.is_empty() {
            pairs.push(("state", state));
        }
        pairs.push(("iss", st.env.issuer.as_str()));
        st.audit.log(Entry { event: "agent.deny", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "agent": a.client_id, "name": a.name }) });
        return ok(json!({ "redirect": with_query(uri, &pairs) }));
    }
    let Some(redirect) = b.get("redirectUri").and_then(Value::as_str).filter(|u| a.redirect_ok(u)) else { return err(StatusCode::BAD_REQUEST, NOT_ITS_ADDRESS) };
    if now_s() - sess.auth_time > CONSENT_FRESH_S {
        return not_fresh();
    }
    let (apps, admin) = match parse_grant(&st, &user, &b) {
        Ok(x) => x,
        Err(r) => return r,
    };
    match st.agents.grant(&a.client_id, &user.sub, apps, admin, Some(redirect)) {
        Ok(a) => {
            st.audit.log(Entry { event: "agent.connect", actor: Some(&user.sub), subject: None, ip: Some(&ip), detail: json!({ "agent": a.client_id, "name": a.name, "scopes": a.scopes() }) });
            crate::notifications::agent_connected(&st, &user, &a.name);
            ok(json!({ "agent": a.public() }))
        }
        Err(e) => err(StatusCode::FORBIDDEN, &e.to_string()),
    }
}

// --- connected agents (account) ----------------------------------------------------------------

/// `GET /api/account/agents`: `{agents:[…], apps:[{id,name,…}], canAdmin}`; a browser or the phone.
async fn list(State(st): St, headers: HeaderMap) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    ok(json!({ "agents": st.agents.list(&c.user.sub).iter().map(Agent::public).collect::<Vec<_>>(), "apps": grantable(&st, &c.user), "canAdmin": c.user.kind == Kind::Admin }))
}

/// `PATCH /api/account/agents/<id> {apps, admin}` with a fresh check (a recent sign-in, the phone's
/// step-up): what it may do from now on (its next exchange already).
async fn edit(State(st): St, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    if !c.fresh {
        return not_fresh();
    }
    if !st.agents.get(&id).is_some_and(|a| a.sub.as_deref() == Some(c.user.sub.as_str())) {
        return err(StatusCode::NOT_FOUND, &t("err.no_such_agent", "No such agent.", &[]));
    }
    let (apps, admin) = match parse_grant(&st, &c.user, &body_json(&body)) {
        Ok(x) => x,
        Err(r) => return r,
    };
    match st.agents.grant(&id, &c.user.sub, apps, admin, None) {
        Ok(a) => {
            st.audit.log(Entry { event: "agent.edit", actor: Some(&c.user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "agent": a.client_id, "name": a.name, "scopes": a.scopes() }) });
            ok(json!({ "agent": a.public() }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `DELETE /api/account/agents/<id>`: disconnected; its tokens end now.
async fn disconnect(State(st): St, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let Some(c) = caller(&st, &headers) else { return signed_out() };
    let gone = st.agents.remove_where(|a| a.client_id == id && a.sub.as_deref() == Some(c.user.sub.as_str()));
    let Some(a) = gone.first() else { return err(StatusCode::NOT_FOUND, &t("err.no_such_agent", "No such agent.", &[])) };
    end_tokens(&st, a, "revoked");
    st.audit.log(Entry { event: "agent.revoke", actor: Some(&c.user.sub), subject: None, ip: Some(&s::client_ip(&headers)), detail: json!({ "agent": a.client_id, "name": a.name }) });
    ok(json!({}))
}

// --- the gateway's registry (internal) ---------------------------------------------------------

/// `GET /internal/mcp/apps`, `Authorization: Bearer <the agent's access token>`, on the stack's
/// network only: `{apps:[{id, name, core, mcp}]}`, the apps this person may use and this agent was
/// given, in the registry's order, each with its own MCP endpoint on the stack's network (a core
/// app's service, `<its events address>/mcp`, while `CoreApp::mcp` says it has one; an extension's, `http://<its service><mcp.path>`); then OwnWing itself (`id`) for an agent with
/// `id:admin`. An extension appears while its manifest has `mcp`.
async fn mcp_apps(State(st): St, ext: axum::http::Extensions, headers: HeaderMap) -> Response {
    if crate::session::from_outside(&ext) {
        return j(StatusCode::NOT_FOUND, json!({ "error": "not_found" }));
    }
    let Some((_, agent, user)) = oidc::bearer(&headers).and_then(|t| live(&st, t)) else { return j(StatusCode::UNAUTHORIZED, json!({ "ok": false, "error": "invalid_token" })) };
    let mut apps: Vec<Value> = st
        .apps
        .all()
        .into_iter()
        .filter(|a| a.enabled && agent.apps.contains_key(&a.id) && api::may_use(&st, &user, &a.id).is_ok())
        .filter_map(|a| {
            let core_app = crate::users::core(&a.id);
            let core = core_app.is_some();
            // a core app's service answers at `/mcp` (when it has an MCP server: `CoreApp::mcp`); an
            // extension's address is what its manifest's `mcp` says (read from the manifests now, so a
            // removed extension is gone from here at once)
            let mcp = match core_app {
                Some(c) => c.mcp.then(|| a.events_url.as_deref().and_then(crate::applications::origin).map(|o| format!("{o}/mcp"))).flatten(),
                None => st.env.seed.apps.iter().find(|s| s.extension && s.id == a.id).and_then(|s| s.mcp.clone()),
            }?;
            Some(json!({ "id": a.id, "name": a.name, "core": core, "mcp": mcp }))
        })
        .collect();
    if agent.admin && user.kind == Kind::Admin {
        apps.push(json!({ "id": ID_APP, "name": "OwnWing", "core": true, "mcp": format!("{}/mcp", st.env.seed.internal) }));
    }
    st.agents.touch(&agent.client_id);
    ok(json!({ "apps": apps }))
}

// --- the apps' audit entries (internal) --------------------------------------------------------

/// `POST /internal/mcp/audit {sub, agent, app, tool, targets[], result}` on the stack's network
/// only (404 through the proxy). An app sends `Authorization: Bearer <the agent's OwnWing token it
/// was called with>` (who, which agent and which app come from the token); the gateway sends its
/// client id and secret (HTTP Basic) and names them. 200 `{ok:true}`.
async fn audit(State(st): St, ext: axum::http::Extensions, headers: HeaderMap, body: Bytes) -> Response {
    if crate::session::from_outside(&ext) {
        return j(StatusCode::NOT_FOUND, json!({ "error": "not_found" }));
    }
    let b = body_json(&body);
    let text = |k: &str, max: usize| b.get(k).and_then(Value::as_str).map(|v| v.chars().filter(|c| !c.is_control()).take(max).collect::<String>()).filter(|v| !v.is_empty());
    let named_agent = text("agent", 80).map(|a| a.strip_prefix("agent:").unwrap_or(&a).to_string());
    let (sub, agent_id, app) = if let Some((_, agent, user)) = oidc::bearer(&headers).and_then(|tok| live(&st, tok)) {
        // the gateway, with the agent's access token: who and which agent from it, the app named
        let Some(app) = text("app", 40) else { return j(StatusCode::BAD_REQUEST, json!({ "error": "app is required" })) };
        if named_agent.as_ref().is_some_and(|n| *n != agent.client_id) || text("sub", 20).is_some_and(|s| s != user.sub) {
            return j(StatusCode::BAD_REQUEST, json!({ "error": "the token names another agent or person" }));
        }
        (user.sub, agent.client_id, app)
    } else if let Some(tok) = oidc::bearer(&headers) {
        let Some(c) = crate::token::claims_of(&st.key.verifying_key(), tok, &st.env.issuer).filter(|c| c.exp + AUDIT_LATE_S > now_s()) else {
            return j(StatusCode::UNAUTHORIZED, json!({ "error": "invalid_token" }));
        };
        let Some(agent) = c.act.as_ref().and_then(|a| a.sub.strip_prefix("agent:")).map(str::to_string) else { return j(StatusCode::BAD_REQUEST, json!({ "error": "not an agent's token" })) };
        if named_agent.as_ref().is_some_and(|n| *n != agent) || text("sub", 20).is_some_and(|s| s != c.sub) {
            return j(StatusCode::BAD_REQUEST, json!({ "error": "the token names another agent or person" }));
        }
        (c.sub, agent, c.aud)
    } else {
        let p: HashMap<String, String> = HashMap::new();
        if let Err(r) = the_gateway(&st, &headers, &p) {
            return r;
        }
        let (Some(sub), Some(agent), Some(app)) = (text("sub", 20), named_agent, text("app", 40)) else { return j(StatusCode::BAD_REQUEST, json!({ "error": "sub, agent and app are required" })) };
        (sub, agent, app)
    };
    let Some(agent) = st.agents.get(&agent_id).filter(|a| a.sub.as_deref() == Some(sub.as_str())) else { return j(StatusCode::NOT_FOUND, json!({ "error": "no such agent" })) };
    let tool = text("tool", 80).unwrap_or_else(|| "?".into());
    let result = text("result", 40).unwrap_or_else(|| "ok".into());
    let targets: Vec<String> = b.get("targets").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).take(20).map(|x| x.chars().filter(|c| !c.is_control()).take(200).collect()).collect();
    st.audit.log(Entry { event: "agent.call", actor: Some(&sub), subject: None, ip: None, detail: json!({ "agent": agent.client_id, "name": agent.name, "app": app, "tool": tool, "targets": targets, "result": result }) });
    st.agents.record(&agent.client_id, LastAction { at: now_ms(), app, tool, targets, result });
    j(StatusCode::OK, json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_an_agent_may_register() {
        for good in [
            "http://127.0.0.1:33418/callback",
            "http://localhost:8080/cb",
            "http://127.0.0.1/callback",
            "http://[::1]:9000/cb",
            "com.example.agent:/callback",
            "com.googleusercontent.apps.123-abc:/oauth",
            "cursor://anysphere.cursor-mcp/oauth/callback",
        ] {
            assert!(valid_redirect(good), "{good}");
        }
        for bad in [
            "https://evil.example.com/cb",
            "http://evil.example.com/cb",
            "http://127.0.0.1.evil.test/cb",
            "http://localhost:80a/cb",
            "javascript:alert(1)",
            "data:text/html,x",
            "http://127.0.0.1:1/cb#x",
            "",
            "x:",
            "ws://localhost/cb",
            // a scheme a browser answers carries the code to any site: only reverse domain names
            "microsoft-edge:https://evil.example/cb",
            "googlechrome://evil.example/cb",
            "x-safari-https://evil.example/cb",
            "firefox:https://evil.example/cb",
            "com..example:/cb",
            ".example:/cb",
            "Com.Example:/cb",
        ] {
            assert!(!valid_redirect(bad), "{bad}");
        }
    }

    #[test]
    fn loopback_on_any_port_everything_else_exact() {
        let a = Agent { client_id: "ag_x".into(), name: "A".into(), redirect_uris: vec!["http://127.0.0.1:33418/callback".into(), "com.example.agent:/cb".into()], client_uri: None, software: None, created_at: 0, sub: None, apps: BTreeMap::new(), admin: false, connected_at: None, last_used_at: None, last_action: None };
        assert!(a.redirect_ok("http://127.0.0.1:51000/callback"));
        assert!(a.redirect_ok("http://127.0.0.1/callback"));
        assert!(!a.redirect_ok("http://localhost:51000/callback"), "another host");
        assert!(!a.redirect_ok("http://127.0.0.1:51000/other"));
        assert!(a.redirect_ok("com.example.agent:/cb"));
        assert!(!a.redirect_ok("com.example.agent:/cb2"));
        assert_eq!((a.host().as_str(), a.loopback()), ("127.0.0.1", true));
    }

    #[test]
    fn scopes_name_each_app_then_admin() {
        let mut apps = BTreeMap::new();
        apps.insert("photos".to_string(), Access::Read);
        apps.insert("files".to_string(), Access::Write);
        let a = Agent { client_id: "ag_x".into(), name: "A".into(), redirect_uris: vec!["cursor://x/cb".into()], client_uri: None, software: None, created_at: 0, sub: None, apps, admin: true, connected_at: None, last_used_at: None, last_action: None };
        assert_eq!(a.scopes(), ["mcp", "files:write", "photos:read", "id:admin"]);
        assert_eq!(a.host(), "cursor:");
    }
}

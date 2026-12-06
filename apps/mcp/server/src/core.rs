//! The gateway's shared state: which apps an agent reaches, a token and an MCP client session per
//! (agent, app), the agent's open sessions (to tell them what changed) and the subscriptions
//! relayed from the apps.
use crate::auth::{Agent, now};
use crate::config::Config;
use crate::id::{AppEntry, AppToken, AuditEntry, Id};
use crate::limits::Rate;
use anyhow::{Context, Result};
use rmcp::model::{ClientConfig, ProtocolVersion, ResourceUpdatedNotificationParam, SubscribeRequestParams, UnsubscribeRequestParams};
use rmcp::service::{NotificationContext, Peer, RunningService, ServiceError};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{ClientHandler, ErrorData, RoleClient, RoleServer, ServiceExt};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

/// An app this agent may reach: its id, and where and with which scopes the gateway talks to it.
#[derive(Clone, Debug)]
pub struct Granted {
    pub id: String,
    pub name: String,
    pub core: bool,
    pub mcp: String,
    pub scope: String,
}

/// Why a call to an app did not give an answer.
#[derive(Debug)]
pub enum Fail {
    /// the app is down, or OwnWing ID refused it a token
    Unavailable(String),
    Timeout,
    /// the app answered with an MCP error: its own words
    App(ErrorData),
}

impl Fail {
    /// The stable code an agent can branch on, and the message it reads.
    pub fn code(&self) -> (&'static str, String) {
        match self {
            Fail::Unavailable(m) => ("app_unavailable", m.clone()),
            Fail::Timeout => ("timeout", "The app did not answer in time.".to_string()),
            Fail::App(e) => ("app_error", e.message.to_string()),
        }
    }
}

pub struct Conn {
    pub svc: RunningService<RoleClient, Relay>,
    pub exp: i64,
    pub subscribed: Mutex<HashSet<String>>,
}

type Slot = Arc<tokio::sync::Mutex<Option<Arc<Conn>>>>;

pub struct Core {
    pub cfg: Config,
    pub id: Arc<dyn Id>,
    me: Weak<Core>,
    tokens: Mutex<HashMap<(String, String), AppToken>>,
    conns: Mutex<HashMap<(String, String), Slot>>,
    registry: Mutex<HashMap<String, (Instant, Vec<AppEntry>)>>,
    live: Mutex<HashMap<String, (Instant, Option<Vec<String>>)>>,
    peers: Mutex<HashMap<String, Vec<Peer<RoleServer>>>>,
    subs: Mutex<HashMap<(String, String), Vec<Peer<RoleServer>>>>,
    down: Mutex<HashSet<(String, String)>>,
    pub rate: Rate,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Core {
    pub fn new(cfg: Config, id: Arc<dyn Id>) -> Arc<Core> {
        Arc::new_cyclic(|me| Core {
            rate: Rate::new(cfg.rate_per_minute),
            cfg,
            id,
            me: me.clone(),
            tokens: Mutex::new(HashMap::new()),
            conns: Mutex::new(HashMap::new()),
            registry: Mutex::new(HashMap::new()),
            live: Mutex::new(HashMap::new()),
            peers: Mutex::new(HashMap::new()),
            subs: Mutex::new(HashMap::new()),
            down: Mutex::new(HashSet::new()),
        })
    }

    // ------------------------------------------------------------------ is the agent still connected

    /// The agent with the scopes OwnWing ID gives it now, or `None` when it was disconnected
    /// (kept a few seconds). `Err`: OwnWing ID did not answer; the call is refused.
    pub async fn live(&self, mut agent: Agent) -> Result<Option<Agent>> {
        let cached = lock(&self.live).get(&agent.token).filter(|(at, _)| at.elapsed() < self.cfg.registry_ttl).map(|(_, s)| s.clone());
        let scopes = match cached {
            Some(s) => s,
            None => {
                let s = self.id.introspect(&agent).await?;
                let mut l = lock(&self.live);
                l.retain(|_, (at, _)| at.elapsed() < std::time::Duration::from_secs(60));
                l.insert(agent.token.clone(), (Instant::now(), s.clone()));
                s
            }
        };
        Ok(scopes.map(|s| {
            agent.scopes = s;
            agent
        }))
    }

    // ------------------------------------------------------------------ which apps

    /// Every app of the registry this person has (kept a few seconds; the last answer stands in
    /// when OwnWing ID does not answer).
    pub async fn registry(&self, agent: &Agent) -> Vec<AppEntry> {
        let key = agent.key();
        if let Some((at, apps)) = lock(&self.registry).get(&key).filter(|(at, _)| at.elapsed() < self.cfg.registry_ttl) {
            let _ = at;
            return apps.clone();
        }
        match self.id.apps(agent).await {
            Ok(apps) => {
                lock(&self.registry).insert(key, (Instant::now(), apps.clone()));
                apps
            }
            Err(e) => {
                tracing::warn!(error = %e, "the applications list is not available");
                lock(&self.registry).get(&key).map(|(_, a)| a.clone()).unwrap_or_default()
            }
        }
    }

    /// The apps this agent may use: in the registry, with an MCP address, and a `<app>:read` or
    /// `<app>:write` (or, for OwnWing ID, `id:admin`) in its token.
    pub async fn granted(&self, agent: &Agent) -> Vec<Granted> {
        self.registry(agent)
            .await
            .into_iter()
            .filter_map(|a| {
                let scopes = agent.app_scopes(&a.id);
                let mcp = a.mcp?;
                if scopes.is_empty() {
                    return None;
                }
                Some(Granted { name: if a.name.is_empty() { a.id.clone() } else { a.name }, id: a.id, core: a.core, mcp, scope: scopes.join(" ") })
            })
            .collect()
    }

    pub async fn granted_app(&self, agent: &Agent, app: &str) -> Option<Granted> {
        self.granted(agent).await.into_iter().find(|g| g.id == app)
    }

    // ------------------------------------------------------------------ sessions with the apps

    async fn app_token(&self, agent: &Agent, g: &Granted) -> Result<AppToken> {
        let k = (agent.key(), g.id.clone());
        if let Some(t) = lock(&self.tokens).get(&k).filter(|t| t.exp - now() > 30) {
            return Ok(t.clone());
        }
        let t = self.id.exchange(agent, &g.id, &g.scope).await?;
        lock(&self.tokens).insert(k, t.clone());
        Ok(t)
    }

    async fn connect(&self, agent: &Agent, g: &Granted) -> Result<Conn> {
        let t = self.app_token(agent, g).await?;
        let cfg = StreamableHttpClientTransportConfig::with_uri(g.mcp.clone()).auth_header(t.token.clone());
        let relay = Relay { core: self.me.clone(), agent: agent.key(), app: g.id.clone() };
        let svc = tokio::time::timeout(self.cfg.timeout, relay.serve(StreamableHttpClientTransport::from_config(cfg)))
            .await
            .map_err(|_| anyhow::anyhow!("{} did not answer in time", g.id))?
            .with_context(|| format!("{} did not accept the connection", g.id))?;
        Ok(Conn { svc, exp: t.exp, subscribed: Mutex::new(HashSet::new()) })
    }

    /// The live session with an app, opened (and its token exchanged) when there is none, or when
    /// its token is about to run out; its subscriptions go with it.
    pub async fn conn(&self, agent: &Agent, g: &Granted) -> Result<Arc<Conn>> {
        let key = (agent.key(), g.id.clone());
        let slot = lock(&self.conns).entry(key.clone()).or_default().clone();
        let mut s = slot.lock().await;
        if let Some(c) = s.as_ref().filter(|c| c.exp - now() > 20 && !c.svc.is_closed()) {
            return Ok(c.clone());
        }
        let old = s.take();
        let fresh = match self.connect(agent, g).await {
            Ok(c) => Arc::new(c),
            Err(e) => {
                drop(s);
                self.mark_down(agent, &g.id, &format!("{e:#}")).await;
                return Err(e);
            }
        };
        if let Some(old) = old {
            let uris: Vec<String> = lock(&old.subscribed).iter().cloned().collect();
            for u in uris {
                #[allow(deprecated)]
                if fresh.svc.subscribe(SubscribeRequestParams::new(u.clone())).await.is_ok() {
                    lock(&fresh.subscribed).insert(u);
                }
            }
        }
        *s = Some(fresh.clone());
        drop(s);
        if lock(&self.down).remove(&key) {
            tracing::info!(app = %g.id, "app is back");
            self.list_changed(&agent.key()).await;
        }
        Ok(fresh)
    }

    /// An app that doesn't answer drops out: a log line, its session closed, and the agent told
    /// its lists changed.
    pub async fn mark_down(&self, agent: &Agent, app: &str, why: &str) {
        let key = (agent.key(), app.to_string());
        let slot = lock(&self.conns).get(&key).cloned();
        if let Some(slot) = slot {
            slot.lock().await.take();
        }
        let first = lock(&self.down).insert(key);
        tracing::warn!(app, error = why, "app is down: its tools leave the list");
        if first {
            self.list_changed(&agent.key()).await;
        }
    }

    /// Runs `f` on the session with an app, with the call timeout; a broken session drops the app.
    pub async fn on_app<T, F, Fut>(&self, agent: &Agent, g: &Granted, f: F) -> Result<T, Fail>
    where
        F: FnOnce(Arc<Conn>) -> Fut,
        Fut: Future<Output = Result<T, ServiceError>>,
    {
        let c = self.conn(agent, g).await.map_err(|e| Fail::Unavailable(format!("{} is not available: {e:#}", g.id)))?;
        match tokio::time::timeout(self.cfg.timeout, f(c)).await {
            Err(_) => Err(Fail::Timeout),
            Ok(Ok(v)) => Ok(v),
            Ok(Err(ServiceError::McpError(e))) => Err(Fail::App(e)),
            Ok(Err(ServiceError::Timeout { .. })) => Err(Fail::Timeout),
            Ok(Err(e)) => {
                self.mark_down(agent, &g.id, &e.to_string()).await;
                Err(Fail::Unavailable(format!("{} stopped answering: {e}", g.id)))
            }
        }
    }

    // ------------------------------------------------------------------ the agent's sessions

    /// Remembers an open session of this agent, to notify it.
    pub fn register(&self, agent_key: &str, peer: Peer<RoleServer>) {
        let mut p = lock(&self.peers);
        let v = p.entry(agent_key.to_string()).or_default();
        v.retain(|x| !x.is_transport_closed());
        v.push(peer);
        let extra = v.len().saturating_sub(16);
        v.drain(..extra);
    }

    fn peers_of(&self, agent_key: &str) -> Vec<Peer<RoleServer>> {
        let mut p = lock(&self.peers);
        let v = p.entry(agent_key.to_string()).or_default();
        v.retain(|x| !x.is_transport_closed());
        v.clone()
    }

    /// `tools/list_changed` (and prompts, resources) to every open session of this agent.
    pub async fn list_changed(&self, agent_key: &str) {
        for p in self.peers_of(agent_key) {
            tokio::spawn(async move {
                let _ = p.notify_tool_list_changed().await;
                let _ = p.notify_prompt_list_changed().await;
                let _ = p.notify_resource_list_changed().await;
            });
        }
    }

    pub fn subscribe_peer(&self, agent_key: &str, uri: &str, peer: Peer<RoleServer>) {
        lock(&self.subs).entry((agent_key.to_string(), uri.to_string())).or_default().push(peer);
    }

    pub fn unsubscribe_peers(&self, agent_key: &str, uri: &str) {
        lock(&self.subs).remove(&(agent_key.to_string(), uri.to_string()));
    }

    #[allow(deprecated)]
    pub async fn subscribe(&self, agent: &Agent, g: &Granted, uri: &str, peer: Peer<RoleServer>) -> Result<(), Fail> {
        let u = uri.to_string();
        self.on_app(agent, g, |c| async move {
            c.svc.subscribe(SubscribeRequestParams::new(u.clone())).await?;
            lock(&c.subscribed).insert(u);
            Ok(())
        })
        .await?;
        self.subscribe_peer(&agent.key(), uri, peer);
        Ok(())
    }

    #[allow(deprecated)]
    pub async fn unsubscribe(&self, agent: &Agent, g: &Granted, uri: &str) -> Result<(), Fail> {
        let u = uri.to_string();
        self.on_app(agent, g, |c| async move {
            lock(&c.subscribed).remove(&u);
            c.svc.unsubscribe(UnsubscribeRequestParams::new(u)).await
        })
        .await?;
        self.unsubscribe_peers(&agent.key(), uri);
        Ok(())
    }

    // ------------------------------------------------------------------ audit

    pub async fn audit(&self, agent: &Agent, app: &str, tool: &str, targets: Vec<String>, result: &str) {
        let a = AuditEntry { sub: agent.sub.clone(), agent: agent.client_id.clone(), app: app.to_string(), tool: tool.to_string(), targets, result: result.to_string() };
        self.id.audit(agent, &a).await;
    }
}

/// The ids a call touches, for the audit entry: string or number values of `id`, `uri`, `*_id`,
/// and the items of `ids` / `*_ids`.
pub fn targets(args: &Option<serde_json::Map<String, serde_json::Value>>) -> Vec<String> {
    use serde_json::Value;
    let mut out = vec![];
    let one = |v: &Value, out: &mut Vec<String>| match v {
        Value::String(s) => out.push(s.chars().take(200).collect()),
        Value::Number(n) => out.push(n.to_string()),
        _ => {}
    };
    for (k, v) in args.iter().flatten() {
        if k == "id" || k == "uri" || k == "path" || k.ends_with("_id") {
            one(v, &mut out);
        } else if (k == "ids" || k.ends_with("_ids")) && let Value::Array(a) = v {
            a.iter().for_each(|x| one(x, &mut out));
        }
    }
    out.truncate(100);
    out
}

/// The client half of an app's session: tells the agent's sessions what the app says changed.
pub struct Relay {
    core: Weak<Core>,
    agent: String,
    app: String,
}

impl ClientHandler for Relay {
    // subscriptions need a session: the handshake lifecycle
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
    }

    async fn on_resource_updated(&self, params: ResourceUpdatedNotificationParam, _ctx: NotificationContext<RoleClient>) {
        let Some(core) = self.core.upgrade() else { return };
        let peers: Vec<_> = lock(&core.subs).get(&(self.agent.clone(), params.uri.clone())).cloned().unwrap_or_default();
        for p in peers {
            let _ = p.notify_resource_updated(params.clone()).await;
        }
    }

    async fn on_tool_list_changed(&self, _ctx: NotificationContext<RoleClient>) {
        if let Some(core) = self.core.upgrade() {
            tracing::info!(app = %self.app, "app's tools changed");
            core.list_changed(&self.agent).await;
        }
    }

    async fn on_prompt_list_changed(&self, _ctx: NotificationContext<RoleClient>) {
        if let Some(core) = self.core.upgrade() {
            core.list_changed(&self.agent).await;
        }
    }

    async fn on_resource_list_changed(&self, _ctx: NotificationContext<RoleClient>) {
        if let Some(core) = self.core.upgrade() {
            core.list_changed(&self.agent).await;
        }
    }
}

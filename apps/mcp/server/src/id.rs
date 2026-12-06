//! What the gateway asks of OwnWing ID, server to server on the stack's network: the apps an agent
//! may reach (the applications registry), a token for one app (token exchange, RFC 8693) and the
//! audit entry of each routed call. A trait so tests put a fake OwnWing ID behind it.
use crate::auth::Agent;
use crate::config::Config;
use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One application of the registry, as `GET <registry_url>` lists it for this agent's person.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct AppEntry {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub core: bool,
    /// the app's own MCP endpoint on the stack's network (`http://<service>[:port]/mcp`): core
    /// apps by service name, an extension's from its manifest (`service` + `mcp`). Absent: the
    /// app has no MCP server and is left out.
    #[serde(default)]
    pub mcp: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AppToken {
    pub token: String,
    /// unix seconds
    pub exp: i64,
}

/// `{sub, agent, app, tool, targets[], result}`
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AuditEntry {
    pub sub: String,
    pub agent: String,
    pub app: String,
    pub tool: String,
    pub targets: Vec<String>,
    pub result: String,
}

#[async_trait]
pub trait Id: Send + Sync {
    async fn apps(&self, agent: &Agent) -> Result<Vec<AppEntry>>;
    /// `scope` is the space-separated `<app>:read|write` words.
    async fn exchange(&self, agent: &Agent, app: &str, scope: &str) -> Result<AppToken>;
    async fn audit(&self, agent: &Agent, entry: &AuditEntry);
    /// The agent's grant as OwnWing ID has it now: its scopes, or `None` when the token is dead
    /// (the agent was disconnected).
    async fn introspect(&self, agent: &Agent) -> Result<Option<Vec<String>>>;
}

pub struct HttpId {
    http: reqwest::Client,
    cfg: Config,
}

impl HttpId {
    pub fn new(cfg: Config) -> Self {
        HttpId { http: reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build().unwrap_or_default(), cfg }
    }
}

impl HttpId {
    /// The gateway's client credentials: HTTP Basic `<client id>:<secret>`.
    fn client_auth(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        r.basic_auth(&self.cfg.client_id, self.cfg.client_secret.as_deref())
    }
}

#[async_trait]
impl Id for HttpId {
    async fn introspect(&self, agent: &Agent) -> Result<Option<Vec<String>>> {
        let r = self.client_auth(self.http.post(&self.cfg.introspect_url)).form(&[("token", agent.token.as_str())]).send().await.context("OwnWing ID did not answer")?;
        if !r.status().is_success() {
            bail!("OwnWing ID refused the introspection ({})", r.status());
        }
        let v: Value = r.json().await?;
        if v.get("active").and_then(Value::as_bool) != Some(true) {
            return Ok(None);
        }
        Ok(Some(v.get("scope").and_then(Value::as_str).unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect()))
    }

    async fn apps(&self, agent: &Agent) -> Result<Vec<AppEntry>> {
        let r = self.http.get(&self.cfg.registry_url).bearer_auth(&agent.token).send().await.context("OwnWing ID did not answer")?;
        if !r.status().is_success() {
            bail!("OwnWing ID refused the applications list ({})", r.status());
        }
        let v: Value = r.json().await?;
        let apps = v.pointer("/data/apps").or_else(|| v.get("apps")).cloned().unwrap_or(json!([]));
        Ok(serde_json::from_value(apps)?)
    }

    async fn exchange(&self, agent: &Agent, app: &str, scope: &str) -> Result<AppToken> {
        // OwnWing ID's own tools are the audience `ownwing-id`
        let audience = if app == "id" { "ownwing-id" } else { app };
        let form = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:token-exchange"),
            ("subject_token", agent.token.as_str()),
            ("subject_token_type", "urn:ietf:params:oauth:token-type:access_token"),
            ("audience", audience),
            ("scope", scope),
        ];
        let r = self.client_auth(self.http.post(&self.cfg.token_url)).form(&form).send().await.context("OwnWing ID did not answer")?;
        let status = r.status();
        let v: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            bail!("OwnWing ID refused a token for {app} ({status}: {})", v.get("error_description").and_then(Value::as_str).unwrap_or("no reason given"));
        }
        let token = v.get("access_token").and_then(Value::as_str).context("the token exchange answered no access_token")?.to_string();
        let ttl = v.get("expires_in").and_then(Value::as_i64).unwrap_or(300);
        Ok(AppToken { token, exp: crate::auth::now() + ttl })
    }

    async fn audit(&self, agent: &Agent, entry: &AuditEntry) {
        match self.http.post(&self.cfg.audit_url).bearer_auth(&agent.token).json(entry).send().await {
            Ok(r) if r.status().is_success() => {}
            Ok(r) => tracing::warn!(status = %r.status(), app = %entry.app, tool = %entry.tool, "audit entry refused"),
            Err(e) => tracing::warn!(error = %e, app = %entry.app, tool = %entry.tool, "audit entry not sent"),
        }
    }
}

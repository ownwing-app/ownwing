//! The gateway's configuration, read from the environment (`.env.example`, `docs/configuration.md`).
use ed25519_dalek::VerifyingKey;
use std::time::Duration;

#[derive(Clone)]
pub struct Config {
    pub bind: String,
    /// The gateway's public address, `https://mcp.<domain>[:port]`: the `aud` of an agent's token
    /// and the `resource` of its metadata.
    pub public_url: String,
    /// OwnWing ID's public address: the `iss` of tokens, named as the authorization server.
    pub issuer: String,
    /// OwnWing ID's public key; without it every call is refused (fail closed).
    pub key: Option<VerifyingKey>,
    /// `POST` here: the token exchange (`OWNWING_ID_TOKEN_URL`).
    pub token_url: String,
    /// `GET` here with the agent's token: the apps it may reach, each with its internal `mcp` address.
    pub registry_url: String,
    /// `POST` here: one audit entry per routed call.
    pub audit_url: String,
    /// The gateway's own client id at OwnWing ID, sent with the token exchange.
    pub client_id: String,
    /// Its client secret (`OWNWING_MCP_CLIENT_SECRET_FILE`, made by `./ownwing init`): the token
    /// exchange and introspection are for the gateway alone.
    pub client_secret: Option<String>,
    /// `POST` here (RFC 7662): is this agent token live, and with which scopes now.
    pub introspect_url: String,
    /// Text per result, in bytes.
    pub max_text: usize,
    /// One call's arguments, in bytes (a base64 upload).
    pub max_upload: usize,
    /// Calls per minute and agent.
    pub rate_per_minute: usize,
    /// How long one call to an app may take.
    pub timeout: Duration,
    /// How long the list of apps is kept per agent.
    pub registry_ttl: Duration,
    /// Extra `Host` values accepted besides the public one (loopback is always).
    pub extra_hosts: Vec<String>,
}

impl Config {
    pub fn from_env() -> Self {
        let var = |k: &str, d: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string());
        let num = |k: &str, d: usize| var(k, "").parse().unwrap_or(d);
        let issuer = var("OWNWING_ID_ISSUER", "https://id.ownwing.localhost");
        let id_internal = var("OWNWING_ID_INTERNAL_URL", "http://id:3000");
        let key = match std::env::var("OWNWING_ID_PUBLIC_KEY").ok().filter(|v| !v.trim().is_empty()) {
            None => {
                tracing::warn!("OwnWing ID is not configured: OWNWING_ID_PUBLIC_KEY is not set; every call is refused until it is");
                None
            }
            Some(v) => {
                let k = crate::auth::parse_key(&v);
                if k.is_none() {
                    tracing::warn!("OWNWING_ID_PUBLIC_KEY is not a base64url Ed25519 public key (32 bytes); every call is refused");
                }
                k
            }
        };
        Config {
            bind: var("MCP_BIND", "0.0.0.0:8080"),
            public_url: var("OWNWING_MCP_PUBLIC_URL", "https://mcp.ownwing.localhost").trim_end_matches('/').to_string(),
            issuer,
            key,
            token_url: var("OWNWING_ID_TOKEN_URL", &format!("{id_internal}/oauth/token")),
            registry_url: var("OWNWING_MCP_REGISTRY_URL", &format!("{id_internal}/internal/mcp/apps")),
            audit_url: var("OWNWING_MCP_AUDIT_URL", &format!("{id_internal}/internal/mcp/audit")),
            client_id: var("OWNWING_MCP_CLIENT_ID", "mcp"),
            client_secret: std::env::var("OWNWING_MCP_CLIENT_SECRET_FILE").ok().and_then(|f| {
                let s = std::fs::read_to_string(&f).map_err(|e| tracing::warn!("OWNWING_MCP_CLIENT_SECRET_FILE {f}: {e}; OwnWing ID will refuse the gateway")).ok()?;
                Some(s.trim().to_string()).filter(|s| !s.is_empty())
            }),
            introspect_url: var("OWNWING_MCP_INTROSPECT_URL", &format!("{id_internal}/oauth/introspect")),
            max_text: num("OWNWING_MCP_MAX_TEXT_KB", 256) * 1024,
            max_upload: num("OWNWING_MCP_MAX_UPLOAD_MB", 25) * 1024 * 1024,
            rate_per_minute: num("OWNWING_MCP_RATE_PER_MINUTE", 120),
            timeout: Duration::from_secs(num("OWNWING_MCP_TIMEOUT_SECONDS", 60) as u64),
            registry_ttl: Duration::from_secs(10),
            extra_hosts: var("OWNWING_MCP_EXTRA_HOSTS", "").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        }
    }

    /// The `Host` values the gateway answers to: its public address, loopback and the extras.
    pub fn hosts(&self) -> Vec<String> {
        let authority = self.public_url.split_once("://").map(|(_, r)| r).unwrap_or(&self.public_url).split('/').next().unwrap_or("").to_string();
        let mut h = vec!["localhost".to_string(), "127.0.0.1".to_string(), "::1".to_string()];
        if let Some((host, _)) = authority.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())) {
            h.push(host.to_string());
        }
        h.push(authority);
        h.extend(self.extra_hosts.clone());
        h
    }

    /// `/.well-known/oauth-protected-resource` (RFC 9728), the address a 401 points at.
    pub fn metadata_url(&self) -> String {
        format!("{}/.well-known/oauth-protected-resource", self.public_url)
    }
}

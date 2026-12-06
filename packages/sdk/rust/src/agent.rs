//! The token the OwnWing MCP gateway sends an extension's MCP server (tools/agent/design/mcp.md § 5,
//! `apps/mcp/AGENTS.md`): an OwnWing token for your app by token exchange (at most 120 seconds,
//! `amr ["device"]`), plus `act` (the coding agent) and `access` (`read` or `write`). The gateway
//! keeps one for up to 90 seconds and calls with it again and again, so unlike a sign-in token it
//! may be shown many times.
use crate::token::{Claims, Spent, verify_steps};
use ed25519_dalek::VerifyingKey;

/// The coding agent acting for the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    /// its client id, `ag_…`
    pub id: String,
    /// the name it registered ("Claude Code")
    pub name: Option<String>,
}

/// What a verified agent call carries into your tools.
#[derive(Debug, Clone)]
pub struct AgentContext {
    /// the person: "owner" or `u_…`
    pub sub: String,
    /// their username (the folder name under /users)
    pub usr: Option<String>,
    /// the person's roles in your app
    pub scopes: Vec<String>,
    /// what the person gave the agent here: `false` = read only, it never changes anything
    pub can_write: bool,
    pub agent: Agent,
    /// the verified token, for the audit entry (`POST /internal/mcp/audit`, Bearer this)
    pub token: String,
    pub claims: Claims,
}

impl AgentContext {
    pub fn has_role(&self, role: &str) -> bool {
        self.scopes.iter().any(|s| s == role)
    }
}

/// Never records a token id (the gateway reuses its exchanged tokens).
struct Reusable;
impl Spent for Reusable {
    fn spend(&self, _: &str, _: i64, _: i64) -> bool {
        true
    }
}

/// Verifies the gateway's token for `audience` (your manifest's `id`): signature, issuer, audience, lifetime
/// as for the phone's token, and `act` naming a coding agent and `access` `read` or `write`. A person's own
/// token, or one without them, is refused: only the gateway opens your MCP server.
pub fn verify_agent_token(key: &VerifyingKey, issuer: &str, audience: &str, token: &str, now: i64) -> Result<AgentContext, &'static str> {
    let c = verify_steps(key, issuer, audience, token, None, now, &Reusable, true)?;
    let agent = c.act.as_ref().and_then(|a| a.sub.strip_prefix("agent:").filter(|id| id.starts_with("ag_") && id.len() > 3 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')).map(|id| Agent { id: id.to_string(), name: a.name.clone() }));
    let agent = agent.ok_or("not a coding agent's token")?;
    let can_write = match c.access.as_deref() {
        Some("write") => true,
        Some("read") => false,
        _ => return Err("no access level"),
    };
    Ok(AgentContext { sub: c.sub.clone(), usr: c.usr.clone(), scopes: c.scopes().into_iter().map(str::to_string).collect(), can_write, agent, token: token.to_string(), claims: c })
}

/// The token of an `Authorization: Bearer <token>` header value.
pub fn bearer(header: Option<&str>) -> Option<&str> {
    let t = header?.strip_prefix("Bearer ").or_else(|| header?.strip_prefix("bearer "))?;
    (!t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))).then_some(t)
}

/// `ownwing://<app>/<kind>/<id>`, the id percent-encoded.
pub fn resource_uri(app: &str, kind: &str, id: &str) -> String {
    let mut enc = String::new();
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            enc.push(b as char);
        } else {
            enc.push_str(&format!("%{b:02X}"));
        }
    }
    format!("ownwing://{app}/{kind}/{enc}")
}

/// The kind and id of one of your resource addresses.
pub fn parse_resource_uri(uri: &str, app: &str) -> Option<(String, String)> {
    let rest = uri.strip_prefix("ownwing://")?.strip_prefix(app)?.strip_prefix('/')?;
    let (kind, id) = rest.split_once('/')?;
    if kind.is_empty() || id.is_empty() || id.contains(['/', '?', '#']) || !kind.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-') {
        return None;
    }
    let mut out = Vec::new();
    let b = id.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some((kind.to_string(), String::from_utf8(out).ok()?))
}

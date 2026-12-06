//! An extension's MCP server on the official Rust SDK, `rmcp` (tools/agent/design/mcp.md § 4 and § 5): the
//! parts every OwnWing app's server shares. Serve rmcp's `StreamableHttpService` at your `mcp.path`
//! behind a middleware that calls [`authenticate`] and puts the [`AgentContext`] in the request's
//! extensions; in a tool, [`agent_of`] reads it back.
//!
//! - [`tool_annotations`]: OwnWing's annotations for a read or write tool.
//! - [`guard`]: the `forbidden` tool error for a write by a read-only agent, or a person without the role.
//! - [`ok`] / [`fail`]: structured results and the stable error codes (`structuredContent.error.code`).
//! - [`Subscriptions`]: `resources/subscribe` kept per person, fed from your own events.
use crate::agent::{AgentContext, bearer, verify_agent_token};
use ed25519_dalek::VerifyingKey;
use rmcp::RoleServer;
use rmcp::model::{CallToolResult, Extensions, ToolAnnotations};
use rmcp::service::Peer;
use serde_json::{Value, json};
use std::sync::Mutex;

/// OwnWing's annotations: a read tool is `readOnlyHint`; a write tool says whether it destroys or
/// overwrites (`destructive`) and whether doing it twice changes nothing more (`idempotent`).
pub fn tool_annotations(title: &str, write: bool, destructive: bool, idempotent: bool) -> ToolAnnotations {
    let a = ToolAnnotations::with_title(title).open_world(false);
    if write { a.read_only(false).destructive(destructive).idempotent(idempotent) } else { a.read_only(true) }
}

/// Checks the `Authorization` header of a request to your MCP path: the gateway's token for `audience`.
pub fn authenticate(key: &VerifyingKey, issuer: &str, audience: &str, authorization: Option<&str>, now: i64) -> Result<AgentContext, &'static str> {
    verify_agent_token(key, issuer, audience, bearer(authorization).ok_or("no token")?, now)
}

/// The agent's context in a tool or resource handler (put there by your middleware as a request extension).
pub fn agent_of(extensions: &Extensions) -> Option<AgentContext> {
    extensions.get::<http::request::Parts>()?.extensions.get::<AgentContext>().cloned()
}

/// A successful result: the object as structured content and as text.
pub fn ok(v: Value) -> CallToolResult {
    CallToolResult::structured(v)
}

/// An error the agent reads: a tool error with a stable `code` (`not_found`, `invalid_arguments`, `forbidden`,
/// `too_large`, `app_error`) and an English message.
pub fn fail(code: &str, message: &str) -> CallToolResult {
    CallToolResult::structured_error(json!({ "error": { "code": code, "message": message } }))
}

/// A write tool for an agent that was only given read, or a role the person lacks: the error to return.
pub fn guard(ctx: &AgentContext, write: bool, role: Option<&str>) -> Result<(), CallToolResult> {
    if write && !ctx.can_write {
        return Err(fail("forbidden", "This agent was given read access to this app only."));
    }
    match role {
        Some(r) if !ctx.has_role(r) => Err(fail("forbidden", &format!("The person doesn't have the \"{r}\" role in this app."))),
        _ => Ok(()),
    }
}

/// What to tell OwnWing ID about a call, for `POST <OwnWing ID>/internal/mcp/audit` (best effort, with your own
/// HTTP client): the `Authorization` header value and the body `{sub, agent, app, tool, targets, result}`.
pub fn audit_entry(ctx: &AgentContext, app: &str, tool: &str, targets: &[String], ok: bool) -> (String, Value) {
    (format!("Bearer {}", ctx.token), json!({ "sub": ctx.sub, "agent": format!("agent:{}", ctx.agent.id), "app": app, "tool": tool, "targets": targets, "result": if ok { "ok" } else { "error" } }))
}

struct Watch {
    sub: String,
    uri: String,
    peer: Peer<RoleServer>,
}

/// `resources/subscribe`, per person: an agent hears of a change only if the resource is theirs. In your
/// handler's `subscribe`, check the person may see `uri`, then [`Subscriptions::watch`]. Feed it from your
/// own events: [`Subscriptions::publish`] when something changes (`owner`: whose it is, None for what
/// everyone shares), [`Subscriptions::revoked`] on OwnWing ID's `revoke` event.
#[derive(Default)]
pub struct Subscriptions(Mutex<Vec<Watch>>);

impl Subscriptions {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Watch>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn watch(&self, sub: &str, uri: &str, peer: Peer<RoleServer>) {
        let mut w = self.lock();
        w.retain(|x| !x.peer.is_transport_closed());
        w.push(Watch { sub: sub.into(), uri: uri.into(), peer });
    }

    pub fn unwatch(&self, sub: &str, uri: &str) {
        self.lock().retain(|x| !(x.sub == sub && x.uri == uri));
    }

    /// Tells every watching session of `owner` (or of anyone, for None) that `uri` changed; how many it told.
    pub async fn publish(&self, uri: &str, owner: Option<&str>) -> usize {
        let peers: Vec<Peer<RoleServer>> = self.lock().iter().filter(|w| w.uri == uri && owner.is_none_or(|o| o == w.sub)).map(|w| w.peer.clone()).collect();
        let mut n = 0;
        for p in peers {
            if p.notify_resource_updated(rmcp::model::ResourceUpdatedNotificationParam::new(uri)).await.is_ok() {
                n += 1;
            }
        }
        n
    }

    /// Every watch of this person ends.
    pub fn revoked(&self, sub: &str) {
        self.lock().retain(|x| x.sub != sub);
    }

    /// The resource is gone.
    pub fn gone(&self, uri: &str) {
        self.lock().retain(|x| x.uri != uri);
    }

    pub fn len(&self) -> usize {
        self.lock().iter().filter(|x| !x.peer.is_transport_closed()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

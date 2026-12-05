//! The gateway is an OAuth protected resource (MCP authorization, RFC 9728): it publishes its
//! metadata naming OwnWing ID as the authorization server, answers a call without a valid token
//! with `401` and `WWW-Authenticate: Bearer resource_metadata="…"`, and verifies the agent's access
//! token with OwnWing ID's public key like every app (packages/contracts/auth/README.md § Verifying): an
//! Ed25519 compact JWS, `iss` = OwnWing ID, `aud` = this gateway's public address (the resource
//! indicator), `scope` holding `mcp`, then `<app>:read|write` per app and `id:admin`.
use crate::config::Config;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Json, Response};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::{Value, json};
use std::sync::Arc;

/// One agent acting for one person: what the access token says.
#[derive(Clone, Debug)]
pub struct Agent {
    /// the raw access token: exchanged for each app's own
    pub token: String,
    /// the person (`owner` or `u_…`)
    pub sub: String,
    pub name: Option<String>,
    pub usr: Option<String>,
    pub kind: Option<String>,
    /// the agent's OAuth client id (what it registered as)
    pub client_id: String,
    /// the agent's display name, when the token carries one (`act.name`)
    pub agent_name: Option<String>,
    pub scopes: Vec<String>,
    pub exp: i64,
}

impl Agent {
    /// One person's one agent: the key of its sessions, tokens and limits.
    pub fn key(&self) -> String {
        format!("{}|{}", self.sub, self.client_id)
    }
    pub fn has(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
    /// The scopes an app's token is asked for: the agent's `<app>:…` words.
    pub fn app_scopes(&self, app: &str) -> Vec<String> {
        let p = format!("{app}:");
        self.scopes.iter().filter(|s| s.starts_with(&p)).cloned().collect()
    }
}

#[derive(Debug, PartialEq)]
pub enum AuthError {
    Invalid(&'static str),
    /// a valid token without the `mcp` scope: 403
    Scope,
}

pub fn parse_key(v: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = B64.decode(v.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

fn valid_sub(s: &str) -> bool {
    s == "owner" || (s.len() == 12 && s.starts_with("u_") && s[2..].bytes().all(|b| matches!(b, b'a'..=b'z' | b'2'..=b'7')))
}

pub fn verify(cfg: &Config, token: &str, now: i64) -> Result<Agent, AuthError> {
    let key = cfg.key.as_ref().ok_or(AuthError::Invalid("the gateway has no OwnWing ID key"))?;
    let parts: Vec<&str> = token.split('.').collect();
    let [h, p, s] = parts[..] else { return Err(AuthError::Invalid("malformed token")) };
    let header: Value = B64.decode(h).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(AuthError::Invalid("malformed token header"))?;
    if header.get("alg").and_then(Value::as_str) != Some("EdDSA") {
        return Err(AuthError::Invalid("token algorithm is not EdDSA"));
    }
    let sig: [u8; 64] = B64.decode(s).ok().and_then(|b| b.try_into().ok()).ok_or(AuthError::Invalid("malformed token signature"))?;
    key.verify_strict(format!("{h}.{p}").as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| AuthError::Invalid("token signature is not valid"))?;
    let c: Value = B64.decode(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(AuthError::Invalid("malformed token payload"))?;
    if c.get("evt").is_some() {
        return Err(AuthError::Invalid("token is an event, not an access token"));
    }
    if c.get("iss").and_then(Value::as_str) != Some(cfg.issuer.as_str()) {
        return Err(AuthError::Invalid("token issuer is not OwnWing ID"));
    }
    // the resource indicator: the gateway's own address (with or without its /mcp path)
    let aud_ok = |a: &str| a.trim_end_matches('/') == cfg.public_url || a.trim_end_matches('/') == format!("{}/mcp", cfg.public_url);
    let aud = match c.get("aud") {
        Some(Value::String(a)) => aud_ok(a),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).any(aud_ok),
        _ => false,
    };
    if !aud {
        return Err(AuthError::Invalid("token is for another resource"));
    }
    let sub = c.get("sub").and_then(Value::as_str).filter(|s| valid_sub(s)).ok_or(AuthError::Invalid("token subject is not an OwnWing person"))?;
    let exp = c.get("exp").and_then(Value::as_i64).ok_or(AuthError::Invalid("token has no expiry"))?;
    if now >= exp {
        return Err(AuthError::Invalid("token has expired"));
    }
    if c.get("iat").and_then(Value::as_i64).is_some_and(|iat| now < iat - 60) {
        return Err(AuthError::Invalid("token is issued in the future"));
    }
    let scopes: Vec<String> = c.get("scope").and_then(Value::as_str).unwrap_or("").split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect();
    if !scopes.iter().any(|s| s == "mcp") {
        return Err(AuthError::Scope);
    }
    let st = |k: &str| c.get(k).and_then(Value::as_str).map(str::to_string);
    let act = c.get("act");
    let client_id = st("client_id")
        .or_else(|| st("azp"))
        .or_else(|| act.and_then(|a| a.get("sub")).and_then(Value::as_str).map(|s| s.strip_prefix("agent:").unwrap_or(s).to_string()))
        .unwrap_or_else(|| "unknown".to_string());
    Ok(Agent {
        token: token.to_string(),
        sub: sub.to_string(),
        name: st("name"),
        usr: st("usr"),
        kind: st("kind"),
        agent_name: act.and_then(|a| a.get("name")).and_then(Value::as_str).map(str::to_string).or_else(|| st("client_name")),
        client_id,
        scopes,
        exp,
    })
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// The metadata document (RFC 9728): where to sign in, and for what.
pub fn metadata(cfg: &Config) -> Json<Value> {
    Json(json!({
        "resource": cfg.public_url,
        "resource_name": "OwnWing",
        "authorization_servers": [cfg.issuer],
        "scopes_supported": ["mcp"],
        "bearer_methods_supported": ["header"],
    }))
}

fn challenge(cfg: &Config, status: StatusCode, error: Option<(&str, &str)>) -> Response {
    let mut v = format!("Bearer resource_metadata=\"{}\"", cfg.metadata_url());
    if let Some((e, d)) = error {
        v.push_str(&format!(", error=\"{e}\", error_description=\"{d}\""));
    }
    let mut r = (status, Json(json!({"error": error.map(|e| e.0).unwrap_or("unauthorized"), "error_description": error.map(|e| e.1).unwrap_or("Sign in with OwnWing ID to use OwnWing's MCP server.")}))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_str(&v).unwrap_or(HeaderValue::from_static("Bearer")));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// Every `/mcp` request: a valid bearer token, else the challenge. The agent goes on in the
/// request's extensions for the MCP handlers.
pub async fn guard(State(core): State<Arc<crate::core::Core>>, mut req: Request, next: Next) -> Response {
    let cfg = &core.cfg;
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer "))).map(str::trim);
    let Some(token) = token else { return challenge(cfg, StatusCode::UNAUTHORIZED, None) };
    match verify(&cfg, token, now()) {
        // the token is genuine; OwnWing ID says whether it is still connected, and to what
        Ok(agent) => match core.live(agent).await {
            Ok(Some(agent)) if agent.has("mcp") => {
                req.extensions_mut().insert(agent);
                next.run(req).await
            }
            Ok(Some(_)) => challenge(cfg, StatusCode::FORBIDDEN, Some(("insufficient_scope", "The token needs the mcp scope."))),
            Ok(None) => challenge(cfg, StatusCode::UNAUTHORIZED, Some(("invalid_token", "This agent was disconnected."))),
            Err(e) => {
                tracing::warn!(error = %e, "OwnWing ID did not answer the introspection");
                (StatusCode::SERVICE_UNAVAILABLE, "OwnWing ID is not answering.").into_response()
            }
        },
        Err(AuthError::Scope) => challenge(cfg, StatusCode::FORBIDDEN, Some(("insufficient_scope", "The token needs the mcp scope."))),
        Err(AuthError::Invalid(why)) => challenge(cfg, StatusCode::UNAUTHORIZED, Some(("invalid_token", why))),
    }
}

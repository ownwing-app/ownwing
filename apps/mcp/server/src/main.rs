//! OwnWing's MCP gateway (tools/agent/design/mcp.md): one MCP server for coding agents at
//! `mcp.<domain>`, in front of every app's own. It holds no data: it signs the agent in through
//! OwnWing ID (OAuth, as a protected resource), finds the apps the person may use, and forwards
//! each call to the app that owns it with a token of that app's own.
mod auth;
mod config;
mod core;
mod gateway;
mod id;
mod limits;
mod tools;
#[cfg(test)]
mod tests;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::get;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use std::sync::Arc;

/// The whole HTTP surface: the metadata, a health check, and `/mcp` behind the token check.
pub fn router(core: Arc<core::Core>, ct: tokio_util::sync::CancellationToken) -> Router {
    let cfg = Arc::new(core.cfg.clone());
    let c2 = core.clone();
    let service = StreamableHttpService::new(
        move || Ok(gateway::Gateway::new(c2.clone())),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default().with_allowed_hosts(cfg.hosts()).with_cancellation_token(ct),
    );
    let meta = cfg.clone();
    let well_known = move || {
        let m = meta.clone();
        async move { auth::metadata(&m) }
    };
    Router::new()
        .route_service("/mcp", service)
        .route_layer(axum::middleware::from_fn_with_state(core.clone(), auth::guard))
        .route("/.well-known/oauth-protected-resource", get(well_known.clone()))
        .route("/.well-known/oauth-protected-resource/mcp", get(well_known))
        .route("/healthz", get(|| async { "ok" }))
        // an upload's base64 and the rest of the request
        .layer(DefaultBodyLimit::max(core.cfg.max_upload + 1024 * 1024))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let cfg = config::Config::from_env();
    let bind = cfg.bind.clone();
    let id = Arc::new(id::HttpId::new(cfg.clone()));
    let ct = tokio_util::sync::CancellationToken::new();
    let app = router(core::Core::new(cfg, id), ct.clone());
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("OwnWing MCP gateway on {bind}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            ct.cancel();
        })
        .await?;
    Ok(())
}

//! Files: OwnWing's drive (ADR 0007, tools/agent/design/drive.md). One process; each person works in
//! their own `Space` (their folder of plain files under the Users share, and their own index).
mod activity;
// P4: search by meaning, OCR, types, duplicates, tips, suggestions, the guard, ask (tools/agent/design/drive.md § AI as built)
mod ai;
mod api;
mod comments;
mod config;
mod ownwing_id;
// a copy of packages/sdk/rust/src/i18n.rs (kept by `tools/scripts/i18n/i18n build`): not every function is used here
#[allow(dead_code)]
mod i18n;
mod lang;
mod links;
mod mcp;
mod names;
mod ops;
mod page;
mod preview_office;
mod scan;
mod serve;
mod service;
mod session;
mod share;
mod space;
mod tags;
mod textindex;
mod upload;
mod vault;
mod versions;
mod webdav;
mod snapshots;
#[cfg(test)]
mod tests;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    match cmd.as_str() {
        "serve" => serve().await,
        "version" | "--version" => {
            println!("files {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => anyhow::bail!("unknown command {other:?} (files serve | files version)"),
    }
}

async fn serve() -> Result<()> {
    let cfg = config::Config::from_env();
    let app = api::App::new(cfg.clone(), ownwing_id::OwnWingId::from_env())?;
    tokio::spawn(app.clone().housekeeping());
    // the default predicate leaves out images, gRPC and server-sent events
    let router = api::router(app).layer(tower_http::compression::CompressionLayer::new().gzip(true).br(true));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("files {} on {} (drives in {})", env!("CARGO_PKG_VERSION"), cfg.bind, cfg.users_root.display());
    // the connection's address: a link's network check when Caddy's X-Real-IP is absent (a dev server)
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>()).with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

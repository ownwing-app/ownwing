//! Notes: OwnWing's notes (tools/agent/design/workspace.md § 6). One process; each person's notes live in
//! their own library (a SQLite database and attachments beside it), each note a Yjs document that
//! live editing, the phones' offline edits and versions all merge into.
mod api;
mod config;
mod doc;
// a copy of packages/sdk/rust/src/i18n.rs (kept by `tools/scripts/i18n/i18n build`): not every function is used here
#[allow(dead_code)]
mod i18n;
mod import;
mod lang;
mod live;
mod mcp;
mod md;
mod names;
mod notify;
mod ownwing_id;
mod page;
mod pdf;
mod service;
mod session;
mod store;
#[cfg(test)]
mod yjs_vectors;
#[cfg(test)]
mod mcp_tests;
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
            println!("notes {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => anyhow::bail!("unknown command {other:?} (notes serve | notes version)"),
    }
}

async fn serve() -> Result<()> {
    let cfg = config::Config::from_env();
    let app = api::App::new(cfg.clone(), ownwing_id::OwnWingId::from_env())?;
    tokio::spawn(app.clone().housekeeping());
    let stop = app.stop.clone();
    let router = api::router(app).layer(tower_http::compression::CompressionLayer::new().gzip(true).br(true));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("notes {} on {} (data in {})", env!("CARGO_PKG_VERSION"), cfg.bind, cfg.data.display());
    axum::serve(listener, router).with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        stop.cancel();
    })
    .await?;
    Ok(())
}

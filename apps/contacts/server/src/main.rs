//! Contacts: one server for `contacts.<domain>` (tools/agent/design/workspace.md § 5). Plain `.vcf` files
//! per person, an index per owner, the JSON API for the web and the phones, and CardDAV
//! (`packages/crates/dav`) for the phones' and computers' own apps, and the MCP server for coding agents.
mod api;
mod config;
mod csv;
mod davstore;
mod lang;
mod mcp;
mod mcp_tools;
mod model;
mod nofollow;
mod notify;
mod photos;
mod service;
mod session;
mod store;
#[cfg(test)]
mod mcp_tests;
#[cfg(test)]
mod notify_tests;
#[cfg(test)]
mod tests;
mod vcard;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    match std::env::args().nth(1).as_deref().unwrap_or("serve") {
        "serve" => serve().await,
        "version" | "--version" => {
            println!("contacts {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => anyhow::bail!("unknown command {other:?} (contacts serve | contacts version)"),
    }
}

async fn serve() -> Result<()> {
    let cfg = config::Config::from_env();
    // app passwords, checked at OwnWing with the key to its internal routes
    let auth = dav::Cached::new(dav::AppPasswords::new(&cfg.app_passwords_url, "contacts", stack::ServiceKey::load("id")), std::time::Duration::from_secs(60));
    if !cfg.internal_key.is_set() {
        tracing::warn!("no key for the internal routes ({}/contacts): Calendar's birthdays are refused", stack::service::DIR);
    }
    let app = api::App::new(cfg.clone(), Box::new(auth))?;
    let router = api::router(app).layer(tower_http::compression::CompressionLayer::new().gzip(true));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("contacts {} on {} (address books in {})", env!("CARGO_PKG_VERSION"), cfg.bind, cfg.users_root.display());
    // the connection's address: X-Real-IP counts only from the proxy (stack::proxy)
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

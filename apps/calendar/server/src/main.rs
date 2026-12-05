//! Calendar and Reminders: one server for `calendar.<domain>` and `reminders.<domain>`
//! (tools/agent/design/workspace.md § 4). Plain `.ics` files per person, an index per owner, the JSON API
//! for the web and the phones, and CalDAV (`packages/crates/dav`) for the phones' own apps.
mod api;
mod config;
mod contacts;
mod davstore;
mod holidays;
mod ical;
mod lang;
mod mcp;
mod mcp_tools;
mod model;
mod recur;
mod service;
mod session;
mod store;
mod subs;
#[cfg(test)]
mod mcp_tests;
#[cfg(test)]
mod tests;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    match std::env::args().nth(1).as_deref().unwrap_or("serve") {
        "serve" => serve().await,
        "version" | "--version" => {
            println!("calendar {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => anyhow::bail!("unknown command {other:?} (calendar serve | calendar version)"),
    }
}

async fn serve() -> Result<()> {
    let cfg = config::Config::from_env();
    let auth = dav::Cached::new(dav::AppPasswords::new(&cfg.app_passwords_url, "calendar"), std::time::Duration::from_secs(60));
    let app = api::App::new(cfg.clone(), Box::new(auth), Box::new(contacts::ContactsBirthdays::new(&cfg.contacts_url)))?;
    tokio::spawn(app.clone().housekeeping());
    let router = api::router(app).layer(tower_http::compression::CompressionLayer::new().gzip(true));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("calendar {} on {} (calendars in {})", env!("CARGO_PKG_VERSION"), cfg.bind, cfg.users_root.display());
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

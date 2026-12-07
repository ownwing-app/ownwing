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
mod nofollow;
mod notify;
mod recur;
mod service;
mod session;
mod store;
mod subs;
#[cfg(test)]
mod mcp_tests;
#[cfg(test)]
mod notify_tests;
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
    // app passwords, checked at OwnWing with the key to its internal routes; birthdays from
    // Contacts with the key to its
    let auth = dav::Cached::new(dav::AppPasswords::new(&cfg.app_passwords_url, "calendar", stack::ServiceKey::load("id")), std::time::Duration::from_secs(60));
    let app = api::App::new(cfg.clone(), Box::new(auth), Box::new(contacts::ContactsBirthdays::new(&cfg.contacts_url, stack::ServiceKey::load("contacts"))))?;
    tokio::spawn(app.clone().housekeeping());
    tokio::spawn(notify::due_reminders(app.clone()));
    let router = api::router(app).layer(tower_http::compression::CompressionLayer::new().gzip(true));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("calendar {} on {} (calendars in {})", env!("CARGO_PKG_VERSION"), cfg.bind, cfg.users_root.display());
    // the connection's address: X-Real-IP counts only from the proxy (stack::proxy)
    axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

//! OwnWing: one sign-in for every OwnWing app (packages/contracts/auth/README.md), at
//! https://ownwing.<your domain> (`env.rs`). The binary is still `ownwing-id`: a wire name.
mod admin;
mod agents;
mod api;
mod app_passwords;
mod attest;
mod applications;
mod audit;
mod browsers;
mod devices;
mod env;
mod events;
mod extensions;
mod flows;
mod grants;
#[allow(dead_code)] // a copy of the shared runtime (tools/scripts/i18n/i18n build): more than this server uses
mod i18n;
mod keys;
mod lang;
mod mcp;
mod notifications;
mod oidc;
mod outpost;
mod page;
mod passkeys;
mod policy;
mod session;
mod setup;
mod token;
mod totp;
mod users;
mod workspace;
#[cfg(test)]
mod agents_test;
#[cfg(test)]
mod app_passwords_test;
#[cfg(test)]
mod flows_test;
#[cfg(test)]
mod mcp_test;
#[cfg(test)]
mod notifications_test;
#[cfg(test)]
mod oidc_test;
#[cfg(test)]
mod workspace_test;

use std::io::Read;
use std::sync::Arc;

pub struct AppState {
    pub env: env::Env,
    pub key: ed25519_dalek::SigningKey,
    pub passkeys: passkeys::Passkeys,
    pub devices: devices::Devices,
    pub browsers: browsers::Browsers,
    pub users: users::Users,
    pub apps: applications::Applications,
    pub audit: audit::Audit,
    pub events: Arc<events::Events>,
    pub throttle: policy::Throttle,
    pub grants: grants::Grants,
    pub consents: grants::Consents,
    pub oidc: oidc::Oidc,
    pub flows: flows::Flows,
    pub outpost: outpost::Outpost,
    pub setup: setup::Setup,
    pub app_passwords: app_passwords::AppPasswords,
    pub agents: agents::Agents,
    pub attest: attest::AppAttest,
    /// the proxy in front, the only peer whose X-Real-IP is believed (`OWNWING_PROXY_HOST`)
    pub proxy: Arc<stack::Proxy>,
    /// the key the stack's services send to `/internal/` (`/run/service/id`)
    pub internal_key: stack::ServiceKey,
    /// each person's notifications (`notifications.rs`)
    pub notifications: notifications::Notifications,
}

impl AppState {
    /// How many phones and iPads are signed in, for the admin's view of the OwnWing app.
    pub fn devices_live(&self) -> usize {
        self.users.all().iter().map(|u| self.devices.list(&u.sub).as_array().map_or(0, Vec::len)).sum()
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        // a new signing key, for secrets/signing_key (`./ownwing init` runs this once)
        Some("keygen") => {
            println!("{}", keys::generate());
            return Ok(());
        }
        // the public half, for every app's OWNWING_ID_PUBLIC_KEY (reads the key on stdin)
        Some("public-key") => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s)?;
            // SAFETY: single-threaded here
            unsafe { std::env::set_var("OWNWING_ID_SIGNING_KEY", s.trim()) };
            println!("{}", keys::public_b64(&keys::load()?));
            return Ok(());
        }
        // a new one-time link for the first-run setup page, while nobody has an account
        // (`docker compose exec id ownwing-id setup-link`)
        Some("setup-link") => {
            let env = env::Env::from_env()?;
            anyhow::ensure!(!users::Users::open(&env.data)?.has_owner(), "OwnWing is already set up. To get back in, use `ownwing-id recover <username>`.");
            let (code, exp) = setup::Setup::new(&env.data).mint()?;
            println!("{}/setup#{code}", env.issuer);
            eprintln!("· works once, until {}", httpdate::fmt_http_date(std::time::UNIX_EPOCH + std::time::Duration::from_millis(exp)));
            return Ok(());
        }
        // a single-use link to choose a new passcode, for someone who can't sign in (break-glass: the
        // owner runs `docker compose exec id ownwing-id recover <username>`); their passcode keeps working
        // meanwhile. No passcode is ever set or shown here.
        Some("recover" | "reset") => {
            let env = env::Env::from_env()?;
            let people = users::Users::open(&env.data)?;
            let who = args.get(2).map(String::as_str).unwrap_or("");
            let u = people.by_username(who).ok_or_else(|| anyhow::anyhow!("No one is called {who:?}. `ownwing-id people` lists them."))?;
            let (u, code, exp) = people.new_setup(&u.sub, false)?;
            // whoever has a shell on the server is trusted: a lost authenticator must not lock anyone out
            let mfa = u.totp.is_some();
            if mfa {
                people.totp_remove(&u.sub)?;
                eprintln!("· their two-step codes are off; they can turn them on again from their account");
            }
            audit::Audit::new(&env.data).log(audit::Entry { event: "cli.reset", actor: None, subject: Some(&u.sub), ip: None, detail: serde_json::json!({ "forgetTotp": mfa }) });
            println!("{}/welcome#{code}", env.issuer);
            eprintln!("· for {} ({}), works once, until {}", u.name, u.username, httpdate::fmt_http_date(std::time::UNIX_EPOCH + std::time::Duration::from_millis(exp)));
            return Ok(());
        }
        // who has an account (no secrets)
        Some("people") => {
            let env = env::Env::from_env()?;
            for u in users::Users::open(&env.data)?.all() {
                println!("{:<14} {:<24} {:<7} {:<10} {}", u.sub, u.username, u.kind.as_str(), u.status.as_str(), u.apps.values().cloned().collect::<Vec<_>>().join(" "));
            }
            return Ok(());
        }
        _ => {}
    }
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(serve())
}

async fn serve() -> anyhow::Result<()> {
    let env = env::Env::from_env().map_err(|e| anyhow::anyhow!("OwnWing can't start: {e}"))?;
    tracing::info!("issuer {} (apps: {})", env.issuer, env.seed.apps.iter().map(|a| format!("{} {}", a.id, a.url)).collect::<Vec<_>>().join(", "));
    lang::init(&std::env::var("OWNWING_ID_LOCALES").unwrap_or_else(|_| "locales".into()));
    let key = keys::load()?;
    if env::secret("OWNWING_ID_SECRET").is_none_or(|s| s.len() < 32) {
        tracing::warn!("OWNWING_ID_SECRET is missing or shorter than 32 characters: nobody can sign in");
    }
    tracing::info!("signing key {}", token::kid(&key.verifying_key()));
    let passkeys = passkeys::Passkeys::new(&env.data, &env.issuer, passkeys::RP_NAME);
    // the applications first: the people store reads which client ids this install uses
    let apps = applications::Applications::open(&env.data, env.seed.clone())?;
    let users = users::Users::open(&env.data)?;
    let setup = setup::Setup::new(&env.data);
    if users.has_owner() {
        setup.clear();
    } else {
        let (code, _) = setup.mint()?;
        tracing::warn!("OwnWing isn't set up yet. Open {}/setup#{code} within 15 minutes to create the owner's account (`ownwing-id setup-link` makes a new link)", env.issuer);
    }
    let events = Arc::new(events::Events::new(&env.data, apps.event_targets()));
    events.spawn(key.clone(), env.issuer.clone());
    let ready: Vec<String> = apps.all().into_iter().filter(|a| a.multi_user && a.enabled).map(|a| a.id).collect();
    tracing::info!("people: {} (apps ready for more people: {})", users.all().len(), ready.join(", "));
    let (devices, retired) = devices::Devices::open(&env.data)?;
    if retired > 0 {
        tracing::warn!("signed out {retired} phone(s) holding a retired token; they sign in again");
    }
    let attest = attest::Config::from_env(|k| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())).map_err(|e| anyhow::anyhow!("OwnWing can't start: {e}"))?;
    tracing::info!("App Attest for step-up keys: {}", attest.mode.as_str());
    let internal_key = stack::ServiceKey::load("id");
    if !internal_key.is_set() {
        tracing::warn!("no key for the internal routes ({}/id): the apps' app-password checks are refused", stack::service::DIR);
    }
    let state = Arc::new(AppState {
        attest: attest::AppAttest::new(attest),
        proxy: stack::Proxy::from_env(),
        internal_key,
        passkeys,
        users,
        apps,
        audit: audit::Audit::new(&env.data),
        events,
        devices,
        browsers: browsers::Browsers::new(&env.data),
        throttle: policy::Throttle::new(&env.data),
        grants: grants::Grants::new(&env.data),
        consents: grants::Consents::new(&env.data),
        oidc: oidc::Oidc::default(),
        flows: flows::Flows::default(),
        outpost: outpost::Outpost::default(),
        setup,
        app_passwords: app_passwords::AppPasswords::new(&env.data),
        agents: agents::Agents::new(&env.data),
        notifications: notifications::Notifications::new(&env.data),
        key,
        env,
    });
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], state.env.port));
    let app = api::router(state).layer(tower_http::compression::CompressionLayer::new());
    tracing::info!("OwnWing on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    // the connection's address: X-Real-IP counts only from the proxy (stack::proxy)
    axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .with_graceful_shutdown(async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM");
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
        })
        .await?;
    Ok(())
}

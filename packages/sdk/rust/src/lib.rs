//! OwnWing's helpers for an extension's Rust server (tools/agent/design/extensions.md): verify Home
//! tokens and events from OwnWing ([`token`]) and sign people in with its OpenID Connect,
//! code + PKCE ([`signin`]), and speak the person's language ([`i18n`], the same catalogs and
//! ICU messages as `@ownwing/sdk/i18n`). The contract is `packages/contracts/auth/README.md`; the tests run its
//! `vectors.json`. An MCP server for coding agents: [`agent`] verifies the gateway's token; [`mcp`] (feature
//! `mcp`, on `rmcp`) has the tool, error and subscription helpers. Screens as data for the adaptive UI: [`ui`] (feature `ui`). Notifications into OwnWing's feed: [`notify`] (feature `notify`). Extracted from Photos (`apps/photos/server/src/ownwing_id.rs`, `signin.rs`).
//!
//! ```no_run
//! use ownwing::{signin::{Config, SignIn, Pending, Fresh}, token::MemorySpent};
//! let sign_in = SignIn::new(Config::from_env("pomodoro", "https://pomodoro.example.com"));
//! // GET /auth/login: keep `p.cookie_value()` in the `ow_state` cookie, redirect to the URL
//! let p = Pending::new("/");
//! let url = sign_in.authorize_url(&p, &Fresh::default());
//! // GET /auth/callback?code&state&iss: check the state and issuer, then
//! # let (code, now) = ("hac_…", 0);
//! let claims = sign_in.finish(code, &p, now);
//! ```
pub mod agent;
pub mod i18n;
#[cfg(feature = "mcp")]
pub mod mcp;
#[cfg(feature = "notify")]
pub mod notify;
pub mod search;
pub mod signin;
pub mod token;
#[cfg(feature = "ui")]
pub mod ui;

pub use token::{Claims, Event, OwnWingEvent, MemorySpent, Spent, verify_event, verify_token};

//! OwnWing's sync engine, shared by the Mac app (through `ffi`, a C ABI) and the Windows app (a Rust
//! dependency). It knows nothing of Finder or Explorer: each app gives it a `LocalSide` (Windows:
//! Cloud Files placeholders) or calls it from its File Provider (the Mac), and the engine does the rest:
//!
//! - `auth`: OwnWing ID's sign-in for native apps (code + PKCE through the system browser, a
//!   loopback or custom-scheme redirect), the rotating refresh token in the OS's keychain (`SecretStore`),
//!   Files' token by token exchange (packages/contracts/auth/README.md § The iPhone: the same path);
//! - `files`: Files' API (listings with ETags, the change stream, ranged downloads, the resumable
//!   chunked uploads Files and Photos share; packages/contracts/files/README.md);
//! - `db`: the local state (SQLite): the remote mirror, what was last synced, settings, uploads;
//! - `planner`: remote vs last synced vs local → actions, conflicts kept as a copy named with the device;
//! - `engine`: refresh, plan, execute; pause and resume, selective folders; `mirror`: a plain folder
//!   `LocalSide` (the tests, and any system without placeholders).
//!
//! Every user-visible word comes from the apps (`Words`): the engine only fills templates.

pub mod app;
pub mod auth;
pub mod db;
pub mod engine;
pub mod error;
pub mod ffi;
pub mod files;
pub mod http;
pub mod mirror;
pub mod planner;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod tests;

pub use error::{Error, Result};

/// Milliseconds since 1970 (Files' times).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

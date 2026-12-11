//! OwnWing Drive for Windows: your OwnWing Files drive in File Explorer, the way OneDrive's is. An
//! "OwnWing" entry with OwnWing's icon in the navigation pane, backed by a Cloud Files sync root
//! (`%USERPROFILE%\OwnWing`): every file a placeholder until it is opened, "Always keep on this
//! device" and "Free up space" from Explorer, local changes uploaded (README.md). A tray icon
//! (status, open, pause, settings, quit) and a small Settings window.
//!
//! Pure, tested on Linux: `logic` (addresses, PKCE, the navigation pane's registry entries, settings,
//! menus), `account` (OwnWing's sign-in and token exchange), `signin` (the browser's side), `sync`
//! (the engine: Files' API, the state database, the planner), `texts`, `words`
//! (`t("drive.…", "English")`), `http`, `error`. Windows only: `cred` (Credential Manager), `reg`
//! (the registry), `navpane` (Explorer's navigation pane), `cf` (Cloud Files: the sync root,
//! placeholders, hydration), `app` (the state and what happens when), `tray`, `settings` (the window).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod account;
mod error;
mod http;
mod logic;
mod signin;
mod sync;
mod texts;
mod words;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod cf;
#[cfg(windows)]
mod cred;
#[cfg(windows)]
mod navpane;
#[cfg(windows)]
mod reg;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod winutil;

pub use error::{Error, Result};

/// Milliseconds since 1970 (Files' times).
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(windows)]
fn main() {
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", words::t("drive.windows.only", "OwnWing Drive for Windows runs on Windows 10 or later."));
}

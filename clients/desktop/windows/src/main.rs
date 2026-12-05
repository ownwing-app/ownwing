//! OwnWing for Windows: Files in Explorer, on the Cloud Files API, on the shared engine
//! (`clients/desktop/engine`). A tray icon with a menu (status, open the folder, pause, which folders,
//! sign in or out); the folder `%USERPROFILE%\OwnWing` is a sync root: placeholders for every file,
//! downloaded when opened, "Always keep on this device" keeps them (docs/windows.md).
//!
//! - `signin`: the sign-in through the system browser and a loopback listener (also asks for the
//!   OwnWing address on first run, in the browser);
//! - `cred`: the refresh token in Windows' Credential Manager;
//! - `cf`: the sync root, placeholders and hydration (the engine's `LocalSide`);
//! - `tray`: the notification-area icon, its menu, and the sync and change-stream threads;
//! - `words`: every visible string, `t("desktop.<what>", "English")`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod signin;
mod words;

#[cfg(windows)]
mod cf;
#[cfg(windows)]
mod cred;
#[cfg(windows)]
mod tray;

#[cfg(windows)]
fn main() {
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", words::t("desktop.windows.only", "OwnWing for Windows runs on Windows 10 (1809) or later."));
}

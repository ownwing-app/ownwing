//! OwnWing Drive for Windows: your OwnWing Files drive in File Explorer, over WebDAV. A tray icon
//! (status, open, connect or disconnect, settings, quit) and a small Settings window; the drive is
//! a Windows network drive (`WNetAddConnection2W` on `\\files.example.com@SSL\OwnWing`), so there is no
//! sync engine and no copy of the files on this PC (README.md).
//!
//! Pure, tested on Linux: `logic` (addresses, names, settings, menus), `account` (OwnWing's
//! sign-in and app passwords), `signin` (the browser's side), `texts`, `words` (`t("drive.…", "English")`),
//! `http`. Windows only: `cred` (Credential Manager), `reg` (the registry), `drive` (the mapping and
//! its look in Explorer), `app` (the state and what happens when), `tray`, `settings` (the window).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod account;
mod http;
mod logic;
mod signin;
mod texts;
mod words;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod cred;
#[cfg(windows)]
mod drive;
#[cfg(windows)]
mod reg;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod winutil;

#[cfg(windows)]
fn main() {
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", words::t("drive.windows.only", "OwnWing Drive for Windows runs on Windows 10 or later."));
}

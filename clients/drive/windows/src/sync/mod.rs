//! The sync engine (the one OwnWing's Windows client had until 0.2.0, back as part of OwnWing Drive).
//! It knows nothing of Explorer: the app gives it a `LocalSide` (Windows: Cloud Files placeholders,
//! `cf.rs`) and the engine does the rest:
//!
//! - `files`: Files' API (listings with ETags, the change stream, ranged downloads, the resumable
//!   chunked uploads; packages/contracts/files/README.md), its session from OwnWing's token exchange;
//! - `db`: the local state (SQLite): the remote mirror, what was last synced, settings, uploads;
//! - `planner`: remote vs last synced vs local → actions, conflicts kept as a copy named with the PC;
//! - `engine`: refresh, plan, execute; pause and resume; `mirror`: a plain folder `LocalSide` (the
//!   tests).
//!
//! OwnWing's own sign-in (`account.rs`) and every word the person reads (`words.rs`) stay outside.

#![allow(dead_code)] // selective sync and the plain-folder side are tested engine features the tray does not use

pub mod db;
pub mod engine;
pub mod files;
pub mod mirror;
pub mod planner;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod tests;

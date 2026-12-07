//! The stack's trust between its own services (`tools/agent/design/ownwing.md` § Trust inside the
//! stack). Two things every core server shares, kept here so they are written once:
//!
//! - [`proxy`]: the client's address. `X-Real-IP` is believed only from the proxy in front (Caddy,
//!   or the install's own: `OWNWING_PROXY_HOST`), found by its name in DNS; from anyone else the
//!   connection's own address counts. A middleware rewrites `X-Real-IP` to that address, so every
//!   handler behind it reads a header it can trust.
//! - [`service`]: the keys to each other's internal routes (`/internal/…`). One key per service that
//!   answers them, mounted only into it and the services that call it: an extension, which shares
//!   the stack's network, holds none.
//! - [`notify`] (feature `notify`): posting into OwnWing's notifications with OwnWing's key, and an
//!   app's own Notifications page relayed for its person (packages/contracts/notifications/README.md).
#[cfg(feature = "proxy")]
pub mod proxy;
#[cfg(feature = "notify")]
pub mod notify;
pub mod service;

#[cfg(feature = "proxy")]
pub use proxy::{Client, Proxy};
#[cfg(feature = "notify")]
pub use notify::{Notification, Notifier};
pub use service::ServiceKey;

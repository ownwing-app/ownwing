//! OwnWing's notifications for Files (packages/contracts/notifications/README.md, ADR 0019): what
//! Files posts (something shared with you, a file request that got a file, the drive running out of
//! space), written in the person's language and sent without making a request wait, and Files' own
//! Notifications page, relayed to OwnWing for the signed-in person and this app only.
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::Value;
use stack::notify::{ListQuery, Relay};
use stack::Notification;

use crate::api::{signed_in, App, R, St};
use crate::i18n::Translator;
use crate::links::Link;
use crate::session::Person;
use crate::share::Grant;
use crate::space::FAMILY;

/// How often each drive's free space is looked at.
pub const STORAGE_EVERY: Duration = Duration::from_secs(3600);

/// The drive is "low" when less than a tenth of the disk is free.
pub fn low(free: u64, total: u64) -> bool {
    total > 0 && free * 10 < total
}

impl App {
    /// This app's id at OwnWing.
    fn notify_id(&self) -> &str {
        &self.ownwing_id.client
    }

    /// Word and post a notification to `sub` in their language, in the background.
    fn notify(self: &Arc<Self>, sub: &str, words: impl FnOnce(&Translator) -> Notification + Send + 'static) {
        if !self.notifier.is_set() {
            return;
        }
        let (app, sub) = (self.clone(), sub.to_string());
        tokio::spawn(async move {
            let id = app.notify_id().to_string();
            app.notifier.notify(&sub, &id, |lang| words(&app.i18n.translator(lang))).await;
        });
    }
}

/// `by` shared `item` through `grant`: everyone it reaches (not `by`) hears of it.
pub fn shared(app: &Arc<App>, by: &Person, grant: &Grant, item: &str) {
    let (url, to) = if grant.grantee.kind == "family" {
        ("/family".to_string(), app.shares.family_subs())
    } else {
        (format!("/shared/{}", grant.id), vec![grant.grantee.sub.clone()])
    };
    for sub in to.into_iter().filter(|s| *s != by.sub) {
        let (name, item, url, key) = (by.name.clone(), item.to_string(), url.clone(), format!("share-{}", grant.id));
        app.notify(&sub, move |t| Notification::new("share", t.t("files.notify.share", "{name} shared “{item}” with you", &[("name", name.into()), ("item", item.into())])).url(url).key(key));
    }
}

/// Someone sent `file` through a file request: its owner (for the family's, whoever made the link) hears of it.
pub fn request_filled(app: &Arc<App>, link: &Link, folder: &str, from: &str, file: &str) {
    let (to, url) = if link.owner == FAMILY { (link.by.clone(), format!("/family/{}", link.node)) } else { (link.owner.clone(), format!("/drive/{}", link.node)) };
    let (from, file, folder) = (from.to_string(), file.to_string(), folder.to_string());
    app.notify(&to, move |t| {
        Notification::new("request.filled", t.t("files.notify.request_filled", "{name} sent “{file}”", &[("name", from.into()), ("file", file.into())]))
            .body(t.t("files.notify.request_filled_body", "To your file request “{folder}”", &[("folder", folder.into())]))
            .url(url)
    });
}

/// The drive of `sub` is nearly full.
pub fn storage_low(app: &Arc<App>, sub: &str, free: u64, total: u64) {
    let percent = (free * 100).checked_div(total).unwrap_or(0);
    app.notify(sub, move |t| {
        Notification::new("storage.low", t.t("files.notify.storage_low", "Your drive is almost full", &[]))
            .body(t.t("files.notify.storage_low_body", "Only {percent}% of the space is left.", &[("percent", percent.into())]))
            .url("/storage")
            .key("storage")
    });
}

/// Look at the free space under every open drive (housekeeping calls it hourly).
pub fn check_storage(app: &Arc<App>) {
    for s in app.open_spaces() {
        let (free, total) = s.disk();
        if low(free, total) {
            storage_low(app, &s.sub, free, total);
        }
    }
}

// ---------- Files' own Notifications page ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/api/notifications", get(list)).route("/api/notifications/read", post(read)).route("/api/notifications/clear", post(clear))
}

async fn list(State(app): St, headers: HeaderMap, Query(q): Query<ListQuery>) -> R<Response> {
    let p = signed_in(&headers, &app)?;
    Ok(app.notifier.relay(&p.sub, app.notify_id(), Relay::List(q)).await)
}

/// `{ids?}`: an empty body means all of them.
fn ids(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}

async fn read(State(app): St, headers: HeaderMap, body: Bytes) -> R<Response> {
    let p = signed_in(&headers, &app)?;
    Ok(app.notifier.relay(&p.sub, app.notify_id(), Relay::Read(&ids(&body))).await)
}

async fn clear(State(app): St, headers: HeaderMap, body: Bytes) -> R<Response> {
    let p = signed_in(&headers, &app)?;
    Ok(app.notifier.relay(&p.sub, app.notify_id(), Relay::Clear(&ids(&body))).await)
}

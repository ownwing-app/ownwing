//! OwnWing's notifications for Notes (packages/contracts/notifications/README.md, ADR 0019): a note
//! or folder shared with someone is posted to them in their own language, without making the request
//! wait, and Notes' own Notifications page is relayed to OwnWing for the signed-in person and this
//! app only.
use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use serde_json::Value;
use stack::Notification;
use stack::notify::{ListQuery, Relay};

use crate::api::{App, Me, R, St};
use crate::i18n::Translator;
use crate::store::{Grant, Library};

impl App {
    /// Word and post a notification to `sub` in their language, in the background (nothing without a runtime).
    fn notify(&self, sub: &str, words: impl FnOnce(&Translator) -> Notification + Send + 'static) {
        if !self.notifier.is_set() {
            return;
        }
        let Ok(rt) = tokio::runtime::Handle::try_current() else { return };
        let (notifier, i18n, id, sub) = (self.notifier.clone(), self.i18n.clone(), self.ownwing_id.client.clone(), sub.to_string());
        rt.spawn(async move {
            notifier.notify(&sub, &id, |lang| words(&i18n.translator(lang))).await;
        });
    }
}

/// `me` shared the note or folder `id` (of `lib`) with `added`: each person it reaches, but `me`, hears of it.
pub fn shared<'a>(app: &App, me: &Me, kind: &str, id: &str, lib: &Arc<Library>, added: impl Iterator<Item = &'a Grant>) {
    let added: Vec<&Grant> = added.collect();
    if added.is_empty() || !app.notifier.is_set() {
        return;
    }
    let name = {
        let c = lib.db.lock().unwrap();
        if kind == "folder" { lib.folder(&c, id).ok().flatten().map(|f| f.name) } else { lib.summary(&c, id).ok().flatten().map(|s| s.title) }.unwrap_or_default()
    };
    let (path, kind) = (format!("/{kind}/{id}"), kind.to_string());
    let key = format!("share-{id}");
    for g in added {
        let to: Vec<String> = if g.grantee.kind == "family" { app.sessions.people().into_iter().map(|(s, _, _)| s).collect() } else { vec![g.grantee.sub.clone()] };
        for sub in to.into_iter().filter(|s| s != me.sub()) {
            let (by, name, path, key, kind) = (me.person.name.clone(), name.clone(), path.clone(), key.clone(), kind.clone());
            app.notify(&sub, move |t| {
                let item = if name.trim().is_empty() { t.t("notes.notify.untitled", "Untitled note", &[]) } else { name };
                let title = if kind == "folder" {
                    t.t("notes.notify.share_folder", "{name} shared the folder “{item}” with you", &[("name", by.into()), ("item", item.into())])
                } else {
                    t.t("notes.notify.share", "{name} shared “{item}” with you", &[("name", by.into()), ("item", item.into())])
                };
                Notification::new("share", title).url(path).key(key)
            });
        }
    }
}

// ---------- Notes' own Notifications page ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/api/notifications", get(list)).route("/api/notifications/read", post(read)).route("/api/notifications/clear", post(clear))
}

async fn list(State(app): St, me: Me, Query(q): Query<ListQuery>) -> R<Response> {
    Ok(app.notifier.relay(me.sub(), &app.ownwing_id.client, Relay::List(q)).await)
}

/// `{ids?}`: an empty body means all of them.
fn ids(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}

async fn read(State(app): St, me: Me, body: Bytes) -> R<Response> {
    Ok(app.notifier.relay(me.sub(), &app.ownwing_id.client, Relay::Read(&ids(&body))).await)
}

async fn clear(State(app): St, me: Me, body: Bytes) -> R<Response> {
    Ok(app.notifier.relay(me.sub(), &app.ownwing_id.client, Relay::Clear(&ids(&body))).await)
}

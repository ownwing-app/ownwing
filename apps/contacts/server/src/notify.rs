//! Contacts' notifications (packages/contracts/notifications/README.md, ADR 0019): possible
//! duplicates after a contact is added or a file imported (`duplicates`), and the relay behind the
//! app's own Notifications page (the person of the session, the app `contacts`).
use axum::{
    Json,
    extract::{Query, State},
    response::Response,
};
use serde_json::Value;
use stack::Notification;
use stack::notify::{ListQuery, Relay};

use crate::api::{App, Me, St, duplicates_op};
use crate::store::Who;

const APP: &str = "contacts";

pub async fn list(State(app): St, Me(w): Me, Query(q): Query<ListQuery>) -> Response {
    app.notifier.relay(&w.sub, APP, Relay::List(q)).await
}

pub async fn read(State(app): St, Me(w): Me, Json(b): Json<Value>) -> Response {
    app.notifier.relay(&w.sub, APP, Relay::Read(&b)).await
}

pub async fn clear(State(app): St, Me(w): Me, Json(b): Json<Value>) -> Response {
    app.notifier.relay(&w.sub, APP, Relay::Clear(&b)).await
}

/// After a contact was added (`added`: its id) or an import finished (None): when the person's
/// contacts now hold duplicates (the same detection the Duplicates page shows), tells them how many
/// groups there are. A new contact says something only when it is part of one. One row, replaced
/// each time (key `duplicates`). Nothing is looked for when no notification could be posted.
pub fn duplicates_found(a: &App, w: &Who, added: Option<&str>) {
    if !a.notifier.is_set() {
        return;
    }
    let Ok(found) = duplicates_op(a, w) else { return };
    let groups = found["groups"].as_array().cloned().unwrap_or_default();
    let involved = added.is_none_or(|id| groups.iter().any(|g| g["contacts"].as_array().is_some_and(|c| c.iter().any(|x| x["id"].as_str() == Some(id)))));
    if groups.is_empty() || !involved {
        return;
    }
    let Ok(rt) = tokio::runtime::Handle::try_current() else { return };
    let (n, messages, sub, count) = (a.notifier.clone(), a.i18n.clone(), w.sub.clone(), groups.len());
    rt.spawn(async move {
        n.notify(&sub, APP, |code| {
            let t = messages.translator(code);
            Notification::new(
                "duplicates",
                t.t("contacts.notify.duplicates", "{count, plural, one {# possible duplicate} other {# possible duplicates}}", &[("count", count.into())]),
            )
            .body(t.t("contacts.notify.duplicates_body", "Some contacts look like the same person. Review them and merge what is the same.", &[]))
            .url("/duplicates")
            .key("duplicates")
        })
        .await;
    });
}

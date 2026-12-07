//! Calendar's and Reminders' notifications (packages/contracts/notifications/README.md, ADR 0019):
//! an invitation (`invitation`, app `calendar`), a reminder that came due (`reminder.due`, app
//! `reminders`), and the relay behind each app's own Notifications page (the person of the session,
//! the app of the host). Events with alarms (VALARM) post nothing: an alert is an occurrence of a
//! repeating event at a time before it, and this server expands those for the page only.
use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    response::Response,
};
use serde_json::Value;
use stack::Notification;
use stack::notify::{ListQuery, Relay};

use crate::api::{App, Me, St};
use crate::ical::{self, Comp};
use crate::model;
use crate::store;

pub async fn list(State(app): St, Me(w, which): Me, Query(q): Query<ListQuery>) -> Response {
    app.notifier.relay(&w.sub, which.id(), Relay::List(q)).await
}

pub async fn read(State(app): St, Me(w, which): Me, Json(b): Json<Value>) -> Response {
    app.notifier.relay(&w.sub, which.id(), Relay::Read(&b)).await
}

pub async fn clear(State(app): St, Me(w, which): Me, Json(b): Json<Value>) -> Response {
    app.notifier.relay(&w.sub, which.id(), Relay::Clear(&b)).await
}

/// The people an event file invites (its series' attendees), by id.
pub fn attendees(cal: &[Comp]) -> Vec<String> {
    model::parts(cal).master.map(|m| m.props_named("ATTENDEE").filter_map(model::sub_of).collect()).unwrap_or_default()
}

/// After an event was saved: tells each person it now invites (not `before`, not the one who
/// saved it) that they are invited. `calendar` is `<owner>/<slug>`, `name` the file's.
pub fn invited(a: &App, by: &store::Who, calendar: &str, name: &str, cal: &[Comp], before: &[String]) {
    let Some(m) = model::parts(cal).master else { return };
    let title = m.text("SUMMARY").unwrap_or_default();
    let organizer = if by.name.is_empty() { by.username.clone() } else { by.name.clone() };
    for sub in attendees(cal).into_iter().filter(|s| *s != by.sub && !before.contains(s)) {
        let (title, organizer) = (title.clone(), organizer.clone());
        let key = format!("invitation-{}", m.text("UID").unwrap_or_else(|| name.to_string()));
        let url = format!("/event/{calendar}/{name}");
        post(a, sub, "calendar", move |lang| {
            Notification::new(
                "invitation",
                lang.t("calendar.notify.invitation", "{name} invited you to {event}", &[("name", organizer.as_str().into()), ("event", title.as_str().into())]),
            )
            .url(url)
            .key(key)
        });
    }
}

/// Posts without waiting, in the person's language (`words` gets a translator for it); nothing
/// without a runtime (a plain thread).
fn post(a: &App, sub: String, app: &'static str, words: impl FnOnce(&ownwing::i18n::Translator) -> Notification + Send + 'static) {
    let Ok(rt) = tokio::runtime::Handle::try_current() else { return };
    let (n, messages) = (a.notifier.clone(), a.i18n.clone());
    rt.spawn(async move {
        n.notify(&sub, app, |code| words(&messages.translator(code))).await;
    });
}

/// Every minute: the reminders that came due since the last look (a clock started now, so a restart
/// never replays what was due before) and aren't done, told to the list's owner, one per reminder.
pub async fn due_reminders(app: Arc<App>) {
    let mut last = store::now_ms();
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        let now = store::now_ms();
        let (a, from) = (app.clone(), last);
        last = now;
        let _ = tokio::task::spawn_blocking(move || due_between(&a, from, now)).await;
    }
}

/// The reminders due in [from, to) (ms) that are open, each told to its list's owner.
pub fn due_between(a: &App, from: i64, to: i64) {
    let Ok(people) = a.store.people() else { return };
    for (sub, username, _) in people {
        for (slug, meta) in a.store.owned(&username, Some("reminders")) {
            let Ok(names) = a.store.due_between(&username, &slug, from, to) else { continue };
            for name in names {
                let Ok(Some((data, _))) = a.store.read(&username, &slug, &name) else { continue };
                let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
                let Some(m) = model::parts(&cal).master else { continue };
                let open = !m.text("STATUS").is_some_and(|s| s.eq_ignore_ascii_case("COMPLETED")) && m.prop("COMPLETED").is_none();
                // a day without a time of day is no moment to be told at
                let timed = m.prop("DUE").and_then(ical::when_of).is_some_and(|d| !d.is_date());
                if !open || !timed {
                    continue;
                }
                let (title, list) = (m.text("SUMMARY").unwrap_or_default(), meta.name.clone());
                let key = format!("due-{}", m.text("UID").unwrap_or_else(|| name.clone()));
                let url = format!("/reminder/{username}/{slug}/{name}");
                post(a, sub.clone(), "reminders", move |lang| {
                    Notification::new("reminder.due", lang.t("reminders.notify.due", "{title} is due", &[("title", title.as_str().into())]))
                        .body(lang.t("reminders.notify.due_in", "In {list}", &[("list", list.as_str().into())]))
                        .url(url)
                        .key(key)
                });
            }
        }
    }
}

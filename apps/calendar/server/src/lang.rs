//! The server's words in the person's language (ownwing-i18n): errors the JSON API sends and the
//! holidays' names are `t("calendar.x", "English", &[...])`. A request's language is the person's
//! own (their `locale` at OwnWing ID), else `Accept-Language`, else English; a task-local keeps it,
//! and [`carry`] takes it along to blocking threads. As Files does (`apps/files/server/src/lang.rs`).
use std::cell::RefCell;
use std::sync::Arc;

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use ownwing::i18n::{Arg, Messages};

use crate::api::App;

#[derive(Clone)]
struct Ctx {
    messages: Arc<Messages>,
    code: &'static str,
}

tokio::task_local! {
    static LANG: Ctx;
}

thread_local! {
    static BLOCKING: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

fn current() -> Option<Ctx> {
    BLOCKING.with(|b| b.borrow().clone()).or_else(|| LANG.try_with(Clone::clone).ok())
}

/// The message for `id` in this request's language, else the English given here.
pub fn t(id: &str, english: &str, args: &[(&str, Arg)]) -> String {
    match current() {
        Some(c) => c.messages.translator(c.code).t(id, english, args),
        None => Messages::default().translator("en").t(id, english, args),
    }
}

pub fn carry<T>(f: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let c = current();
    move || {
        let before = BLOCKING.with(|b| b.replace(c));
        let out = f();
        BLOCKING.with(|b| *b.borrow_mut() = before);
        out
    }
}

pub async fn layer(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let code = app.language(req.headers());
    LANG.scope(Ctx { messages: app.i18n.clone(), code }, next.run(req)).await
}

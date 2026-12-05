//! The server's words in the person's language (the ownwing-i18n skill): the messages the JSON API
//! sends ("That name is already taken", shown in toasts and on the phone) are worded with
//! `t("notes.err.x", "English", &[...])` where the error is raised. The language of a request is the
//! signed-in person's own (their `locale` at OwnWing ID), else `Accept-Language`, else English; a
//! middleware keeps it in a task-local. Work moved to a blocking thread carries it along through
//! [`carry`] (a task-local doesn't cross threads); outside a request (tests, the scan) it is English.
use std::cell::RefCell;
use std::sync::Arc;

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::api::App;
use crate::i18n::{Arg, Messages};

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

/// Wrap a closure bound for a blocking thread so it speaks this request's language there too.
pub fn carry<T>(f: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let c = current();
    move || {
        let before = BLOCKING.with(|b| b.replace(c));
        let out = f();
        BLOCKING.with(|b| *b.borrow_mut() = before);
        out
    }
}

/// Answer an API request in its language.
pub async fn layer(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let p = req.uri().path();
    if !(p.starts_with("/api/") || p.starts_with("/auth/")) {
        return next.run(req).await;
    }
    let code = app.translator(req.headers()).code;
    LANG.scope(Ctx { messages: app.i18n.clone(), code }, next.run(req)).await
}

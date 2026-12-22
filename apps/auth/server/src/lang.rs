//! The server's words in the person's language (the ownwing-i18n skill): the messages the API
//! sends a person ("That code is not right.") and the pages it renders itself. The language of a
//! request is the signed-in person's own (users.rs `locale`, Settings › General › Language; English
//! when there is no catalog for it), else
//! the browser's or phone's `Accept-Language`, else English. A middleware keeps it in a task-local,
//! so `t("id", "English", &[...])` anywhere in a handler answers in it, and outside a request (tests,
//! the command line) in English. `i18n.rs` is the shared runtime, a copy kept by `tools/scripts/i18n/i18n build`;
//! the catalogs are `locales/<code>.json` next to this crate (the Docker image ships them).
use std::path::Path;
use std::sync::{Arc, OnceLock};

use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};

use crate::AppState;
use crate::i18n::{Arg, Locale, Messages, accept_language, load_or_empty, locale};

static MESSAGES: OnceLock<Messages> = OnceLock::new();

tokio::task_local! {
    static LANG: &'static str;
}

/// Load the catalogs (at start); a missing folder means English everywhere.
pub fn init(dir: &str) {
    let _ = MESSAGES.set(load_or_empty(Path::new(dir)));
}

fn messages() -> &'static Messages {
    MESSAGES.get_or_init(Messages::default)
}

/// The language this request is answered in: its code (`zh_CN`), `en` outside a request.
pub fn code() -> &'static str {
    LANG.try_with(|c| *c).unwrap_or("en")
}

/// Run `f` in `code`'s language (an outside request's: a notification written for its person);
/// a language this server doesn't speak is English.
pub fn scoped<R>(code: &str, f: impl FnOnce() -> R) -> R {
    let code = messages().negotiate(Some(code), &[]);
    LANG.sync_scope(code, f)
}

/// That language, for `<html lang dir>`.
pub fn current() -> Locale {
    locale(code())
}

/// The message for `id` in this request's language, else the English given here.
pub fn t(id: &str, english: &str, args: &[(&str, Arg)]) -> String {
    messages().translator(code()).t(id, english, args)
}

/// Answer the request in its language: the person's own when a session or token says who they are,
/// else the one the browser asks for.
pub async fn layer(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    if path.starts_with("/assets/") || path.starts_with("/icons/") {
        return next.run(req).await;
    }
    let own = crate::api::caller(&st, req.headers()).and_then(|c| c.user.locale().map(str::to_string));
    let asked = accept_language(req.headers().get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or(""));
    let code = messages().negotiate(own.as_deref(), &asked);
    LANG.scope(code, next.run(req)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_outside_a_request_and_the_requests_language_inside() {
        assert_eq!(code(), "en");
        assert_eq!(current().dir, "ltr");
        let (c, dir) = LANG.sync_scope("ar", || (code(), current().dir));
        assert_eq!((c, dir), ("ar", "rtl"));
    }
}

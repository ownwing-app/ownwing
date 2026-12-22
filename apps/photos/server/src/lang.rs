//! The words the API sends a person (an error shown as a toast, the sorter's reasons, why a photo is
//! private) in their language (the ownwing-i18n skill). The language of a request is the signed-in
//! person's own (OwnWing's `locale`: behind the gateway it passes it in `x-photos-locale`, a library on
//! its own keeps it from sign-in and the `prefs` event), else the browser's or phone's
//! `Accept-Language`, else English. A middleware keeps it in a task-local, so `t("id", "English", &[..])`
//! anywhere in a handler answers in it, and outside a request (jobs, tests) in English. Machine-matched
//! strings (error codes such as `needs_password`, the backup protocol's reasons) are never translated.
use std::sync::RwLock;

use axum::{
    extract::{Request, State},
    http::header,
    middleware::Next,
    response::Response,
};

use crate::api::AppState;
use crate::i18n::{Arg, accept_language};

/// A library on its own: the owner's language, a BCP 47 tag (None: automatic).
static ACCOUNT: RwLock<Option<String>> = RwLock::new(None);

tokio::task_local! {
    static LANG: &'static str;
}

/// Remember the owner's language of a library on its own (at start, at sign-in, on a `prefs` event).
pub fn set_account(tag: Option<&str>) {
    if let Ok(mut a) = ACCOUNT.write() {
        *a = tag.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    }
}

fn account() -> Option<String> {
    ACCOUNT.read().ok().and_then(|a| a.clone())
}

/// The language this request is answered in: its code (`zh_CN`), `en` outside a request.
pub fn code() -> &'static str {
    LANG.try_with(|c| *c).unwrap_or("en")
}

/// The message for `id` in this request's language, else the English given here.
pub fn t(id: &str, english: &str, args: &[(&str, Arg)]) -> String {
    crate::page::messages().translator(code()).t(id, english, args)
}

/// The language for a request with these headers and this person's own choice (a BCP 47 tag, if any).
pub fn pick(h: &axum::http::HeaderMap, own: Option<&str>) -> &'static str {
    crate::page::messages().negotiate(own, &accept_language(h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or("")))
}

/// Run `f` answering in `code` (the gateway scopes `answer` this way; the library uses `layer`).
pub async fn scoped<F: std::future::Future>(code: &'static str, f: F) -> F::Output {
    LANG.scope(code, f).await
}

/// Answer the request in its language. A public link's visitor is nobody: their browser's language.
pub async fn layer(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let h = req.headers();
    let public = req.uri().path().starts_with("/api/public/");
    let own = if public {
        None
    } else {
        match &st.gateway {
            Some(secret) => crate::auth::gateway_locale(secret, h),
            None => account(),
        }
    };
    let asked = accept_language(h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or(""));
    let code = crate::page::messages().negotiate(own.as_deref(), &asked);
    LANG.scope(code, next.run(req)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_outside_a_request_and_the_requests_language_inside() {
        assert_eq!(code(), "en");
        assert_eq!(t("photos.api.x", "Hello {n}", &[("n", 2.into())]), "Hello 2");
        assert_eq!(LANG.sync_scope("ar", code), "ar");
    }
}

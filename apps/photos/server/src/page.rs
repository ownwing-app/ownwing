//! The page a person sees when they land on a sign-in answer in a browser and it went wrong: one
//! of OwnWing's quiet pages (the `ownwing-design` skill, brand-moments.md): a bird on OwnWing's blue
//! floor, a title, one sentence, one button, light and dark. API clients (the iPhone, `fetch`) keep their JSON: only a request whose
//! `Accept` names `text/html`, a browser's navigation, gets the page. Files carries
//! the same small page (`apps/files/server/src/page.rs`), and an extension's server carries it too.
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::sync::OnceLock;

use crate::i18n::{self, Messages, Translator};

const APP: &str = "Photos";

/// OwnWing's logo and the page's style (docs/brand/system writes both, and the birds).
const LOGO: &str = include_str!("moment/logo.svg");
const CSS: &str = include_str!("moment/moment.css");

/// The catalogs of this server's own pages (`server/locales/<code>.json`, written by
/// `tools/scripts/i18n/i18n build`; `PHOTOS_LOCALES` says where, `/app/locales` in the image). None there
/// means English.
#[cfg(not(test))]
pub fn messages() -> &'static Messages {
    static M: OnceLock<Messages> = OnceLock::new();
    M.get_or_init(|| i18n::load_or_empty(std::path::Path::new(&std::env::var("PHOTOS_LOCALES").unwrap_or_else(|_| "/app/locales".into()))))
}

/// In the tests: a server that speaks French, Arabic and Simplified Chinese, whatever this checkout has.
#[cfg(test)]
pub fn messages() -> &'static Messages {
    static M: OnceLock<Messages> = OnceLock::new();
    M.get_or_init(|| {
        let mut m = Messages::default();
        for code in ["fr", "ar", "zh_CN"] {
            m.add(code, "{}").expect("an empty catalog");
        }
        m
    })
}

/// The language of a page for this request: the one the signed-in person chose at OwnWing (English
/// when Photos doesn't speak it), else the browser's `Accept-Language`, else English. A share link's visitor has no session: the
/// browser's.
pub fn translator(h: &HeaderMap, session_locale: Option<&str>) -> Translator<'static> {
    let accept = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).map(i18n::accept_language).unwrap_or_default();
    messages().translator(messages().negotiate(session_locale, &accept))
}

/// Whether the request is a browser's page load (`Accept: text/html, …`), not an API call.
pub fn wants_html(h: &HeaderMap) -> bool {
    h.get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.split(',').any(|m| m.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("text/html")))
}

/// Why the page is here, which says the bird on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symbol {
    /// something broke (the server, a refused answer)
    Failed,
    /// it took too long, or was started elsewhere
    Expired,
    /// not allowed in
    Locked,
    /// OwnWing or the library isn't answering
    Offline,
}

impl Symbol {
    /// What each page says, as its scene: Tap mending it, the plug out of the wall, the sand run through, Luna at the gate.
    fn bird(self) -> &'static str {
        match self {
            Symbol::Failed => include_str!("moment/broken.svg"),
            Symbol::Offline => include_str!("moment/offline.svg"),
            Symbol::Expired => include_str!("moment/not-ready.svg"),
            Symbol::Locked => include_str!("moment/not-yours.svg"),
        }
    }
}

/// What went wrong, in the person's words, and the one way on.
pub struct Problem<'a> {
    pub symbol: Symbol,
    pub title: String,
    pub text: String,
    pub action: String,
    /// a path on this server (`/auth/login?next=…`, `/auth/apps`)
    pub href: &'a str,
}

pub fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            '\'' => "&#39;".into(),
            c => c.to_string(),
        })
        .collect()
}

/// The page: never cached, and nothing on it runs (no script, no outside resource).
pub fn problem(status: StatusCode, p: &Problem, tr: &Translator) -> Response {
    let html = format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><meta name="color-scheme" content="light dark"><meta name="robots" content="noindex"><title>{title} · {APP}</title><style>{CSS}</style></head><body><main class="ow-moment"><div class="ow-sky"><span class="ow-logo">{LOGO}</span>{bird}</div><div class="ow-column"><h1 class="ow-title">{title}</h1><p class="ow-text">{text}</p><a class="ow-btn" href="{href}">{action}</a></div></main></body></html>"#,
        lang = tr.lang,
        dir = tr.dir,
        title = esc(&p.title),
        bird = p.symbol.bird(),
        text = esc(&p.text),
        href = esc(p.href),
        action = esc(&p.action),
    );
    let mut r = (status, html).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_browser_page_load_gets_html() {
        let h = |a: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::ACCEPT, HeaderValue::from_str(a).unwrap());
            h
        };
        assert!(wants_html(&h("text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")));
        assert!(wants_html(&h("TEXT/HTML")));
        assert!(!wants_html(&h("*/*")));
        assert!(!wants_html(&h("application/json")));
        assert!(!wants_html(&HeaderMap::new()));
    }

    #[tokio::test]
    async fn the_page_escapes_what_it_prints() {
        let r = problem(StatusCode::BAD_REQUEST, &Problem { symbol: Symbol::Expired, title: "a<b".into(), text: "\"x\"".into(), action: "Try again".into(), href: "/auth/login?next=%2F&x=\"><script>" }, &messages().translator("en"));
        assert_eq!(r.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
        let body = String::from_utf8(axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
        assert!(body.contains("a&lt;b") && body.contains("&quot;x&quot;"));
        assert!(body.contains(r#"href="/auth/login?next=%2F&amp;x=&quot;&gt;&lt;script&gt;""#));
        assert!(!body.contains("<script>"));
    }
}

#[cfg(test)]
mod i18n_tests {
    use super::*;

    #[test]
    fn the_page_speaks_the_session_language_then_the_browsers() {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("ar;q=0.9, fr"));
        assert_eq!(translator(&h, Some("zh-Hans-CN")).code, "zh_CN", "the person's own choice wins");
        assert_eq!(translator(&h, None).code, "fr", "the most wanted of the browser's languages");
        assert_eq!(translator(&HeaderMap::new(), None).code, "en");
        assert_eq!(translator(&h, Some("not-a-tag")).code, "fr");
    }

    #[tokio::test]
    async fn the_page_carries_its_language_and_direction() {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("ar"));
        let tr = translator(&h, None);
        let p = Problem { symbol: Symbol::Failed, title: "t".into(), text: "x".into(), action: "a".into(), href: "/" };
        let body = String::from_utf8(axum::body::to_bytes(problem(StatusCode::BAD_REQUEST, &p, &tr).into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
        assert!(body.contains(r#"<html lang="ar" dir="rtl">"#));
    }
}

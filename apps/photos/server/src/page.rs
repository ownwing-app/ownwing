//! The page a person sees when they land on a sign-in answer in a browser and it went wrong: one
//! of OwnWing's brand moments (the `ownwing-design` skill, § Brand moments: the grouped `bg`, a
//! centred column, a symbol in a soft circle, a title, one sentence, one blue button, light and
//! dark, the system font). API clients (the iPhone, `fetch`) keep their JSON: only a request whose
//! `Accept` names `text/html`, a browser's navigation, gets the page. Files carries
//! the same small page (`apps/files/server/src/page.rs`), and an extension's server carries it too.
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use std::sync::OnceLock;

use crate::i18n::{self, Messages, Translator};

const APP: &str = "Photos";

/// Photos' mark (docs/brand/photos-mark.svg).
const MARK: &str = r##"<svg viewBox="0 0 120 120" aria-hidden="true"><defs><linearGradient id="gphotos" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFD54A"/><stop offset="1" stop-color="#FF9F0A"/></linearGradient><clipPath id="pf"><rect x="26" y="32" width="68" height="56" rx="12"/></clipPath></defs><rect width="120" height="120" rx="28" fill="url(#gphotos)"/><path d="M38 30 H82 A14 14 0 0 1 96 44 V76 A14 14 0 0 1 82 90 H38 A14 14 0 0 1 24 76 V44 A14 14 0 0 1 38 30 Z" fill="none" stroke="#FFFFFF" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/><circle cx="74" cy="48" r="8" fill="#FFF1C4"/><g clip-path="url(#pf)"><path d="M20 96 V90 L50 61 A4 4 0 0 1 56 61 L66 73 L73 66 A4 4 0 0 1 79 66 L100 90 V96 Z" fill="#FFFFFF"/></g></svg>"##;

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

/// The symbol in the soft circle: red only for a real failure, grey otherwise.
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
    fn svg(self) -> &'static str {
        match self {
            Symbol::Failed => r#"<path d="M15 8.5v8"/><circle cx="15" cy="21.5" r=".6" fill="currentColor"/><circle cx="15" cy="15" r="12"/>"#,
            Symbol::Expired => r#"<circle cx="15" cy="15" r="12"/><path d="M15 8.5V15l4.5 3"/>"#,
            Symbol::Locked => r#"<rect x="7" y="13" width="16" height="12" rx="3"/><path d="M10.5 13V10a4.5 4.5 0 0 1 9 0v3"/>"#,
            Symbol::Offline => r#"<path d="M9 22h12.5a5.5 5.5 0 0 0 .9-10.93A7.5 7.5 0 0 0 8.1 13.1 4.5 4.5 0 0 0 9 22Z"/><path d="M5 5l20 20"/>"#,
        }
    }
    fn tone(self) -> &'static str {
        if self == Symbol::Failed { "symbol danger" } else { "symbol" }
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
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><meta name="color-scheme" content="light dark"><meta name="robots" content="noindex"><title>{title} · {APP}</title><style>{CSS}</style></head><body><main><section class="card"><div class="{tone}"><svg viewBox="0 0 30 30" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{symbol}</svg></div><h1>{title}</h1><p>{text}</p><a class="btn" href="{href}">{action}</a></section><p class="foot">{MARK}<span>{foot}</span></p></main></body></html>"#,
        lang = tr.lang,
        dir = tr.dir,
        foot = esc(&tr.t("photos.page.foot", "{app} · with OwnWing", &[("app", APP.into())])),
        title = esc(&p.title),
        tone = p.symbol.tone(),
        symbol = p.symbol.svg(),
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

/// OwnWing's tokens (light, then dark) and the error column.
const CSS: &str = r#":root{color-scheme:light dark;--accent:#1068F0;--bg:#F2F2F7;--card:#FFFFFF;--card-2:#F2F2F7;--label:#000000;--label-2:rgb(60 60 67/.6);--danger:#FF3B30}@media(prefers-color-scheme:dark){:root{--accent:#3D8BFF;--bg:#000000;--card:#1C1C1E;--card-2:#2C2C2E;--label:#FFFFFF;--label-2:rgb(235 235 245/.6);--danger:#FF453A}}*{box-sizing:border-box}html{background:var(--bg)}body{margin:0;min-height:100vh;min-height:100dvh;display:grid;place-items:center;padding:max(32px,env(safe-area-inset-top)) 16px max(32px,env(safe-area-inset-bottom));background:var(--bg);color:var(--label);font:16px/1.4 -apple-system,BlinkMacSystemFont,"SF Pro Text","SF Pro Display","Inter",system-ui,sans-serif;-webkit-font-smoothing:antialiased;-webkit-text-size-adjust:100%}main{width:100%;max-width:400px;display:grid;justify-items:center;text-align:center}.card{width:100%;background:var(--card);border-radius:12px;padding:32px 20px 20px}.symbol{width:64px;height:64px;margin:0 auto 16px;border-radius:50%;display:grid;place-items:center;background:var(--card-2);color:var(--label-2)}.symbol svg{width:30px;height:30px}.symbol.danger{background:color-mix(in srgb,var(--danger) 14%,transparent);color:var(--danger)}h1{margin:0;font-size:22px;line-height:28px;font-weight:600;letter-spacing:-.26px}.card p{margin:8px 0 24px;font-size:15px;line-height:20px;color:var(--label-2)}.btn{display:flex;align-items:center;justify-content:center;width:100%;height:50px;border-radius:12px;background:var(--accent);color:#FFFFFF;font-size:17px;font-weight:600;text-decoration:none;-webkit-tap-highlight-color:transparent;transition:opacity .15s}.btn:hover{opacity:.9}.btn:active{opacity:.75}.btn:focus-visible{outline:3px solid color-mix(in srgb,var(--accent) 45%,transparent);outline-offset:2px}.foot{margin:20px 0 0;display:inline-flex;align-items:center;gap:8px;font-size:13px;line-height:18px;color:var(--label-2)}.foot svg{width:18px;height:18px;flex:none}"#;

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

//! The few pages OwnWing's server renders itself, for a browser that lands on an address where the
//! web app can't help: an authorize request it can't send back to the app (an unknown app, an address
//! that isn't the app's), and a protected site's sign-in that went wrong (the outpost). They are
//! OwnWing's quiet pages (`.claude/skills/ownwing-design`, brand-moments.md): a bird on the blue floor,
//! what happened, what to do, one button; light and dark. Anything that isn't a browser page still gets the API's JSON.
use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::api::err;
use crate::lang::current;

/// Whether the request is a browser opening a page (its `Accept` puts HTML first or lists it).
pub fn wants_html(headers: &HeaderMap) -> bool {
    headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()).is_some_and(|a| a.contains("text/html"))
}

/// What went wrong, for a person: `title` says what happened, `text` what to do, `action` where the
/// one button goes. `danger`: a real failure (Owen asleep), otherwise Owen thinking.
pub struct Problem<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub action: (&'a str, &'a str),
    pub danger: bool,
}

/// The error as a page for a browser, or as `{ok:false, error}` for anything else.
pub fn problem(headers: &HeaderMap, status: StatusCode, msg: &str, p: Problem) -> Response {
    if !wants_html(headers) {
        return err(status, msg);
    }
    let mut r = (status, render(&p)).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&csp()) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    r
}

/// The one line of script the page has: Appearance, as this browser last chose it on this host.
const THEME: &str = r#"try{var t=localStorage.getItem("ownwing-theme");if(t)document.documentElement.dataset.theme=t}catch(e){}"#;

/// The page's own policy: its inline style, that one script by its hash, nothing else (it may be
/// served on a protected site's host, by the outpost).
fn csp() -> String {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let hash = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(THEME.as_bytes()));
    format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'sha256-{hash}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// The page itself: no script but the one line that honours Appearance on OwnWing's own host.
pub fn render(p: &Problem) -> String {
    let bird = if p.danger { include_str!("moment/owen-sleep.svg") } else { include_str!("moment/owen-think.svg") };
    let l = current();
    format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="robots" content="noindex"><title>{title} · OwnWing</title><script>{THEME}</script><style>{CSS}</style></head><body><main class="ow-moment"><div class="ow-sky"><span class="ow-logo">{LOGO}</span>{bird}</div><div class="ow-column"><h1 class="ow-title">{title}</h1><p class="ow-text">{text}</p><a class="ow-btn" href="{href}">{label}</a></div></main></body></html>"#,
        title = esc(p.title),
        text = esc(p.text),
        href = esc(p.action.1),
        label = esc(p.action.0),
        lang = l.bcp47,
        dir = l.dir,
    )
}

/// OwnWing's logo and the page's style (docs/brand/system writes both, and the birds).
const LOGO: &str = include_str!("moment/logo.svg");
const CSS: &str = include_str!("moment/moment.css");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_gets_a_page_and_anything_else_json() {
        let p = || Problem { title: "This app isn't known here", text: "Open it <again>.", action: ("Back to OwnWing", "/"), danger: false };
        let mut h = HeaderMap::new();
        assert_eq!(problem(&h, StatusCode::BAD_REQUEST, "Unknown app.", p()).headers()[header::CONTENT_TYPE], "application/json");
        h.insert(header::ACCEPT, HeaderValue::from_static("text/html,application/xhtml+xml,*/*;q=0.8"));
        let r = problem(&h, StatusCode::BAD_REQUEST, "Unknown app.", p());
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
        assert!(r.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
        let html = render(&p());
        assert!(html.contains("Open it &lt;again&gt;.") && !html.contains("<again>"));
    }

    #[test]
    fn the_page_runs_only_its_own_line_of_script() {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT, HeaderValue::from_static("text/html"));
        let r = problem(&h, StatusCode::BAD_REQUEST, "x", Problem { title: "t", text: "x", action: ("a", "/"), danger: true });
        let csp = r.headers()[header::CONTENT_SECURITY_POLICY].to_str().unwrap().to_string();
        assert!(csp.starts_with("default-src 'none'") && csp.contains("frame-ancestors 'none'"), "{csp}");
        // the hash is of the script the page carries, byte for byte
        use base64::Engine;
        use sha2::{Digest, Sha256};
        let html = render(&Problem { title: "t", text: "x", action: ("a", "/"), danger: true });
        let script = html.split("<script>").nth(1).unwrap().split("</script>").next().unwrap();
        let want = format!("'sha256-{}'", base64::engine::general_purpose::STANDARD.encode(Sha256::digest(script.as_bytes())));
        assert!(csp.contains(&want), "{csp}");
        assert_eq!(html.matches("<script").count(), 1);
    }
}

//! The few pages OwnWing ID's server renders itself, for a browser that lands on an address where the
//! web app can't help: an authorize request it can't send back to the app (an unknown app, an address
//! that isn't the app's), and a protected site's sign-in that went wrong (the outpost). They follow
//! OwnWing's error page (`.claude/skills/ownwing-design` § Brand moments): the grouped background, a
//! symbol in a soft circle, what happened, what to do, one button; light and dark, the same tokens
//! as the web app's `styles.css`. Anything that isn't a browser page still gets the API's JSON.
use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::api::err;
use crate::lang::{current, t};

/// Whether the request is a browser opening a page (its `Accept` puts HTML first or lists it).
pub fn wants_html(headers: &HeaderMap) -> bool {
    headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()).is_some_and(|a| a.contains("text/html"))
}

/// What went wrong, for a person: `title` says what happened, `text` what to do, `action` where the
/// one button goes. `danger`: a real failure (a red symbol), otherwise a calm grey one.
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
const THEME: &str = r#"try{var t=localStorage.getItem("hid-theme");if(t)document.documentElement.dataset.theme=t}catch(e){}"#;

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

/// The page itself: no script but the one line that honours Appearance on OwnWing ID's own host.
pub fn render(p: &Problem) -> String {
    let symbol = if p.danger { SYMBOL_ALERT } else { SYMBOL_INFO };
    let l = current();
    format!(
        r#"<!doctype html><html lang="{lang}" dir="{dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"><meta name="robots" content="noindex"><title>{title} · OwnWing ID</title><script>{THEME}</script><style>{CSS}</style></head><body><main><div class="col"><span class="symbol{danger}">{symbol}</span><h1>{title}</h1><p>{text}</p><a class="btn" href="{href}">{label}</a></div><p class="foot"><svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/></svg>OwnWing ID · {private}</p></main></body></html>"#,
        title = esc(p.title),
        text = esc(p.text),
        href = esc(p.action.1),
        label = esc(p.action.0),
        danger = if p.danger { " danger" } else { "" },
        lang = l.bcp47,
        dir = l.dir,
        private = esc(&t("brand.private", "private to your server", &[])),
    )
}

const SYMBOL_INFO: &str = r#"<svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5M12 7.6h.01"/></svg>"#;
const SYMBOL_ALERT: &str = r#"<svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10.3 4.2L2.9 17.5A2 2 0 0 0 4.6 20.5h14.8a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z"/><path d="M12 9.5v4.5M12 17.2h.01"/></svg>"#;

/// OwnWing's tokens (apps/auth/web/src/styles.css), light, dark and the Appearance switch.
const CSS: &str = concat!(
    ":root{--accent:#1068F0;--bg:#F2F2F7;--label:#000;--label-2:rgb(60 60 67/.6);--fill:rgb(120 120 128/.16);--danger:#FF3B30;color-scheme:light}",
    "@media (prefers-color-scheme:dark){:root:not([data-theme=light]){--accent:#3D8BFF;--bg:#000;--label:#fff;--label-2:rgb(235 235 245/.6);--fill:rgb(120 120 128/.32);--danger:#FF453A;color-scheme:dark}}",
    ":root[data-theme=dark]{--accent:#3D8BFF;--bg:#000;--label:#fff;--label-2:rgb(235 235 245/.6);--fill:rgb(120 120 128/.32);--danger:#FF453A;color-scheme:dark}",
    "*{box-sizing:border-box}html,body{margin:0;background:var(--bg);color:var(--label);font:16px/1.4 -apple-system,BlinkMacSystemFont,\"SF Pro Text\",\"Inter\",system-ui,sans-serif;-webkit-font-smoothing:antialiased}",
    "main{min-height:100dvh;display:grid;grid-template-rows:1fr auto;justify-items:center;padding:40px 16px 20px}",
    ".col{width:min(400px,100%);align-self:center;display:grid;justify-items:center;gap:12px;text-align:center;padding:24px 0 32px}",
    ".symbol{display:grid;place-items:center;width:72px;height:72px;border-radius:50%;background:var(--fill);color:var(--label-2)}",
    ".symbol.danger{background:color-mix(in srgb,var(--danger) 14%,transparent);color:var(--danger)}",
    "h1{margin:6px 0 0;font-size:32px;line-height:1.15;font-weight:700;letter-spacing:-.4px}",
    "p{margin:0;color:var(--label-2);max-width:340px}",
    ".btn{margin-top:16px;display:flex;align-items:center;justify-content:center;width:100%;min-height:50px;border-radius:12px;background:var(--accent);color:#fff;font-size:17px;font-weight:600;text-decoration:none}",
    ".foot{display:flex;gap:6px;align-items:center;font-size:12px;color:var(--label-2);padding-top:12px}",
);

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

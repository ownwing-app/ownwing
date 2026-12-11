//! Signing in through the system browser (RFC 8252): a listener on `127.0.0.1:<any port>`.
//!
//! 1. The browser opens `http://127.0.0.1:<port>/`: a small page asks for the OwnWing address
//!    (filled in when known) and sends it to `/start`;
//! 2. `/start?id=<address>` → 302 to OwnWing's sign-in (`start` gives the address, with the
//!    redirect `http://127.0.0.1:<port>/auth/callback`);
//! 3. OwnWing sends the browser back to `/auth/callback?code&state&iss`: a "you can close this
//!    window" page, and the full callback address goes back to the app.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use crate::words::{t, tf};

/// One request line → (path, query pairs).
pub fn parse_request(line: &str) -> Option<(String, Vec<(String, String)>)> {
    let mut parts = line.split(' ');
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    Some((path.to_string(), url::form_urlencoded::parse(q.as_bytes()).into_owned().collect()))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// OwnWing's brand moment for these pages: one template for the Mac and Windows, with OwnWing's tile.
const PAGE: &str = include_str!("../../page.html");
const MARK: &str = include_str!("../../../../docs/brand/ownwing-icon.svg");

/// The template filled: every text is escaped here; `content` is markup built from escaped text.
fn page(title: &str, body: &str, badge: &str, content: &str, foot: &str) -> String {
    let (lang, rtl) = crate::words::page_lang();
    [
        ("{{lang}}", lang.as_str()), ("{{dir}}", if rtl { "rtl" } else { "ltr" }),
        ("{{title}}", &html_escape(title)), ("{{body}}", &html_escape(body)), ("{{badge}}", badge),
        ("{{content}}", content), ("{{foot}}", &html_escape(foot)), ("{{mark}}", MARK),
    ]
    .iter()
    .fold(PAGE.to_string(), |p, (k, v)| p.replace(k, v))
}

/// The first page: the OwnWing address, with a sentence above it when something went wrong.
pub fn ask_page(known: Option<&str>, problem: Option<&str>) -> String {
    let form = format!(
        "<form action=\"/start\"><p class=\"problem\">{problem}</p><label for=\"id\">{label}</label>\
<input id=\"id\" name=\"id\" type=\"url\" dir=\"ltr\" required autofocus placeholder=\"https://ownwing.example.com\" value=\"{value}\"><button>{go}</button></form>",
        problem = html_escape(problem.unwrap_or("")),
        label = html_escape(&t("drive.signin.address", "OwnWing address")),
        value = html_escape(known.unwrap_or("")),
        go = html_escape(&t("drive.signin.continue", "Continue")),
    );
    page(
        &t("drive.signin.title", "Sign in to OwnWing Drive"),
        &t("drive.signin.lead", "Your OwnWing address: the one you sign in at, like https://ownwing.example.com."),
        "",
        &form,
        "OwnWing Drive",
    )
}

fn done_page(ok: bool, host: &str) -> String {
    let (title, text) = if ok {
        (t("drive.signin.done", "You're signed in"), t("drive.signin.close", "You can close this window. OwnWing Drive is connecting your files."))
    } else {
        (t("drive.signin.failed", "Sign-in didn't finish"), t("drive.signin.again", "Close this window and choose Sign in again from OwnWing Drive's icon."))
    };
    let foot = if host.is_empty() { "OwnWing Drive".to_string() } else { tf("drive.page.foot", "OwnWing · {host} · private to your server", &[("host", host)]) };
    page(&title, &text, if ok { "ok" } else { "failed" }, "", &foot)
}

fn respond(stream: &mut std::net::TcpStream, status: &str, extra: &str, body: &str) {
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n{body}", body.len());
}

/// Serves the sign-in on `listener` until the callback comes (or `wait` passes). `start` gets the
/// address typed and the redirect URI, and answers OwnWing's sign-in address (or a sentence to
/// show). Returns (the OwnWing address, the full callback address).
pub fn serve(listener: &TcpListener, known: Option<&str>, wait: Duration, start: &mut dyn FnMut(&str, &str) -> Result<String, String>) -> Option<(String, String)> {
    let port = listener.local_addr().ok()?.port();
    let redirect = crate::logic::loopback_redirect(port);
    let deadline = Instant::now() + wait;
    let mut id_url: Option<String> = known.map(str::to_string);
    listener.set_nonblocking(true).ok()?;
    while Instant::now() < deadline {
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(_) => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        let Some((path, q)) = parse_request(line.trim_end()) else {
            respond(&mut stream, "405 Method Not Allowed", "", "");
            continue;
        };
        let get = |k: &str| q.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        match path.as_str() {
            "/" => respond(&mut stream, "200 OK", "", &ask_page(id_url.as_deref(), None)),
            "/start" => {
                let addr = get("id").unwrap_or_default().trim().trim_end_matches('/').to_string();
                match start(&addr, &redirect) {
                    Ok(to) => {
                        id_url = Some(addr);
                        respond(&mut stream, "302 Found", &format!("Location: {to}\r\n"), "");
                    }
                    Err(msg) => respond(&mut stream, "200 OK", "", &ask_page(Some(&addr), Some(&msg))),
                }
            }
            "/auth/callback" => {
                let ok = get("code").is_some();
                let host = id_url.as_deref().map(|u| u.trim_start_matches("https://").trim_start_matches("http://")).unwrap_or("");
                respond(&mut stream, "200 OK", "", &done_page(ok, host));
                let rest = line.split(' ').nth(1).unwrap_or("");
                return id_url.map(|i| (i, format!("http://127.0.0.1:{port}{rest}")));
            }
            _ => respond(&mut stream, "404 Not Found", "", ""),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn request_lines() {
        let (p, q) = parse_request("GET /auth/callback?code=hac_1&state=s%20t HTTP/1.1").unwrap();
        assert_eq!(p, "/auth/callback");
        assert_eq!(q, [("code".to_string(), "hac_1".to_string()), ("state".to_string(), "s t".to_string())]);
        assert!(parse_request("POST / HTTP/1.1").is_none());
        assert!(ask_page(Some("\"><script>"), Some("<i>")).contains("&quot;&gt;&lt;script&gt;"));
        assert!(!ask_page(None, Some("<i>")).contains("<i>"));
        // OwnWing's page: the tile, the badge, every slot filled
        let done = done_page(true, "ownwing.example.com");
        assert!(done.contains("linearGradient") && done.contains("badge ok") && done.contains("ownwing.example.com") && !done.contains("{{"));
        assert!(done_page(false, "").contains("badge failed"));
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn the_browser_goes_round_once() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || {
            let first = get(port, "/");
            assert!(first.contains("<form action=\"/start\">") && !first.contains("{{"), "{first}");
            let bad = get(port, "/start?id=nope");
            assert!(bad.starts_with("HTTP/1.1 200") && bad.contains("That address"), "{bad}");
            let r = get(port, "/start?id=https%3A%2F%2Fownwing.example.com%2F");
            assert!(r.starts_with("HTTP/1.1 302") && r.contains("Location: https://ownwing.example.com/oauth/authorize?redirect_uri=http://127.0.0.1:"), "{r}");
            get(port, "/auth/callback?code=hac_9&state=abc&iss=https%3A%2F%2Fownwing.example.com")
        });
        let got = serve(&l, None, Duration::from_secs(20), &mut |id, redirect| if id.starts_with("https://") { Ok(format!("{id}/oauth/authorize?redirect_uri={redirect}")) } else { Err("That address isn't one.".into()) }).unwrap();
        assert!(browser.join().unwrap().contains("signed in"));
        assert_eq!(got.0, "https://ownwing.example.com");
        assert_eq!(got.1, format!("http://127.0.0.1:{port}/auth/callback?code=hac_9&state=abc&iss=https%3A%2F%2Fownwing.example.com"));
    }

    #[test]
    fn gives_up_after_the_wait() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(serve(&l, None, Duration::from_millis(200), &mut |_, _| Err("x".into())).is_none());
    }
}

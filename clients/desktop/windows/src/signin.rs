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
use std::time::Duration;

use crate::words::t;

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

/// The first page: the OwnWing address.
pub fn ask_page(known: Option<&str>) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>OwnWing</title>\
<style>body{{font:16px system-ui;max-width:28rem;margin:4rem auto;padding:0 1rem;color:#1d1d1f}}input,button{{font:inherit;width:100%;padding:.6rem;margin:.4rem 0;box-sizing:border-box;border-radius:10px;border:1px solid #c7c7cc}}button{{background:#0a84ff;color:#fff;border:0}}\
@media(prefers-color-scheme:dark){{body{{background:#000;color:#f5f5f7}}input{{background:#1c1c1e;color:#f5f5f7;border-color:#3a3a3c}}}}</style>\
<h1>{title}</h1><p>{lead}</p><form action=/start><label>{label}<input name=id type=url required placeholder='https://ownwing.example.com' value=\"{value}\"></label><button>{go}</button></form>",
        title = html_escape(&t("desktop.signin.title", "Sign in to OwnWing")),
        lead = html_escape(&t("desktop.signin.lead", "Your OwnWing address: the one you sign in at, like https://ownwing.example.com.")),
        label = html_escape(&t("desktop.signin.address", "OwnWing address")),
        value = html_escape(known.unwrap_or("")),
        go = html_escape(&t("desktop.signin.continue", "Continue")),
    )
}

fn done_page(ok: bool) -> String {
    let (title, text) = if ok {
        (t("desktop.signin.done", "You're signed in"), t("desktop.signin.close", "You can close this window. OwnWing is setting up your files."))
    } else {
        (t("desktop.signin.failed", "Sign-in didn't finish"), t("desktop.signin.again", "Close this window and choose Sign in again from OwnWing's icon."))
    };
    format!("<!doctype html><meta charset=utf-8><title>OwnWing</title><style>body{{font:16px system-ui;max-width:28rem;margin:4rem auto;padding:0 1rem}}@media(prefers-color-scheme:dark){{body{{background:#000;color:#f5f5f7}}}}</style><h1>{}</h1><p>{}</p>", html_escape(&title), html_escape(&text))
}

fn respond(stream: &mut std::net::TcpStream, status: &str, extra: &str, body: &str) {
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n{body}", body.len());
}

/// Serves the sign-in on `listener` until the callback comes (or 10 minutes pass). `start` gets
/// the address typed and the redirect URI, and answers OwnWing's sign-in address (or a sentence
/// to show). Returns (the OwnWing address, the full callback address).
pub fn serve(listener: &TcpListener, known: Option<&str>, start: &mut dyn FnMut(&str, &str) -> Result<String, String>) -> Option<(String, String)> {
    let port = listener.local_addr().ok()?.port();
    let redirect = format!("http://127.0.0.1:{port}/auth/callback");
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    let mut id_url: Option<String> = known.map(str::to_string);
    listener.set_nonblocking(false).ok()?;
    while std::time::Instant::now() < deadline {
        let Ok((mut stream, _)) = listener.accept() else { continue };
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
            "/" => respond(&mut stream, "200 OK", "", &ask_page(id_url.as_deref())),
            "/start" => {
                let addr = get("id").unwrap_or_default().trim().trim_end_matches('/').to_string();
                match start(&addr, &redirect) {
                    Ok(to) => {
                        id_url = Some(addr);
                        respond(&mut stream, "302 Found", &format!("Location: {to}\r\n"), "");
                    }
                    Err(msg) => respond(&mut stream, "200 OK", "", &format!("<p>{}</p>{}", html_escape(&msg), ask_page(Some(&addr)))),
                }
            }
            "/auth/callback" => {
                let ok = get("code").is_some();
                respond(&mut stream, "200 OK", "", &done_page(ok));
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
        assert!(ask_page(Some("\"><script>")).contains("&quot;&gt;&lt;script&gt;"));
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
            assert!(get(port, "/").contains("<form action=/start>"));
            let r = get(port, "/start?id=https%3A%2F%2Fownwing.example.com%2F");
            assert!(r.starts_with("HTTP/1.1 302") && r.contains("Location: https://ownwing.example.com/oauth/authorize?redirect_uri=http://127.0.0.1:"), "{r}");
            get(port, "/auth/callback?code=hac_9&state=abc&iss=https%3A%2F%2Fownwing.example.com")
        });
        let got = serve(&l, None, &mut |id, redirect| Ok(format!("{id}/oauth/authorize?redirect_uri={redirect}"))).unwrap();
        assert!(browser.join().unwrap().contains("signed in"));
        assert_eq!(got.0, "https://ownwing.example.com");
        assert_eq!(got.1, format!("http://127.0.0.1:{port}/auth/callback?code=hac_9&state=abc&iss=https%3A%2F%2Fownwing.example.com"));
    }
}

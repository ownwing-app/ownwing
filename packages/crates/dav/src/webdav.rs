//! WebDAV for Files (Class 1 and 2, RFC 4918): the protocol over a [`Fs`] the app implements on its
//! own drive. Same crate, same XML ([`crate::xml`]) and same app-password check ([`crate::auth`]) as
//! CalDAV and CardDAV; what differs is the model: a tree of folders and files named by path, not
//! collections of objects.
//!
//! Split with the app, because file bodies are the app's to stream: **`GET`, `HEAD` and `PUT` stay in
//! the app** (ranges, large uploads, versions, the quota); it calls [`WebDav::path`] to read the
//! URL and [`WebDav::check_write`] before a `PUT` (read-only passwords, locks). Everything else
//! (`OPTIONS`, `PROPFIND`, `PROPPATCH`, `MKCOL`, `DELETE`, `COPY`, `MOVE`, `LOCK`, `UNLOCK`) is
//! [`WebDav::handle`]. Locks live in memory (a restart drops them, as clients expect); they are
//! kept per person, so two devices of one person see each other's locks.
//!
//! The clients it is written for (their requests are in `tests.rs`): macOS Finder (locks before it
//! saves, `quota-*` properties), Windows Explorer's WebClient (`OPTIONS` on the root, `MS-Author-Via`,
//! the `Win32*` properties and a `PROPPATCH` of them after each upload) and rclone.
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use http::{HeaderMap, StatusCode, header};

use crate::Response;
use crate::auth::Principal;
use crate::xml::{self, DAV, El, Name};

/// Microsoft's property namespace (Windows Explorer asks for and sets `Win32*` times).
const MS: &str = "urn:schemas-microsoft-com:";

/// A file or folder, as the drive tells it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// its name (the last path segment; empty for the root)
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// ms since 1970
    pub modified: i64,
    pub created: i64,
    /// quoted, as in an `ETag` header
    pub etag: String,
    pub content_type: String,
}

/// Why the drive refused.
#[derive(Clone, Debug, PartialEq)]
pub enum FsError {
    NotFound,
    /// 403: read-only folder, a name kept for the server, the Vault
    Forbidden(String),
    /// 409: the parent is missing, or a name is taken in the way
    Conflict(String),
    /// 507
    Full,
    Invalid(String),
    Internal(String),
}

pub type FsResult<T> = Result<T, FsError>;

/// A person's drive. Paths are normalised (`a/b/c`, no leading or trailing slash, never `.` or
/// `..`; the root is `""`), and every call is that person's own.
pub trait Fs {
    fn stat(&self, path: &str) -> FsResult<Option<Entry>>;
    /// A folder's members (the app leaves out what is never shown).
    fn list(&self, path: &str) -> FsResult<Vec<Entry>>;
    /// A new folder: its parent exists (the caller checked).
    fn mkcol(&self, path: &str) -> FsResult<()>;
    /// To the trash.
    fn delete(&self, path: &str) -> FsResult<()>;
    /// `replace`: something is at `to` and goes (to the trash) first.
    fn copy(&self, from: &str, to: &str, replace: bool) -> FsResult<()>;
    fn rename(&self, from: &str, to: &str, replace: bool) -> FsResult<()>;
    /// A client's modified time (`PROPPATCH`).
    fn set_modified(&self, path: &str, ms: i64) -> FsResult<()>;
    /// `(used, available)` bytes, for `quota-*`.
    fn quota(&self) -> Option<(u64, u64)> {
        None
    }
}

// ---------- locks ----------

#[derive(Clone, Debug)]
struct Lock {
    token: String,
    /// the person (`sub`): locks are on their drive
    who: String,
    path: String,
    deep: bool,
    exclusive: bool,
    /// the owner's `<owner>` content, as the client sent it
    owner: String,
    expires: Instant,
    secs: u64,
}

/// The longest a lock lives without a refresh.
pub const MAX_LOCK_SECS: u64 = 86_400;
const DEFAULT_LOCK_SECS: u64 = 3600;

#[derive(Default)]
struct Locks(Mutex<Vec<Lock>>);

fn under(path: &str, ancestor: &str) -> bool {
    ancestor.is_empty() || path == ancestor || path.strip_prefix(ancestor).is_some_and(|r| r.starts_with('/'))
}

impl Locks {
    fn live<R>(&self, f: impl FnOnce(&mut Vec<Lock>) -> R) -> R {
        let mut l = self.0.lock().unwrap();
        let now = Instant::now();
        l.retain(|k| k.expires > now);
        f(&mut l)
    }

    /// The locks that stop a write to `path` unless the client holds their token: on it, above it
    /// (deep), and, for a `deep` change (a delete or move of a folder), below it.
    fn blocking(&self, who: &str, path: &str, deep: bool, tokens: &[String]) -> Option<Lock> {
        self.live(|l| l.iter().find(|k| k.who == who && !tokens.contains(&k.token) && (under(path, &k.path) && (k.path == path || k.deep) || deep && under(&k.path, path))).cloned())
    }
}

/// The lock tokens an `If` header names (`(<opaquelocktoken:…>)`, `<urn:uuid:…>`).
fn tokens(h: &HeaderMap) -> Vec<String> {
    let mut out = vec![];
    for v in h.get_all("if") {
        let Ok(s) = v.to_str() else { continue };
        let mut rest = s;
        while let Some(a) = rest.find('<') {
            let Some(b) = rest[a..].find('>') else { break };
            let tok = &rest[a + 1..a + b];
            if tok.starts_with("opaquelocktoken:") || tok.starts_with("urn:") {
                out.push(tok.to_string());
            }
            rest = &rest[a + b + 1..];
        }
    }
    out
}

fn random_hex() -> String {
    use sha2::Digest;
    let mut b = [0u8; 16];
    let ok = std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok();
    if !ok {
        // no /dev/urandom (not on Linux): a hash of the clock and a counter, unique if not secret
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let h = sha2::Sha256::digest(format!("{t}{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        b.copy_from_slice(&h[..16]);
    }
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

// ---------- the server ----------

/// A WebDAV server mounted at `prefix` (`/dav`).
pub struct WebDav {
    pub prefix: String,
    locks: Locks,
}

fn plain(s: StatusCode, msg: &str) -> Response {
    http::Response::builder().status(s).header(header::CONTENT_TYPE, "text/plain; charset=utf-8").body(format!("{msg}\n").into_bytes()).unwrap()
}

fn empty(s: StatusCode) -> Response {
    http::Response::builder().status(s).header(header::CONTENT_LENGTH, "0").body(Vec::new()).unwrap()
}

fn xml_response(s: StatusCode, body: String) -> Response {
    http::Response::builder().status(s).header(header::CONTENT_TYPE, "application/xml; charset=utf-8").header("ms-author-via", "DAV").body(body.into_bytes()).unwrap()
}

fn fs_error(e: FsError) -> Response {
    match e {
        FsError::NotFound => plain(StatusCode::NOT_FOUND, "Not found."),
        FsError::Forbidden(m) => plain(StatusCode::FORBIDDEN, &m),
        FsError::Conflict(m) => plain(StatusCode::CONFLICT, &m),
        FsError::Full => plain(StatusCode::INSUFFICIENT_STORAGE, "There is no room for that."),
        FsError::Invalid(m) => plain(StatusCode::BAD_REQUEST, &m),
        FsError::Internal(m) => {
            let _ = m;
            plain(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.")
        }
    }
}

/// Percent-encodes a path segment for an href.
fn encode(seg: &str) -> String {
    let mut o = String::new();
    for b in seg.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(p, _)| p)
}

impl WebDav {
    pub fn new(prefix: &str) -> Self {
        WebDav { prefix: prefix.trim_end_matches('/').to_string(), locks: Locks::default() }
    }

    /// What `OPTIONS` answers, at any path, without signing in (Windows asks on the root first).
    pub fn options(&self) -> Response {
        http::Response::builder()
            .status(StatusCode::OK)
            .header("dav", "1, 2")
            .header("ms-author-via", "DAV")
            .header(header::ALLOW, "OPTIONS, GET, HEAD, PUT, DELETE, MKCOL, COPY, MOVE, PROPFIND, PROPPATCH, LOCK, UNLOCK")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, "0")
            .body(Vec::new())
            .unwrap()
    }

    /// The normalised drive path of a request path under the prefix; 400 for anything that tries
    /// to leave it (`..`), 404 outside the prefix.
    pub fn path(&self, uri_path: &str) -> Result<String, Response> {
        let rest = uri_path.strip_prefix(&self.prefix).filter(|r| r.is_empty() || r.starts_with('/')).ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        let dec = decode(rest).ok_or_else(|| plain(StatusCode::BAD_REQUEST, "The address isn't valid."))?;
        let mut segs = vec![];
        for s in dec.split('/') {
            if s.is_empty() {
                continue;
            }
            if s == "." || s == ".." || s.chars().any(|c| c.is_control() || c == '\\') {
                return Err(plain(StatusCode::BAD_REQUEST, "That name isn't allowed."));
            }
            segs.push(s);
        }
        Ok(segs.join("/"))
    }

    /// An href for `path`.
    pub fn href(&self, path: &str, dir: bool) -> String {
        let mut o = self.prefix.clone();
        o.push('/');
        for s in path.split('/').filter(|s| !s.is_empty()) {
            o.push_str(&encode(s));
            o.push('/');
        }
        if !dir && !path.is_empty() {
            o.pop();
        }
        o
    }

    /// Before a write the app does itself (`PUT`): a read-only password, a lock someone else holds.
    pub fn check_write(&self, p: &Principal, path: &str, headers: &HeaderMap) -> Result<(), Response> {
        if !p.can_write() {
            return Err(plain(StatusCode::FORBIDDEN, "This app password can only read."));
        }
        self.locked(p, path, false, headers)
    }

    fn locked(&self, p: &Principal, path: &str, deep: bool, headers: &HeaderMap) -> Result<(), Response> {
        match self.locks.blocking(&p.sub, path, deep, &tokens(headers)) {
            Some(_) => Err(xml_response(StatusCode::LOCKED, xml::error(DAV, "lock-token-submitted"))),
            None => Ok(()),
        }
    }

    /// Everything but `GET`, `HEAD`, `PUT` and `OPTIONS`.
    pub fn handle<F: Fs>(&self, fs: &F, p: &Principal, method: &str, uri_path: &str, headers: &HeaderMap, body: &[u8]) -> Response {
        let path = match self.path(uri_path) {
            Ok(p) => p,
            Err(r) => return r,
        };
        let r = match method {
            "PROPFIND" => self.propfind(fs, &path, headers, body),
            "PROPPATCH" => self.proppatch(fs, p, &path, headers, body),
            "MKCOL" => self.mkcol(fs, p, &path, headers, body),
            "DELETE" => self.delete(fs, p, &path, headers),
            "COPY" | "MOVE" => self.copy_move(fs, p, method == "MOVE", &path, headers),
            "LOCK" => self.lock(fs, p, &path, headers, body),
            "UNLOCK" => self.unlock(p, &path, headers),
            _ => Err(plain(StatusCode::METHOD_NOT_ALLOWED, "Not supported.")),
        };
        r.unwrap_or_else(|e| e)
    }

    fn writer(p: &Principal) -> Result<(), Response> {
        if p.can_write() { Ok(()) } else { Err(plain(StatusCode::FORBIDDEN, "This app password can only read.")) }
    }

    // ---------- PROPFIND ----------

    fn propfind<F: Fs>(&self, fs: &F, path: &str, headers: &HeaderMap, body: &[u8]) -> Result<Response, Response> {
        let depth = match headers.get("depth").and_then(|v| v.to_str().ok()).map(str::trim) {
            Some("0") => 0,
            Some("1") => 1,
            _ => 2,
        };
        let req = xml::parse(body).map_err(|e| plain(StatusCode::BAD_REQUEST, &e))?;
        let want: Want = match &req {
            None => Want::All,
            Some(r) if r.is(DAV, "propfind") => {
                if r.child(DAV, "propname").is_some() {
                    Want::Names
                } else if let Some(pr) = r.child(DAV, "prop") {
                    Want::Some(pr.children.iter().map(Name::of).collect())
                } else {
                    Want::All
                }
            }
            Some(_) => return Err(plain(StatusCode::BAD_REQUEST, "Not a propfind.")),
        };
        let here = fs.stat(path).map_err(fs_error)?.ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        if depth == 2 && here.dir {
            return Ok(xml_response(StatusCode::FORBIDDEN, xml::error(DAV, "propfind-finite-depth")));
        }
        let quota = if here.dir { fs.quota() } else { None };
        let mut out = vec![self.response(path, &here, &want, quota)];
        if depth == 1 && here.dir {
            for e in fs.list(path).map_err(fs_error)? {
                let child = if path.is_empty() { e.name.clone() } else { format!("{path}/{}", e.name) };
                out.push(self.response(&child, &e, &want, if e.dir { quota } else { None }));
            }
        }
        Ok(xml_response(StatusCode::MULTI_STATUS, xml::multistatus(&out, None)))
    }

    fn response(&self, path: &str, e: &Entry, want: &Want, quota: Option<(u64, u64)>) -> xml::Response {
        let mut all: Vec<(Name, String)> = vec![
            (Name::new(DAV, "resourcetype"), if e.dir { "<d:collection/>".into() } else { String::new() }),
            (Name::new(DAV, "displayname"), xml::escape(&e.name)),
            (Name::new(DAV, "getlastmodified"), http_date(e.modified)),
            (Name::new(DAV, "creationdate"), iso_date(e.created)),
            (Name::new(DAV, "getetag"), xml::escape(&e.etag)),
            (Name::new(DAV, "supportedlock"), "<d:lockentry><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockentry><d:lockentry><d:lockscope><d:shared/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockentry>".into()),
            (Name::new(DAV, "lockdiscovery"), self.discovery(path)),
        ];
        if !e.dir {
            all.push((Name::new(DAV, "getcontentlength"), e.size.to_string()));
            all.push((Name::new(DAV, "getcontenttype"), xml::escape(&e.content_type)));
        }
        if let Some((used, avail)) = quota {
            all.push((Name::new(DAV, "quota-used-bytes"), used.to_string()));
            all.push((Name::new(DAV, "quota-available-bytes"), avail.to_string()));
        }
        // Windows Explorer's own times and attributes (hex: 0x10 folder, 0x20 file)
        all.push((Name::new(MS, "Win32CreationTime"), http_date(e.created)));
        all.push((Name::new(MS, "Win32LastModifiedTime"), http_date(e.modified)));
        all.push((Name::new(MS, "Win32LastAccessTime"), http_date(e.modified)));
        all.push((Name::new(MS, "Win32FileAttributes"), if e.dir { "00000010" } else { "00000020" }.into()));
        let mut r = xml::Response { href: self.href(path, e.dir), ..Default::default() };
        match want {
            Want::All => r.ok = all.into_iter().filter(|(n, _)| n.0 == DAV).collect(),
            Want::Names => r.ok = all.into_iter().map(|(n, _)| (n, String::new())).collect(),
            Want::Some(names) => {
                let mut missing = vec![];
                for n in names {
                    match all.iter().find(|(k, _)| k == n) {
                        Some((k, v)) => r.ok.push((k.clone(), v.clone())),
                        None => missing.push(n.clone()),
                    }
                }
                r.other.push((404, missing));
            }
        }
        r
    }

    fn discovery(&self, path: &str) -> String {
        self.locks.live(|l| l.iter().filter(|k| under(path, &k.path) && (k.path == path || k.deep)).map(|k| active(k, &self.href(&k.path, true))).collect())
    }

    // ---------- PROPPATCH ----------

    fn proppatch<F: Fs>(&self, fs: &F, p: &Principal, path: &str, headers: &HeaderMap, body: &[u8]) -> Result<Response, Response> {
        Self::writer(p)?;
        let req = xml::parse(body).map_err(|e| plain(StatusCode::BAD_REQUEST, &e))?.ok_or_else(|| plain(StatusCode::BAD_REQUEST, "Nothing to change."))?;
        if !req.is(DAV, "propertyupdate") {
            return Err(plain(StatusCode::BAD_REQUEST, "Not a propertyupdate."));
        }
        let here = fs.stat(path).map_err(fs_error)?.ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        self.locked(p, path, false, headers)?;
        // every property asked, set or removed, in order
        let mut asked: Vec<(Name, Option<String>)> = vec![];
        for op in &req.children {
            let set = op.is(DAV, "set");
            if !set && !op.is(DAV, "remove") {
                continue;
            }
            for pr in op.children_named(DAV, "prop") {
                for v in &pr.children {
                    asked.push((Name::of(v), set.then(|| v.text_all())));
                }
            }
        }
        let mut mtime: Option<i64> = None;
        let mut ok = vec![];
        let mut refused = vec![];
        for (n, v) in &asked {
            let times = (n.0 == DAV && matches!(n.1.as_str(), "getlastmodified" | "lastmodified")) || (n.0 == MS && n.1 == "Win32LastModifiedTime");
            let ignored = n.0 == MS && matches!(n.1.as_str(), "Win32CreationTime" | "Win32LastAccessTime" | "Win32FileAttributes");
            if times && let Some(t) = v.as_deref().and_then(parse_date) {
                mtime = Some(t);
                ok.push(n.clone());
            } else if ignored {
                ok.push(n.clone());
            } else {
                refused.push(n.clone());
            }
        }
        let (code_ok, mut other): (u16, Vec<(u16, Vec<Name>)>) = if refused.is_empty() {
            if let Some(t) = mtime {
                fs.set_modified(path, t).map_err(fs_error)?;
            }
            (200, vec![])
        } else {
            // all or none: what could have been kept fails with 424
            (424, vec![(403, std::mem::take(&mut refused))])
        };
        let mut r = xml::Response { href: self.href(path, here.dir), ..Default::default() };
        if code_ok == 200 {
            r.ok = ok.into_iter().map(|n| (n, String::new())).collect();
        } else {
            other.push((424, ok));
        }
        r.other = other;
        Ok(xml_response(StatusCode::MULTI_STATUS, xml::multistatus(&[r], None)))
    }

    // ---------- MKCOL, DELETE ----------

    fn mkcol<F: Fs>(&self, fs: &F, p: &Principal, path: &str, headers: &HeaderMap, body: &[u8]) -> Result<Response, Response> {
        Self::writer(p)?;
        if !body.is_empty() {
            return Err(plain(StatusCode::UNSUPPORTED_MEDIA_TYPE, "A folder takes no body."));
        }
        if path.is_empty() || fs.stat(path).map_err(fs_error)?.is_some() {
            return Err(plain(StatusCode::METHOD_NOT_ALLOWED, "It exists already."));
        }
        if !parent(path).is_empty() && !fs.stat(parent(path)).map_err(fs_error)?.is_some_and(|e| e.dir) {
            return Err(plain(StatusCode::CONFLICT, "The folder above doesn't exist."));
        }
        self.locked(p, path, false, headers)?;
        fs.mkcol(path).map_err(fs_error)?;
        Ok(empty(StatusCode::CREATED))
    }

    fn delete<F: Fs>(&self, fs: &F, p: &Principal, path: &str, headers: &HeaderMap) -> Result<Response, Response> {
        Self::writer(p)?;
        if path.is_empty() {
            return Err(plain(StatusCode::FORBIDDEN, "My Drive can't be deleted."));
        }
        fs.stat(path).map_err(fs_error)?.ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        self.locked(p, path, true, headers)?;
        fs.delete(path).map_err(fs_error)?;
        self.drop_locks(&p.sub, path);
        Ok(empty(StatusCode::NO_CONTENT))
    }

    fn drop_locks(&self, who: &str, path: &str) {
        self.locks.live(|l| l.retain(|k| !(k.who == who && under(&k.path, path))));
    }

    // ---------- COPY, MOVE ----------

    fn destination(&self, headers: &HeaderMap) -> Result<String, Response> {
        let d = headers.get("destination").and_then(|v| v.to_str().ok()).ok_or_else(|| plain(StatusCode::BAD_REQUEST, "No Destination."))?;
        // an absolute URL: the host is whatever the client reached us by
        let path = match d.split_once("://") {
            Some((_, rest)) => rest.find('/').map_or("/", |i| &rest[i..]),
            None => d,
        };
        let path = path.split(['?', '#']).next().unwrap_or("");
        self.path(path).map_err(|r| if r.status() == StatusCode::NOT_FOUND { plain(StatusCode::BAD_GATEWAY, "That Destination isn't on this server.") } else { r })
    }

    fn copy_move<F: Fs>(&self, fs: &F, p: &Principal, mv: bool, from: &str, headers: &HeaderMap) -> Result<Response, Response> {
        Self::writer(p)?;
        let to = self.destination(headers)?;
        let overwrite = headers.get("overwrite").and_then(|v| v.to_str().ok()).is_none_or(|v| !v.trim().eq_ignore_ascii_case("f"));
        if from.is_empty() || to.is_empty() {
            return Err(plain(StatusCode::FORBIDDEN, "My Drive can't be copied, moved or replaced."));
        }
        if from == to {
            return Err(plain(StatusCode::FORBIDDEN, "The source and the destination are the same."));
        }
        let src = fs.stat(from).map_err(fs_error)?.ok_or_else(|| plain(StatusCode::NOT_FOUND, "Not found."))?;
        if src.dir && under(&to, from) {
            return Err(plain(StatusCode::FORBIDDEN, "A folder can't go inside itself."));
        }
        if !parent(&to).is_empty() && !fs.stat(parent(&to)).map_err(fs_error)?.is_some_and(|e| e.dir) {
            return Err(plain(StatusCode::CONFLICT, "The folder above the destination doesn't exist."));
        }
        let existing = fs.stat(&to).map_err(fs_error)?;
        if existing.is_some() && !overwrite {
            return Err(plain(StatusCode::PRECONDITION_FAILED, "The destination exists."));
        }
        if mv {
            self.locked(p, from, true, headers)?;
        }
        self.locked(p, &to, true, headers)?;
        let replace = existing.is_some();
        if mv {
            fs.rename(from, &to, replace).map_err(fs_error)?;
            self.drop_locks(&p.sub, from);
        } else {
            fs.copy(from, &to, replace).map_err(fs_error)?;
        }
        if replace {
            self.drop_locks(&p.sub, &to);
        }
        Ok(empty(if replace { StatusCode::NO_CONTENT } else { StatusCode::CREATED }))
    }

    // ---------- LOCK, UNLOCK ----------

    fn lock<F: Fs>(&self, fs: &F, p: &Principal, path: &str, headers: &HeaderMap, body: &[u8]) -> Result<Response, Response> {
        Self::writer(p)?;
        let secs = timeout(headers);
        let req = xml::parse(body).map_err(|e| plain(StatusCode::BAD_REQUEST, &e))?;
        let here = fs.stat(path).map_err(fs_error)?;
        let Some(req) = req else {
            // a refresh: the lock named in the If header lives on
            let held = tokens(headers);
            let renewed = self.locks.live(|l| {
                let k = l.iter_mut().find(|k| k.who == p.sub && under(path, &k.path) && held.contains(&k.token))?;
                k.expires = Instant::now() + Duration::from_secs(secs);
                k.secs = secs;
                Some(k.clone())
            });
            let k = renewed.ok_or_else(|| xml_response(StatusCode::PRECONDITION_FAILED, xml::error(DAV, "lock-token-matches-request-uri")))?;
            return Ok(lock_response(&k, &self.href(&k.path, true), false));
        };
        if !req.is(DAV, "lockinfo") {
            return Err(plain(StatusCode::BAD_REQUEST, "Not a lockinfo."));
        }
        let exclusive = req.child(DAV, "lockscope").is_none_or(|s| s.child(DAV, "shared").is_none());
        let owner = req.child(DAV, "owner").map(|o| inner_xml(o)).unwrap_or_default();
        let deep = headers.get("depth").and_then(|v| v.to_str().ok()).map(str::trim) != Some("0");
        if here.is_none() && !parent(path).is_empty() && !fs.stat(parent(path)).map_err(fs_error)?.is_some_and(|e| e.dir) {
            return Err(plain(StatusCode::CONFLICT, "The folder above doesn't exist."));
        }
        let deep = deep && here.as_ref().is_some_and(|e| e.dir);
        let created = here.is_none();
        let token = format!("opaquelocktoken:{}", random_hex());
        let k = Lock { token, who: p.sub.clone(), path: path.to_string(), deep, exclusive, owner, expires: Instant::now() + Duration::from_secs(secs), secs };
        let held = tokens(headers);
        let taken = self.locks.live(|l| {
            let clash = l.iter().any(|o| o.who == k.who && !held.contains(&o.token) && (o.exclusive || k.exclusive) && (under(path, &o.path) && (o.path == path || o.deep) || k.deep && under(&o.path, path)));
            if !clash {
                l.push(k.clone());
            }
            !clash
        });
        if !taken {
            return Err(xml_response(StatusCode::LOCKED, xml::error(DAV, "no-conflicting-lock")));
        }
        Ok(lock_response(&k, &self.href(path, deep), created))
    }

    fn unlock(&self, p: &Principal, path: &str, headers: &HeaderMap) -> Result<Response, Response> {
        Self::writer(p)?;
        let t = headers.get("lock-token").and_then(|v| v.to_str().ok()).map(|v| v.trim().trim_start_matches('<').trim_end_matches('>').to_string()).ok_or_else(|| plain(StatusCode::BAD_REQUEST, "No Lock-Token."))?;
        let gone = self.locks.live(|l| {
            let n = l.len();
            l.retain(|k| !(k.who == p.sub && k.token == t && under(path, &k.path)));
            l.len() != n
        });
        if gone { Ok(empty(StatusCode::NO_CONTENT)) } else { Err(xml_response(StatusCode::CONFLICT, xml::error(DAV, "lock-token-matches-request-uri"))) }
    }
}

enum Want {
    All,
    Names,
    Some(Vec<Name>),
}

fn timeout(h: &HeaderMap) -> u64 {
    h.get("timeout")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(',').map(str::trim).find_map(|t| t.strip_prefix("Second-").and_then(|n| n.parse::<u64>().ok()).or_else(|| t.eq_ignore_ascii_case("infinite").then_some(MAX_LOCK_SECS)))
        })
        .unwrap_or(DEFAULT_LOCK_SECS)
        .clamp(1, MAX_LOCK_SECS)
}

fn inner_xml(e: &El) -> String {
    let mut s = xml::escape(&e.text);
    for c in &e.children {
        let n = Name::of(c);
        s.push_str(&n.element(&inner_xml(c)));
    }
    s.trim().to_string()
}

fn active(k: &Lock, root: &str) -> String {
    format!(
        "<d:activelock><d:locktype><d:write/></d:locktype><d:lockscope>{}</d:lockscope><d:depth>{}</d:depth>{}<d:timeout>Second-{}</d:timeout><d:locktoken><d:href>{}</d:href></d:locktoken><d:lockroot><d:href>{}</d:href></d:lockroot></d:activelock>",
        if k.exclusive { "<d:exclusive/>" } else { "<d:shared/>" },
        if k.deep { "infinity" } else { "0" },
        if k.owner.is_empty() { String::new() } else { format!("<d:owner>{}</d:owner>", k.owner) },
        k.secs,
        xml::escape(&k.token),
        xml::escape(root)
    )
}

fn lock_response(k: &Lock, root: &str, created: bool) -> Response {
    let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:prop xmlns:d=\"DAV:\"><d:lockdiscovery>{}</d:lockdiscovery></d:prop>\n", active(k, root));
    let mut r = xml_response(if created { StatusCode::CREATED } else { StatusCode::OK }, body);
    r.headers_mut().insert("lock-token", http::HeaderValue::from_str(&format!("<{}>", k.token)).unwrap());
    r
}

// ---------- dates ----------

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `Wed, 02 Dec 2026 10:00:00 GMT`
pub fn http_date(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let s = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    format!("{}, {d:02} {} {y:04} {:02}:{:02}:{:02} GMT", DAYS[days.rem_euclid(7) as usize], MONTHS[(m - 1) as usize], s / 3600, s % 3600 / 60, s % 60)
}

/// `2026-12-02T10:00:00Z`
pub fn iso_date(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s % 3600 / 60, s % 60)
}

/// An HTTP date (`Wed, 02 Dec 2026 10:00:00 GMT`) or an ISO one (`2026-12-02T10:00:00Z`) → ms.
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    let clock = |c: &str| -> Option<i64> {
        let mut p = c.trim_end_matches('Z').trim_end_matches("GMT").trim().split(':');
        let (h, m, sec): (i64, i64, f64) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next().unwrap_or("0").parse().ok()?);
        Some(h * 3_600_000 + m * 60_000 + (sec * 1000.0) as i64)
    };
    if let Some((_, rest)) = s.split_once(", ") {
        let mut p = rest.split_whitespace();
        let d: i64 = p.next()?.parse().ok()?;
        let mon = p.next()?;
        let m = MONTHS.iter().position(|x| x.eq_ignore_ascii_case(mon))? as i64 + 1;
        let y: i64 = p.next()?.parse().ok()?;
        return Some(days_from_civil(y, m, d) * 86_400_000 + clock(p.next()?)?);
    }
    let (date, time) = s.split_once('T')?;
    let mut p = date.split('-');
    let (y, m, d): (i64, i64, i64) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    let time = time.split(['+', '-']).next()?;
    Some(days_from_civil(y, m, d) * 86_400_000 + clock(time)?)
}

/// A drive in memory: the reference for what an [`Fs`] does, and the tests' fixture.
#[derive(Default)]
pub struct MemFs {
    pub nodes: Mutex<BTreeMap<String, (Entry, Vec<u8>)>>,
    pub trash: Mutex<Vec<String>>,
}

impl MemFs {
    pub fn with_files(files: &[(&str, &str)]) -> Self {
        let fs = MemFs::default();
        for (p, body) in files {
            fs.put(p, body.as_bytes());
        }
        fs
    }
    /// Writes a file (and the folders above it).
    pub fn put(&self, path: &str, body: &[u8]) {
        let mut n = self.nodes.lock().unwrap();
        let mut at = String::new();
        let parts: Vec<&str> = path.split('/').collect();
        for (i, s) in parts.iter().enumerate() {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(s);
            let last = i == parts.len() - 1;
            let e = Entry { name: (*s).into(), dir: !last, size: if last { body.len() as u64 } else { 0 }, modified: 1_796_205_600_000, created: 1_796_205_600_000, etag: format!("\"{}\"", body.len()), content_type: "text/plain".into() };
            if last || !n.contains_key(&at) {
                n.insert(at.clone(), (e, if last { body.to_vec() } else { vec![] }));
            }
        }
    }
    fn subtree(&self, path: &str) -> Vec<String> {
        self.nodes.lock().unwrap().keys().filter(|k| under(k, path)).cloned().collect()
    }
}

impl Fs for MemFs {
    fn stat(&self, path: &str) -> FsResult<Option<Entry>> {
        if path.is_empty() {
            return Ok(Some(Entry { name: String::new(), dir: true, size: 0, modified: 1_796_205_600_000, created: 1_796_205_600_000, etag: "\"root\"".into(), content_type: String::new() }));
        }
        Ok(self.nodes.lock().unwrap().get(path).map(|(e, _)| e.clone()))
    }
    fn list(&self, path: &str) -> FsResult<Vec<Entry>> {
        Ok(self.nodes.lock().unwrap().iter().filter(|(k, _)| parent(k) == path).map(|(_, (e, _))| e.clone()).collect())
    }
    fn mkcol(&self, path: &str) -> FsResult<()> {
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        let e = Entry { name, dir: true, size: 0, modified: 1_796_205_600_000, created: 1_796_205_600_000, etag: "\"d\"".into(), content_type: String::new() };
        self.nodes.lock().unwrap().insert(path.into(), (e, vec![]));
        Ok(())
    }
    fn delete(&self, path: &str) -> FsResult<()> {
        for k in self.subtree(path) {
            self.nodes.lock().unwrap().remove(&k);
        }
        self.trash.lock().unwrap().push(path.into());
        Ok(())
    }
    fn copy(&self, from: &str, to: &str, replace: bool) -> FsResult<()> {
        if replace {
            self.delete(to)?;
        }
        for k in self.subtree(from) {
            let (mut e, b) = self.nodes.lock().unwrap().get(&k).cloned().unwrap();
            let nk = format!("{to}{}", &k[from.len()..]);
            if nk == to {
                e.name = to.rsplit('/').next().unwrap_or("").into();
            }
            self.nodes.lock().unwrap().insert(nk, (e, b));
        }
        Ok(())
    }
    fn rename(&self, from: &str, to: &str, replace: bool) -> FsResult<()> {
        self.copy(from, to, replace)?;
        for k in self.subtree(from) {
            self.nodes.lock().unwrap().remove(&k);
        }
        Ok(())
    }
    fn set_modified(&self, path: &str, ms: i64) -> FsResult<()> {
        self.nodes.lock().unwrap().get_mut(path).map(|(e, _)| e.modified = ms).ok_or(FsError::NotFound)
    }
    fn quota(&self) -> Option<(u64, u64)> {
        Some((1000, 9000))
    }
}

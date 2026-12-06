//! OwnWing's DAV layer (`tools/agent/design/workspace.md` § 3.3): CalDAV and CardDAV for the phones' and
//! computers' own apps, over a [`Store`] the app implements on its plain files, with OwnWing ID's
//! app passwords ([`auth`]). Framework-free: give [`Dav::handle`] a method, path, headers and body;
//! it answers an `http::Response`. Blocking (the store reads disks): run it off async threads.
//!
//! ```no_run
//! use dav::{Dav, Flavor, MemStore, auth::{AppPasswords, Cached}};
//! # fn store() -> MemStore { MemStore::default() }
//! let auth = Cached::new(AppPasswords::new("http://id:3000/internal/app-passwords/verify", "calendar", stack::ServiceKey::load("id")), std::time::Duration::from_secs(60));
//! let dav = Dav::new(store(), "/dav", Flavor::CalDav);
//! # let (headers, body) = (http::HeaderMap::new(), Vec::<u8>::new());
//! let res = match dav::authenticate(&auth, &headers, "OwnWing Calendar") {
//!     Ok(p) => dav.handle(&p, "PROPFIND", "/dav/", &headers, &body),
//!     Err(r) => r,
//! };
//! ```
pub mod auth;
pub mod store;
pub mod xml;
pub mod memory;
pub mod webdav;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod webdav_tests;

pub use memory::MemStore;
pub use webdav::{Entry, Fs, FsError, FsResult, WebDav};
pub use auth::{AppPasswords, AuthError, Authenticator, Cached, Principal, StaticAuth};
pub use store::{CalendarQuery, Changes, Collection, CollectionProps, Condition, Error, Meta, Object, Store};

use http::{HeaderMap, HeaderValue, StatusCode, header};
use xml::{APPLE, CALDAV, CARDDAV, CS, DAV, El, Name};

pub type Response = http::Response<Vec<u8>>;

/// CalDAV (calendars and reminders lists, `.ics`) or CardDAV (address books, `.vcf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    CalDav,
    CardDav,
}

impl Flavor {
    /// the home's path segment
    pub fn home(self) -> &'static str {
        match self {
            Flavor::CalDav => "calendars",
            Flavor::CardDav => "addressbooks",
        }
    }
    pub fn content_type(self) -> &'static str {
        match self {
            Flavor::CalDav => "text/calendar; charset=utf-8",
            Flavor::CardDav => "text/vcard; charset=utf-8",
        }
    }
    fn data_prop(self) -> Name {
        match self {
            Flavor::CalDav => Name::new(CALDAV, "calendar-data"),
            Flavor::CardDav => Name::new(CARDDAV, "address-data"),
        }
    }
}

/// The prefix of the opaque sync tokens this crate hands out (RFC 6578 wants a URI).
const SYNC: &str = "urn:ownwing:sync:";

/// A DAV server on one store, mounted at `prefix` (`/dav`).
pub struct Dav<S> {
    pub store: S,
    pub prefix: String,
    pub flavor: Flavor,
}

/// What a path names.
#[derive(Clone, Debug, PartialEq)]
enum Res {
    Root,
    Principals,
    Principal(String),
    Home(String),
    Coll(String, String),
    Obj(String, String, String),
}

/// `/.well-known/caldav` and `/.well-known/carddav` → the DAV root (RFC 6764).
pub fn well_known(path: &str, prefix: &str) -> Option<Response> {
    match path.trim_end_matches('/') {
        "/.well-known/caldav" | "/.well-known/carddav" => Some(
            http::Response::builder()
                .status(StatusCode::MOVED_PERMANENTLY)
                .header(header::LOCATION, format!("{}/", prefix.trim_end_matches('/')))
                .body(Vec::new())
                .unwrap(),
        ),
        _ => None,
    }
}

/// The person an `Authorization: Basic` header names, or the 401/429/503 to answer.
pub fn authenticate(auth: &dyn Authenticator, headers: &HeaderMap, realm: &str) -> Result<Principal, Response> {
    authenticate_from(auth, headers, realm, None)
}

/// [`authenticate`], passing the client's address on to OwnWing ID (`address`, an IP literal).
pub fn authenticate_from(auth: &dyn Authenticator, headers: &HeaderMap, realm: &str, address: Option<&str>) -> Result<Principal, Response> {
    let challenge = || {
        http::Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, format!("Basic realm=\"{}\", charset=\"UTF-8\"", realm.replace('"', "")))
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(b"Sign in with an app password from your OwnWing account.\n".to_vec())
            .unwrap()
    };
    let Some((u, p)) = auth::basic_credentials(headers) else { return Err(challenge()) };
    match auth.verify_from(&u, &p, address) {
        Ok(pr) if pr.can_read() => Ok(pr),
        Ok(_) | Err(AuthError::Refused) => Err(challenge()),
        Err(AuthError::TooMany) => Err(plain(StatusCode::TOO_MANY_REQUESTS, "Too many tries: wait a minute.\n")),
        Err(AuthError::Unavailable(_)) => Err(plain(StatusCode::SERVICE_UNAVAILABLE, "OwnWing ID isn't answering: try again in a moment.\n")),
    }
}

fn plain(s: StatusCode, msg: &str) -> Response {
    http::Response::builder().status(s).header(header::CONTENT_TYPE, "text/plain; charset=utf-8").body(msg.as_bytes().to_vec()).unwrap()
}

fn empty(s: StatusCode) -> Response {
    http::Response::builder().status(s).body(Vec::new()).unwrap()
}

fn xml_body(s: StatusCode, body: String) -> Response {
    http::Response::builder().status(s).header(header::CONTENT_TYPE, "application/xml; charset=utf-8").body(body.into_bytes()).unwrap()
}

fn precondition(s: StatusCode, ns: &str, name: &str) -> Response {
    xml_body(s, xml::error(ns, name))
}

fn store_error(e: Error) -> Response {
    match e {
        Error::NotFound => plain(StatusCode::NOT_FOUND, "Not found.\n"),
        Error::Forbidden => plain(StatusCode::FORBIDDEN, "You can't change this.\n"),
        Error::PreconditionFailed => plain(StatusCode::PRECONDITION_FAILED, "It changed since you read it.\n"),
        Error::Exists => plain(StatusCode::METHOD_NOT_ALLOWED, "It exists already.\n"),
        Error::Invalid(m) => plain(StatusCode::BAD_REQUEST, &format!("{m}\n")),
        Error::InvalidSyncToken => precondition(StatusCode::FORBIDDEN, DAV, "valid-sync-token"),
        Error::Internal(m) => {
            eprintln!("dav: {m}");
            plain(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.\n")
        }
    }
}

/// Percent-decodes a path segment.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encodes a path segment (everything but unreserved characters and `@+=~`).
pub fn encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~@+=".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// The ETag an `If-Match` header asks for.
fn condition(h: &HeaderMap) -> Condition {
    Condition {
        if_match: h.get(header::IF_MATCH).and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string()),
        if_none_match_any: h.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|v| v.trim() == "*"),
    }
}

impl<S: Store> Dav<S> {
    pub fn new(store: S, prefix: &str, flavor: Flavor) -> Self {
        Dav { store, prefix: prefix.trim_end_matches('/').to_string(), flavor }
    }

    /// the file extension objects carry (`.ics`, `.vcf`)
    pub fn extension(&self) -> &'static str {
        match self.flavor {
            Flavor::CalDav => ".ics",
            Flavor::CardDav => ".vcf",
        }
    }

    fn resolve(&self, path: &str) -> Option<Res> {
        let rest = path.strip_prefix(&self.prefix)?;
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        let parts: Vec<String> = rest.split('/').filter(|s| !s.is_empty()).map(decode).collect();
        if parts.iter().any(|p| p == "." || p == ".." || p.contains('/') || p.contains('\0')) {
            return None;
        }
        let home = self.flavor.home();
        Some(match parts.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            [] => Res::Root,
            ["principals"] => Res::Principals,
            ["principals", u] => Res::Principal(u.to_string()),
            [h, u] if *h == home => Res::Home(u.to_string()),
            [h, u, c] if *h == home => Res::Coll(u.to_string(), c.to_string()),
            [h, u, c, o] if *h == home => Res::Obj(u.to_string(), c.to_string(), o.to_string()),
            _ => return None,
        })
    }

    fn principal_href(&self, u: &str) -> String {
        format!("{}/principals/{}/", self.prefix, encode(u))
    }
    fn home_href(&self, u: &str) -> String {
        format!("{}/{}/{}/", self.prefix, self.flavor.home(), encode(u))
    }
    fn coll_href(&self, u: &str, c: &str) -> String {
        format!("{}{}/", self.home_href(u), encode(c))
    }
    fn obj_href(&self, u: &str, c: &str, o: &str) -> String {
        format!("{}{}", self.coll_href(u, c), encode(o))
    }

    /// Answers one DAV request from a signed-in person.
    pub fn handle(&self, p: &Principal, method: &str, path: &str, headers: &HeaderMap, body: &[u8]) -> Response {
        if method == "OPTIONS" {
            return self.options();
        }
        let Some(res) = self.resolve(path) else { return plain(StatusCode::NOT_FOUND, "Not found.\n") };
        // only your own principal and home: what others share with you shows inside yours
        let user = match &res {
            Res::Principal(u) | Res::Home(u) | Res::Coll(u, _) | Res::Obj(u, _, _) => Some(u.as_str()),
            _ => None,
        };
        if user.is_some_and(|u| u != p.username) {
            return plain(StatusCode::FORBIDDEN, "That's someone else's.\n");
        }
        let writes = matches!(method, "PUT" | "DELETE" | "MKCALENDAR" | "MKCOL" | "PROPPATCH" | "MOVE");
        if writes && !p.can_write() {
            return plain(StatusCode::FORBIDDEN, "This app password can only read.\n");
        }
        match method {
            "PROPFIND" => self.propfind(p, &res, headers, body),
            "REPORT" => self.report(p, &res, body),
            "GET" | "HEAD" => self.get(p, &res, method == "HEAD"),
            "PUT" => self.put(p, &res, headers, body),
            "DELETE" => self.delete(p, &res, headers),
            "MKCALENDAR" | "MKCOL" => self.mkcol(p, &res, body),
            "PROPPATCH" => self.proppatch(p, &res, body),
            "MOVE" => self.mv(p, &res, headers),
            _ => {
                let mut r = plain(StatusCode::METHOD_NOT_ALLOWED, "Not allowed here.\n");
                r.headers_mut().insert(header::ALLOW, HeaderValue::from_static(ALLOW));
                r
            }
        }
    }

    /// `OPTIONS`: what this server speaks (no sign-in needed).
    pub fn options(&self) -> Response {
        let dav = match self.flavor {
            Flavor::CalDav => "1, 2, 3, calendar-access, extended-mkcol",
            Flavor::CardDav => "1, 2, 3, addressbook, extended-mkcol",
        };
        http::Response::builder().status(StatusCode::OK).header("DAV", dav).header(header::ALLOW, ALLOW).body(Vec::new()).unwrap()
    }

    // ---------- PROPFIND ----------

    fn propfind(&self, p: &Principal, res: &Res, headers: &HeaderMap, body: &[u8]) -> Response {
        let depth = headers.get("depth").and_then(|v| v.to_str().ok()).unwrap_or("1").trim().to_ascii_lowercase();
        let deep = depth != "0";
        let req = match xml::parse(body) {
            Ok(r) => r,
            Err(e) => return plain(StatusCode::BAD_REQUEST, &format!("{e}\n")),
        };
        // None = allprop; Some(names) = prop; propname is treated as allprop
        let wanted: Option<Vec<Name>> = req.as_ref().and_then(|r| r.child(DAV, "prop")).map(|pr| pr.children.iter().map(Name::of).collect());
        let mut out = Vec::new();
        let r = self.resource_props(p, res, wanted.as_deref());
        match r {
            Ok(Some(r)) => out.push(r),
            Ok(None) => return plain(StatusCode::NOT_FOUND, "Not found.\n"),
            Err(e) => return store_error(e),
        }
        if deep {
            let kids: Vec<Res> = match res {
                Res::Root => vec![Res::Principal(p.username.clone()), Res::Home(p.username.clone())],
                Res::Principals => vec![Res::Principal(p.username.clone())],
                Res::Home(u) => match self.store.collections(p) {
                    Ok(cs) => cs.into_iter().map(|c| Res::Coll(u.clone(), c.id)).collect(),
                    Err(e) => return store_error(e),
                },
                Res::Coll(u, c) => {
                    let metas = match self.store.list(p, c) {
                        Ok(m) => m,
                        Err(e) => return store_error(e),
                    };
                    let wants_data = wanted.as_ref().is_some_and(|w| w.contains(&self.flavor.data_prop()));
                    for m in metas {
                        out.push(self.object_props(p, u, c, &m, wanted.as_deref(), wants_data));
                    }
                    vec![]
                }
                _ => vec![],
            };
            for k in kids {
                match self.resource_props(p, &k, wanted.as_deref()) {
                    Ok(Some(r)) => out.push(r),
                    Ok(None) => {}
                    Err(e) => return store_error(e),
                }
            }
        }
        xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&out, None))
    }

    /// One resource's properties: those asked (`wanted`), or all of them.
    fn resource_props(&self, p: &Principal, res: &Res, wanted: Option<&[Name]>) -> store::Result<Option<xml::Response>> {
        let me = &p.username;
        let mut all: Vec<(Name, String)> = vec![(Name::new(DAV, "current-user-principal"), href(&self.principal_href(me)))];
        let href_of;
        match res {
            Res::Root => {
                href_of = format!("{}/", self.prefix);
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/>".into()));
                all.push((Name::new(DAV, "displayname"), "OwnWing".into()));
            }
            Res::Principals => {
                href_of = format!("{}/principals/", self.prefix);
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/>".into()));
            }
            Res::Principal(u) => {
                href_of = self.principal_href(u);
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/><d:principal/>".into()));
                all.push((Name::new(DAV, "displayname"), xml::escape(u)));
                all.push((Name::new(DAV, "principal-URL"), href(&href_of)));
                all.push((Name::new(DAV, "principal-collection-set"), href(&format!("{}/principals/", self.prefix))));
                match self.flavor {
                    Flavor::CalDav => {
                        all.push((Name::new(CALDAV, "calendar-home-set"), href(&self.home_href(u))));
                        all.push((Name::new(CALDAV, "calendar-user-address-set"), href(&href_of)));
                        all.push((Name::new(CALDAV, "calendar-user-type"), "INDIVIDUAL".into()));
                    }
                    Flavor::CardDav => all.push((Name::new(CARDDAV, "addressbook-home-set"), href(&self.home_href(u)))),
                }
            }
            Res::Home(u) => {
                href_of = self.home_href(u);
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/>".into()));
                all.push((Name::new(DAV, "owner"), href(&self.principal_href(u))));
                all.push((Name::new(DAV, "current-user-privilege-set"), privileges(p.can_write())));
            }
            Res::Coll(u, c) => {
                let Some(col) = self.store.collection(p, c)? else { return Ok(None) };
                href_of = self.coll_href(u, c);
                all.extend(self.collection_props(u, &col, p.can_write() && col.writable));
            }
            Res::Obj(u, c, o) => {
                let Some(obj) = self.store.get(p, c, o)? else { return Ok(None) };
                let wants_data = wanted.is_some_and(|w| w.contains(&self.flavor.data_prop()));
                let meta = Meta { name: obj.name.clone(), etag: obj.etag.clone() };
                let mut r = self.object_props_with(p, u, c, &meta, wanted, if wants_data { Some(&obj.data) } else { None });
                r.href = self.obj_href(u, c, o);
                return Ok(Some(r));
            }
        }
        Ok(Some(pick(href_of, all, wanted)))
    }

    fn collection_props(&self, u: &str, col: &Collection, writable: bool) -> Vec<(Name, String)> {
        let mut all = vec![
            (Name::new(DAV, "displayname"), xml::escape(&col.display_name)),
            (Name::new(DAV, "owner"), href(&self.principal_href(u))),
            (Name::new(DAV, "current-user-privilege-set"), privileges(writable)),
            (Name::new(CS, "getctag"), xml::escape(&col.ctag)),
            (Name::new(DAV, "getetag"), xml::escape(&format!("\"{}\"", col.ctag))),
            (Name::new(DAV, "sync-token"), xml::escape(&format!("{SYNC}{}", col.sync_token))),
        ];
        match self.flavor {
            Flavor::CalDav => {
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/><c:calendar/>".into()));
                let comps: String = col.components.iter().map(|c| format!("<c:comp name=\"{}\"/>", xml::escape(c))).collect();
                all.push((Name::new(CALDAV, "supported-calendar-component-set"), comps));
                all.push((Name::new(CALDAV, "supported-calendar-data"), "<c:calendar-data content-type=\"text/calendar\" version=\"2.0\"/>".into()));
                all.push((Name::new(CALDAV, "max-resource-size"), "10000000".into()));
                if let Some(c) = &col.color {
                    all.push((Name::new(APPLE, "calendar-color"), xml::escape(&format!("{}FF", c.to_ascii_uppercase()))));
                }
                if let Some(o) = col.order {
                    all.push((Name::new(APPLE, "calendar-order"), o.to_string()));
                }
                all.push((Name::new(CALDAV, "calendar-description"), xml::escape(col.description.as_deref().unwrap_or(""))));
                all.push((
                    Name::new(DAV, "supported-report-set"),
                    ["c:calendar-multiget", "c:calendar-query", "d:sync-collection"].iter().map(|r| format!("<d:supported-report><d:report><{r}/></d:report></d:supported-report>")).collect(),
                ));
            }
            Flavor::CardDav => {
                all.push((Name::new(DAV, "resourcetype"), "<d:collection/><card:addressbook/>".into()));
                all.push((Name::new(CARDDAV, "addressbook-description"), xml::escape(col.description.as_deref().unwrap_or(""))));
                all.push((Name::new(CARDDAV, "supported-address-data"), "<card:address-data-type content-type=\"text/vcard\" version=\"3.0\"/>".into()));
                all.push((Name::new(CARDDAV, "max-resource-size"), "10000000".into()));
                all.push((
                    Name::new(DAV, "supported-report-set"),
                    ["card:addressbook-multiget", "card:addressbook-query", "d:sync-collection"].iter().map(|r| format!("<d:supported-report><d:report><{r}/></d:report></d:supported-report>")).collect(),
                ));
            }
        }
        all
    }

    fn object_props(&self, p: &Principal, u: &str, c: &str, m: &Meta, wanted: Option<&[Name]>, wants_data: bool) -> xml::Response {
        let data = if wants_data { self.store.get(p, c, &m.name).ok().flatten().map(|o| o.data) } else { None };
        self.object_props_with(p, u, c, m, wanted, data.as_deref())
    }

    fn object_props_with(&self, _p: &Principal, u: &str, c: &str, m: &Meta, wanted: Option<&[Name]>, data: Option<&[u8]>) -> xml::Response {
        let mut all = vec![
            (Name::new(DAV, "resourcetype"), String::new()),
            (Name::new(DAV, "getetag"), xml::escape(&m.etag)),
            (Name::new(DAV, "getcontenttype"), self.flavor.content_type().into()),
        ];
        if let Some(d) = data {
            all.push((Name::new(DAV, "getcontentlength"), d.len().to_string()));
            all.push((self.flavor.data_prop(), xml::escape(&String::from_utf8_lossy(d))));
        }
        pick(self.obj_href(u, c, &m.name), all, wanted)
    }

    // ---------- REPORT ----------

    fn report(&self, p: &Principal, res: &Res, body: &[u8]) -> Response {
        let req = match xml::parse(body) {
            Ok(Some(r)) => r,
            Ok(None) => return plain(StatusCode::BAD_REQUEST, "A REPORT needs a body.\n"),
            Err(e) => return plain(StatusCode::BAD_REQUEST, &format!("{e}\n")),
        };
        let wanted: Option<Vec<Name>> = req.child(DAV, "prop").map(|pr| pr.children.iter().map(Name::of).collect());
        let data_wanted = wanted.as_ref().is_some_and(|w| w.contains(&self.flavor.data_prop()));
        match (req.ns.as_str(), req.name.as_str()) {
            (CALDAV, "calendar-multiget") | (CARDDAV, "addressbook-multiget") => {
                let mut out = Vec::new();
                for h in req.children_named(DAV, "href") {
                    let raw = h.text_all();
                    let path = path_of(&raw);
                    match self.resolve(&path) {
                        Some(Res::Obj(u, c, o)) if u == p.username => match self.store.get(p, &c, &o) {
                            Ok(Some(obj)) => {
                                let m = Meta { name: obj.name.clone(), etag: obj.etag.clone() };
                                let mut r = self.object_props_with(p, &u, &c, &m, wanted.as_deref(), if data_wanted { Some(&obj.data) } else { None });
                                r.href = raw;
                                out.push(r);
                            }
                            Ok(None) => out.push(xml::Response { href: raw, status: Some(404), ..Default::default() }),
                            Err(e) => return store_error(e),
                        },
                        _ => out.push(xml::Response { href: raw, status: Some(404), ..Default::default() }),
                    }
                }
                xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&out, None))
            }
            (CALDAV, "calendar-query") | (CARDDAV, "addressbook-query") => {
                let Res::Coll(u, c) = res else { return precondition(StatusCode::FORBIDDEN, DAV, "supported-report") };
                let q = calendar_query(&req);
                let names = match self.store.query(p, c, &q) {
                    Ok(n) => n,
                    Err(e) => return store_error(e),
                };
                let metas = match self.store.list(p, c) {
                    Ok(m) => m,
                    Err(e) => return store_error(e),
                };
                let mut out = Vec::new();
                for m in metas {
                    if let Some(ns) = &names
                        && !ns.contains(&m.name)
                    {
                        continue;
                    }
                    let need = data_wanted || (names.is_none() && q.component.is_some());
                    let obj = if need {
                        match self.store.get(p, c, &m.name) {
                            Ok(Some(o)) => Some(o),
                            Ok(None) => continue,
                            Err(e) => return store_error(e),
                        }
                    } else {
                        None
                    };
                    if names.is_none()
                        && let (Some(comp), Some(o)) = (&q.component, &obj)
                        && !String::from_utf8_lossy(&o.data).contains(&format!("BEGIN:{comp}"))
                    {
                        continue;
                    }
                    out.push(self.object_props_with(p, u, c, &m, wanted.as_deref(), if data_wanted { obj.as_ref().map(|o| o.data.as_slice()) } else { None }));
                }
                xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&out, None))
            }
            (DAV, "sync-collection") => {
                let Res::Coll(u, c) = res else { return precondition(StatusCode::FORBIDDEN, DAV, "supported-report") };
                let tok = req.child(DAV, "sync-token").map(|t| t.text_all()).filter(|t| !t.is_empty());
                let since = match &tok {
                    Some(t) => match t.strip_prefix(SYNC) {
                        Some(s) => Some(s.to_string()),
                        None => return precondition(StatusCode::FORBIDDEN, DAV, "valid-sync-token"),
                    },
                    None => None,
                };
                let ch = match self.store.changes(p, c, since.as_deref()) {
                    Ok(ch) => ch,
                    Err(e) => return store_error(e),
                };
                let mut out = Vec::new();
                for name in &ch.changed {
                    match self.store.get(p, c, name) {
                        Ok(Some(obj)) => {
                            let m = Meta { name: obj.name.clone(), etag: obj.etag.clone() };
                            out.push(self.object_props_with(p, u, c, &m, wanted.as_deref(), if data_wanted { Some(&obj.data) } else { None }));
                        }
                        Ok(None) => out.push(xml::Response { href: self.obj_href(u, c, name), status: Some(404), ..Default::default() }),
                        Err(e) => return store_error(e),
                    }
                }
                for name in &ch.deleted {
                    out.push(xml::Response { href: self.obj_href(u, c, name), status: Some(404), ..Default::default() });
                }
                xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&out, Some(&format!("{SYNC}{}", ch.token))))
            }
            _ => precondition(StatusCode::FORBIDDEN, DAV, "supported-report"),
        }
    }

    // ---------- objects ----------

    fn get(&self, p: &Principal, res: &Res, head: bool) -> Response {
        match res {
            Res::Obj(_, c, o) => match self.store.get(p, c, o) {
                Ok(Some(obj)) => {
                    let len = obj.data.len();
                    let mut r = http::Response::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, self.flavor.content_type())
                        .header(header::ETAG, obj.etag)
                        .header(header::CONTENT_LENGTH, len)
                        .body(if head { Vec::new() } else { obj.data })
                        .unwrap();
                    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                    r
                }
                Ok(None) => plain(StatusCode::NOT_FOUND, "Not found.\n"),
                Err(e) => store_error(e),
            },
            _ => plain(StatusCode::OK, "OwnWing DAV: add this address to your calendar or contacts app.\n"),
        }
    }

    fn put(&self, p: &Principal, res: &Res, headers: &HeaderMap, body: &[u8]) -> Response {
        let Res::Obj(_, c, o) = res else { return plain(StatusCode::METHOD_NOT_ALLOWED, "PUT an object into a collection.\n") };
        let cond = condition(headers);
        if cond.if_match.is_some() || cond.if_none_match_any {
            let current = match self.store.get(p, c, o) {
                Ok(x) => x.map(|x| x.etag),
                Err(e) => return store_error(e),
            };
            if !cond.passes(current.as_deref()) {
                return plain(StatusCode::PRECONDITION_FAILED, "It changed since you read it.\n");
            }
        }
        match self.store.put(p, c, o, body, &cond) {
            Ok((etag, created)) => http::Response::builder()
                .status(if created { StatusCode::CREATED } else { StatusCode::NO_CONTENT })
                .header(header::ETAG, etag)
                .body(Vec::new())
                .unwrap(),
            Err(Error::Invalid(_)) if self.flavor == Flavor::CalDav => precondition(StatusCode::FORBIDDEN, CALDAV, "valid-calendar-data"),
            Err(e) => store_error(e),
        }
    }

    fn delete(&self, p: &Principal, res: &Res, headers: &HeaderMap) -> Response {
        let r = match res {
            Res::Obj(_, c, o) => self.store.delete(p, c, o, &condition(headers)),
            Res::Coll(_, c) => self.store.delete_collection(p, c),
            _ => return plain(StatusCode::FORBIDDEN, "That can't be deleted.\n"),
        };
        match r {
            Ok(()) => empty(StatusCode::NO_CONTENT),
            Err(e) => store_error(e),
        }
    }

    fn mv(&self, p: &Principal, res: &Res, headers: &HeaderMap) -> Response {
        let Res::Obj(u, c, o) = res else { return plain(StatusCode::FORBIDDEN, "Only objects move.\n") };
        let Some(dest) = headers.get("destination").and_then(|v| v.to_str().ok()) else { return plain(StatusCode::BAD_REQUEST, "No Destination.\n") };
        let Some(Res::Obj(du, dc, dn)) = self.resolve(&path_of(dest)) else { return plain(StatusCode::BAD_GATEWAY, "The destination isn't here.\n") };
        if &du != u {
            return plain(StatusCode::FORBIDDEN, "That's someone else's.\n");
        }
        let overwrite = headers.get("overwrite").and_then(|v| v.to_str().ok()).map(|v| v.trim() != "F").unwrap_or(true);
        let obj = match self.store.get(p, c, o) {
            Ok(Some(x)) => x,
            Ok(None) => return plain(StatusCode::NOT_FOUND, "Not found.\n"),
            Err(e) => return store_error(e),
        };
        let cond = Condition { if_match: None, if_none_match_any: !overwrite };
        let created = match self.store.put(p, &dc, &dn, &obj.data, &cond) {
            Ok((_, created)) => created,
            Err(e) => return store_error(e),
        };
        if let Err(e) = self.store.delete(p, c, o, &Condition::default()) {
            return store_error(e);
        }
        empty(if created { StatusCode::CREATED } else { StatusCode::NO_CONTENT })
    }

    // ---------- collections ----------

    fn mkcol(&self, p: &Principal, res: &Res, body: &[u8]) -> Response {
        let Res::Coll(_, c) = res else { return plain(StatusCode::FORBIDDEN, "Collections go in your home.\n") };
        let req = match xml::parse(body) {
            Ok(r) => r,
            Err(e) => return plain(StatusCode::BAD_REQUEST, &format!("{e}\n")),
        };
        let props = req.as_ref().and_then(|r| r.child(DAV, "set")).and_then(|s| s.child(DAV, "prop"));
        let mut cp = props.map(collection_props).unwrap_or_default();
        if cp.components.is_none() && self.flavor == Flavor::CalDav {
            cp.components = Some(vec!["VEVENT".into(), "VTODO".into()]);
        }
        match self.store.create_collection(p, c, &cp) {
            Ok(()) => empty(StatusCode::CREATED),
            Err(e) => store_error(e),
        }
    }

    fn proppatch(&self, p: &Principal, res: &Res, body: &[u8]) -> Response {
        let Res::Coll(u, c) = res else { return plain(StatusCode::FORBIDDEN, "Only collections' properties change.\n") };
        let req = match xml::parse(body) {
            Ok(Some(r)) => r,
            Ok(None) => return plain(StatusCode::BAD_REQUEST, "PROPPATCH needs a body.\n"),
            Err(e) => return plain(StatusCode::BAD_REQUEST, &format!("{e}\n")),
        };
        let mut known = Vec::new();
        let mut unknown = Vec::new();
        let mut cp = CollectionProps::default();
        for op in &req.children {
            let set = op.is(DAV, "set");
            let Some(prop) = op.child(DAV, "prop") else { continue };
            for el in &prop.children {
                let n = Name::of(el);
                let v = el.text_all();
                let ok = match (el.ns.as_str(), el.name.as_str()) {
                    (DAV, "displayname") => {
                        cp.display_name = Some(if set { v } else { String::new() });
                        true
                    }
                    (APPLE, "calendar-color") => {
                        if set {
                            cp.color = Some(v.chars().take(7).collect());
                        }
                        true
                    }
                    (APPLE, "calendar-order") => {
                        cp.order = v.parse().ok();
                        true
                    }
                    (CALDAV, "calendar-description") | (CARDDAV, "addressbook-description") => {
                        cp.description = Some(if set { v } else { String::new() });
                        true
                    }
                    // iOS sends these; nothing to keep, but no reason to fail the rest
                    (CALDAV, "calendar-timezone") | (APPLE, "calendar-enabled") | (CALDAV, "schedule-calendar-transp") => true,
                    _ => false,
                };
                if ok { known.push(n) } else { unknown.push(n) }
            }
        }
        if !unknown.is_empty() {
            // atomic: nothing changes when one property can't be set
            let r = xml::Response { href: self.coll_href(u, c), other: vec![(403, unknown), (424, known)], ..Default::default() };
            return xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&[r], None));
        }
        if let Err(e) = self.store.update_collection(p, c, &cp) {
            return store_error(e);
        }
        let r = xml::Response { href: self.coll_href(u, c), ok: known.into_iter().map(|n| (n, String::new())).collect(), ..Default::default() };
        xml_body(StatusCode::MULTI_STATUS, xml::multistatus(&[r], None))
    }
}

const ALLOW: &str = "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, REPORT, MKCALENDAR, MKCOL, MOVE";

fn href(h: &str) -> String {
    format!("<d:href>{}</d:href>", xml::escape(h))
}

fn privileges(write: bool) -> String {
    let mut s = String::from("<d:privilege><d:read/></d:privilege><d:privilege><d:read-current-user-privilege-set/></d:privilege>");
    if write {
        for w in ["write", "write-properties", "write-content", "bind", "unbind"] {
            s.push_str(&format!("<d:privilege><d:{w}/></d:privilege>"));
        }
    }
    s
}

/// Keeps the asked properties (the others asked: 404), or all of them.
fn pick(href: String, all: Vec<(Name, String)>, wanted: Option<&[Name]>) -> xml::Response {
    match wanted {
        None => xml::Response { href, ok: all, ..Default::default() },
        Some(w) => {
            let mut ok = Vec::new();
            let mut missing = Vec::new();
            for n in w {
                match all.iter().find(|(k, _)| k == n) {
                    Some((k, v)) => ok.push((k.clone(), v.clone())),
                    None => missing.push(n.clone()),
                }
            }
            xml::Response { href, ok, other: vec![(404, missing)], ..Default::default() }
        }
    }
}

/// The path of an href, which may be a full URL.
fn path_of(h: &str) -> String {
    let h = h.trim();
    if let Some(rest) = h.strip_prefix("https://").or_else(|| h.strip_prefix("http://")) {
        return rest.find('/').map(|i| rest[i..].to_string()).unwrap_or_else(|| "/".into());
    }
    h.to_string()
}

fn collection_props(prop: &El) -> CollectionProps {
    let mut cp = CollectionProps::default();
    for el in &prop.children {
        match (el.ns.as_str(), el.name.as_str()) {
            (DAV, "displayname") => cp.display_name = Some(el.text_all()),
            (APPLE, "calendar-color") => cp.color = Some(el.text_all().chars().take(7).collect()),
            (APPLE, "calendar-order") => cp.order = el.text_all().parse().ok(),
            (CALDAV, "calendar-description") | (CARDDAV, "addressbook-description") => cp.description = Some(el.text_all()),
            (CALDAV, "supported-calendar-component-set") => cp.components = Some(el.children_named(CALDAV, "comp").filter_map(|c| c.attr("name").map(str::to_string)).collect()),
            _ => {}
        }
    }
    cp
}

/// The component and time range of a calendar-query's filter.
fn calendar_query(req: &El) -> CalendarQuery {
    let mut q = CalendarQuery::default();
    let Some(f) = req.child(CALDAV, "filter") else { return q };
    let Some(vcal) = f.child(CALDAV, "comp-filter") else { return q };
    if let Some(inner) = vcal.child(CALDAV, "comp-filter") {
        q.component = inner.attr("name").map(str::to_string);
        if let Some(tr) = inner.child(CALDAV, "time-range") {
            q.start = tr.attr("start").map(str::to_string);
            q.end = tr.attr("end").map(str::to_string);
        }
    }
    q
}

//! A fake OwnWing and Files in memory, speaking the contracts' wire (packages/contracts/auth, packages/contracts/files)
//! closely enough for the engine: PKCE codes, rotating refresh tokens with reuse detection, token
//! exchange, Files' session, listings with ETags, ranges, chunked uploads with digests, trash.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Cursor;
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::Result;
use crate::sync::files::{Node, ROOT, digest};
use crate::http::{Request, Response, Transport};

pub const ID: &str = "https://ownwing.test";
pub const FILES: &str = "https://files.test";

struct Item {
    node: Node,
    data: Vec<u8>,
    trashed: bool,
}

struct Up {
    parent: i64,
    name: String,
    size: u64,
    mtime: Option<i64>,
    replace: bool,
    data: Vec<u8>,
    received: BTreeSet<u64>,
    node: Option<i64>,
}

#[derive(Default)]
struct State {
    items: BTreeMap<i64, Item>,
    next: i64,
    clock: i64,
    codes: HashMap<String, (String, String)>,
    refresh: Option<String>,
    spent: HashSet<String>,
    access: HashSet<String>,
    module: HashSet<String>,
    sessions: HashSet<String>,
    uploads: HashMap<String, Up>,
    events: Vec<String>,
    /// chunk numbers to refuse once (a dropped connection)
    fail_chunks: HashSet<u64>,
    pub log: Vec<String>,
    pub devices: Vec<(String, String)>,
    /// OwnWing's launcher lists no Files
    hide_files: bool,
    offline: bool,
}

pub struct Fake {
    s: Mutex<State>,
    pub chunk: u64,
}

fn resp(status: u16, v: Value) -> Result<Response> {
    Ok(Response { status, headers: vec![("content-type".into(), "application/json".into())], body: Box::new(Cursor::new(serde_json::to_vec(&v).unwrap())) })
}

fn err(status: u16, msg: &str) -> Result<Response> {
    resp(status, json!({ "error": msg }))
}

fn oauth(status: u16, e: &str) -> Result<Response> {
    resp(status, json!({ "error": e, "error_description": e }))
}

fn query(url: &str) -> (String, String, HashMap<String, String>) {
    let u = url::Url::parse(url).unwrap();
    (u.host_str().unwrap_or("").to_string(), u.path().to_string(), u.query_pairs().into_owned().collect())
}

impl State {
    fn tick(&mut self) -> i64 {
        self.clock += 1;
        self.clock
    }

    fn id(&mut self) -> i64 {
        self.next += 1;
        self.next
    }

    fn live(&self, id: i64) -> Option<&Item> {
        let mut at = self.items.get(&id)?;
        let found = at;
        loop {
            if at.trashed {
                return None;
            }
            match at.node.parent {
                Some(p) => at = self.items.get(&p)?,
                None => return Some(found),
            }
        }
    }

    fn children(&self, parent: i64) -> Vec<Node> {
        let mut v: Vec<Node> = self.items.values().filter(|i| i.node.parent == Some(parent) && !i.trashed).map(|i| i.node.clone()).collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        v
    }

    fn taken(&self, parent: i64, name: &str) -> Option<i64> {
        self.children(parent).into_iter().find(|n| n.name.eq_ignore_ascii_case(name)).map(|n| n.id)
    }

    fn free_name(&self, parent: i64, name: &str) -> String {
        if self.taken(parent, name).is_none() {
            return name.into();
        }
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name, ""),
        };
        (2..).map(|n| format!("{stem} ({n}){ext}")).find(|c| self.taken(parent, c).is_none()).unwrap()
    }

    fn changed(&mut self, folder: i64) {
        self.events.push(format!("data: {}\n", json!({ "type": "changed", "folders": [folder] })));
        let t = self.tick();
        if let Some(f) = self.items.get_mut(&folder) {
            f.node.mtime = t * 1000;
            f.node.ver = format!("v{t}");
        }
    }

    fn add(&mut self, parent: i64, name: &str, folder: bool, data: Vec<u8>, mtime: Option<i64>) -> Node {
        let id = self.id();
        let t = self.tick();
        let node = Node { id, parent: Some(parent), name: name.into(), folder, size: data.len() as i64, mtime: mtime.unwrap_or(t * 1000), ver: format!("v{t}"), readonly: false, app: None };
        self.items.insert(id, Item { node: node.clone(), data, trashed: false });
        self.changed(parent);
        node
    }
}

impl Fake {
    pub fn new() -> Self {
        let mut s = State { next: 1, clock: 1000, ..Default::default() };
        let root = Node { id: ROOT, parent: None, name: String::new(), folder: true, size: 0, mtime: 0, ver: "v0".into(), readonly: false, app: None };
        s.items.insert(ROOT, Item { node: root, data: vec![], trashed: false });
        Fake { s: Mutex::new(s), chunk: 4 }
    }

    // --- what a test does on the server's side ---

    pub fn mkdir(&self, parent: i64, name: &str) -> i64 {
        self.s.lock().unwrap().add(parent, name, true, vec![], None).id
    }

    pub fn put(&self, parent: i64, name: &str, data: &[u8]) -> i64 {
        self.s.lock().unwrap().add(parent, name, false, data.to_vec(), None).id
    }

    pub fn edit(&self, id: i64, data: &[u8]) {
        let mut s = self.s.lock().unwrap();
        let t = s.tick();
        let it = s.items.get_mut(&id).unwrap();
        it.data = data.to_vec();
        it.node.size = data.len() as i64;
        it.node.mtime = t * 1000;
        it.node.ver = format!("v{t}");
        let p = it.node.parent.unwrap();
        s.changed(p);
    }

    pub fn rename(&self, id: i64, name: &str) {
        let mut s = self.s.lock().unwrap();
        let it = s.items.get_mut(&id).unwrap();
        it.node.name = name.into();
        let p = it.node.parent.unwrap();
        s.changed(p);
    }

    pub fn move_to(&self, id: i64, parent: i64) {
        let mut s = self.s.lock().unwrap();
        let it = s.items.get_mut(&id).unwrap();
        let old = it.node.parent.unwrap();
        it.node.parent = Some(parent);
        s.changed(old);
        s.changed(parent);
    }

    pub fn trash(&self, id: i64) {
        let mut s = self.s.lock().unwrap();
        let it = s.items.get_mut(&id).unwrap();
        it.trashed = true;
        let p = it.node.parent.unwrap();
        s.changed(p);
    }

    pub fn trashed(&self, id: i64) -> bool {
        self.s.lock().unwrap().items.get(&id).is_some_and(|i| i.trashed)
    }

    /// The live item at a path from My Drive.
    pub fn find(&self, path: &str) -> Option<i64> {
        let s = self.s.lock().unwrap();
        let mut at = ROOT;
        for part in path.split('/') {
            at = s.children(at).into_iter().find(|n| n.name == part)?.id;
        }
        Some(at)
    }

    pub fn content(&self, id: i64) -> Vec<u8> {
        self.s.lock().unwrap().items[&id].data.clone()
    }

    pub fn names(&self, parent: i64) -> Vec<String> {
        self.s.lock().unwrap().children(parent).into_iter().map(|n| n.name).collect()
    }

    pub fn log(&self) -> Vec<String> {
        self.s.lock().unwrap().log.clone()
    }

    pub fn clear_log(&self) {
        self.s.lock().unwrap().log.clear();
    }

    pub fn devices(&self) -> Vec<(String, String)> {
        self.s.lock().unwrap().devices.clone()
    }

    /// Files forgets every session (a restart): the next call gets a 401.
    pub fn drop_sessions(&self) {
        self.s.lock().unwrap().sessions.clear();
    }

    /// OwnWing forgets its access tokens (a restart: they live in memory).
    pub fn drop_access(&self) {
        self.s.lock().unwrap().access.clear();
    }

    /// OwnWing's launcher lists no Files for this person.
    pub fn hide_files(&self) {
        self.s.lock().unwrap().hide_files = true;
    }

    /// Nothing answers (no network).
    pub fn go_offline(&self) {
        self.s.lock().unwrap().offline = true;
    }

    pub fn refresh_token(&self) -> Option<String> {
        self.s.lock().unwrap().refresh.clone()
    }

    pub fn fail_chunk_once(&self, n: u64) {
        self.s.lock().unwrap().fail_chunks.insert(n);
    }

    /// The browser's part: OwnWing signs the person in and sends them back with a code.
    pub fn authorize(&self, url: &str) -> String {
        let (_, path, q) = query(url);
        assert_eq!(path, "/oauth/authorize");
        assert_eq!(q["client_id"], crate::logic::CLIENT_ID);
        assert_eq!(q["code_challenge_method"], "S256");
        assert!(q["scope"].contains("offline_access"));
        let mut s = self.s.lock().unwrap();
        let code = format!("hac_{}", s.tick());
        s.codes.insert(code.clone(), (q["code_challenge"].clone(), q["redirect_uri"].clone()));
        let sep = if q["redirect_uri"].contains('?') { '&' } else { '?' };
        format!("{}{sep}code={code}&state={}&iss={}", q["redirect_uri"], q["state"], urlencoding(ID))
    }

    // --- the wire ---

    fn id_route(&self, s: &mut State, req: &Request, path: &str) -> Result<Response> {
        let form: HashMap<String, String> = url::form_urlencoded::parse(&req.body).into_owned().collect();
        match path {
            "/oauth/token" => {
                if form.get("client_id").map(String::as_str) != Some(crate::logic::CLIENT_ID) {
                    return oauth(401, "invalid_client");
                }
                match form.get("grant_type").map(String::as_str) {
                    Some("authorization_code") => {
                        let Some((challenge, redirect)) = s.codes.remove(&form["code"]) else { return oauth(400, "invalid_grant") };
                        if Some(&redirect) != form.get("redirect_uri") || crate::logic::challenge(&form["code_verifier"]) != challenge {
                            return oauth(400, "invalid_grant");
                        }
                        s.devices.push((form.get("device_name").cloned().unwrap_or_default(), form.get("device_kind").cloned().unwrap_or_default()));
                        let (a, r) = (format!("hat_{}", s.tick()), format!("hrt_{}", s.tick()));
                        s.access.insert(a.clone());
                        s.refresh = Some(r.clone());
                        resp(200, json!({ "access_token": a, "token_type": "Bearer", "expires_in": 600, "refresh_token": r, "id_token": "x", "scope": "openid offline_access" }))
                    }
                    Some("refresh_token") => {
                        let rt = form.get("refresh_token").cloned().unwrap_or_default();
                        if s.refresh.as_ref() == Some(&rt) {
                            s.spent.insert(rt);
                            let (a, r) = (format!("hat_{}", s.tick()), format!("hrt_{}", s.tick()));
                            s.access.insert(a.clone());
                            s.refresh = Some(r.clone());
                            return resp(200, json!({ "access_token": a, "token_type": "Bearer", "expires_in": 600, "refresh_token": r }));
                        }
                        if s.spent.contains(&rt) {
                            // reuse: the family ends
                            s.refresh = None;
                        }
                        oauth(400, "invalid_grant")
                    }
                    Some("urn:ietf:params:oauth:grant-type:token-exchange") => {
                        if !s.access.contains(form.get("subject_token").map(String::as_str).unwrap_or("")) {
                            return oauth(400, "invalid_grant");
                        }
                        if form.get("audience").map(String::as_str) != Some("files") {
                            return oauth(400, "invalid_target");
                        }
                        let m = format!("ot_{}", s.tick());
                        s.module.insert(m.clone());
                        resp(200, json!({ "access_token": m, "issued_token_type": "urn:ietf:params:oauth:token-type:jwt", "token_type": "N_A", "expires_in": 300 }))
                    }
                    _ => oauth(400, "unsupported_grant_type"),
                }
            }
            "/oauth/revoke" => {
                if s.refresh.as_deref() == form.get("token").map(String::as_str) {
                    s.refresh = None;
                }
                resp(200, json!({}))
            }
            "/.well-known/openid-configuration" => resp(200, json!({ "issuer": ID, "authorization_endpoint": format!("{ID}/oauth/authorize") })),
            "/api/apps" => {
                let ok = req.get_header("authorization").and_then(|h| h.strip_prefix("Bearer ")).is_some_and(|t| s.access.contains(t));
                if !ok {
                    return err(401, "sign in");
                }
                let apps = if s.hide_files { vec![] } else { vec![json!({ "id": "files", "name": "Files", "url": FILES, "icon": "", "color": "#000000" })] };
                resp(200, json!({ "ok": true, "data": { "apps": apps } }))
            }
            _ => err(404, "not here"),
        }
    }

    fn files_route(&self, s: &mut State, req: &Request, path: &str, q: &HashMap<String, String>) -> Result<Response> {
        let body: Value = serde_json::from_slice(&req.body).unwrap_or_default();
        if path == "/api/auth/phone" {
            if !s.module.remove(body["token"].as_str().unwrap_or("")) {
                return err(401, "token");
            }
            let t = format!("fs_{}", s.tick());
            s.sessions.insert(t.clone());
            return resp(200, json!({ "token": t, "person": { "sub": "owner", "username": "alex", "name": "alex", "scopes": ["files"] } }));
        }
        let ok = req.get_header("authorization").and_then(|h| h.strip_prefix("Bearer ")).is_some_and(|t| s.sessions.contains(t));
        if !ok {
            return err(401, "Sign in again.");
        }
        if req.method != "GET" && req.get_header("x-files") != Some("1") {
            return err(403, "X-Files");
        }
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let id_of = |p: &str| if p == "root" { Some(ROOT) } else { p.parse::<i64>().ok() };
        match (req.method, parts.as_slice()) {
            ("GET", ["api", "me"]) => resp(200, json!({ "chunk": self.chunk, "drive": true, "location": "/users/alex", "person": { "sub": "owner" } })),
            ("GET", ["api", "events"]) => {
                let mut text = format!("data: {}\n\n: keep-alive\n", json!({ "type": "hello" }));
                for e in s.events.drain(..) {
                    text.push_str(&e);
                    text.push('\n');
                }
                Ok(Response { status: 200, headers: vec![("content-type".into(), "text/event-stream".into())], body: Box::new(Cursor::new(text.into_bytes())) })
            }
            ("GET", ["api", "nodes", id, "children"]) => {
                let Some(id) = id_of(id).filter(|i| s.live(*i).is_some_and(|it| it.node.folder)) else { return err(404, "Not here.") };
                let all = s.children(id);
                let off: usize = q.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
                let lim: usize = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(2000);
                let sig: String = all.iter().map(|n| format!("{}:{}:{};", n.id, n.name, n.ver)).collect();
                let etag = format!("\"{:x}-{off}-{lim}\"", crate::logic::challenge(&sig).len() as u64 + sig.len() as u64 * 31 + sig.bytes().map(u64::from).sum::<u64>());
                if req.get_header("if-none-match") == Some(etag.as_str()) {
                    return Ok(Response { status: 304, headers: vec![], body: Box::new(Cursor::new(vec![])) });
                }
                let items: Vec<Node> = all.iter().skip(off).take(lim).cloned().collect();
                let mut r = resp(200, json!({ "folder": s.items[&id].node, "items": items, "total": all.len(), "offset": off }))?;
                r.headers.push(("etag".into(), etag));
                Ok(r)
            }
            ("GET", ["api", "nodes", id]) => match id_of(id).and_then(|i| s.live(i)) {
                Some(it) => resp(200, json!({ "node": it.node })),
                None => err(404, "Not here."),
            },
            ("POST", ["api", "nodes"]) => {
                let parent = body["parent"].as_i64().unwrap_or(ROOT);
                let name = body["name"].as_str().unwrap_or("");
                if s.taken(parent, name).is_some() {
                    return err(409, "That name is taken.");
                }
                let n = s.add(parent, name, true, vec![], None);
                resp(200, json!({ "node": n }))
            }
            ("PATCH", ["api", "nodes", id]) => {
                let Some(id) = id_of(id).filter(|i| s.live(*i).is_some()) else { return err(404, "Not here.") };
                let name = body["name"].as_str().unwrap_or("").to_string();
                let it = s.items.get_mut(&id).unwrap();
                it.node.name = name;
                let (n, p) = (it.node.clone(), it.node.parent.unwrap());
                s.changed(p);
                resp(200, json!({ "node": n }))
            }
            ("POST", ["api", "nodes", "move"]) => {
                let parent = body["parent"].as_i64().unwrap_or(ROOT);
                let mut out = vec![];
                for id in body["ids"].as_array().cloned().unwrap_or_default().iter().filter_map(Value::as_i64) {
                    let name = s.items[&id].node.name.clone();
                    let free = s.free_name(parent, &name);
                    let it = s.items.get_mut(&id).unwrap();
                    let old = it.node.parent.unwrap();
                    it.node.parent = Some(parent);
                    it.node.name = free;
                    out.push(it.node.clone());
                    s.changed(old);
                    s.changed(parent);
                }
                resp(200, json!({ "items": out }))
            }
            ("POST", ["api", "nodes", "trash"]) => {
                let ids: Vec<i64> = body["ids"].as_array().cloned().unwrap_or_default().iter().filter_map(Value::as_i64).collect();
                for id in &ids {
                    if s.live(*id).is_none() {
                        return err(404, "Not here.");
                    }
                    let it = s.items.get_mut(id).unwrap();
                    it.trashed = true;
                    let p = it.node.parent.unwrap();
                    s.changed(p);
                }
                resp(200, json!({ "ok": true, "ids": ids }))
            }
            ("GET", ["api", "files", id]) => {
                let Some(it) = id_of(id).and_then(|i| s.live(i)) else { return err(404, "Not here.") };
                let data = it.data.clone();
                match req.get_header("range").and_then(|r| r.strip_prefix("bytes=")) {
                    Some(r) => {
                        let (a, b) = r.split_once('-').unwrap();
                        let a: usize = a.parse().unwrap();
                        let b: usize = if b.is_empty() { data.len() - 1 } else { b.parse::<usize>().unwrap().min(data.len() - 1) };
                        Ok(Response { status: 206, headers: vec![], body: Box::new(Cursor::new(data[a..=b].to_vec())) })
                    }
                    None => Ok(Response { status: 200, headers: vec![], body: Box::new(Cursor::new(data)) }),
                }
            }
            ("POST", ["api", "uploads"]) => {
                let id = format!("up{}", s.tick());
                let size = body["size"].as_u64().unwrap_or(0);
                let u = Up { parent: body["parent"].as_i64().unwrap_or(ROOT), name: body["name"].as_str().unwrap_or("").into(), size, mtime: body["mtime"].as_i64(), replace: body["conflict"] == "replace", data: vec![0; size as usize], received: BTreeSet::new(), node: None };
                s.uploads.insert(id.clone(), u);
                resp(200, self.status(s, &id))
            }
            ("GET", ["api", "uploads", id]) => match s.uploads.contains_key(*id) {
                true => resp(200, self.status(s, id)),
                false => err(404, "Not here."),
            },
            ("DELETE", ["api", "uploads", id]) => {
                s.uploads.remove(*id);
                resp(200, json!({ "ok": true }))
            }
            ("PUT", ["api", "uploads", id, n]) => {
                let n: u64 = n.parse().unwrap();
                if s.fail_chunks.remove(&n) {
                    return err(500, "dropped");
                }
                if req.get_header("content-digest") != Some(digest(&req.body).as_str()) {
                    return err(400, "digest");
                }
                let chunk = self.chunk;
                let Some(u) = s.uploads.get_mut(*id) else { return err(404, "Not here.") };
                let start = (n * chunk) as usize;
                u.data[start..start + req.body.len()].copy_from_slice(&req.body);
                u.received.insert(n);
                let chunks = if u.size == 0 { 1 } else { u.size.div_ceil(chunk) };
                if (u.received.len() as u64) < chunks {
                    return resp(200, json!({ "done": false }));
                }
                let (parent, name, data, mtime, replace) = (u.parent, u.name.clone(), u.data.clone(), u.mtime, u.replace);
                let name = match s.taken(parent, &name) {
                    Some(old) if replace => {
                        s.items.get_mut(&old).unwrap().trashed = true;
                        name
                    }
                    Some(_) => s.free_name(parent, &name),
                    None => name,
                };
                let node = s.add(parent, &name, false, data, mtime);
                s.uploads.get_mut(*id).unwrap().node = Some(node.id);
                resp(200, json!({ "done": true, "node": node }))
            }
            _ => err(404, "Not here."),
        }
    }

    fn status(&self, s: &State, id: &str) -> Value {
        let u = &s.uploads[id];
        let chunks = if u.size == 0 { 1 } else { u.size.div_ceil(self.chunk) };
        json!({ "id": id, "size": u.size, "chunk": self.chunk, "chunks": chunks, "received": u.received, "node": u.node.and_then(|n| s.items.get(&n)).map(|i| i.node.clone()) })
    }
}

fn urlencoding(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

impl Transport for Fake {
    fn send(&self, req: Request) -> Result<Response> {
        let (host, path, q) = query(&req.url);
        let mut s = self.s.lock().unwrap();
        if s.offline {
            return Err(crate::Error::Network("offline".into()));
        }
        s.log.push(format!("{} {}{}", req.method, host, path));
        if host == "ownwing.test" { self.id_route(&mut s, &req, &path) } else { self.files_route(&mut s, &req, &path, &q) }
    }
}

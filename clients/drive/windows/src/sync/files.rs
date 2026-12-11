//! Files' API for the sync engine (packages/contracts/files/README.md): the session (OwnWing token → Files'
//! own, at `/api/auth/phone`), listings, the change stream, ranged downloads, the resumable chunked
//! uploads (Photos' backup protocol) and the few writes a sync needs (new folder, rename, move, trash).
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::account::Account;
use crate::http::{Request, Response, Transport};
use crate::{Error, Result};

/// My Drive's id (Files' `"root"`).
pub const ROOT: i64 = 1;
/// A page of a listing (Files' default and the most it sends at once without asking for more).
const PAGE: usize = 2000;

/// A file or folder as Files describes it (packages/contracts/files § Node), the fields a sync needs.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Node {
    pub id: i64,
    pub parent: Option<i64>,
    pub name: String,
    pub folder: bool,
    pub size: i64,
    /// the content's last change, ms
    pub mtime: i64,
    /// changes with the content
    pub ver: String,
    #[serde(default)]
    pub readonly: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}

#[derive(Debug)]
pub struct Listing {
    pub folder: Node,
    pub items: Vec<Node>,
    pub etag: Option<String>,
}

/// One message of `/api/events`.
#[derive(Debug, PartialEq)]
pub enum Event {
    Hello,
    /// these folders' contents changed (0 = the trash)
    Changed(Vec<i64>),
}

/// An SSE line (`data: {...}`) → an event; anything else (comments, keep-alives) → None.
pub fn parse_event(line: &str) -> Option<Event> {
    let data = line.strip_prefix("data:")?.trim();
    let v: Value = serde_json::from_str(data).ok()?;
    match v["type"].as_str()? {
        "hello" => Some(Event::Hello),
        "changed" => Some(Event::Changed(v["folders"].as_array()?.iter().filter_map(Value::as_i64).collect())),
        _ => None,
    }
}

/// `Content-Digest: sha-256=:<base64>:` for a chunk.
pub fn digest(bytes: &[u8]) -> String {
    format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(bytes)))
}

/// What to upload.
pub struct NewUpload<'a> {
    pub parent: i64,
    pub name: &'a str,
    pub size: u64,
    pub mtime: Option<i64>,
    /// `replace`: the file with that name goes to the trash when this one lands; else a taken name
    /// becomes "name (2)"
    pub replace: bool,
}

pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// Files, for one person on this computer.
pub struct Files {
    pub base: String,
    /// Files' client id at OwnWing (the token exchange's audience)
    pub audience: String,
    account: Arc<Account>,
    http: Arc<dyn Transport>,
    session: Mutex<Option<String>>,
}

impl Files {
    pub fn new(base: &str, audience: &str, account: Arc<Account>, http: Arc<dyn Transport>) -> Self {
        Files { base: base.trim_end_matches('/').into(), audience: audience.into(), account, http, session: Mutex::new(None) }
    }

    /// Files' session: OwnWing's token for Files (token exchange), traded at `/api/auth/phone`
    /// `{token}` → `{token, person}`, as the iPhone does. Kept until Files answers 401.
    /// Returns the session's token and the person it is for.
    fn sign_in(&self) -> Result<(String, Value)> {
        let token = self.account.module_token(&self.audience)?;
        let v: Value = self.http.send(Request::new("POST", format!("{}/api/auth/phone", self.base)).json(&json!({ "token": token })))?.ok_json()?;
        let t = v["token"].as_str().ok_or_else(|| Error::Protocol("no token from /api/auth/phone".into()))?.to_string();
        *self.session.lock().unwrap() = Some(t.clone());
        Ok((t, v["person"].clone()))
    }

    /// Signs in to Files now; the person (`{sub, username, name, scopes}`).
    pub fn person(&self) -> Result<Value> {
        self.sign_in().map(|(_, p)| p)
    }

    fn session(&self) -> Result<String> {
        if let Some(t) = self.session.lock().unwrap().clone() {
            return Ok(t);
        }
        self.sign_in().map(|(t, _)| t)
    }

    /// Sends with Files' session; a 401 means a new session (exchange again), retried once.
    fn call(&self, build: &dyn Fn() -> Request) -> Result<Response> {
        for attempt in 0..2 {
            let t = self.session()?;
            let r = self.http.send(build().header("authorization", format!("Bearer {t}")))?;
            if r.status == 401 && attempt == 0 {
                *self.session.lock().unwrap() = None;
                continue;
            }
            return Ok(r);
        }
        unreachable!()
    }

    fn write(&self, method: &'static str, path: &str, body: Value) -> Result<Value> {
        let url = format!("{}{path}", self.base);
        self.call(&|| Request::new(method, url.clone()).header("x-files", "1").json(&body))?.ok_json()
    }

    pub fn me(&self) -> Result<Value> {
        let url = format!("{}/api/me", self.base);
        self.call(&|| Request::new("GET", url.clone()))?.ok_json()
    }

    /// A folder's children, every page. `etag`: the last listing's; None back when it is unchanged.
    pub fn children(&self, id: i64, etag: Option<&str>) -> Result<Option<Listing>> {
        let mut items = vec![];
        let mut folder = None;
        let mut first_etag = None;
        loop {
            let url = format!("{}/api/nodes/{id}/children?offset={}&limit={PAGE}", self.base, items.len());
            let first = items.is_empty();
            let r = self.call(&|| {
                let r = Request::new("GET", url.clone());
                match etag.filter(|_| first) {
                    Some(e) => r.header("if-none-match", e),
                    None => r,
                }
            })?;
            if r.status == 304 {
                return Ok(None);
            }
            let r = r.ok()?;
            if first {
                first_etag = r.header("etag").map(str::to_string);
            }
            let v: Value = r.json()?;
            let page: Vec<Node> = serde_json::from_value(v["items"].clone())?;
            if folder.is_none() {
                folder = Some(serde_json::from_value(v["folder"].clone())?);
            }
            let total = v["total"].as_u64().unwrap_or(0) as usize;
            let n = page.len();
            items.extend(page);
            if n == 0 || items.len() >= total {
                break;
            }
        }
        // the ETag names the page: it only stands for the whole folder when one page held it
        let etag = first_etag.filter(|_| items.len() <= PAGE);
        Ok(Some(Listing { folder: folder.ok_or_else(|| Error::Protocol("no folder".into()))?, items, etag }))
    }

    pub fn node(&self, id: i64) -> Result<Node> {
        let url = format!("{}/api/nodes/{id}", self.base);
        let v: Value = self.call(&|| Request::new("GET", url.clone()))?.ok_json()?;
        Ok(serde_json::from_value(v["node"].clone())?)
    }

    /// A new folder (409 when the name is taken).
    pub fn mkdir(&self, parent: i64, name: &str) -> Result<Node> {
        let v = self.write("POST", "/api/nodes", json!({ "parent": parent, "name": name }))?;
        Ok(serde_json::from_value(v["node"].clone())?)
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<Node> {
        let v = self.write("PATCH", &format!("/api/nodes/{id}"), json!({ "name": name }))?;
        Ok(serde_json::from_value(v["node"].clone())?)
    }

    /// Moves one item (a name taken there becomes "name (2)": the answer says which).
    pub fn move_to(&self, id: i64, parent: i64) -> Result<Node> {
        let v = self.write("POST", "/api/nodes/move", json!({ "ids": [id], "parent": parent }))?;
        let items: Vec<Node> = serde_json::from_value(v["items"].clone())?;
        items.into_iter().next().ok_or_else(|| Error::Protocol("move answered no item".into()))
    }

    /// To Files' trash (never deleted for good from a computer).
    pub fn trash(&self, id: i64) -> Result<()> {
        self.write("POST", "/api/nodes/trash", json!({ "ids": [id] }))?;
        Ok(())
    }

    /// The file's bytes from `offset` (`len`: that many, else to the end) into `out`; how many came.
    pub fn download(&self, id: i64, offset: u64, len: Option<u64>, out: &mut dyn Write) -> Result<u64> {
        let url = format!("{}/api/files/{id}?download=1", self.base);
        let range = match len {
            Some(l) if l > 0 => Some(format!("bytes={offset}-{}", offset + l - 1)),
            _ if offset > 0 => Some(format!("bytes={offset}-")),
            _ => None,
        };
        let r = self.call(&|| {
            let r = Request::new("GET", url.clone());
            match &range {
                Some(h) => r.header("range", h.clone()),
                None => r,
            }
        })?;
        let mut r = r.ok()?;
        if range.is_some() && r.status != 206 {
            return Err(Error::Protocol("the server ignored the range".into()));
        }
        Ok(std::io::copy(&mut r.body, out)?)
    }

    /// Uploads `src` (`size` bytes) with the resumable protocol: a manifest, then each missing chunk
    /// with its digest. `resume`: an upload id from before (its chunks already in are skipped);
    /// `started` hears the id as soon as there is one, to keep for a resume; `progress` the bytes sent.
    pub fn upload(&self, u: &NewUpload, src: &mut dyn ReadSeek, resume: Option<&str>, started: &mut dyn FnMut(&str), progress: &mut dyn FnMut(u64)) -> Result<Node> {
        let status = match resume.map(|id| self.upload_status(id)) {
            Some(Ok(s)) if s["size"].as_u64() == Some(u.size) => s,
            _ => {
                let mut body = json!({ "parent": u.parent, "name": u.name, "size": u.size, "conflict": if u.replace { "replace" } else { "keep" } });
                if let Some(m) = u.mtime {
                    body["mtime"] = json!(m);
                }
                self.write("POST", "/api/uploads", body)?
            }
        };
        let id = status["id"].as_str().ok_or_else(|| Error::Protocol("no upload id".into()))?.to_string();
        started(&id);
        if let Some(n) = status.get("node").filter(|n| !n.is_null()) {
            return Ok(serde_json::from_value(n.clone())?);
        }
        let chunk = status["chunk"].as_u64().filter(|c| *c > 0).ok_or_else(|| Error::Protocol("no chunk size".into()))?;
        let chunks = status["chunks"].as_u64().unwrap_or(1);
        let have: Vec<u64> = status["received"].as_array().map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
        let mut sent = have.len() as u64 * chunk;
        progress(sent.min(u.size));
        let mut done = None;
        for n in (0..chunks).filter(|n| !have.contains(n)) {
            let start = n * chunk;
            let len = chunk.min(u.size.saturating_sub(start));
            let mut buf = vec![0u8; len as usize];
            src.seek(SeekFrom::Start(start))?;
            src.read_exact(&mut buf)?;
            let url = format!("{}/api/uploads/{id}/{n}", self.base);
            let d = digest(&buf);
            let v: Value = self
                .call(&|| {
                    let mut r = Request::new("PUT", url.clone()).header("x-files", "1").header("content-digest", d.clone()).header("content-type", "application/octet-stream");
                    r.body = buf.clone();
                    r
                })?
                .ok_json()?;
            sent += len;
            progress(sent.min(u.size));
            if v["done"] == true {
                done = Some(serde_json::from_value(v["node"].clone())?);
            }
        }
        match done {
            Some(n) => Ok(n),
            // every chunk was already in: ask where the file landed
            None => {
                let s = self.upload_status(&id)?;
                s.get("node").filter(|n| !n.is_null()).map(|n| serde_json::from_value(n.clone())).transpose()?.ok_or_else(|| Error::Protocol("upload not placed".into()))
            }
        }
    }

    pub fn upload_status(&self, id: &str) -> Result<Value> {
        let url = format!("{}/api/uploads/{id}", self.base);
        self.call(&|| Request::new("GET", url.clone()))?.ok_json()
    }

    pub fn upload_cancel(&self, id: &str) -> Result<()> {
        let url = format!("{}/api/uploads/{id}", self.base);
        self.call(&|| Request::new("DELETE", url.clone()).header("x-files", "1"))?.ok()?;
        Ok(())
    }

    /// Follows `/api/events` until the stream ends or `on` says stop (false). Blocks.
    pub fn events(&self, on: &mut dyn FnMut(Event) -> bool) -> Result<()> {
        let url = format!("{}/api/events", self.base);
        let r = self.call(&|| Request::new("GET", url.clone()).header("accept", "text/event-stream"))?.ok()?;
        let mut reader = std::io::BufReader::new(r.body);
        let mut line = String::new();
        loop {
            line.clear();
            if std::io::BufRead::read_line(&mut reader, &mut line)? == 0 {
                return Ok(());
            }
            if let Some(e) = parse_event(line.trim_end())
                && !on(e)
            {
                return Ok(());
            }
        }
    }
}

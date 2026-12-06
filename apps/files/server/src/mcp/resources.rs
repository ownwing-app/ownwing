//! Resources (`ownwing://files/node/<id>`), prompts, subscriptions, and the short-lived download
//! links for binaries. A resource is a folder's listing, a file's text (256 KB a read, `offset` and
//! `length` for the rest), an Office file's preview JSON, or a binary's metadata with a download
//! link: never a path.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use rmcp::model::{Prompt, PromptArgument, Resource, ResourceContents, ResourceTemplate, ResourceUpdatedNotificationParam};
use rmcp::service::Peer;
use rmcp::RoleServer;
use serde_json::{Value, json};

use super::tools::{self, MAX_TEXT, brief};
use super::{Fail, Who, blocking};
use crate::api::{App, R};
use crate::links::Client;
use crate::space::{NODE_COLS, ROOT, Space, node_of, refuse};

const PREFIX: &str = "ownwing://files/node/";
/// How long a download link works.
const LINK_SECS: i64 = 300;

// ---------- download links ----------

/// Links handed to agents for binaries: a random token, kept in memory only, for five minutes.
#[derive(Default)]
pub struct Downloads {
    map: Mutex<HashMap<String, (String, i64, i64)>>,
}

impl Downloads {
    /// A link that downloads `node` of `owner`'s space (only the home network can open it).
    pub fn link(&self, app: &App, owner: &str, node: i64) -> String {
        let now = crate::session::now();
        let token = crate::session::random_token(24);
        let mut m = self.map.lock().unwrap();
        m.retain(|_, (_, _, exp)| *exp > now);
        if m.len() >= 2000 {
            m.clear();
        }
        m.insert(token.clone(), (owner.to_string(), node, now + LINK_SECS));
        format!("{}/api/mcp/download/{token}", app.cfg.public_url)
    }

    fn get(&self, token: &str) -> Option<(String, i64)> {
        let now = crate::session::now();
        self.map.lock().unwrap().get(token).filter(|(_, _, exp)| *exp > now).map(|(o, n, _)| (o.clone(), *n))
    }
}

/// GET /api/mcp/download/{token}: the file, as an attachment. The home-network rule of links
/// applies; the Vault stays closed here, so a Vault file never downloads.
pub async fn download(State(app): State<Arc<App>>, client: Client, headers: HeaderMap, Path(token): Path<String>) -> R<Response> {
    crate::links::allowed(&app, &client)?;
    let (owner, id) = app.downloads.get(&token).ok_or_else(|| crate::api::ApiError::new(404, "This link has expired."))?;
    crate::api::blocking(move || {
        let s = app.space_of(&owner)?;
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        let f = s.open_file(&c, id)?;
        drop(c);
        crate::serve::file(&n, f, &headers, true)
    })
    .await
}

// ---------- listing and reading ----------

pub fn templates() -> Vec<ResourceTemplate> {
    vec![
        ResourceTemplate::new("ownwing://files/node/{id}", "node")
            .with_title("A file or folder")
            .with_description("A folder's listing (JSON), a text file's text (up to 256 KB; add ?offset=<bytes>&length=<bytes> for the rest), an Office file's preview (JSON), or a binary's metadata with a short-lived download link. {id} is `root` for My Drive. Add ?shared=<key> (from list_shared) to read what another person shared.")
            .with_mime_type("text/plain"),
    ]
}

fn uri_of(id: i64) -> String {
    if id == ROOT { format!("{PREFIX}root") } else { format!("{PREFIX}{id}") }
}

pub async fn list(app: &Arc<App>, who: &Who) -> Result<Vec<Resource>, Fail> {
    let (app, who) = (app.clone(), who.clone());
    blocking(move || {
        let s = app.space(&who.person)?;
        let c = s.db.lock().unwrap();
        let vid = crate::vault::id(&c).unwrap_or(-1);
        let mut out = vec![Resource::new(uri_of(ROOT), "My Drive").with_description("The top of the drive: its folders and files").with_mime_type("application/json")];
        for (title, sql) in [
            ("Starred", format!("SELECT {NODE_COLS} FROM node WHERE starred=1 AND gone=0 AND missing_since IS NULL AND id != ?1 ORDER BY fold LIMIT 30")),
            ("Recent", format!("SELECT {NODE_COLS} FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL AND id != ?1 ORDER BY MAX(mtime, COALESCE(opened_at,0), added) DESC LIMIT 20")),
        ] {
            let mut q = c.prepare(&sql)?;
            let rows: Vec<_> = q.query_map([vid], node_of)?.filter_map(Result::ok).collect();
            let hidden = crate::vault::hidden(&c, rows.iter().map(|n| n.id));
            for n in rows.into_iter().filter(|n| !hidden.contains(&n.id)) {
                if out.iter().any(|r| r.uri == uri_of(n.id)) {
                    continue;
                }
                let mut r = Resource::new(uri_of(n.id), n.name.clone()).with_description(format!("{title}: {}", n.kind)).with_size(n.size.max(0) as u64);
                r = r.with_mime_type(if n.folder { "application/json".to_string() } else { n.mime.clone() });
                out.push(r);
            }
        }
        Ok(out)
    })
    .await
}

struct Addr {
    id: i64,
    shared: Option<String>,
    offset: u64,
    length: usize,
    limit: usize,
}

fn parse_uri(uri: &str) -> Result<Addr> {
    let bad = || refuse(404, "There is no such resource.");
    let rest = uri.strip_prefix(PREFIX).ok_or_else(bad)?;
    let (id, query) = rest.split_once('?').unwrap_or((rest, ""));
    let id = if id == "root" { ROOT } else { id.parse().map_err(|_| bad())? };
    let mut a = Addr { id, shared: None, offset: 0, length: MAX_TEXT, limit: 100 };
    for kv in query.split('&').filter(|x| !x.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        match k {
            "offset" => a.offset = v.parse().map_err(|_| refuse(400, "offset is a number of bytes."))?,
            "length" => a.length = v.parse().map_err(|_| refuse(400, "length is a number of bytes."))?,
            "limit" => a.limit = v.parse().map_err(|_| refuse(400, "limit is a number."))?,
            "shared" => a.shared = Some(v.to_string()),
            _ => {}
        }
    }
    Ok(a)
}

pub async fn read(app: &Arc<App>, who: &Who, uri: &str) -> Result<Vec<ResourceContents>, Fail> {
    let (app, who, u) = (app.clone(), who.clone(), uri.to_string());
    blocking(move || {
        let a = parse_uri(&u)?;
        let src_view;
        let s: Arc<Space> = match a.shared.as_deref().filter(|k| !k.is_empty()) {
            Some(k) => {
                src_view = Some(crate::share::view_for(&app, &who.person, k)?);
                src_view.as_ref().map(|v| v.space.clone()).unwrap()
            }
            None => {
                src_view = None;
                if !who.person.can("files") {
                    return Err(refuse(403, "This person's OwnWing role doesn't include a drive of their own."));
                }
                app.space(&who.person)?
            }
        };
        let id = if a.id == ROOT { src_view.as_ref().map_or(ROOT, |v| v.root) } else { a.id };
        let c = s.db.lock().unwrap();
        let n = match &src_view {
            Some(v) => v.node(&c, id)?,
            None => s.node(&c, id)?,
        };
        let json = |v: Value| ResourceContents::text(serde_json::to_string_pretty(&v).unwrap_or_default(), u.clone()).with_mime_type("application/json");
        if n.folder {
            return Ok(vec![json(tools::folder_page(&s, &c, id, None, false, a.limit.clamp(1, 500), a.offset as usize, src_view.as_ref())?)]);
        }
        let f = match &src_view {
            Some(v) => v.open_file(&c, id)?,
            None => s.open_file(&c, id)?,
        };
        if matches!(n.kind, "text" | "code") {
            let v = tools::read_text_of(&s, &c, &n, f, a.offset, a.length)?;
            let mime = if n.mime.is_empty() { "text/plain".to_string() } else { n.mime.clone() };
            let mut out = vec![ResourceContents::text(v["text"].as_str().unwrap_or_default(), u.clone()).with_mime_type(mime)];
            if let Some(next) = v["next_offset"].as_u64() {
                out.push(json(json!({ "item": brief(&n, None), "next": format!("{PREFIX}{id}?offset={next}") })));
            }
            return Ok(out);
        }
        if let Some(fmt) = crate::preview_office::format_of(&n.name).filter(|_| n.size <= crate::preview_office::MAX_FILE) {
            let mut b = vec![];
            std::io::Read::read_to_end(&mut { f }, &mut b)?;
            let p = std::panic::catch_unwind(|| crate::preview_office::read(&b, fmt, crate::preview_office::Limits::PREVIEW)).map_err(|_| anyhow::anyhow!("the Office reader gave up"))?;
            if let Ok(p) = p {
                return Ok(vec![json(json!({ "item": brief(&n, None), "preview": p }))]);
            }
            return Ok(vec![json(json!({ "item": brief(&n, None), "download_url": app.downloads.link(&app, &s.sub, id), "expires_in": LINK_SECS }))]);
        }
        Ok(vec![json(json!({ "item": brief(&n, None), "download_url": app.downloads.link(&app, &s.sub, id), "expires_in": LINK_SECS }))])
    })
    .await
}

// ---------- prompts ----------

pub fn prompts() -> Vec<Prompt> {
    vec![
        Prompt::new(
            "tidy_my_downloads",
            Some("Look through the Downloads folder, propose how to sort it, and tidy it once the person agrees."),
            Some(vec![PromptArgument::new("folder").with_description("The folder's name (default: Downloads)").with_required(false)]),
        )
        .with_title("Tidy my Downloads"),
        Prompt::new(
            "what_changed_this_week",
            Some("Summarize the files that were added or changed in the last 7 days."),
            Some(vec![PromptArgument::new("folder").with_description("Only inside this folder's name (default: everywhere)").with_required(false)]),
        )
        .with_title("What changed this week"),
    ]
}

pub fn prompt(name: &str, args: &serde_json::Map<String, Value>) -> Option<String> {
    let folder = args.get("folder").and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty());
    match name {
        "tidy_my_downloads" => Some(format!(
            "Tidy the \"{f}\" folder in my OwnWing Files. Find it with search (kind folder, query \"{f}\"), look at it with summarize_folder, then call organize_folder without apply to get the plan. Tell me what you would move where and wait for my go-ahead; only then call organize_folder with apply and confirm true. Never delete anything, and leave alone anything I tell you to.",
            f = folder.unwrap_or("Downloads")
        )),
        "what_changed_this_week" => Some(format!(
            "What changed in my OwnWing Files in the last 7 days{}? Call search with an empty query, modified_after set to 7 days ago (RFC 3339) and sort modified{}; group the results by folder and kind and summarize them in a few lines, with the most important changes first.",
            folder.map(|f| format!(" inside \"{f}\"")).unwrap_or_default(),
            folder.map(|f| format!(" (find the folder \"{f}\" first and pass its id as folder)")).unwrap_or_default()
        )),
        _ => None,
    }
}

// ---------- subscriptions ----------

/// Watches a resource for this session: its changes come from the drive's own event stream (the
/// one the web's live updates use). A folder is told when its listing changes; a file when its
/// version does (or it goes).
pub async fn watch(app: Arc<App>, who: Who, uri: String, peer: Peer<RoleServer>) -> Result<tokio::task::JoinHandle<()>, Fail> {
    let (a, w, u) = (app.clone(), who.clone(), uri.clone());
    let (s, id, folder, parent, ver) = blocking(move || {
        let ad = parse_uri(&u)?;
        if ad.shared.is_some() {
            return Err(refuse(400, "Watching what others shared isn't available yet."));
        }
        if !w.person.can("files") {
            return Err(refuse(403, "This person's OwnWing role doesn't include a drive of their own."));
        }
        let s = a.space(&w.person)?;
        let n = { let c = s.db.lock().unwrap(); s.node(&c, ad.id)? };
        Ok((s, n.id, n.folder, n.parent, n.ver))
    })
    .await?;
    let mut rx = s.events.subscribe();
    Ok(tokio::spawn(async move {
        let mut last = ver;
        loop {
            let msg = match rx.recv().await {
                Ok(m) => m,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => String::new(),
                Err(_) => return,
            };
            let hit = if msg.is_empty() {
                true
            } else {
                let Ok(j) = serde_json::from_str::<Value>(&msg) else { continue };
                j["type"] == "changed" && j["folders"].as_array().is_some_and(|f| f.iter().any(|x| x.as_i64() == Some(if folder { id } else { parent.unwrap_or(ROOT) })))
            };
            if !hit {
                continue;
            }
            if !folder {
                let s2 = s.clone();
                let now = tokio::task::spawn_blocking(move || {
                    let c = s2.db.lock().unwrap();
                    s2.node(&c, id).map(|n| n.ver).ok()
                })
                .await
                .ok()
                .flatten();
                if now.as_deref() == Some(last.as_str()) {
                    continue;
                }
                if let Some(v) = now {
                    last = v;
                }
            }
            if peer.notify_resource_updated(ResourceUpdatedNotificationParam::new(uri.clone())).await.is_err() {
                return;
            }
        }
    }))
}

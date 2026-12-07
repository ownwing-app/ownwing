//! Files' AI (P4, `tools/agent/design/drive.md` § AI as built), on the server's own hardware: search by
//! meaning, text in scans, document types, duplicates and similar files, storage tips, organise
//! suggestions, the sensitive-file guard (every person), and ask your files and summaries (only when
//! `photos-ml` has a GPU and its language model). Per person, in their own `index.db`; the Vault is
//! never read; nothing leaves the server.
pub mod ask;
pub mod backend;
pub mod index;
pub mod insight;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{App, Me, R, SearchQ, St, blocking, listing, search_items};
use crate::lang::t;
use crate::space::{NODE_COLS, ROOT, Space, now_ms, refuse};
use backend::{Backend, Health};

pub use index::SCHEMA;

/// The models and who is being indexed now.
pub struct Ai {
    pub backend: Option<Box<dyn Backend>>,
    /// the people whose pass runs now
    running: Mutex<HashSet<String>>,
}

impl Ai {
    pub fn new(cfg: Option<&str>) -> Ai {
        Ai { backend: backend::of(cfg), running: Default::default() }
    }
    pub fn backend(&self) -> Option<&dyn Backend> {
        self.backend.as_deref()
    }
    pub fn health(&self) -> Health {
        index::health(self.backend())
    }
    fn is_running(&self, sub: &str) -> bool {
        self.running.lock().unwrap().contains(sub)
    }
}

/// AI is on for this person (Settings › Search & AI).
pub fn on(c: &Connection) -> bool {
    c.query_row("SELECT v FROM kv WHERE k='ai'", [], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten().as_deref() != Some("off")
}

/// Indexes the person's files until nothing is left (waits for a pass already running). Blocking;
/// the server's own work, so it runs as `vault::internal` (and leaves the Vault out itself).
pub fn run(app: &App, s: &Space) {
    loop {
        if app.ai.running.lock().unwrap().insert(s.sub.clone()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    crate::vault::internal(|| {
        for _ in 0..100_000 {
            match index::pass(s, app.ai.backend()) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("AI index of {}: {e:#}", s.username);
                    break;
                }
            }
        }
        if let Err(e) = index::hashes(s, 2000) {
            tracing::warn!("hashes of {}: {e:#}", s.username);
        }
    });
    app.ai.running.lock().unwrap().remove(&s.sub);
}

/// Starts a pass in the background unless one runs.
pub fn kick(app: &Arc<App>, s: &Arc<Space>) {
    if app.ai.is_running(&s.sub) {
        return;
    }
    let (a, sp) = (app.clone(), s.clone());
    tokio::task::spawn_blocking(move || run(&a, &sp));
}

// ---------- search ----------

/// Reciprocal-rank fusion's constant.
const RRF: f64 = 60.0;

/// The search the web, the phone, the cross-app search and the MCP server run: words (names and
/// the words index) blended with meaning (vectors) when the models are there.
pub fn search(app: &App, s: &Space, q: &SearchQ) -> Result<Vec<Value>> {
    let text = q.q.as_deref().map(str::trim).unwrap_or("").to_string();
    let want = !text.is_empty() && q.meaning != Some(false) && on(&s.db.lock().unwrap());
    let backend = app.ai.backend().filter(|b| want && b.health().ml);
    let qv = backend.and_then(|b| b.embed_query(&text).map_err(|e| tracing::debug!("query vectors: {e:#}")).ok());
    let c = s.db.lock().unwrap();
    let mut words = search_items(s, &c, q)?;
    let (Some(qv), Some(b)) = (qv, backend) else {
        annotate(&c, &mut words);
        return Ok(words);
    };
    let (fd, fi) = b.floors();
    let doc = index::nearest(&c, "doc", &qv.doc, fd, 60);
    let img = qv.img.as_ref().map(|v| index::nearest(&c, "img", v, fi, 60)).unwrap_or_default();
    let ids: Vec<i64> = doc.iter().chain(&img).map(|x| x.0).collect::<HashSet<_>>().into_iter().collect();
    let found = if ids.is_empty() {
        vec![]
    } else {
        let mut q2 = q.clone();
        q2.q = None;
        q2.only = Some(ids);
        search_items(s, &c, &q2)?
    };
    let mut score: HashMap<i64, f64> = HashMap::new();
    let mut how: HashMap<i64, &str> = HashMap::new();
    for (r, v) in words.iter().enumerate() {
        let id = v["id"].as_i64().unwrap_or_default();
        *score.entry(id).or_default() += 1.0 / (RRF + r as f64 + 1.0);
        how.insert(id, "words");
    }
    let allowed: HashSet<i64> = found.iter().filter_map(|v| v["id"].as_i64()).collect();
    let mut passage: HashMap<i64, String> = HashMap::new();
    for list in [&doc, &img] {
        for (r, (id, _, p)) in list.iter().filter(|x| allowed.contains(&x.0)).enumerate() {
            *score.entry(*id).or_default() += 1.0 / (RRF + r as f64 + 1.0);
            how.entry(*id).and_modify(|h| *h = if *h == "words" { "both" } else { h }).or_insert("meaning");
            if let Some(p) = p {
                passage.entry(*id).or_insert_with(|| p.chars().take(220).collect());
            }
        }
    }
    let mut all: HashMap<i64, Value> = HashMap::new();
    for v in words.into_iter().chain(found) {
        let id = v["id"].as_i64().unwrap_or_default();
        all.entry(id).or_insert(v);
    }
    let mut out: Vec<Value> = all.into_values().collect();
    out.sort_by(|a, b| {
        let (x, y) = (a["id"].as_i64().unwrap_or_default(), b["id"].as_i64().unwrap_or_default());
        score.get(&y).unwrap_or(&0.0).total_cmp(score.get(&x).unwrap_or(&0.0)).then(x.cmp(&y))
    });
    for v in out.iter_mut() {
        let id = v["id"].as_i64().unwrap_or_default();
        let m = how.get(&id).copied().unwrap_or("words");
        v["match"] = json!(m);
        if m == "meaning"
            && v.get("snippet").is_none()
            && let Some(p) = passage.get(&id)
        {
            v["snippet"] = json!(p);
        }
    }
    out.truncate(500);
    annotate(&c, &mut out);
    Ok(out)
}

/// Adds what the rules found to listed items: `doctype`, `sensitive` (codes).
pub fn annotate(c: &Connection, items: &mut [Value]) {
    let Ok(mut q) = c.prepare("SELECT doctype, sensitive FROM ai_seen WHERE node=?1") else { return };
    for v in items.iter_mut() {
        let Some(id) = v["id"].as_i64() else { continue };
        if let Ok(Some((ty, sens))) = q.query_row([id], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?))).optional() {
            if let Some(ty) = ty {
                v["doctype"] = json!(ty);
            }
            if let Some(s) = sens {
                v["sensitive"] = json!(s.split(',').collect::<Vec<_>>());
            }
        }
    }
}

/// The SQL conditions search adds for `doctype` and `sensitive`.
pub fn filters(q: &SearchQ, w: &mut Vec<String>, args: &mut Vec<Box<dyn rusqlite::ToSql>>) {
    if let Some(ty) = q.doctype.as_deref().filter(|t| !t.is_empty()) {
        args.push(Box::new(ty.to_string()));
        w.push(format!("n.id IN (SELECT node FROM ai_seen WHERE doctype=?{})", args.len()));
    }
    if q.sensitive == Some(true) {
        w.push("n.id IN (SELECT node FROM ai_seen WHERE sensitive IS NOT NULL)".into());
    }
    if let Some(ids) = &q.only {
        let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        w.push(format!("n.id IN ({list})"));
    }
}

// ---------- similar files, duplicates, tips ----------

fn items(s: &Space, c: &Connection, ids: &[i64]) -> Result<Vec<Value>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let rows = listing(s, c, &format!("SELECT {NODE_COLS} FROM node WHERE id IN ({list}) AND gone=0 AND missing_since IS NULL"), &[])?;
    let mut by: HashMap<i64, Value> = rows.into_iter().map(|v| (v["id"].as_i64().unwrap_or_default(), v)).collect();
    let mut out: Vec<Value> = ids.iter().filter_map(|i| by.remove(i)).collect();
    annotate(c, &mut out);
    Ok(out)
}

/// Files like this one: exact copies first, then the nearest by meaning.
pub fn similar(app: &App, s: &Space, c: &Connection, id: i64, limit: usize) -> Result<Vec<Value>> {
    let n = s.node(c, id)?;
    if n.folder {
        return Err(refuse(400, t("files.err.ai_file_only", "Choose a file.", &[])));
    }
    let mut out: Vec<(i64, f64, &str)> = vec![];
    let hash: Option<String> = c.query_row("SELECT hash FROM ai_seen WHERE node=?1", [id], |r| r.get(0)).optional()?.flatten();
    if let Some(h) = hash {
        let mut q = c.prepare("SELECT node FROM ai_seen WHERE hash=?1 AND node != ?2")?;
        for o in q.query_map(params![h, id], |r| r.get::<_, i64>(0))?.filter_map(Result::ok) {
            out.push((o, 1.0, "copy"));
        }
    }
    if let Some(b) = app.ai.backend() {
        let (nd, ni) = b.near();
        for (which, floor) in [("img", ni - 0.15), ("doc", nd - 0.08)] {
            let all = index::node_vectors(c, which);
            let Some((_, me)) = all.iter().find(|(n, _)| *n == id) else { continue };
            for (o, v) in &all {
                if *o == id || out.iter().any(|x| x.0 == *o) {
                    continue;
                }
                let sc = backend::cosine(me, v);
                if sc >= floor {
                    out.push((*o, sc as f64, "similar"));
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    let ids: Vec<i64> = out.iter().map(|x| x.0).collect();
    let hidden = crate::vault::hidden(c, ids.iter().copied());
    let ids: Vec<i64> = ids.into_iter().filter(|i| !hidden.contains(i)).take(limit).collect();
    let mut rows = items(s, c, &ids)?;
    for v in rows.iter_mut() {
        let i = v["id"].as_i64().unwrap_or_default();
        if let Some(x) = out.iter().find(|x| x.0 == i) {
            v["similarity"] = json!((x.1 * 1000.0).round() / 1000.0);
            v["copy"] = json!(x.2 == "copy");
        }
    }
    Ok(rows)
}

/// Groups of exact copies (same content) and of near duplicates (pictures and documents whose
/// vectors all but match), the biggest waste first.
pub fn duplicates(app: &App, s: &Space, c: &Connection) -> Result<Value> {
    let mut groups: Vec<(String, Vec<i64>)> = vec![];
    {
        let mut q = c.prepare(
            "SELECT a.hash, GROUP_CONCAT(a.node) FROM ai_seen a JOIN node n ON n.id=a.node WHERE a.hash IS NOT NULL AND n.gone=0 AND n.missing_since IS NULL GROUP BY a.hash HAVING COUNT(*) > 1",
        )?;
        for (_, list) in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.filter_map(Result::ok) {
            groups.push(("copies".into(), list.split(',').filter_map(|x| x.parse().ok()).collect()));
        }
    }
    let copied: HashSet<i64> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
    if let Some(b) = app.ai.backend() {
        let (nd, ni) = b.near();
        for (which, floor) in [("img", ni), ("doc", nd)] {
            let all: Vec<(i64, Vec<f32>)> = index::node_vectors(c, which).into_iter().filter(|(n, _)| !copied.contains(n)).take(4000).collect();
            let mut used: HashSet<i64> = HashSet::new();
            for (i, (a, va)) in all.iter().enumerate() {
                if used.contains(a) {
                    continue;
                }
                let mut g = vec![*a];
                for (bn, vb) in &all[i + 1..] {
                    if !used.contains(bn) && backend::cosine(va, vb) >= floor {
                        g.push(*bn);
                    }
                }
                if g.len() > 1 {
                    used.extend(g.iter().copied());
                    groups.push(("similar".into(), g));
                }
            }
        }
    }
    let mut out = vec![];
    let mut wasted_all = 0i64;
    for (kind, ids) in groups {
        let hidden = crate::vault::hidden(c, ids.iter().copied());
        let ids: Vec<i64> = ids.into_iter().filter(|i| !hidden.contains(i)).collect();
        let rows = items(s, c, &ids)?;
        if rows.len() < 2 {
            continue;
        }
        let sizes: Vec<i64> = rows.iter().map(|v| v["size"].as_i64().unwrap_or(0)).collect();
        let wasted = sizes.iter().sum::<i64>() - sizes.iter().max().copied().unwrap_or(0);
        if kind == "copies" {
            wasted_all += wasted;
        }
        out.push(json!({ "kind": kind, "wasted": wasted, "items": rows }));
    }
    out.sort_by_key(|g| std::cmp::Reverse(g["wasted"].as_i64().unwrap_or(0)));
    Ok(json!({ "groups": out, "wasted": wasted_all }))
}

const INSTALLERS: [&str; 10] = ["dmg", "pkg", "exe", "msi", "iso", "deb", "rpm", "apk", "appimage", "img"];
const DOWNLOADS: [&str; 4] = ["downloads", "telechargements", "التنزيلات", "download"];
const DAY: i64 = 86_400_000;

/// Where space goes: the largest files, copies, old downloads, old installers, the trash.
pub fn tips(app: &App, s: &Space, c: &Connection) -> Result<Value> {
    let largest = listing(
        s,
        c,
        &format!("SELECT {NODE_COLS} FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL AND size >= 20000000 ORDER BY size DESC LIMIT 12"),
        &[],
    )?;
    let dups = duplicates(app, s, c)?;
    let copies = dups["groups"].as_array().map(|g| g.iter().filter(|x| x["kind"] == "copies").count()).unwrap_or(0);
    let downloads: Vec<i64> = {
        let mut q = c.prepare("SELECT id, name FROM node WHERE parent=?1 AND folder=1 AND gone=0")?;
        q.query_map([ROOT], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.filter_map(Result::ok).filter(|(_, n)| DOWNLOADS.contains(&insight::plain(n).as_str())).map(|x| x.0).collect()
    };
    let old = now_ms() - 90 * DAY;
    let mut old_downloads = vec![];
    for d in downloads {
        old_downloads.extend(listing(
            s,
            c,
            &format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND folder=0 AND gone=0 AND missing_since IS NULL AND MAX(mtime, COALESCE(opened_at,0)) < ?2 ORDER BY size DESC LIMIT 50"),
            &[&d, &old],
        )?);
    }
    let like = INSTALLERS.iter().map(|e| format!("lower(name) LIKE '%.{e}'")).collect::<Vec<_>>().join(" OR ");
    let month = now_ms() - 30 * DAY;
    let installers = listing(
        s,
        c,
        &format!("SELECT {NODE_COLS} FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL AND ({like}) AND MAX(mtime, COALESCE(opened_at,0)) < ?1 ORDER BY size DESC LIMIT 50"),
        &[&month],
    )?;
    let (trash_items, trash_bytes): (i64, i64) = c.query_row("SELECT COUNT(*), COALESCE(SUM(size),0) FROM node WHERE trashed_at IS NOT NULL", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let bytes = |v: &[Value]| v.iter().map(|x| x["size"].as_i64().unwrap_or(0)).sum::<i64>();
    Ok(json!({
        "largest": largest,
        "duplicates": { "groups": copies, "wasted": dups["wasted"] },
        "oldDownloads": { "items": old_downloads, "bytes": bytes(&old_downloads) },
        "installers": { "items": installers, "bytes": bytes(&installers) },
        "trash": { "items": trash_items, "bytes": trash_bytes },
    }))
}

// ---------- organise suggestions ----------

/// Files left at the top of My Drive or in Downloads, each with the folder it seems to belong in:
/// the nearest folder by meaning, else the folder named for its type, else a new one by that name.
pub fn suggestions(app: &App, s: &Space, c: &Connection) -> Result<Vec<Value>> {
    let mut inbox = vec![ROOT];
    {
        let mut q = c.prepare("SELECT id, name FROM node WHERE parent=?1 AND folder=1 AND gone=0")?;
        inbox.extend(
            q.query_map([ROOT], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.filter_map(Result::ok).filter(|(_, n)| DOWNLOADS.contains(&insight::plain(n).as_str())).map(|x| x.0),
        );
    }
    let list = inbox.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let mut files = listing(
        s,
        c,
        &format!("SELECT {NODE_COLS} FROM node WHERE parent IN ({list}) AND folder=0 AND gone=0 AND missing_since IS NULL AND id NOT IN (SELECT node FROM ai_dismissed) ORDER BY mtime DESC LIMIT 300"),
        &[],
    )?;
    files.retain(|v| v["app"].is_null());
    annotate(c, &mut files);
    // the folders a file may go to: live, writable, not the inbox, not the Vault, not in an app's folder
    let vault = crate::vault::id(c);
    let folders: Vec<(i64, String)> = {
        let mut q = c.prepare("SELECT id, name FROM node WHERE folder=1 AND gone=0 AND missing_since IS NULL AND id != ?1 ORDER BY id")?;
        q.query_map([ROOT], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(Result::ok)
            .filter(|(id, _)| !inbox.contains(id) && Some(*id) != vault && s.app_of(c, *id).is_none())
            .collect()
    };
    let hidden = crate::vault::hidden(c, folders.iter().map(|f| f.0));
    let folders: Vec<(i64, String)> = folders.into_iter().filter(|f| !hidden.contains(&f.0)).collect();
    // each folder's centroid of its files' vectors
    let parent_of: HashMap<i64, i64> = {
        let mut q = c.prepare("SELECT id, parent FROM node WHERE folder=0 AND gone=0 AND parent IS NOT NULL")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(Result::ok).collect()
    };
    let near = app.ai.backend().map(|b| b.floors().0 + 0.05);
    let mut centroids: Vec<(String, HashMap<i64, Vec<f32>>, HashMap<i64, Vec<f32>>)> = vec![];
    for which in ["doc", "img"] {
        let vecs = index::node_vectors(c, which);
        let mut sum: HashMap<i64, Vec<f32>> = HashMap::new();
        for (n, v) in &vecs {
            let Some(p) = parent_of.get(n) else { continue };
            if !folders.iter().any(|f| f.0 == *p) {
                continue;
            }
            let e = sum.entry(*p).or_insert_with(|| vec![0.0; v.len()]);
            if e.len() == v.len() {
                e.iter_mut().zip(v).for_each(|(a, b)| *a += b);
            }
        }
        let sum = sum.into_iter().map(|(k, v)| (k, backend::normalise(v))).collect();
        centroids.push((which.into(), vecs.into_iter().collect(), sum));
    }
    let name_of = |id: i64| folders.iter().find(|f| f.0 == id).map(|f| f.1.clone()).unwrap_or_default();
    let mut out = vec![];
    for f in files {
        let id = f["id"].as_i64().unwrap_or_default();
        let mut to: Option<(Option<i64>, String, &str)> = None;
        if let Some(floor) = near {
            let mut best: Option<(i64, f32)> = None;
            for (which, mine, cents) in &centroids {
                let Some(v) = mine.get(&id) else { continue };
                let floor = if which == "img" { app.ai.backend().map(|b| b.floors().1 + 0.05).unwrap_or(1.0) } else { floor };
                for (fid, cv) in cents {
                    let sc = backend::cosine(v, cv);
                    if sc >= floor && best.is_none_or(|b| sc > b.1) {
                        best = Some((*fid, sc));
                    }
                }
            }
            if let Some((fid, _)) = best {
                to = Some((Some(fid), name_of(fid), "meaning"));
            }
        }
        if to.is_none()
            && let Some(ty) = f["doctype"].as_str()
        {
            let (words, new) = insight::folder_words(ty);
            if !new.is_empty() {
                let found = folders.iter().find(|(_, n)| words.contains(&insight::plain(n).as_str()));
                to = Some(match found {
                    Some((fid, n)) => (Some(*fid), n.clone(), "type"),
                    None => (None, new.to_string(), "type"),
                });
            }
        }
        let Some((fid, name, why)) = to else { continue };
        let path = match fid {
            Some(fid) => s.path(c, fid)?.into_iter().map(|p| p.1).filter(|n| !n.is_empty()).collect::<Vec<_>>().join("/"),
            None => name.clone(),
        };
        out.push(json!({ "item": f, "folder": { "id": fid, "name": name, "path": path, "new": fid.is_none() }, "why": why }));
    }
    Ok(out)
}

#[derive(Deserialize, Default)]
struct AcceptB {
    /// the folder to move it into; none: `name`, a new folder at the top (or the one there by that name)
    folder: Option<i64>,
    name: Option<String>,
}

// ---------- the status ----------

fn status(app: &App, s: &Space, c: &Connection) -> Value {
    let h = app.ai.health();
    let model = if h.ml { app.ai.backend().map(|b| b.model()) } else { None };
    let (total, indexed) = index::progress(c, model.as_deref());
    let mut types = vec![];
    if let Ok(mut q) = c.prepare("SELECT a.doctype, COUNT(*) FROM ai_seen a JOIN node n ON n.id=a.node WHERE a.doctype IS NOT NULL AND n.gone=0 GROUP BY a.doctype") {
        let counts: HashMap<String, i64> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.filter_map(Result::ok).collect()).unwrap_or_default();
        for ty in insight::TYPES {
            if let Some(n) = counts.get(ty) {
                types.push(json!({ "type": ty, "count": n }));
            }
        }
    }
    let sensitive: i64 = c.query_row("SELECT COUNT(*) FROM ai_seen a JOIN node n ON n.id=a.node WHERE a.sensitive IS NOT NULL AND n.gone=0", [], |r| r.get(0)).unwrap_or(0);
    json!({
        "on": on(c),
        "ml": h.ml,
        "gpu": h.ask,
        "total": total,
        "indexed": indexed,
        "running": app.ai.is_running(&s.sub),
        "types": types,
        "sensitive": sensitive,
    })
}

// ---------- routes ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/ai", get(get_status).put(set_status))
        .route("/api/ai/rebuild", post(rebuild))
        .route("/api/ai/duplicates", get(get_duplicates))
        .route("/api/ai/tips", get(get_tips))
        .route("/api/ai/suggestions", get(get_suggestions))
        .route("/api/ai/suggestions/{id}/accept", post(accept))
        .route("/api/ai/suggestions/{id}/dismiss", post(dismiss))
        .route("/api/ai/ask", post(ask::ask_route))
        .route("/api/nodes/{id}/ai", get(node_ai))
        .route("/api/nodes/{id}/similar", get(get_similar))
        .route("/api/nodes/{id}/summary", post(ask::summary_route))
}

async fn get_status(me: Me, State(app): St) -> R<Json<Value>> {
    let s = me.space;
    let a = app.clone();
    let (v, pending) = blocking(move || {
        let c = s.db.lock().unwrap();
        let v = status(&a, &s, &c);
        Ok((v, s.clone()))
    })
    .await?;
    // left over from a restart: resume
    if v["on"] == true && v["indexed"].as_i64() < v["total"].as_i64() && v["running"] == false {
        kick(&app, &pending);
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
struct OnB {
    on: bool,
}

async fn set_status(me: Me, State(app): St, Json(b): Json<OnB>) -> R<Json<Value>> {
    let s = me.space;
    let a = app.clone();
    let (v, sp) = blocking(move || {
        let c = s.db.lock().unwrap();
        if b.on {
            c.execute("DELETE FROM kv WHERE k='ai'", [])?;
        } else {
            c.execute("INSERT INTO kv(k, v) VALUES('ai','off') ON CONFLICT(k) DO UPDATE SET v='off'", [])?;
        }
        Ok((status(&a, &s, &c), s.clone()))
    })
    .await?;
    if b.on {
        kick(&app, &sp);
    }
    Ok(Json(v))
}

/// Forgets every vector, type and flag, and reads everything again.
async fn rebuild(me: Me, State(app): St) -> R<Json<Value>> {
    let s = me.space;
    let a = app.clone();
    let (v, sp) = blocking(move || {
        let c = s.db.lock().unwrap();
        for t in ["ai_seen", "ai_vec", "ai_summary"] {
            c.execute(&format!("DELETE FROM {t}"), [])?;
        }
        Ok((status(&a, &s, &c), s.clone()))
    })
    .await?;
    kick(&app, &sp);
    Ok(Json(v))
}

async fn get_duplicates(me: Me, State(app): St) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(duplicates(&app, &s, &c)?))
    })
    .await
}

async fn get_tips(me: Me, State(app): St) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(tips(&app, &s, &c)?))
    })
    .await
}

async fn get_suggestions(me: Me, State(app): St) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(json!({ "items": suggestions(&app, &s, &c)? })))
    })
    .await
}

async fn accept(me: Me, Path(id): Path<i64>, body: Option<Json<AcceptB>>) -> R<Json<Value>> {
    let b = body.map(|b| b.0).unwrap_or_default();
    let s = me.space;
    let who = me.person.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        let to = match (b.folder, b.name.as_deref().map(str::trim).filter(|n| !n.is_empty())) {
            (Some(f), _) => f,
            (None, Some(name)) => {
                let fold = crate::names::fold(name);
                let have: Option<i64> = c.query_row("SELECT id FROM node WHERE parent=?1 AND folder=1 AND gone=0 AND fold=?2", params![ROOT, fold], |r| r.get(0)).optional()?;
                match have {
                    Some(f) => f,
                    None => {
                        let n = crate::ops::mkdir(&s, &c, ROOT, name, true, &who.sub)?;
                        s.changed(&[ROOT]);
                        n.id
                    }
                }
            }
            (None, None) => return Err(refuse(400, t("files.err.choose_a_folder", "Choose a folder.", &[]))),
        };
        if crate::vault::inside(&c, to) {
            return Err(refuse(403, t("files.err.ai_not_into_vault", "Suggestions don't move files into the Vault.", &[])));
        }
        let (moved, folders) = crate::ops::move_to(&s, &c, &[id], to)?;
        crate::activity::note_all(&s, &c, &[id], &who.sub, &who.name, "move");
        s.changed(&folders);
        c.execute("DELETE FROM ai_dismissed WHERE node=?1", [id])?;
        Ok(Json(json!({ "node": moved.into_iter().next() })))
    })
    .await
}

async fn dismiss(me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        s.node(&c, id)?;
        c.execute("INSERT OR REPLACE INTO ai_dismissed(node, at) VALUES(?1, ?2)", params![id, now_ms()])?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

/// What the models and rules know of one file: its type, the guard's flags, whether its words came
/// from OCR, whether it is indexed, its summary when one was made for this content.
async fn node_ai(me: Me, Path(id): Path<i64>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        if crate::vault::inside(&c, id) {
            return Ok(Json(json!({ "indexed": false, "sensitive": [], "ocr": false, "vault": true })));
        }
        let row: Option<(Option<String>, Option<String>, bool)> =
            c.query_row("SELECT doctype, sensitive, ocr FROM ai_seen WHERE node=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1))).optional()?;
        let summary: Option<String> = c.query_row("SELECT text FROM ai_summary WHERE node=?1 AND ver=?2", params![id, n.ver], |r| r.get(0)).optional()?;
        let (ty, sens, ocr) = row.clone().unwrap_or((None, None, false));
        let mut v = json!({
            "indexed": row.is_some(),
            "sensitive": sens.map(|x| x.split(',').map(str::to_string).collect::<Vec<_>>()).unwrap_or_default(),
            "ocr": ocr,
        });
        if let Some(ty) = ty {
            v["doctype"] = json!(ty);
        }
        if let Some(sm) = summary {
            v["summary"] = json!(sm);
        }
        Ok(Json(v))
    })
    .await
}

async fn get_similar(me: Me, State(app): St, Path(id): Path<i64>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(json!({ "items": similar(&app, &s, &c, id, 12)? })))
    })
    .await
}

/// 409 `{error, needs: "gpu"}`: ask your files and summaries need the local model.
pub fn needs_gpu() -> Response {
    (
        StatusCode::CONFLICT,
        Json(json!({ "error": t("files.err.ai_needs_gpu", "Ask and summaries need a GPU on the server, with its language model. Everything else works without one.", &[]), "needs": "gpu" })),
    )
        .into_response()
}

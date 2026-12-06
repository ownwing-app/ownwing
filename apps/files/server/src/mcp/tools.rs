//! What each tool does. Every tool runs on a blocking thread as the signed-in person: their own
//! `Space` (or a `View` of what is shared with them), through the same `ops`, `versions`, `tags`,
//! `comments`, `share` and `links` functions the web API calls. Nothing here takes or returns a
//! server path; the Vault is left out of every list and answers "not found" by id.
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::fs::FileExt;
use std::sync::Arc;

use anyhow::Result;
use base64::Engine;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

use super::Who;
use crate::api::{App, SearchQ, listing};
use crate::session::Person;
use crate::share::{self, Grantee, View};
use crate::space::{FAMILY, NODE_COLS, Node, ROOT, Space, node_of, not_found, now_ms, refuse};
use crate::{activity, comments, links, ops, tags, upload, versions, vault};

/// Text returned by one call (design § 6).
pub const MAX_TEXT: usize = 256 * 1024;
/// The biggest upload in one call (design § 6).
pub const MAX_UPLOAD: usize = 25 * 1024 * 1024;

// ---------- time ----------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// RFC 3339 → ms since 1970: `2026-12-01`, `2026-12-01T09:00`, `…:30Z`, `…:30.5+02:00`.
pub fn parse_time(text: &str) -> Result<i64> {
    let bad = || refuse(400, format!("\"{text}\" is not a date: use RFC 3339, like 2026-12-01 or 2026-12-01T09:00:00Z."));
    let t = text.trim();
    let (date, rest) = t.split_once(['T', 't', ' ']).map_or((t, ""), |(d, r)| (d, r));
    let mut dp = date.split('-');
    let (y, m, d): (i64, i64, i64) = (
        dp.next().and_then(|x| x.parse().ok()).ok_or_else(bad)?,
        dp.next().and_then(|x| x.parse().ok()).ok_or_else(bad)?,
        dp.next().and_then(|x| x.parse().ok()).ok_or_else(bad)?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1970..=9999).contains(&y) {
        return Err(bad());
    }
    let mut ms = days_from_civil(y, m, d) * 86_400_000;
    if !rest.is_empty() {
        let (clock, off) = match rest.find(['Z', 'z', '+']).or_else(|| rest.rfind('-')) {
            Some(p) => (&rest[..p], &rest[p..]),
            None => (rest, ""),
        };
        let mut cp = clock.split(':');
        let h: i64 = cp.next().and_then(|x| x.parse().ok()).ok_or_else(bad)?;
        let mi: i64 = cp.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let sec: f64 = cp.next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
        ms += h * 3_600_000 + mi * 60_000 + (sec * 1000.0) as i64;
        if let Some(sign) = off.chars().next().filter(|c| *c == '+' || *c == '-') {
            let o = &off[1..];
            let (oh, om) = o.split_once(':').unwrap_or((o, "0"));
            let o = oh.parse::<i64>().map_err(|_| bad())? * 60 + om.parse::<i64>().unwrap_or(0);
            ms -= if sign == '+' { o } else { -o } * 60_000;
        }
    }
    Ok(ms)
}

/// ms since 1970 → `2026-12-01T09:00:00Z`.
pub fn rfc3339(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let secs = ms.rem_euclid(86_400_000) / 1000;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

// ---------- shapes ----------

/// An item as every tool shows it.
pub fn brief(n: &Node, folder_name: Option<&str>) -> Value {
    let mut v = json!({ "id": n.id, "name": n.name, "kind": n.kind, "folder": n.folder, "size": n.size, "modified": rfc3339(n.mtime), "starred": n.starred, "tags": n.tags, "version": n.ver });
    if let Some(p) = n.parent {
        v["parent"] = json!(p);
    }
    if let Some(f) = folder_name {
        v["folder_name"] = json!(f);
    }
    if !n.folder {
        v["mime"] = json!(n.mime);
    }
    if n.trashed_at.is_some() {
        v["trashed"] = json!(true);
    }
    if n.readonly {
        v["readonly"] = json!(true);
    }
    v
}

/// The same from a search or list row (`listing`'s JSON: a node plus `folderName`, `snippet`).
fn brief_row(v: &Value) -> Value {
    let mut o = json!({
        "id": v["id"], "name": v["name"], "kind": v["kind"], "folder": v["folder"], "size": v["size"],
        "modified": rfc3339(v["mtime"].as_i64().unwrap_or(0)), "starred": v["starred"],
        "tags": v.get("tags").cloned().unwrap_or(json!([])), "version": v["ver"],
    });
    for (from, to) in [("parent", "parent"), ("folderName", "folder_name"), ("mime", "mime")] {
        if !v[from].is_null() && !(to == "mime" && v["folder"] == true) {
            o[to] = v[from].clone();
        }
    }
    if v["trashedAt"].is_number() || v["trashed_at"].is_number() {
        o["trashed"] = json!(true);
    }
    if v["readonly"] == true {
        o["readonly"] = json!(true);
    }
    if let Some(s) = v["snippet"].as_str() {
        o["snippet"] = json!(s.replace('\u{2}', "«").replace('\u{3}', "»"));
    }
    for k in ["match", "doctype", "sensitive", "similarity", "copy"] {
        if !v[k].is_null() {
            o[if k == "doctype" { "document_type" } else { k }] = v[k].clone();
        }
    }
    o
}

fn path_of(s: &Space, c: &Connection, id: i64) -> Result<String> {
    let p = s.path(c, id)?;
    Ok(format!("/{}", p.iter().skip(1).map(|(_, n)| n.as_str()).collect::<Vec<_>>().join("/")))
}

fn folder_name(c: &Connection, id: Option<i64>) -> Option<String> {
    let id = id?;
    if id == ROOT {
        return Some("My Drive".into());
    }
    c.query_row("SELECT name FROM node WHERE id=?1", [id], |r| r.get(0)).ok()
}

// ---------- arguments ----------

fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T> {
    serde_json::from_value(args).map_err(|e| refuse(400, format!("The arguments don't fit this tool: {e}")))
}

fn ids_ok(ids: &[i64]) -> Result<()> {
    if ids.is_empty() || ids.len() > 500 {
        return Err(refuse(400, "Give between 1 and 500 ids."));
    }
    Ok(())
}

/// The Vault's id, or -1 (never an id): what the subtree queries leave out.
fn vault_id(c: &Connection) -> i64 {
    vault::id(c).unwrap_or(-1)
}

/// Where a read looks: the person's own drive, or a folder shared with them.
enum Src {
    Own(Arc<Space>),
    Shared(View),
}

impl Src {
    fn of(app: &Arc<App>, p: &Person, shared: Option<&str>) -> Result<Src> {
        match shared.filter(|k| !k.is_empty()) {
            None => {
                if !p.can("files") {
                    return Err(refuse(403, "This person's OwnWing role doesn't include a drive of their own."));
                }
                Ok(Src::Own(app.space(p)?))
            }
            Some(key) => Ok(Src::Shared(share::view_for(app, p, key)?)),
        }
    }
    fn space(&self) -> &Arc<Space> {
        match self {
            Src::Own(s) => s,
            Src::Shared(v) => &v.space,
        }
    }
    fn node(&self, c: &Connection, id: i64) -> Result<Node> {
        match self {
            Src::Own(s) => s.node(c, id),
            Src::Shared(v) => v.node(c, v.id(&id.to_string()).map_err(|_| not_found())?),
        }
    }
    /// A request's folder: `None` is the top (My Drive, or the shared item itself).
    fn folder(&self, id: Option<i64>) -> i64 {
        match (self, id) {
            (_, Some(i)) => i,
            (Src::Own(_), None) => ROOT,
            (Src::Shared(v), None) => v.root,
        }
    }
    fn open_file(&self, c: &Connection, id: i64) -> Result<std::fs::File> {
        match self {
            Src::Own(s) => s.open_file(c, id),
            Src::Shared(v) => v.open_file(c, id),
        }
    }
    fn role(&self) -> Option<&'static str> {
        match self {
            Src::Own(_) => None,
            Src::Shared(v) => Some(v.role.as_str()),
        }
    }
}

// ---------- the dispatcher ----------

pub fn call(app: &Arc<App>, who: &Who, name: &str, args: Value) -> Result<Value> {
    let p = &who.person;
    match name {
        "search" => search(app, p, parse(args)?),
        "list_folder" => list_folder(app, p, parse(args)?),
        "get_info" => get_info(app, who, parse(args)?),
        "read_text" => read_text(app, p, parse(args)?),
        "write_text" => write_text(app, who, parse(args)?),
        "upload" => upload_tool(app, who, parse(args)?),
        "create_folder" => create_folder(app, who, parse(args)?),
        "rename" => rename(app, who, parse(args)?),
        "move" => move_items(app, who, parse(args)?),
        "copy" => copy_items(app, who, parse(args)?),
        "trash" => trash(app, who, parse(args)?),
        "restore" => restore(app, who, parse(args)?),
        "star" => star(app, p, parse(args)?),
        "tag" => tag(app, p, parse(args)?),
        "list_versions" => list_versions(app, p, parse(args)?),
        "restore_version" => restore_version(app, who, parse(args)?),
        "comment" => comment(app, who, parse(args)?),
        "share" => share_tool(app, who, parse(args)?),
        "create_link" => create_link(app, who, parse(args)?),
        "list_shared" => list_shared(app, p),
        "organize_folder" => organize_folder(app, who, parse(args)?),
        "summarize_folder" => summarize_folder(app, p, parse(args)?),
        "find_large_files" => find_large_files(app, p, parse(args)?),
        "find_similar" => find_similar(app, p, parse(args)?),
        "document_types" => document_types(app, p, parse(args)?),
        "ask" => ask(app, p, parse(args)?),
        other => Err(refuse(404, format!("There is no tool {other}."))),
    }
}

fn own(app: &Arc<App>, p: &Person) -> Result<Arc<Space>> {
    match Src::of(app, p, None)? {
        Src::Own(s) => Ok(s),
        Src::Shared(_) => unreachable!(),
    }
}

// ---------- reading ----------

#[derive(Deserialize)]
struct SearchA {
    #[serde(default)]
    query: String,
    limit: Option<usize>,
    kind: Option<String>,
    tag: Option<String>,
    folder: Option<i64>,
    modified_after: Option<Value>,
    modified_before: Option<Value>,
    min_size: Option<i64>,
    starred: Option<bool>,
    #[serde(default)]
    trashed: bool,
    sort: Option<String>,
    meaning: Option<bool>,
    document_type: Option<String>,
    sensitive: Option<bool>,
}

fn when(v: &Option<Value>) -> Result<Option<i64>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => parse_time(s).map(Some),
        Some(Value::Number(n)) => Ok(n.as_i64()),
        Some(_) => Err(refuse(400, "A date is an RFC 3339 string.")),
    }
}

fn search(app: &Arc<App>, p: &Person, a: SearchA) -> Result<Value> {
    let s = own(app, p)?;
    let limit = a.limit.unwrap_or(20).clamp(1, 100);
    let mut rows = if a.trashed {
        let c = s.db.lock().unwrap();
        let hidden_all = |rows: &[Value]| vault::hidden(&c, rows.iter().filter_map(|v| v["id"].as_i64()));
        let mut rows = listing(&s, &c, &format!("SELECT {NODE_COLS} FROM node WHERE trashed_at IS NOT NULL ORDER BY trashed_at DESC"), &[])?;
        let hid = hidden_all(&rows);
        rows.retain(|v| !hid.contains(&v["id"].as_i64().unwrap_or(-1)));
        let q = crate::names::fold(a.query.trim());
        if !q.is_empty() {
            rows.retain(|v| crate::names::fold(v["name"].as_str().unwrap_or("")).contains(&q));
        }
        if let Some(k) = a.kind.as_deref().filter(|k| !k.is_empty()) {
            rows.retain(|v| v["kind"] == k);
        }
        rows
    } else {
        let q = SearchQ {
            q: Some(a.query.clone()),
            kind: a.kind.clone(),
            after: when(&a.modified_after)?,
            before: when(&a.modified_before)?,
            within: a.folder,
            min_size: a.min_size,
            starred: a.starred,
            tag: a.tag.clone(),
            meaning: a.meaning,
            doctype: a.document_type.clone(),
            sensitive: a.sensitive,
            ..Default::default()
        };
        // words blended with meaning (P4): the web's own search
        crate::ai::search(app, &s, &q)?
    };
    match a.sort.as_deref() {
        Some("name") => rows.sort_by_key(|v| crate::names::fold(v["name"].as_str().unwrap_or(""))),
        Some("size") => rows.sort_by_key(|v| std::cmp::Reverse(v["size"].as_i64().unwrap_or(0))),
        _ => {}
    }
    let total = rows.len();
    Ok(json!({ "items": rows.iter().take(limit).map(brief_row).collect::<Vec<_>>(), "total": total, "truncated": total > limit }))
}

#[derive(Deserialize)]
struct ListA {
    id: Option<i64>,
    shared: Option<String>,
    sort: Option<String>,
    #[serde(default)]
    descending: bool,
    limit: Option<usize>,
    cursor: Option<String>,
}

/// One page of a folder, for the tool and for the folder resource.
pub fn folder_page(src_space: &Space, c: &Connection, id: i64, sort: Option<&str>, desc: bool, limit: usize, offset: usize, role: Option<&View>) -> Result<Value> {
    let folder = match role {
        Some(v) => v.node(c, id)?,
        None => src_space.live_folder(c, id)?,
    };
    if crate::scan::refresh(src_space, c, id)? {
        src_space.changed(&[id]);
    }
    let d = if desc { "DESC" } else { "ASC" };
    let by = match sort {
        Some("modified") => format!("mtime {d}, fold ASC"),
        Some("size") => format!("size {d}, fold ASC"),
        _ => format!("fold {d}"),
    };
    let vid = vault_id(c);
    let total: i64 = c.query_row("SELECT COUNT(*) FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL AND id != ?2", params![id, vid], |r| r.get(0))?;
    let mut q = c.prepare(&format!(
        "SELECT {NODE_COLS} FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL AND id != ?4 ORDER BY folder DESC, {by}, id LIMIT ?2 OFFSET ?3"
    ))?;
    let mut items: Vec<Node> = q.query_map(params![id, limit as i64, offset as i64, vid], node_of)?.filter_map(Result::ok).collect();
    src_space.tag_all(c, &mut items);
    let items: Vec<Node> = match role {
        Some(v) => items.into_iter().map(|n| v.show(n)).collect(),
        None => items,
    };
    let here = folder.name.clone();
    let path = match role {
        Some(v) => format!("/{}", v.path(c, id)?.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join("/")),
        None => path_of(src_space, c, id)?,
    };
    let mut out = json!({ "folder": brief(&folder, None), "path": path, "items": items.iter().map(|n| brief(n, Some(&here))).collect::<Vec<_>>(), "total": total });
    if (offset + limit) < total as usize {
        out["next_cursor"] = json!((offset + limit).to_string());
    }
    Ok(out)
}

fn list_folder(app: &Arc<App>, p: &Person, a: ListA) -> Result<Value> {
    let src = Src::of(app, p, a.shared.as_deref())?;
    let id = src.folder(a.id);
    let s = src.space().clone();
    let c = s.db.lock().unwrap();
    let limit = a.limit.unwrap_or(100).clamp(1, 500);
    let offset: usize = match a.cursor.as_deref() {
        None | Some("") => 0,
        Some(x) => x.parse().map_err(|_| refuse(400, "That cursor isn't one this tool gave."))?,
    };
    let mut out = folder_page(&s, &c, id, a.sort.as_deref(), a.descending, limit, offset, match &src {
        Src::Shared(v) => Some(v),
        _ => None,
    })?;
    if let Some(r) = src.role() {
        out["role"] = json!(r);
    }
    Ok(out)
}

#[derive(Deserialize)]
struct IdShared {
    id: i64,
    shared: Option<String>,
}

fn get_info(app: &Arc<App>, who: &Who, a: IdShared) -> Result<Value> {
    let src = Src::of(app, &who.person, a.shared.as_deref())?;
    let s = src.space().clone();
    let c = s.db.lock().unwrap();
    let n = src.node(&c, a.id)?;
    let parent_name = folder_name(&c, n.parent);
    let mut out = json!({ "item": brief(&n, parent_name.as_deref()) });
    out["path"] = json!(match &src {
        Src::Own(_) => path_of(&s, &c, n.parent.unwrap_or(ROOT))?,
        Src::Shared(v) => format!("/{}", v.path(&c, n.parent.unwrap_or(v.root))?.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join("/")),
    });
    if n.folder {
        let vid = vault_id(&c);
        let (files, folders, bytes): (i64, i64, i64) = c.query_row(
            "WITH RECURSIVE sub(id) AS (SELECT id FROM node WHERE parent=?1 AND missing_since IS NULL AND gone=0 AND id != ?2 UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id WHERE n.missing_since IS NULL AND n.gone=0)
             SELECT COALESCE(SUM(folder=0),0), COALESCE(SUM(folder=1),0), COALESCE(SUM(size),0) FROM node WHERE id IN (SELECT id FROM sub)",
            params![n.id, vid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        out["contents"] = json!({ "files": files, "folders": folders, "bytes": bytes });
    } else {
        out["versions"] = json!(versions::list(&c, n.id)?.len());
    }
    out["comments"] = json!(comments::list(&c, n.id, &who.person.sub)?.into_iter().map(|x| json!({ "id": x.id, "author": x.author.name, "body": x.body, "created": rfc3339(x.created) })).collect::<Vec<_>>());
    out["activity"] = json!(activity::of(&c, n.id)?.into_iter().take(10).map(|e| {
        let mut v = json!({ "at": rfc3339(e.at), "who": e.who.name, "what": e.what });
        if let Some(d) = e.detail {
            v["detail"] = json!(d);
        }
        v
    }).collect::<Vec<_>>());
    if let Src::Own(_) = &src {
        out["shared_with"] = json!(shared_with(app, &s, n.id)?);
    }
    if let Some(r) = src.role() {
        out["role"] = json!(r);
    }
    if !n.folder {
        let (owner, key) = match &src {
            Src::Own(s) => (s.sub.clone(), None),
            Src::Shared(v) => (v.space.sub.clone(), Some(v.key.clone())),
        };
        let _ = key;
        out["download_url"] = json!(app.downloads.link(app, &owner, n.id));
    }
    Ok(out)
}

fn shared_with(app: &Arc<App>, s: &Space, id: i64) -> Result<Vec<Value>> {
    Ok(app
        .shares
        .grants_on(&s.sub, id)?
        .into_iter()
        .map(|g| {
            let who = if g.grantee.kind == "family" { "Family".to_string() } else { app.shares.someone(&g.grantee.sub).map(|p| p.name).unwrap_or_default() };
            json!({ "who": who, "role": g.role.as_str() })
        })
        .collect())
}

#[derive(Deserialize)]
struct ReadA {
    id: i64,
    shared: Option<String>,
    offset: Option<u64>,
    length: Option<usize>,
}

/// A file's text: bytes `offset..` up to `length` (at most [`MAX_TEXT`]); an Office file's words.
pub fn read_text_of(src_space: &Space, c: &Connection, n: &Node, file: std::fs::File, offset: u64, length: usize) -> Result<Value> {
    let _ = src_space;
    if n.folder {
        return Err(refuse(400, "That's a folder: use list_folder."));
    }
    let length = length.clamp(1, MAX_TEXT);
    let _ = c;
    if matches!(n.kind, "text" | "code") {
        let mut buf = vec![0u8; length];
        let got = file.read_at(&mut buf, offset)?;
        buf.truncate(got);
        // never cut a character in two at the end
        let keep = match std::str::from_utf8(&buf) {
            Ok(_) => buf.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => buf.len(),
        };
        let text = String::from_utf8_lossy(&buf[..keep]).into_owned();
        let end = offset + keep as u64;
        let mut out = json!({ "text": text, "offset": offset, "bytes": keep, "size": n.size, "source": "file", "version": n.ver });
        if (end as i64) < n.size {
            out["next_offset"] = json!(end);
        }
        return Ok(out);
    }
    if let Some(fmt) = crate::preview_office::format_of(&n.name) {
        if n.size > crate::preview_office::MAX_FILE {
            return Err(refuse(413, "This document is too big to read here; use get_info's download_url."));
        }
        let mut b = vec![];
        let mut f = file;
        f.read_to_end(&mut b)?;
        let p = std::panic::catch_unwind(|| crate::preview_office::read(&b, fmt, crate::preview_office::Limits::PREVIEW))
            .map_err(|_| anyhow::anyhow!("the Office reader gave up"))?
            .map_err(|_| refuse(422, "Files couldn't read this document; use get_info's download_url."))?;
        let all = p.text().into_bytes();
        let start = (offset as usize).min(all.len());
        let mut end = (start + length).min(all.len());
        while end > start && end < all.len() && !std::str::from_utf8(&all[start..end]).is_ok() {
            end -= 1;
        }
        let text = String::from_utf8_lossy(&all[start..end]).into_owned();
        let mut out = json!({ "text": text, "offset": start, "bytes": end - start, "size": all.len(), "source": "document", "version": n.ver });
        if end < all.len() {
            out["next_offset"] = json!(end);
        }
        return Ok(out);
    }
    Err(refuse(415, "This file has no text to read here (it is a picture, video, archive or other binary): use get_info's download_url."))
}

fn read_text(app: &Arc<App>, p: &Person, a: ReadA) -> Result<Value> {
    let src = Src::of(app, p, a.shared.as_deref())?;
    let s = src.space().clone();
    let c = s.db.lock().unwrap();
    let n = src.node(&c, a.id)?;
    let f = src.open_file(&c, a.id)?;
    drop(c);
    let c = s.db.lock().unwrap();
    read_text_of(&s, &c, &n, f, a.offset.unwrap_or(0), a.length.unwrap_or(MAX_TEXT))
}

// ---------- writing ----------

/// Stamps the agent on the versions made since `after` (the newest version id before the change).
fn via(c: &Connection, who: &Who, node: i64, after: i64) {
    let _ = c.execute("UPDATE version SET via=?1 WHERE node=?2 AND id>?3", params![who.agent, node, after]);
}

fn last_version(c: &Connection, node: i64) -> i64 {
    c.query_row("SELECT COALESCE(MAX(id),0) FROM version WHERE node=?1", [node], |r| r.get(0)).unwrap_or(0)
}

/// Puts `bytes` in a new file `name` in `parent` through Files' own upload path (quota, name rules,
/// app folders, the index). `replace`: an existing file of that name gets it as a new version.
fn put_file(app: &Arc<App>, who: &Who, s: &Arc<Space>, parent: i64, name: &str, bytes: &[u8], replace: bool) -> Result<(Node, bool)> {
    if bytes.len() > MAX_UPLOAD {
        return Err(refuse(413, format!("That is over {} MB: an upload through MCP is capped at 25 MB per call.", MAX_UPLOAD / 1024 / 1024)));
    }
    let chunk = app.cfg.chunk as i64;
    let existing: Option<i64>;
    let st = {
        let c = s.db.lock().unwrap();
        existing = c
            .query_row("SELECT id FROM node WHERE parent=?1 AND fold=?2 AND folder=0 AND trashed_at IS NULL AND missing_since IS NULL", params![parent, crate::names::fold(name)], |r| r.get(0))
            .optional()?;
        let b = upload::NewUpload { parent, dirs: vec![], name: name.to_string(), size: bytes.len() as i64, mtime: None, conflict: Some(if replace { "replace" } else { "keep" }.into()) };
        upload::create(s, &c, &b, chunk, app.cfg.quota)?
    };
    let before = existing.map(|e| last_version(&s.db.lock().unwrap(), e)).unwrap_or(0);
    let by = who.person.sub.clone();
    let n = st.chunks.max(1);
    let mut done = None;
    for k in 0..n {
        let from = (k * chunk) as usize;
        let to = ((k + 1) * chunk).min(bytes.len() as i64) as usize;
        upload::write_chunk(s, &st.id, k, &bytes[from.min(bytes.len())..to.max(from.min(bytes.len()))])?;
        if k == n - 1 {
            let c = s.db.lock().unwrap();
            done = upload::finish(s, &c, &st.id, &by)?;
        }
    }
    let (node, folders) = done.ok_or_else(|| anyhow::anyhow!("the upload did not finish"))?;
    let c = s.db.lock().unwrap();
    let replaced = existing == Some(node.id);
    if replaced {
        via(&c, who, node.id, before);
    }
    activity::note(s, &c, node.id, &who.person.sub, &who.actor(), if replaced { "version" } else { "upload" }, None);
    s.changed(&folders);
    Ok((node, replaced))
}

#[derive(Deserialize)]
struct WriteA {
    id: Option<i64>,
    parent: Option<i64>,
    name: Option<String>,
    text: String,
    if_version: Option<String>,
}

fn write_text(app: &Arc<App>, who: &Who, a: WriteA) -> Result<Value> {
    let s = own(app, &who.person)?;
    if let Some(id) = a.id {
        let c = s.db.lock().unwrap();
        let before = last_version(&c, id);
        let n = versions::save_text(&s, &c, id, a.text.as_bytes(), a.if_version.as_deref(), &who.person.sub)?;
        via(&c, who, id, before);
        activity::note(&s, &c, id, &who.person.sub, &who.actor(), "version", None);
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        let after = last_version(&c, id);
        let mut out = json!({ "item": brief(&n, None), "created": false });
        if after > before {
            out["replaced_version"] = json!(after);
        }
        return Ok(out);
    }
    let name = a.name.ok_or_else(|| refuse(400, "Give the id of a file to replace, or parent and name for a new one."))?;
    let (n, _) = put_file(app, who, &s, a.parent.unwrap_or(ROOT), &name, a.text.as_bytes(), true)?;
    Ok(json!({ "item": brief(&n, None), "created": true }))
}

#[derive(Deserialize)]
struct UploadA {
    parent: Option<i64>,
    name: String,
    text: Option<String>,
    base64: Option<String>,
    conflict: Option<String>,
}

fn upload_tool(app: &Arc<App>, who: &Who, a: UploadA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let bytes = match (&a.text, &a.base64) {
        (Some(t), None) => t.clone().into_bytes(),
        (None, Some(b)) => {
            if b.len() > MAX_UPLOAD / 3 * 4 + 8 {
                return Err(refuse(413, "That is over 25 MB: an upload through MCP is capped at 25 MB per call."));
            }
            base64::engine::general_purpose::STANDARD.decode(b.trim()).map_err(|_| refuse(400, "The base64 isn't valid."))?
        }
        _ => return Err(refuse(400, "Give either text or base64.")),
    };
    let (n, _) = put_file(app, who, &s, a.parent.unwrap_or(ROOT), &a.name, &bytes, a.conflict.as_deref() == Some("replace"))?;
    Ok(json!({ "item": brief(&n, None) }))
}

#[derive(Deserialize)]
struct FolderA {
    parent: Option<i64>,
    name: String,
    #[serde(default)]
    keep: bool,
}

fn create_folder(app: &Arc<App>, who: &Who, a: FolderA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let parent = a.parent.unwrap_or(ROOT);
    let n = ops::mkdir(&s, &c, parent, &a.name, a.keep, &who.person.sub)?;
    activity::note(&s, &c, n.id, &who.person.sub, &who.actor(), "folder", None);
    s.changed(&[parent]);
    Ok(json!({ "item": brief(&n, None) }))
}

#[derive(Deserialize)]
struct RenameA {
    id: i64,
    name: String,
}

fn rename(app: &Arc<App>, who: &Who, a: RenameA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let before = s.node(&c, a.id)?.name;
    let n = ops::rename(&s, &c, a.id, &a.name)?;
    if n.name != before {
        activity::note(&s, &c, a.id, &who.person.sub, &who.actor(), "rename", Some(&before));
    }
    s.changed(&[n.parent.unwrap_or(ROOT)]);
    Ok(json!({ "item": brief(&n, None) }))
}

#[derive(Deserialize)]
struct MoveA {
    ids: Vec<i64>,
    to: i64,
}

fn rows(items: &[Node]) -> Value {
    json!({ "items": items.iter().map(|n| brief(n, None)).collect::<Vec<_>>() })
}

fn move_items(app: &Arc<App>, who: &Who, a: MoveA) -> Result<Value> {
    ids_ok(&a.ids)?;
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let (moved, folders) = ops::move_to(&s, &c, &a.ids, a.to)?;
    activity::note_all(&s, &c, &moved.iter().map(|n| n.id).collect::<Vec<_>>(), &who.person.sub, &who.actor(), "move");
    s.changed(&folders);
    Ok(rows(&moved))
}

fn copy_items(app: &Arc<App>, who: &Who, a: MoveA) -> Result<Value> {
    ids_ok(&a.ids)?;
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let items = ops::copy_to(&s, &c, &a.ids, a.to, &who.person.sub)?;
    s.changed(&[a.to]);
    Ok(rows(&items))
}

#[derive(Deserialize)]
struct IdsA {
    ids: Vec<i64>,
}

fn trash(app: &Arc<App>, who: &Who, a: IdsA) -> Result<Value> {
    ids_ok(&a.ids)?;
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let folders = ops::trash(&s, &c, &a.ids)?;
    activity::note_all(&s, &c, &a.ids, &who.person.sub, &who.actor(), "trash");
    s.changed(&folders);
    s.changed(&[0]);
    Ok(json!({ "trashed": a.ids }))
}

fn restore(app: &Arc<App>, who: &Who, a: IdsA) -> Result<Value> {
    ids_ok(&a.ids)?;
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let (items, folders) = ops::restore(&s, &c, &a.ids)?;
    activity::note_all(&s, &c, &items.iter().map(|n| n.id).collect::<Vec<_>>(), &who.person.sub, &who.actor(), "restore");
    s.changed(&folders);
    s.changed(&[0]);
    Ok(rows(&items))
}

#[derive(Deserialize)]
struct StarA {
    ids: Vec<i64>,
    starred: Option<bool>,
}

fn star(app: &Arc<App>, p: &Person, a: StarA) -> Result<Value> {
    ids_ok(&a.ids)?;
    let s = own(app, p)?;
    let c = s.db.lock().unwrap();
    let mut out = vec![];
    let mut folders = vec![];
    for id in &a.ids {
        let n = ops::mark(&s, &c, *id, Some(a.starred.unwrap_or(true)), None, None)?;
        folders.push(n.parent.unwrap_or(ROOT));
        out.push(n);
    }
    s.changed(&folders);
    Ok(rows(&out))
}

#[derive(Deserialize)]
struct TagA {
    id: i64,
    tags: Vec<String>,
    mode: Option<String>,
}

fn tag(app: &Arc<App>, p: &Person, a: TagA) -> Result<Value> {
    let s = own(app, p)?;
    let c = s.db.lock().unwrap();
    s.node(&c, a.id)?;
    let have = tags::of(&c, &[a.id]).remove(&a.id).unwrap_or_default();
    let fold = |t: &str| crate::names::fold(t);
    let next: Vec<String> = match a.mode.as_deref().unwrap_or("set") {
        "set" => a.tags.clone(),
        "add" => have.iter().cloned().chain(a.tags.iter().cloned()).collect(),
        "remove" => have.iter().filter(|h| !a.tags.iter().any(|t| fold(t) == fold(h))).cloned().collect(),
        _ => return Err(refuse(400, "mode is set, add or remove.")),
    };
    let n = tags::set(&s, &c, a.id, &next)?;
    s.changed(&[n.parent.unwrap_or(ROOT)]);
    Ok(json!({ "item": brief(&n, None) }))
}

#[derive(Deserialize)]
struct IdA {
    id: i64,
}

fn list_versions(app: &Arc<App>, p: &Person, a: IdA) -> Result<Value> {
    let s = own(app, p)?;
    let c = s.db.lock().unwrap();
    let n = s.node(&c, a.id)?;
    let items = if n.folder { vec![] } else { versions::list(&c, a.id)? };
    Ok(json!({ "versions": items.iter().map(|v| {
        let mut o = json!({ "id": v.id, "size": v.size, "modified": rfc3339(v.mtime), "replaced": rfc3339(v.created), "keep": v.keep });
        if let Some(b) = &v.by {
            o["by"] = json!(app.shares.someone(b).map(|p| p.name).unwrap_or_else(|| b.clone()));
        }
        if let Some(x) = &v.via {
            o["via"] = json!(x);
        }
        o
    }).collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
struct RestoreVA {
    id: i64,
    version: i64,
}

fn restore_version(app: &Arc<App>, who: &Who, a: RestoreVA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let before = last_version(&c, a.id);
    let n = versions::restore(&s, &c, a.id, a.version, &who.person.sub)?;
    via(&c, who, a.id, before);
    activity::note(&s, &c, n.id, &who.person.sub, &who.actor(), "version", None);
    s.changed(&[n.parent.unwrap_or(ROOT)]);
    Ok(json!({ "item": brief(&n, None) }))
}

#[derive(Deserialize)]
struct CommentA {
    id: i64,
    text: String,
}

fn comment(app: &Arc<App>, who: &Who, a: CommentA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    let mut p = who.person.clone();
    p.name = who.actor();
    let x = comments::add(&s, &c, a.id, &p, &a.text)?;
    Ok(json!({ "comment": { "id": x.id, "author": x.author.name, "body": x.body, "created": rfc3339(x.created) } }))
}

// ---------- sharing ----------

#[derive(Deserialize)]
struct ShareA {
    id: i64,
    with: String,
    role: String,
}

fn share_tool(app: &Arc<App>, who: &Who, a: ShareA) -> Result<Value> {
    if !who.person.can("share") {
        return Err(refuse(403, "This person's OwnWing role doesn't include sharing."));
    }
    let s = own(app, &who.person)?;
    let c = s.db.lock().unwrap();
    if a.id == ROOT {
        return Err(refuse(400, "Share folders or files inside My Drive, not all of it."));
    }
    // the Vault answers "not found" (node's gate) before "can't be shared"
    let n = s.node(&c, a.id)?;
    vault::not_shared(&c, a.id)?;
    let target = if a.with.eq_ignore_ascii_case("family") {
        Grantee { kind: "family".into(), sub: FAMILY.into() }
    } else {
        let people = app.shares.people(&who.person.sub)?;
        let w = a.with.trim().to_lowercase();
        let found = people.into_iter().find(|x| x.sub == a.with || x.username.to_lowercase() == w || x.name.to_lowercase() == w);
        let Some(x) = found else { return Err(refuse(404, "Files doesn't know that person: they need to open Files once, or check the username.")) };
        Grantee { kind: "person".into(), sub: x.sub }
    };
    let to = if target.kind == "family" { "Family".to_string() } else { app.shares.someone(&target.sub).map(|p| p.name).unwrap_or_default() };
    match a.role.as_str() {
        "viewer" | "editor" => {
            if s.is_gone(&c, a.id)? {
                return Err(refuse(409, "Restore it from the trash first."));
            }
            let role = if a.role == "editor" { share::Role::Editor } else { share::Role::Viewer };
            app.shares.put(&s.sub, a.id, &target, role, &who.person.sub)?;
            activity::note(&s, &c, n.id, &who.person.sub, &who.actor(), "share", Some(&format!("{to} ({})", a.role)));
        }
        "none" => {
            if let Some(g) = app.shares.grants_on(&s.sub, a.id)?.into_iter().find(|g| g.grantee == target) {
                app.shares.remove(&g)?;
                activity::note(&s, &c, n.id, &who.person.sub, &who.actor(), "unshare", Some(&to));
            }
        }
        _ => return Err(refuse(400, "role is viewer, editor or none.")),
    }
    s.changed(&[n.parent.unwrap_or(ROOT)]);
    Ok(json!({ "shared_with": shared_with(app, &s, a.id)? }))
}

#[derive(Deserialize)]
struct LinkA {
    id: i64,
    kind: Option<String>,
    expires: Option<String>,
    password: Option<String>,
    downloads: Option<bool>,
}

fn create_link(app: &Arc<App>, who: &Who, a: LinkA) -> Result<Value> {
    let s = own(app, &who.person)?;
    s.node(&s.db.lock().unwrap(), a.id)?;
    let expires_at = a.expires.as_deref().filter(|e| !e.trim().is_empty()).map(parse_time).transpose()?;
    let v = links::make(app, &who.person, &s, &who.actor(), links::NewLink { node: a.id, space: None, kind: a.kind, expires_at, password: a.password, downloads: a.downloads })?;
    let mut out = json!({ "url": v["url"], "id": v["id"], "kind": v["kind"], "password": v["password"] });
    if let Some(e) = v["expiresAt"].as_i64() {
        out["expires"] = json!(rfc3339(e));
    }
    Ok(out)
}

fn list_shared(app: &Arc<App>, p: &Person) -> Result<Value> {
    if !(p.can("shared") || p.can("files")) {
        return Err(refuse(403, "This person's OwnWing role doesn't include shared files."));
    }
    let mut grants = app.shares.to(&p.sub)?;
    grants.sort_by_key(|g| (g.role != share::Role::Editor, g.grantee.kind != "person"));
    let mut seen = std::collections::HashSet::new();
    grants.retain(|g| seen.insert((g.owner.clone(), g.node)));
    let mut shares = vec![];
    for g in grants {
        let Ok(v) = share::view_for(app, p, &g.id) else { continue };
        let c = v.space.db.lock().unwrap();
        let Ok(mut n) = v.node(&c, v.root) else { continue };
        v.space.tag(&c, &mut n);
        let n = v.show(n);
        shares.push(json!({ "key": g.id, "role": g.role.as_str(), "owner": v.owner["name"], "via_family": g.grantee.kind == "family", "item": brief(&n, None) }));
    }
    let family = app.shares.in_family(&p.sub);
    Ok(json!({ "shares": shares, "family": family }))
}

// ---------- tasks ----------

fn children_of(c: &Connection, id: i64) -> Result<Vec<Node>> {
    let mut q = c.prepare(&format!("SELECT {NODE_COLS} FROM node WHERE parent=?1 AND trashed_at IS NULL AND missing_since IS NULL AND id != ?2 ORDER BY folder DESC, fold, id"))?;
    let rows = q.query_map(params![id, vault_id(c)], node_of)?.filter_map(Result::ok).collect();
    Ok(rows)
}

fn bucket(kind: &str) -> &'static str {
    match kind {
        "image" => "Images",
        "video" => "Videos",
        "audio" => "Audio",
        "pdf" | "doc" | "sheet" | "slides" | "text" => "Documents",
        "code" => "Code",
        "archive" => "Archives",
        _ => "Other",
    }
}

#[derive(Deserialize)]
struct OrganizeA {
    id: Option<i64>,
    #[serde(default)]
    apply: bool,
    #[serde(default)]
    confirm: bool,
    #[serde(default)]
    exclude: Vec<i64>,
}

fn organize_folder(app: &Arc<App>, who: &Who, a: OrganizeA) -> Result<Value> {
    let s = own(app, &who.person)?;
    let id = a.id.unwrap_or(ROOT);
    let c = s.db.lock().unwrap();
    let folder = s.live_folder(&c, id)?;
    s.writable(&c, id)?;
    let kids = children_of(&c, id)?;
    // loose files only; a folder, a file another app keeps and what the person excluded stay
    let mut groups: Vec<(&'static str, Vec<&Node>)> = vec![];
    for n in kids.iter().filter(|n| !n.folder && !a.exclude.contains(&n.id)) {
        let b = bucket(n.kind);
        match groups.iter_mut().find(|g| g.0 == b) {
            Some(g) => g.1.push(n),
            None => groups.push((b, vec![n])),
        }
    }
    groups.sort_by_key(|g| g.0);
    let existing = |b: &str| kids.iter().find(|n| n.folder && crate::names::fold(&n.name) == crate::names::fold(b)).map(|n| n.id);
    let plan: Vec<Value> = groups
        .iter()
        .map(|(b, files)| json!({ "to": b, "will_create": existing(b).is_none(), "files": files.iter().map(|n| json!({ "id": n.id, "name": n.name })).collect::<Vec<_>>() }))
        .collect();
    let mut out = json!({ "folder": brief(&folder, None), "applied": false, "plan": plan });
    if !a.apply {
        return Ok(out);
    }
    if !a.confirm {
        return Err(refuse(409, "Show the plan to the person, then call again with apply=true and confirm=true."));
    }
    let mut moved = 0;
    let mut changed = vec![id];
    for (b, files) in &groups {
        let dest = match existing(b) {
            Some(d) => d,
            None => {
                let n = ops::mkdir(&s, &c, id, b, true, &who.person.sub)?;
                activity::note(&s, &c, n.id, &who.person.sub, &who.actor(), "folder", None);
                n.id
            }
        };
        let ids: Vec<i64> = files.iter().map(|n| n.id).collect();
        let (done, folders) = ops::move_to(&s, &c, &ids, dest)?;
        activity::note_all(&s, &c, &done.iter().map(|n| n.id).collect::<Vec<_>>(), &who.person.sub, &who.actor(), "move");
        moved += done.len();
        changed.extend(folders);
    }
    s.changed(&changed);
    out["applied"] = json!(true);
    out["moved"] = json!(moved);
    Ok(out)
}

#[derive(Deserialize)]
struct OptId {
    id: Option<i64>,
}

const SUB: &str = "WITH RECURSIVE sub(id) AS (SELECT id FROM node WHERE parent=?1 AND gone=0 AND missing_since IS NULL AND id != ?2 UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id WHERE n.gone=0 AND n.missing_since IS NULL)";

fn nodes(s: &Space, c: &Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Node>> {
    let mut q = c.prepare(sql)?;
    let mut rows: Vec<Node> = q.query_map(args, node_of)?.filter_map(Result::ok).collect();
    s.tag_all(c, &mut rows);
    Ok(rows)
}

fn summarize_folder(app: &Arc<App>, p: &Person, a: OptId) -> Result<Value> {
    let s = own(app, p)?;
    let id = a.id.unwrap_or(ROOT);
    let c = s.db.lock().unwrap();
    let folder = s.live_folder(&c, id)?;
    let vid = vault_id(&c);
    let cols = NODE_COLS;
    let (files, folders, bytes): (i64, i64, i64) = c.query_row(&format!("{SUB} SELECT COALESCE(SUM(folder=0),0), COALESCE(SUM(folder=1),0), COALESCE(SUM(size),0) FROM node WHERE id IN (SELECT id FROM sub)"), params![id, vid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let by_kind: Vec<Value> = {
        let rows = nodes(&s, &c, &format!("{SUB} SELECT {cols} FROM node WHERE id IN (SELECT id FROM sub) AND folder=0"), &[&id, &vid])?;
        let mut m: HashMap<&str, (i64, i64)> = HashMap::new();
        for n in &rows {
            let e = m.entry(n.kind).or_default();
            e.0 += 1;
            e.1 += n.size;
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by_key(|(_, (_, b))| std::cmp::Reverse(*b));
        v.into_iter().map(|(k, (n, b))| json!({ "kind": k, "files": n, "bytes": b })).collect()
    };
    let largest = nodes(&s, &c, &format!("{SUB} SELECT {cols} FROM node WHERE id IN (SELECT id FROM sub) AND folder=0 ORDER BY size DESC LIMIT 5"), &[&id, &vid])?;
    let recent = nodes(&s, &c, &format!("{SUB} SELECT {cols} FROM node WHERE id IN (SELECT id FROM sub) AND folder=0 ORDER BY mtime DESC LIMIT 5"), &[&id, &vid])?;
    let top = children_of(&c, id)?;
    let week = now_ms() - 7 * 86_400_000;
    let (last7, oldest): (i64, Option<i64>) = c.query_row(&format!("{SUB} SELECT COALESCE(SUM(mtime >= ?3),0), MIN(mtime) FROM node WHERE id IN (SELECT id FROM sub) AND folder=0"), params![id, vid, week], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut tag_count: Vec<(String, i64)> = {
        let mut q = c.prepare(&format!("{SUB} SELECT MIN(tag), COUNT(*) FROM tag WHERE node IN (SELECT id FROM sub) GROUP BY fold ORDER BY COUNT(*) DESC LIMIT 20"))?;
        let rows = q.query_map(params![id, vid], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(Result::ok).collect();
        rows
    };
    tag_count.truncate(20);
    let here = folder.name.clone();
    let mut out = json!({
        "folder": brief(&folder, None),
        "path": path_of(&s, &c, id)?,
        "totals": { "files": files, "folders": folders, "bytes": bytes },
        "by_kind": by_kind,
        "largest": largest.iter().map(|n| brief(n, None)).collect::<Vec<_>>(),
        "recently_changed": recent.iter().map(|n| brief(n, None)).collect::<Vec<_>>(),
        "top_level": top.iter().take(40).map(|n| brief(n, Some(&here))).collect::<Vec<_>>(),
        "tags": tag_count.into_iter().map(|(t, n)| json!({ "tag": t, "count": n })).collect::<Vec<_>>(),
        "changed_last_7_days": last7,
    });
    if let Some(o) = oldest {
        out["oldest_change"] = json!(rfc3339(o));
    }
    Ok(out)
}

#[derive(Deserialize)]
struct LargeA {
    id: Option<i64>,
    min_size: Option<i64>,
    limit: Option<usize>,
}

fn find_large_files(app: &Arc<App>, p: &Person, a: LargeA) -> Result<Value> {
    let s = own(app, p)?;
    let id = a.id.unwrap_or(ROOT);
    let c = s.db.lock().unwrap();
    s.live_folder(&c, id)?;
    let vid = vault_id(&c);
    let lim = a.limit.unwrap_or(20).clamp(1, 100) as i64;
    let min = a.min_size.unwrap_or(10 * 1024 * 1024);
    let rows = nodes(&s, &c, &format!("{SUB} SELECT {NODE_COLS} FROM node WHERE id IN (SELECT id FROM sub) AND folder=0 AND size >= ?3 ORDER BY size DESC LIMIT ?4"), &[&id, &vid, &min, &lim])?;
    let mut names: HashMap<i64, String> = HashMap::new();
    let items: Vec<Value> = rows
        .iter()
        .map(|n| {
            let f = n.parent.and_then(|pp| names.entry(pp).or_insert_with(|| path_of(&s, &c, pp).unwrap_or_default()).clone().into());
            brief(n, f.as_deref())
        })
        .collect();
    Ok(json!({ "items": items, "total_bytes": rows.iter().map(|n| n.size).sum::<i64>() }))
}

// ---------- P4: meaning, similar files, types, ask ----------

#[derive(Deserialize)]
struct SimilarA {
    id: i64,
    limit: Option<usize>,
}

fn find_similar(app: &Arc<App>, p: &Person, a: SimilarA) -> Result<Value> {
    let s = own(app, p)?;
    let c = s.db.lock().unwrap();
    let rows = crate::ai::similar(app, &s, &c, a.id, a.limit.unwrap_or(10).clamp(1, 50))?;
    Ok(json!({ "items": rows.iter().map(brief_row).collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
struct TypesA {
    #[serde(rename = "type")]
    ty: Option<String>,
    limit: Option<usize>,
}

fn document_types(app: &Arc<App>, p: &Person, a: TypesA) -> Result<Value> {
    let s = own(app, p)?;
    match a.ty.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        None => {
            let c = s.db.lock().unwrap();
            let mut q = c.prepare("SELECT a.doctype, COUNT(*) FROM ai_seen a JOIN node n ON n.id=a.node WHERE a.doctype IS NOT NULL AND n.gone=0 AND n.missing_since IS NULL GROUP BY a.doctype ORDER BY COUNT(*) DESC")?;
            let rows: Vec<(String, i64)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(Result::ok).collect();
            let hidden_ok = rows.iter().map(|(t, n)| json!({ "type": t, "count": n })).collect::<Vec<_>>();
            Ok(json!({ "types": hidden_ok, "items": [] }))
        }
        Some(ty) => {
            if !crate::ai::insight::TYPES.contains(&ty) {
                return Err(refuse(400, format!("A type is one of {}.", crate::ai::insight::TYPES.join(", "))));
            }
            let limit = a.limit.unwrap_or(50).clamp(1, 200);
            let q = SearchQ { doctype: Some(ty.to_string()), ..Default::default() };
            let rows = crate::ai::search(app, &s, &q)?;
            Ok(json!({ "types": [], "items": rows.iter().take(limit).map(brief_row).collect::<Vec<_>>() }))
        }
    }
}

#[derive(Deserialize)]
struct AskA {
    question: String,
}

fn ask(app: &Arc<App>, p: &Person, a: AskA) -> Result<Value> {
    let s = own(app, p)?;
    let v = crate::ai::ask::ask(app, &s, &a.question)?;
    let sources: Vec<Value> = v["sources"]
        .as_array()
        .map(|l| l.iter().map(|x| json!({ "n": x["n"], "id": x["id"], "name": x["name"], "folder_name": x["folderName"], "passage": x["passage"] })).collect())
        .unwrap_or_default();
    Ok(json!({ "answer": v["answer"], "sources": sources }))
}

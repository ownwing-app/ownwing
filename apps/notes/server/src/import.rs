//! Notes from elsewhere: Google Keep (a Takeout ZIP, or one note's `.json`), Evernote (`.enex`) and
//! Markdown (one `.md`, or a ZIP of folders of them). Each becomes blocks plus the files it carries;
//! the API stores them (attachments referenced as `#<n>`, the n-th file of the note).
use std::io::{Cursor, Read};

use anyhow::{Result, anyhow};
use base64::Engine;
use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::Value;

use crate::doc::{Block, Run};
use crate::md;

#[derive(Debug, Default)]
pub struct Imported {
    /// folders, outermost first (Markdown folders)
    pub path: Vec<String>,
    pub blocks: Vec<Block>,
    pub pinned: bool,
    pub created: Option<i64>,
    pub updated: Option<i64>,
    /// (name, mime, bytes): `Block.attachment` = `#<index>`
    pub files: Vec<(String, String, Vec<u8>)>,
}

const MAX_NOTES: usize = 20_000;

pub fn is_zip(b: &[u8]) -> bool {
    b.starts_with(b"PK\x03\x04")
}

fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "pdf" => "application/pdf",
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "3gp" => "audio/3gpp",
        "txt" | "md" => "text/plain",
        _ => "application/octet-stream",
    }
}

fn attach(n: &mut Imported, name: &str, mime: &str, bytes: Vec<u8>) {
    let idx = n.files.len();
    let size = bytes.len() as u64;
    n.files.push((name.to_string(), mime.to_string(), bytes));
    let id = format!("#{idx}");
    n.blocks.push(if mime.starts_with("image/") { Block::image(&id, name) } else { Block::file(&id, name, size, mime) });
}

/// Every file of a ZIP: (path, bytes), at most `limit` bytes in all.
fn unzip(b: &[u8], limit: usize) -> Result<Vec<(String, Vec<u8>)>> {
    let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|e| anyhow!("not a ZIP: {e}"))?;
    let mut out = vec![];
    let mut total = 0usize;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let Some(path) = f.enclosed_name().map(|p| p.to_string_lossy().replace('\\', "/")) else { continue };
        let mut buf = vec![];
        (&mut f).take((limit - total) as u64 + 1).read_to_end(&mut buf)?;
        total += buf.len();
        if total > limit {
            return Err(anyhow!("the archive is larger than the import limit"));
        }
        out.push((path, buf));
    }
    Ok(out)
}

// ---------- Google Keep ----------

fn keep_note(v: &Value, files: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Imported> {
    if v.get("isTrashed").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let mut n = Imported { pinned: v.get("isPinned").and_then(Value::as_bool).unwrap_or(false), ..Default::default() };
    let usec = |k: &str| v.get(k).and_then(Value::as_i64).map(|u| u / 1000);
    n.created = usec("createdTimestampUsec");
    n.updated = usec("userEditedTimestampUsec");
    let title = v.get("title").and_then(Value::as_str).unwrap_or("").trim();
    if !title.is_empty() {
        n.blocks.push(Block::heading(1, title));
    }
    if let Some(t) = v.get("textContent").and_then(Value::as_str) {
        for line in t.split('\n') {
            n.blocks.push(Block::paragraph(line));
        }
    }
    for item in v.get("listContent").and_then(Value::as_array).into_iter().flatten() {
        n.blocks.push(Block::check(item.get("text").and_then(Value::as_str).unwrap_or(""), item.get("isChecked").and_then(Value::as_bool).unwrap_or(false)));
    }
    let labels: Vec<String> = v.get("labels").and_then(Value::as_array).into_iter().flatten().filter_map(|l| l.get("name").and_then(Value::as_str)).map(|l| format!("#{}", l.split_whitespace().collect::<Vec<_>>().join("-"))).collect();
    if !labels.is_empty() {
        n.blocks.push(Block::paragraph(&labels.join(" ")));
    }
    for a in v.get("attachments").and_then(Value::as_array).into_iter().flatten() {
        let path = a.get("filePath").and_then(Value::as_str).unwrap_or("");
        if let Some(bytes) = files(path) {
            let mime = a.get("mimetype").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| mime_of(path).to_string());
            attach(&mut n, path, &mime, bytes);
        }
    }
    Some(n)
}

pub fn keep(body: &[u8], limit: usize) -> Result<Vec<Imported>> {
    if !is_zip(body) {
        let v: Value = serde_json::from_slice(body).map_err(|_| anyhow!("not a Google Keep note (.json) or Takeout archive (.zip)"))?;
        return Ok(keep_note(&v, &|_| None).into_iter().collect());
    }
    let entries = unzip(body, limit)?;
    let find = |name: &str| -> Option<Vec<u8>> {
        if name.is_empty() {
            return None;
        }
        entries.iter().find(|(p, _)| p.rsplit('/').next() == Some(name)).map(|(_, b)| b.clone())
    };
    let mut out = vec![];
    for (p, b) in &entries {
        if !p.to_ascii_lowercase().ends_with(".json") || out.len() >= MAX_NOTES {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(b) else { continue };
        if v.get("textContent").is_none() && v.get("listContent").is_none() && v.get("title").is_none() {
            continue;
        }
        out.extend(keep_note(&v, &find));
    }
    Ok(out)
}

// ---------- Evernote ----------

/// `20201231T235959Z` in ms.
fn enex_time(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.len() < 15 {
        return None;
    }
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(4, 6)?, n(6, 8)?, n(9, 11)?, n(11, 13)?, n(13, 15)?);
    // days from the civil date (Howard Hinnant's algorithm)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(((days * 86400) + h * 3600 + mi * 60 + se) * 1000)
}

/// ENML (Evernote's XHTML) into blocks.
fn enml(src: &str) -> Vec<Block> {
    let mut r = Reader::from_str(src);
    r.config_mut().check_end_names = false;
    let mut out: Vec<Block> = vec![];
    let mut cur: Option<Block> = None;
    let mut runs: Vec<Run> = vec![];
    let (mut bold, mut italic, mut under, mut strike, mut quote) = (0, 0, 0, 0, 0);
    let mut lists: Vec<bool> = vec![];
    let mut link: Option<String> = None;
    let mut todo: Option<bool> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut cell: Option<String> = None;
    let mut pre: Option<String> = None;
    fn flush(cur: &mut Option<Block>, runs: &mut Vec<Run>, out: &mut Vec<Block>) {
        if let Some(mut b) = cur.take() {
            b.runs = Some(std::mem::take(runs));
            out.push(b);
        } else if runs.iter().any(|r| !r.text.trim().is_empty()) {
            out.push(Block::of("paragraph", std::mem::take(runs)));
        }
        runs.clear();
    }
    let block_kind = |lists: &Vec<bool>, todo: Option<bool>, quote: i32| -> Block {
        if let Some(c) = todo {
            return Block::check("", c);
        }
        if let Some(o) = lists.last() {
            let mut b = Block::of(if *o { "ordered" } else { "bullet" }, vec![]);
            b.indent = Some(lists.len() as u32 - 1);
            return b;
        }
        Block::of(if quote > 0 { "quote" } else { "paragraph" }, vec![])
    };
    let mut buf = vec![];
    loop {
        let ev = match r.read_event_into(&mut buf) {
            Ok(Event::Eof) | Err(_) => break,
            Ok(e) => e,
        };
        match ev {
            Event::Start(e) | Event::Empty(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                let attr = |k: &str| e.attributes().flatten().find(|a| a.key.as_ref() == k.as_bytes()).map(|a| String::from_utf8_lossy(&a.value).to_string());
                match name.as_str() {
                    "div" | "p" => {
                        if cur.as_ref().is_none_or(|b| !runs.is_empty() || b.kind == "paragraph" || b.kind == "quote") {
                            flush(&mut cur, &mut runs, &mut out);
                            todo = None;
                            cur = Some(block_kind(&lists, None, quote));
                        }
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush(&mut cur, &mut runs, &mut out);
                        cur = Some(Block { level: Some(name[1..].parse::<u8>().unwrap_or(1).min(3)), ..Block::of("heading", vec![]) });
                    }
                    "ul" | "ol" => {
                        flush(&mut cur, &mut runs, &mut out);
                        lists.push(name == "ol");
                    }
                    "li" => {
                        flush(&mut cur, &mut runs, &mut out);
                        cur = Some(block_kind(&lists, None, quote));
                    }
                    "en-todo" => {
                        let c = attr("checked").as_deref() == Some("true");
                        todo = Some(c);
                        let indent = cur.as_ref().map(|b| b.indent());
                        cur = Some(Block { indent: indent.or(Some(0)), ..block_kind(&lists, Some(c), quote) });
                    }
                    "blockquote" => {
                        flush(&mut cur, &mut runs, &mut out);
                        quote += 1;
                    }
                    "br" => {
                        if cur.is_some() && !runs.is_empty() {
                            runs.push(Run::plain("\n"));
                        }
                    }
                    "hr" => {
                        flush(&mut cur, &mut runs, &mut out);
                        out.push(Block::divider());
                    }
                    "b" | "strong" => bold += 1,
                    "i" | "em" => italic += 1,
                    "u" => under += 1,
                    "s" | "strike" | "del" => strike += 1,
                    "a" => link = attr("href"),
                    "table" => {
                        flush(&mut cur, &mut runs, &mut out);
                        table = Some(vec![]);
                    }
                    "tr" => {
                        if let Some(t) = table.as_mut() {
                            t.push(vec![]);
                        }
                    }
                    "td" | "th" => cell = Some(String::new()),
                    "pre" => {
                        flush(&mut cur, &mut runs, &mut out);
                        pre = Some(String::new());
                    }
                    _ => {}
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                match name.as_str() {
                    "div" | "p" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush(&mut cur, &mut runs, &mut out);
                        todo = None;
                    }
                    "ul" | "ol" => {
                        flush(&mut cur, &mut runs, &mut out);
                        lists.pop();
                    }
                    "blockquote" => {
                        flush(&mut cur, &mut runs, &mut out);
                        quote -= 1;
                    }
                    "b" | "strong" => bold -= 1,
                    "i" | "em" => italic -= 1,
                    "u" => under -= 1,
                    "s" | "strike" | "del" => strike -= 1,
                    "a" => link = None,
                    "td" | "th" => {
                        if let (Some(t), Some(c)) = (table.as_mut(), cell.take())
                            && let Some(row) = t.last_mut()
                        {
                            row.push(c.trim().to_string());
                        }
                    }
                    "table" => {
                        if let Some(t) = table.take() {
                            out.push(Block::table(t));
                        }
                    }
                    "pre" => {
                        if let Some(p) = pre.take() {
                            out.push(Block::code(p.trim_end_matches('\n'), ""));
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                let text = t.xml10_content().map(|c| c.to_string()).unwrap_or_default();
                push_text(&text, &mut pre, &mut cell, &mut cur, &mut runs, (bold, italic, under, strike), &link, &lists, todo, quote, &block_kind);
            }
            Event::CData(t) => {
                let text = String::from_utf8_lossy(&t).to_string();
                push_text(&text, &mut pre, &mut cell, &mut cur, &mut runs, (bold, italic, under, strike), &link, &lists, todo, quote, &block_kind);
            }
            Event::GeneralRef(e) => {
                let name = String::from_utf8_lossy(&e).to_string();
                let text = match name.as_str() {
                    "nbsp" => "\u{A0}".to_string(),
                    "amp" => "&".into(),
                    "lt" => "<".into(),
                    "gt" => ">".into(),
                    "quot" => "\"".into(),
                    "apos" => "'".into(),
                    n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32).map(String::from).unwrap_or_default(),
                    n if n.starts_with('#') => n[1..].parse::<u32>().ok().and_then(char::from_u32).map(String::from).unwrap_or_default(),
                    _ => String::new(),
                };
                push_text(&text, &mut pre, &mut cell, &mut cur, &mut runs, (bold, italic, under, strike), &link, &lists, todo, quote, &block_kind);
            }
            _ => {}
        }
        buf.clear();
    }
    flush(&mut cur, &mut runs, &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn push_text(
    text: &str,
    pre: &mut Option<String>,
    cell: &mut Option<String>,
    cur: &mut Option<Block>,
    runs: &mut Vec<Run>,
    (bold, italic, under, strike): (i32, i32, i32, i32),
    link: &Option<String>,
    lists: &Vec<bool>,
    todo: Option<bool>,
    quote: i32,
    block_kind: &dyn Fn(&Vec<bool>, Option<bool>, i32) -> Block,
) {
    if let Some(p) = pre.as_mut() {
        p.push_str(text);
        return;
    }
    if let Some(c) = cell.as_mut() {
        c.push_str(text);
        return;
    }
    if text.trim().is_empty() && runs.is_empty() {
        return;
    }
    if cur.is_none() {
        *cur = Some(block_kind(lists, todo, quote));
    }
    let l = link.clone().filter(|u| u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:"));
    let r = Run { text: text.to_string(), bold: bold > 0, italic: italic > 0, underline: under > 0, strike: strike > 0, link: l, ..Default::default() };
    match runs.last_mut() {
        Some(last) if (last.bold, last.italic, last.underline, last.strike, &last.link) == (r.bold, r.italic, r.underline, r.strike, &r.link) => last.text.push_str(&r.text),
        _ => runs.push(r),
    }
}

pub fn enex(body: &[u8]) -> Result<Vec<Imported>> {
    let src = std::str::from_utf8(body).map_err(|_| anyhow!("not an Evernote export (.enex)"))?;
    let mut r = Reader::from_str(src);
    r.config_mut().trim_text(false);
    let mut out = vec![];
    let mut path: Vec<String> = vec![];
    let mut text = String::new();
    let mut n: Option<Imported> = None;
    let mut title = String::new();
    let mut tags: Vec<String> = vec![];
    // the resource being read: (data, mime, name)
    let mut res: Option<(String, String, String)> = None;
    let mut buf = vec![];
    let mut seen_export = false;
    loop {
        let ev = match r.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow!("the .enex doesn't read: {e}")),
            Ok(e) => e,
        };
        match ev {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                if name == "en-export" {
                    seen_export = true;
                }
                if name == "note" {
                    n = Some(Imported::default());
                    title.clear();
                    tags.clear();
                }
                if name == "resource" {
                    res = Some(Default::default());
                }
                path.push(name);
                text.clear();
            }
            Event::Text(t) => text.push_str(&t.xml10_content().map(|c| c.to_string()).unwrap_or_default()),
            Event::GeneralRef(e) => {
                let name = String::from_utf8_lossy(&e).to_string();
                text.push_str(match name.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => "",
                });
            }
            Event::CData(t) => text.push_str(&String::from_utf8_lossy(&t)),
            Event::End(_) => {
                let name = path.pop().unwrap_or_default();
                let parent = path.last().map(String::as_str).unwrap_or("");
                match (parent, name.as_str()) {
                    ("note", "title") => title = text.trim().to_string(),
                    ("note", "content") => {
                        if let Some(n) = n.as_mut() {
                            n.blocks = enml(&text);
                        }
                    }
                    ("note", "created") => {
                        if let Some(n) = n.as_mut() {
                            n.created = enex_time(&text);
                        }
                    }
                    ("note", "updated") => {
                        if let Some(n) = n.as_mut() {
                            n.updated = enex_time(&text);
                        }
                    }
                    ("note", "tag") => tags.push(format!("#{}", text.split_whitespace().collect::<Vec<_>>().join("-"))),
                    ("resource", "data") => {
                        if let Some(r) = res.as_mut() {
                            r.0 = text.split_whitespace().collect();
                        }
                    }
                    ("resource", "mime") => {
                        if let Some(r) = res.as_mut() {
                            r.1 = text.trim().to_string();
                        }
                    }
                    ("resource-attributes", "file-name") => {
                        if let Some(r) = res.as_mut() {
                            r.2 = text.trim().to_string();
                        }
                    }
                    ("note", "resource") => {
                        if let (Some(n), Some((data, mime, fname))) = (n.as_mut(), res.take())
                            && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data.as_bytes())
                        {
                            let fname = if fname.is_empty() { format!("attachment.{}", mime.rsplit('/').next().unwrap_or("bin")) } else { fname };
                            attach(n, &fname, if mime.is_empty() { mime_of(&fname) } else { &mime }, bytes);
                        }
                    }
                    (_, "note") => {
                        if let Some(mut done) = n.take() {
                            if !title.is_empty() {
                                done.blocks.insert(0, Block::heading(1, &title));
                            }
                            if !tags.is_empty() {
                                done.blocks.push(Block::paragraph(&tags.join(" ")));
                            }
                            if out.len() < MAX_NOTES {
                                out.push(done);
                            }
                        }
                    }
                    _ => {}
                }
                text.clear();
            }
            _ => {}
        }
        buf.clear();
    }
    if !seen_export {
        return Err(anyhow!("not an Evernote export (.enex)"));
    }
    Ok(out)
}

// ---------- Markdown ----------

fn md_note(path: &str, src: &str) -> Imported {
    let mut parts: Vec<String> = path.split('/').filter(|p| !p.is_empty()).map(str::to_string).collect();
    let file = parts.pop().unwrap_or_default();
    let stem = file.rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or(file);
    let mut blocks = md::from_markdown(src);
    if blocks.first().is_none_or(|b| b.kind != "heading") && !stem.is_empty() {
        blocks.insert(0, Block::heading(1, &stem));
    }
    Imported { path: parts, blocks, ..Default::default() }
}

pub fn markdown(body: &[u8], name: &str, limit: usize) -> Result<Vec<Imported>> {
    if !is_zip(body) {
        let src = String::from_utf8_lossy(body);
        return Ok(vec![md_note(if name.is_empty() { "Note.md" } else { name }, &src)]);
    }
    let mut out = vec![];
    for (p, b) in unzip(body, limit)? {
        let lower = p.to_ascii_lowercase();
        if !(lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt")) || p.split('/').any(|s| s.starts_with('.') || s == "__MACOSX") {
            continue;
        }
        if out.len() < MAX_NOTES {
            out.push(md_note(&p, &String::from_utf8_lossy(&b)));
        }
    }
    Ok(out)
}

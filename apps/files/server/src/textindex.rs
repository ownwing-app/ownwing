//! The words inside documents (P3): text taken out of PDFs, plain text, Markdown and the Office
//! kinds Files reads (`preview_office.rs`) into the person's own full-text index (SQLite FTS5,
//! `doc_text`, beside the names in `index.db`), so search finds a file by what it says and shows
//! the passage. The scanner keeps it current (after each full scan, a pass over what changed); an
//! upload or a save is indexed when it lands. The Vault's files are never indexed.
use std::io::Read;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::space::{Node, Space};

/// The most text kept per file, and the biggest file read for it.
const MAX_TEXT: usize = 2 << 20;
const MAX_PLAIN: u64 = 8 << 20;
const MAX_PDF: i64 = 64 << 20;
/// Files indexed per pass (the next pass goes on).
const PER_PASS: usize = 400;
/// Uploads and saves up to this size are indexed at once; bigger ones on the next pass.
pub const AT_ONCE: i64 = 16 << 20;
/// The stack a reader runs on: PDF and Office files nest, and a reader's recursion must not reach
/// the end of a runtime thread's small one (an overflow is not a panic: it ends the process).
const READER_STACK: usize = 64 << 20;

enum Source {
    Plain,
    Pdf,
    Office(&'static str),
}

fn source_of(n: &Node) -> Option<Source> {
    if n.folder {
        return None;
    }
    if let Some(f) = crate::preview_office::format_of(&n.name) {
        return Some(Source::Office(f));
    }
    let ext = n.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" => Some(Source::Pdf),
        "txt" | "md" | "markdown" | "text" | "csv" | "tsv" | "log" | "rtf" | "org" | "rst" | "tex" => Some(Source::Plain),
        _ => None,
    }
}

/// The extensions the index reads (for the scanner's query).
const EXTS: [&str; 18] = ["pdf", "txt", "md", "markdown", "text", "csv", "tsv", "log", "rtf", "org", "rst", "tex", "docx", "xlsx", "pptx", "odt", "ods", "odp"];

fn tidy(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(MAX_TEXT));
    for ch in s.chars() {
        if out.len() >= MAX_TEXT {
            break;
        }
        out.push(if ch.is_control() && ch != '\n' && ch != '\t' { ' ' } else { ch });
    }
    out
}

/// A file's words.
fn extract(src: Source, mut f: std::fs::File, size: i64) -> Result<String> {
    match src {
        Source::Plain => {
            let mut b = vec![];
            (&mut f).take(MAX_PLAIN).read_to_end(&mut b)?;
            Ok(tidy(&String::from_utf8_lossy(&b)))
        }
        Source::Pdf => {
            if size > MAX_PDF {
                return Ok(String::new());
            }
            let mut b = vec![];
            f.read_to_end(&mut b)?;
            let text = pdf_extract::extract_text_from_mem(&b)?;
            Ok(tidy(&text))
        }
        Source::Office(fmt) => {
            if size > crate::preview_office::MAX_FILE {
                return Ok(String::new());
            }
            let mut b = vec![];
            f.read_to_end(&mut b)?;
            let p = crate::preview_office::read(&b, fmt, crate::preview_office::Limits::INDEX)?;
            Ok(tidy(&p.text()))
        }
    }
}

/// A file's words, read on a thread of its own with a big stack: a broken or hostile file must not
/// take the server down, so a reader that panics (or can't start) is an error, an empty text.
fn read_words(src: Source, f: std::fs::File, size: i64) -> Result<String> {
    std::thread::Builder::new()
        .name("files-words".into())
        .stack_size(READER_STACK)
        .spawn(move || extract(src, f, size))?
        .join()
        .map_err(|_| anyhow::anyhow!("the reader gave up"))?
}

/// Marks a file as read before its reader runs, so one that takes the process down anyway is not
/// read again on every start: it stays without words until it changes.
fn seen(c: &Connection, n: &Node, inode: i64) -> Result<()> {
    store(c, n, inode, "")
}

fn store(c: &Connection, n: &Node, inode: i64, text: &str) -> Result<()> {
    c.execute("DELETE FROM doc_text WHERE rowid=?1", [n.id])?;
    if !text.trim().is_empty() {
        c.execute("INSERT INTO doc_text(rowid, body) VALUES(?1, ?2)", params![n.id, text])?;
    }
    c.execute("INSERT INTO doc_seen(node, size, mtime, inode) VALUES(?1,?2,?3,?4) ON CONFLICT(node) DO UPDATE SET size=excluded.size, mtime=excluded.mtime, inode=excluded.inode", params![n.id, n.size, n.mtime, inode])?;
    Ok(())
}

/// Indexes one file now (an upload that landed, a text saved), unless it is big or in the Vault.
pub fn index_node(space: &Space, c: &Connection, id: i64) -> Result<()> {
    let n = space.node(c, id)?;
    if n.size > AT_ONCE || crate::vault::inside(c, id) {
        return Ok(());
    }
    let Some(src) = source_of(&n) else { return Ok(()) };
    let f = space.open_file(c, id)?;
    let inode = rustix::fs::fstat(&f)?.st_ino as i64;
    seen(c, &n, inode)?;
    let text = read_words(src, f, n.size).unwrap_or_default();
    store(c, &n, inode, &text)
}

/// One pass of the scanner: indexes what changed since it was last read, forgets what went.
/// Returns how many files it read.
pub fn update(space: &Space) -> Result<usize> {
    crate::vault::internal(|| {
        let todo: Vec<i64> = {
            let c = space.db.lock().unwrap();
            c.execute("DELETE FROM doc_text WHERE rowid NOT IN (SELECT id FROM node WHERE gone=0 AND missing_since IS NULL)", [])?;
            c.execute("DELETE FROM doc_seen WHERE node NOT IN (SELECT id FROM node WHERE gone=0 AND missing_since IS NULL)", [])?;
            let like = EXTS.iter().map(|e| format!("lower(n.name) LIKE '%.{e}'")).collect::<Vec<_>>().join(" OR ");
            let mut q = c.prepare(&format!(
                "SELECT n.id FROM node n LEFT JOIN doc_seen d ON d.node=n.id WHERE n.folder=0 AND n.gone=0 AND n.missing_since IS NULL AND ({like})
                 AND (d.node IS NULL OR d.size != n.size OR d.mtime != n.mtime OR d.inode IS NOT n.inode) LIMIT {}",
                PER_PASS * 4
            ))?;
            let ids: Vec<i64> = q.query_map([], |r| r.get(0))?.filter_map(Result::ok).collect();
            let hidden = crate::vault::hidden(&c, ids.iter().copied());
            // the Vault's files were never indexed; forget any words of one moved in since
            for h in &hidden {
                c.execute("DELETE FROM doc_text WHERE rowid=?1", [h])?;
            }
            ids.into_iter().filter(|i| !hidden.contains(i)).take(PER_PASS).collect()
        };
        let mut read = 0;
        for id in todo {
            // the index isn't held while a file is read
            let opened = {
                let c = space.db.lock().unwrap();
                space.node(&c, id).ok().and_then(|n| {
                    let src = source_of(&n)?;
                    let f = space.open_file(&c, id).ok()?;
                    Some((n, src, f))
                })
            };
            let Some((n, src, f)) = opened else { continue };
            let inode = rustix::fs::fstat(&f).map(|s| s.st_ino as i64).unwrap_or(0);
            seen(&space.db.lock().unwrap(), &n, inode)?;
            let text = match read_words(src, f, n.size) {
                Ok(t) => t,
                Err(e) => {
                    tracing::debug!("words of {}: {e:#}", n.name);
                    String::new()
                }
            };
            let c = space.db.lock().unwrap();
            store(&c, &n, inode, &text)?;
            read += 1;
        }
        Ok(read)
    })
}

/// An FTS5 query for what someone typed: every word, each as a prefix ("budg" finds "budget").
pub fn query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .take(8)
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Adds `snippet` (the passage around the words, each match between U+0002 and U+0003, which
/// the clients bold) to the items whose content matched.
pub fn snippets(c: &Connection, q: &str, items: &mut [Value]) {
    let Ok(mut stmt) = c.prepare("SELECT snippet(doc_text, 0, char(2), char(3), '…', 14) FROM doc_text WHERE doc_text MATCH ?1 AND rowid=?2") else { return };
    for v in items.iter_mut() {
        let Some(id) = v["id"].as_i64() else { continue };
        if let Ok(Some(s)) = stmt.query_row(params![q, id], |r| r.get::<_, String>(0)).optional() {
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            v["snippet"] = Value::String(s);
        }
    }
}

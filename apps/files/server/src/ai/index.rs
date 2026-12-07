//! The indexing pass: each file's vectors (its passages, or the picture), the text OCR finds in
//! pictures and scanned PDFs (into the words index), its type, the sensitive-file guard and, for
//! files whose size matches another's, a content hash. Resumable: each file's row is written when
//! it is done, and the next pass takes what is left. The Vault is never read.
use std::io::Read;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use super::backend::{Backend, Health};
use super::insight;
use crate::space::{Node, Space};

/// Files per pass.
pub const PER_PASS: usize = 32;
/// The most passages kept per file, and their length (characters).
const MAX_PASSAGES: usize = 24;
const PASSAGE: usize = 800;
/// Pictures up to this size are sent whole; scanned PDFs up to this size are rendered for OCR.
const MAX_PICTURE: i64 = 30 << 20;
const MAX_SCAN: i64 = 64 << 20;
/// Pages of a scanned PDF read by OCR.
const SCAN_PAGES: u32 = 5;
/// Files bigger than this aren't hashed for duplicates.
const MAX_HASH: i64 = 8 << 30;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS ai_seen(node INTEGER PRIMARY KEY, size INTEGER NOT NULL, mtime INTEGER NOT NULL, inode INTEGER,
  model TEXT, wants INTEGER NOT NULL DEFAULT 0, doctype TEXT, sensitive TEXT, hash TEXT, ocr INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS ai_seen_type ON ai_seen(doctype) WHERE doctype IS NOT NULL;
CREATE INDEX IF NOT EXISTS ai_seen_hash ON ai_seen(hash) WHERE hash IS NOT NULL;
CREATE TABLE IF NOT EXISTS ai_vec(node INTEGER NOT NULL, space TEXT NOT NULL, n INTEGER NOT NULL, passage TEXT, vec BLOB NOT NULL, PRIMARY KEY(node, space, n)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS ai_summary(node INTEGER PRIMARY KEY, ver TEXT NOT NULL, text TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS ai_dismissed(node INTEGER PRIMARY KEY, at INTEGER NOT NULL);
";

pub fn blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn unblob(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

const PICTURES: [&str; 8] = ["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];

fn ext(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// The live files the pass hasn't read as they are now (or not with this model).
const TODO: &str = "FROM node n LEFT JOIN ai_seen a ON a.node=n.id WHERE n.folder=0 AND n.gone=0 AND n.missing_since IS NULL
  AND (a.node IS NULL OR a.size != n.size OR a.mtime != n.mtime OR a.inode IS NOT n.inode OR (?1 IS NOT NULL AND a.wants=1 AND a.model IS NOT ?1))";

/// (files, files read as they are now) for the progress bar; the Vault left out of both.
pub fn progress(c: &Connection, model: Option<&str>) -> (i64, i64) {
    let vault = crate::vault::id(c).unwrap_or(-1);
    let in_vault: i64 = if vault > 0 {
        c.query_row(
            "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT x.id FROM node x JOIN sub ON x.parent=sub.id) SELECT COUNT(*) FROM node WHERE id IN (SELECT id FROM sub) AND folder=0 AND gone=0",
            [vault],
            |r| r.get(0),
        )
        .unwrap_or(0)
    } else {
        0
    };
    let total: i64 = c.query_row("SELECT COUNT(*) FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL", [], |r| r.get(0)).unwrap_or(0) - in_vault;
    let todo: i64 = c.query_row(&format!("SELECT COUNT(*) {TODO}"), params![model], |r| r.get(0)).unwrap_or(0) - in_vault;
    (total.max(0), (total - todo.max(0)).max(0))
}

/// Forgets what went: files gone, files now in the Vault.
fn forget(c: &Connection) -> Result<()> {
    for t in ["ai_seen", "ai_vec", "ai_summary", "ai_dismissed"] {
        c.execute(&format!("DELETE FROM {t} WHERE node NOT IN (SELECT id FROM node WHERE gone=0 AND missing_since IS NULL)"), [])?;
    }
    if let Some(v) = crate::vault::id(c) {
        let ids: Vec<i64> = {
            let mut q = c.prepare(&format!(
                "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT x.id FROM node x JOIN sub ON x.parent=sub.id) SELECT id FROM sub"
            ))?;
            q.query_map([v], |r| r.get(0))?.filter_map(Result::ok).collect()
        };
        for id in ids {
            drop_rows(c, id)?;
        }
    }
    Ok(())
}

fn drop_rows(c: &Connection, id: i64) -> Result<()> {
    for t in ["ai_seen", "ai_vec", "ai_summary"] {
        c.execute(&format!("DELETE FROM {t} WHERE node=?1"), [id])?;
    }
    Ok(())
}

/// Passages of about `PASSAGE` characters, cut at a space.
pub fn passages(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for w in text.split_whitespace() {
        if cur.chars().count() + w.chars().count() + 1 > PASSAGE && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            if out.len() >= MAX_PASSAGES {
                return out;
            }
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.trim().is_empty() && out.len() < MAX_PASSAGES {
        out.push(cur);
    }
    out
}

/// A scanned PDF's first pages as PNGs (`pdftoppm`, poppler: already the thumbnailer's for PDFs).
fn render_pdf(bytes: &[u8]) -> Result<Vec<Vec<u8>>> {
    let dir = std::env::temp_dir().join(format!("files-scan-{}", crate::session::random_token(8).replace(['-', '_'], "x")));
    std::fs::create_dir_all(&dir)?;
    let run = || -> Result<Vec<Vec<u8>>> {
        let src = dir.join("in.pdf");
        std::fs::write(&src, bytes)?;
        let st = std::process::Command::new("pdftoppm")
            .args(["-png", "-r", "150", "-scale-to", "1800", "-f", "1", "-l", &SCAN_PAGES.to_string()])
            .arg(&src)
            .arg(dir.join("p"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        anyhow::ensure!(st.success(), "pdftoppm failed");
        let mut pages: Vec<_> = std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        pages.sort();
        Ok(pages.iter().filter_map(|p| std::fs::read(p).ok()).collect())
    };
    let out = run();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

struct Work {
    node: Node,
    inode: i64,
    text: String,
    has_words: bool,
    /// it has something for the models (words, a picture, a scan)
    wants: bool,
    /// the picture's bytes, to embed (and read, when `ocr`)
    picture: Option<Vec<u8>>,
    /// a PDF without words: its bytes, for OCR
    scan: Option<Vec<u8>>,
}

/// What the pass needs of one file, read with the index held; `None`: skip it (and forget it).
fn gather(space: &Space, c: &Connection, id: i64, ml: bool) -> Option<Work> {
    let node = space.node(c, id).ok()?;
    if node.folder {
        return None;
    }
    let text: Option<String> = c.query_row("SELECT body FROM doc_text WHERE rowid=?1", [id], |r| r.get(0)).optional().ok().flatten();
    let has_words = text.as_deref().is_some_and(|t| !t.trim().is_empty());
    let e = ext(&node.name);
    // Photos reads its own folder's pictures
    let photos = node.app.as_deref() == Some("photos");
    let is_picture = PICTURES.contains(&e.as_str()) && node.size > 0 && node.size <= MAX_PICTURE && !photos;
    let is_scan = e == "pdf" && !has_words && node.size > 0 && node.size <= MAX_SCAN;
    let wants = has_words || is_picture || is_scan;
    let (want_picture, want_scan) = (ml && is_picture, ml && is_scan);
    let mut picture = None;
    let mut scan = None;
    let mut inode = node_inode(c, id);
    if want_picture || want_scan {
        if let Ok(mut f) = space.open_file(c, id) {
            inode = rustix::fs::fstat(&f).map(|s| s.st_ino as i64).unwrap_or(inode);
            let mut b = vec![];
            if (&mut f).take(MAX_SCAN as u64).read_to_end(&mut b).is_ok() {
                if want_picture {
                    picture = Some(b);
                } else {
                    scan = Some(b);
                }
            }
        }
    }
    Some(Work { node, inode, text: text.unwrap_or_default(), has_words, wants, picture, scan })
}

fn node_inode(c: &Connection, id: i64) -> i64 {
    c.query_row("SELECT inode FROM node WHERE id=?1", [id], |r| r.get::<_, Option<i64>>(0)).ok().flatten().unwrap_or(0)
}

/// One pass over at most `PER_PASS` files. Returns how many it read.
pub fn pass(space: &Space, backend: Option<&dyn Backend>) -> Result<usize> {
    let health = backend.map(|b| b.health()).unwrap_or_default();
    let model = if health.ml { backend.map(|b| b.model()).filter(|m| !m.is_empty()) } else { None };
    let todo: Vec<i64> = {
        let c = space.db.lock().unwrap();
        if !super::on(&c) {
            return Ok(0);
        }
        forget(&c)?;
        let mut q = c.prepare(&format!("SELECT n.id {TODO} ORDER BY n.mtime DESC LIMIT {}", PER_PASS * 4))?;
        let ids: Vec<i64> = q.query_map(params![model], |r| r.get(0))?.filter_map(Result::ok).collect();
        let hidden = crate::vault::hidden(&c, ids.iter().copied());
        ids.into_iter().filter(|i| !hidden.contains(i)).take(PER_PASS).collect()
    };
    let ml = health.ml && model.is_some();
    let mut read = 0;
    for id in todo {
        let work = {
            let c = space.db.lock().unwrap();
            gather(space, &c, id, ml)
        };
        let Some(mut w) = work else {
            let c = space.db.lock().unwrap();
            drop_rows(&c, id)?;
            continue;
        };
        let mut ocr = false;
        let mut img_vec = None;
        if let (Some(b), Some(bytes)) = (backend.filter(|_| ml), w.picture.take()) {
            match b.picture(&bytes, true, !w.has_words) {
                Ok(p) => {
                    img_vec = p.vec;
                    if !w.has_words && !p.text.trim().is_empty() {
                        w.text = p.text;
                        ocr = true;
                    }
                }
                Err(e) => tracing::debug!("picture {}: {e:#}", w.node.name),
            }
        }
        if let (Some(b), Some(bytes)) = (backend.filter(|_| ml), w.scan.take()) {
            let pages = if bytes.starts_with(b"%PDF") { render_pdf(&bytes).unwrap_or_default() } else { vec![] };
            let mut words = vec![];
            for p in pages {
                if let Ok(r) = b.picture(&p, false, true) {
                    words.push(r.text);
                }
            }
            let t = words.join("\n");
            if !t.trim().is_empty() {
                w.text = t;
                ocr = true;
            }
        }
        let parts = passages(&w.text);
        let mut doc_vecs = vec![];
        if let Some(b) = backend.filter(|_| ml && !parts.is_empty()) {
            match b.embed_passages(&parts) {
                Ok(v) => doc_vecs = v,
                Err(e) => tracing::debug!("passages of {}: {e:#}", w.node.name),
            }
        }
        let flags = insight::sensitive(&w.node.name, &w.text);
        let flags = (!flags.is_empty()).then(|| flags.join(","));
        let ty = insight::doctype(&w.node.name, w.node.kind, &w.text, flags.as_deref());
        let c = space.db.lock().unwrap();
        // the file may have changed or gone meanwhile: the next pass takes it again
        let Ok(now) = space.node(&c, id) else { continue };
        if now.size != w.node.size || now.mtime != w.node.mtime {
            continue;
        }
        c.execute("DELETE FROM ai_vec WHERE node=?1", [id])?;
        if ocr {
            let has: bool = c.query_row("SELECT 1 FROM doc_text WHERE rowid=?1", [id], |_| Ok(true)).optional()?.unwrap_or(false);
            if !has {
                c.execute("INSERT INTO doc_text(rowid, body) VALUES(?1, ?2)", params![id, w.text])?;
            }
        }
        if let Some(v) = &img_vec {
            c.execute("INSERT INTO ai_vec(node, space, n, passage, vec) VALUES(?1,'img',0,NULL,?2)", params![id, blob(v)])?;
        }
        for (n, (p, v)) in parts.iter().zip(&doc_vecs).enumerate() {
            c.execute("INSERT INTO ai_vec(node, space, n, passage, vec) VALUES(?1,'doc',?2,?3,?4)", params![id, n as i64, p, blob(v)])?;
        }
        // read with this model (a failure too: it is tried again when the file or the model changes)
        let done_model = if ml { model.as_deref() } else { None };
        c.execute(
            "INSERT INTO ai_seen(node, size, mtime, inode, model, wants, doctype, sensitive, hash, ocr, at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,NULL,?9,?10)
             ON CONFLICT(node) DO UPDATE SET size=excluded.size, mtime=excluded.mtime, inode=excluded.inode, model=excluded.model, wants=excluded.wants,
               doctype=excluded.doctype, sensitive=excluded.sensitive, hash=NULL, ocr=excluded.ocr, at=excluded.at",
            params![id, w.node.size, w.node.mtime, w.inode, done_model, w.wants as i64, ty, flags, ocr as i64, crate::space::now_ms()],
        )?;
        read += 1;
    }
    Ok(read)
}

/// Hashes the files whose size matches another's (duplicates): `limit` at most per call.
pub fn hashes(space: &Space, limit: usize) -> Result<usize> {
    let todo: Vec<i64> = {
        let c = space.db.lock().unwrap();
        let mut q = c.prepare(
            "SELECT a.node FROM ai_seen a JOIN node n ON n.id=a.node WHERE a.hash IS NULL AND n.gone=0 AND n.missing_since IS NULL AND n.size > 0 AND n.size <= ?1
             AND n.size IN (SELECT size FROM node WHERE folder=0 AND gone=0 AND missing_since IS NULL AND size > 0 GROUP BY size HAVING COUNT(*) > 1) LIMIT ?2",
        )?;
        q.query_map(params![MAX_HASH, limit as i64], |r| r.get(0))?.filter_map(Result::ok).collect()
    };
    let mut done = 0;
    for id in todo {
        let f = {
            let c = space.db.lock().unwrap();
            space.open_file(&c, id).ok()
        };
        let Some(mut f) = f else { continue };
        let mut h = blake3::Hasher::new();
        if std::io::copy(&mut f, &mut h).is_err() {
            continue;
        }
        let c = space.db.lock().unwrap();
        c.execute("UPDATE ai_seen SET hash=?2 WHERE node=?1", params![id, h.finalize().to_hex().to_string()])?;
        done += 1;
    }
    Ok(done)
}

/// Every vector of one space: (node, passage n, passage text, vector).
pub fn vectors(c: &Connection, which: &str) -> Vec<(i64, i64, Option<String>, Vec<f32>)> {
    let Ok(mut q) = c.prepare("SELECT node, n, passage, vec FROM ai_vec WHERE space=?1") else { return vec![] };
    q.query_map([which], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, unblob(&r.get::<_, Vec<u8>>(3)?))))
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default()
}

/// Each node's one vector in a space: its picture's, or the mean of its passages'.
pub fn node_vectors(c: &Connection, which: &str) -> Vec<(i64, Vec<f32>)> {
    let mut by: std::collections::BTreeMap<i64, (Vec<f32>, usize)> = Default::default();
    for (node, _, _, v) in vectors(c, which) {
        let e = by.entry(node).or_insert_with(|| (vec![0.0; v.len()], 0));
        if e.0.len() == v.len() {
            e.0.iter_mut().zip(&v).for_each(|(a, b)| *a += b);
            e.1 += 1;
        }
    }
    by.into_iter().map(|(n, (v, _))| (n, super::backend::normalise(v))).collect()
}

/// The nodes nearest to `q` in a space, best first, each with its best passage.
pub fn nearest(c: &Connection, which: &str, q: &[f32], floor: f32, limit: usize) -> Vec<(i64, f32, Option<String>)> {
    let mut best: std::collections::HashMap<i64, (f32, Option<String>)> = Default::default();
    for (node, _, passage, v) in vectors(c, which) {
        let s = super::backend::cosine(q, &v);
        if s < floor {
            continue;
        }
        let e = best.entry(node).or_insert((f32::MIN, None));
        if s > e.0 {
            *e = (s, passage);
        }
    }
    let mut out: Vec<(i64, f32, Option<String>)> = best.into_iter().map(|(n, (s, p))| (n, s, p)).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.truncate(limit);
    out
}

/// Runs the health check, for the status.
pub fn health(backend: Option<&dyn Backend>) -> Health {
    backend.map(|b| b.health()).unwrap_or_default()
}

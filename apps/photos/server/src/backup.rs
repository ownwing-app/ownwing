//! Phone backup (docs/decisions/0006-phone-backup.md): the OwnWing app's Photos module sends its camera
//! roll here, replacing Nextcloud's auto-upload.
//!
//! A phone registers once (`install_id` → device). Per photo it first asks which of its items the
//! library already has (`check`: exact SHA-256, or a likely match on capture second and size), then
//! sends a manifest of the photo's files (`assets`: photo, Live Photo video, RAW, edited render with
//! their sizes and SHA-256) and the chunks of each file in any order (`PUT uploads/{id}/{n}`, each
//! with its own `Content-Digest`). Chunks are written with pwrite into a sparse staging file in the
//! hidden `.photos-incoming/` folder of the library (same Btrfs volume, ignored by the scanner and the
//! sorter). When the last chunk lands, the server checks every file whole (SHA-256, size, real file
//! type), fills only the metadata the file lacks, renames the files with one shared name stem into
//! `Camera Uploads/<device>/YYYY/MM/` (never overwriting) and hands them to the sorter at once,
//! which files them into the library like any upload. The phone never has to wake up to commit.
//!
//! The destination is always this library's own inbox: with per-person libraries (the multi-user
//! design) each person's process has its own root, inbox, sorter, catalogue and quota.
use crate::api::AppState;
use crate::auth::Owner;
use crate::db;
use crate::library;
use crate::scan::Ctx;
use crate::sorter::INBOX;
use anyhow::{Context, Result, anyhow};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;
use tokio::sync::Semaphore;
use tracing::{info, warn};

/// Hidden staging folder at the library root: unfinished uploads, on the same volume as the inbox.
pub const STAGING: &str = ".photos-incoming";
/// The biggest single file accepted (a long ProRes video).
pub const MAX_FILE: i64 = 50 << 30;
/// Photos a device may have in flight at once.
const MAX_OPEN_PER_DEVICE: i64 = 200;
/// Files per photo: photo, Live Photo video, RAW, edited render, video.
const MAX_RESOURCES: usize = 5;
/// Chunk writes at once (the library is on HDDs) and whole-file checks at once.
pub const CHUNK_WRITES: usize = 3;
static CHUNK_SEM: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(CHUNK_WRITES));
static FINALIZE_SEM: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

// Upload states, in order: receiving, verifying, placed (in the inbox, waiting for the sorter),
// filed (moved into the library by the sorter), done (in the catalogue); or failed.

/// 16 MiB by default (a photo in one request, a video in a few); `PHOTOS_BACKUP_CHUNK` or the kv
/// setting change it (tests use small chunks).
pub fn chunk_size(c: &Connection) -> i64 {
    let d = std::env::var("PHOTOS_BACKUP_CHUNK").ok().and_then(|v| v.parse().ok()).unwrap_or(16 << 20);
    db::setting(c, "backup_chunk_size", d, 4096, 64 << 20)
}
fn free_floor(c: &Connection) -> i64 {
    db::setting(c, "backup_free_floor", 20 << 30, 0, 1 << 42)
}
fn quota(c: &Connection) -> Option<i64> {
    db::kv_get(c, "backup_quota_bytes").ok().flatten().and_then(|v| v.parse::<i64>().ok()).filter(|v| *v > 0)
}

// ---------- errors ----------

/// A refusal with its HTTP status (429 and 503 tell the phone when to come back).
#[derive(Debug)]
pub struct Refuse(pub StatusCode, pub String);
impl std::fmt::Display for Refuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}
impl std::error::Error for Refuse {}
fn refuse(code: StatusCode, msg: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(Refuse(code, msg.into()))
}
fn bad(msg: impl Into<String>) -> anyhow::Error {
    refuse(StatusCode::BAD_REQUEST, msg)
}

pub struct BErr(StatusCode, String);
impl From<anyhow::Error> for BErr {
    fn from(e: anyhow::Error) -> Self {
        match e.downcast_ref::<Refuse>() {
            Some(r) => BErr(r.0, r.1.clone()),
            None => {
                // the detail is for the log only
                warn!("backup: {e:#}");
                BErr(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server. Try again in a moment.".into())
            }
        }
    }
}
impl IntoResponse for BErr {
    fn into_response(self) -> Response {
        let mut r = (self.0, Json(json!({"error": self.1}))).into_response();
        if matches!(self.0, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE) {
            r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
        }
        r
    }
}
type R<T> = Result<T, BErr>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| BErr::from(anyhow!(e)))?.map_err(BErr::from)
}

// ---------- small helpers ----------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn random_id() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).expect("random");
    hex(&b)
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn sha256_file(path: &std::path::Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// A device's folder name: what the person called the phone, made safe for a folder.
pub fn folder_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\u{2215}' | '\u{29f8}') { ' ' } else { c }).collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let s = words.join(" ");
    // never a hidden or relative folder
    let s = s.trim_start_matches(|c: char| c == '.' || c == '~' || c.is_whitespace());
    let s: String = s.chars().take(60).collect();
    let s = s.trim_end_matches('.').trim().to_string();
    if s.is_empty() { "iPhone".into() } else { s }
}

/// A sent file name, reduced to a safe base name (never a path) with a known extension.
fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.len() > 200 || n.contains('/') || n.contains('\\') || n.contains('\0') || n.contains('\u{2215}') || n.starts_with('.') || n.ends_with(".part") || n == ".." {
        return Err(bad("not a valid file name"));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err(bad("not a valid file name"));
    }
    if library::ext_of(n).is_none() || library::stem_of(n).trim().is_empty() {
        return Err(bad("the file name needs an extension"));
    }
    Ok(n.to_string())
}

/// Which roles may carry which extensions.
fn role_allows(role: &str, ext: &str) -> bool {
    match role {
        "photo" | "render" => matches!(ext, "heic" | "heif" | "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "tif" | "tiff" | "dng"),
        "raw" => ext == "dng",
        "video" | "live_video" => matches!(ext, "mov" | "mp4" | "m4v"),
        _ => false,
    }
}

/// What the first bytes say the file is: "jpeg", "png", "gif", "webp", "heif", "tiff", "video".
pub fn sniff(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpeg");
    }
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Some("webp");
    }
    if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        return Some("tiff");
    }
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        let brand = &head[8..12];
        let image: &[&[u8]] = &[b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1", b"avif", b"avis"];
        return Some(if image.contains(&brand) { "heif" } else { "video" });
    }
    // QuickTime files may start with another atom (wide, mdat, moov) before or without ftyp
    if head.len() >= 8 && matches!(&head[4..8], b"wide" | b"mdat" | b"moov" | b"free" | b"skip") {
        return Some("video");
    }
    None
}

fn sniff_matches(kind: &str, ext: &str) -> bool {
    match ext {
        "jpg" | "jpeg" => kind == "jpeg",
        "png" => kind == "png",
        "gif" => kind == "gif",
        "webp" => kind == "webp",
        "heic" | "heif" | "avif" => kind == "heif",
        "dng" | "tif" | "tiff" => kind == "tiff",
        "mov" | "mp4" | "m4v" => kind == "video",
        _ => false,
    }
}

fn bitmap_new(n: i64) -> Vec<u8> {
    vec![0u8; ((n + 7) / 8) as usize]
}
fn bit(b: &[u8], i: i64) -> bool {
    b.get((i / 8) as usize).map(|x| x & (1 << (i % 8)) != 0).unwrap_or(false)
}
fn missing(b: &[u8], n: i64) -> Vec<i64> {
    (0..n).filter(|i| !bit(b, *i)).collect()
}
fn chunks_of(size: i64, chunk: i64) -> i64 {
    (size + chunk - 1) / chunk
}

fn free_bytes(ctx: &Ctx) -> i64 {
    rustix::fs::statvfs(&ctx.library).map(|s| (s.f_bavail as i64).saturating_mul(s.f_frsize as i64)).unwrap_or(i64::MAX)
}

fn staging_dir(ctx: &Ctx) -> PathBuf {
    ctx.library.join(STAGING)
}

// ---------- devices ----------

#[derive(Deserialize)]
pub struct DeviceIn {
    pub install_id: String,
    pub name: String,
    pub model: Option<String>,
}

fn device_json(c: &Connection, id: i64) -> Result<Value> {
    let d = c.query_row(
        "SELECT id, name, folder, model, created_at, last_seen, paused, report, report_at FROM backup_device WHERE id=?1",
        [id],
        |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "folder": format!("{INBOX}/{}", r.get::<_, String>(2)?),
                "model": r.get::<_, Option<String>>(3)?, "created": r.get::<_, i64>(4)?, "last_seen": r.get::<_, i64>(5)?,
                "paused": r.get::<_, i64>(6)? != 0,
                "report": r.get::<_, Option<String>>(7)?.and_then(|s| serde_json::from_str::<Value>(&s).ok()),
                "report_at": r.get::<_, Option<i64>>(8)?,
            }))
        },
    ).optional()?.ok_or_else(|| refuse(StatusCode::NOT_FOUND, "this device is not known here"))?;
    let (items, bytes, last): (i64, i64, Option<i64>) = c.query_row(
        "SELECT count(DISTINCT a.id), coalesce(sum(u.size), 0), max(a.placed_at) FROM backup_asset a JOIN backup_upload u ON u.asset_id=a.id
         WHERE a.device_id=?1 AND a.state IN ('placed','filed','done')",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (open, failed): (i64, i64) = c.query_row(
        "SELECT count(*) FILTER (WHERE state IN ('receiving','verifying')), count(*) FILTER (WHERE state='failed') FROM backup_asset WHERE device_id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut d = d;
    let o = d.as_object_mut().unwrap();
    o.insert("backed_up".into(), json!(items));
    o.insert("bytes".into(), json!(bytes));
    o.insert("last_backup".into(), json!(last));
    o.insert("in_flight".into(), json!(open));
    o.insert("failed".into(), json!(failed));
    Ok(d)
}

fn unique_folder(c: &Connection, want: &str, except: Option<i64>) -> Result<String> {
    let taken = |f: &str| -> Result<bool> {
        Ok(c.query_row("SELECT 1 FROM backup_device WHERE lower(folder)=lower(?1) AND id IS NOT ?2", params![f, except], |_| Ok(())).optional()?.is_some())
    };
    if !taken(want)? {
        return Ok(want.to_string());
    }
    for n in 2.. {
        let f = format!("{want} ({n})");
        if !taken(&f)? {
            return Ok(f);
        }
    }
    unreachable!()
}

/// Register a phone, or refresh one already known (same install id): idempotent.
pub fn register(ctx: &Ctx, d: &DeviceIn) -> Result<Value> {
    let iid = d.install_id.trim();
    if !(8..=64).contains(&iid.len()) || !iid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(bad("not a valid install id"));
    }
    let model = d.model.as_deref().map(|m| m.trim().chars().take(60).collect::<String>()).filter(|m| !m.is_empty());
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        let now = db::now();
        let id: i64 = match tx.query_row("SELECT id FROM backup_device WHERE install_id=?1", [iid], |r| r.get(0)).optional()? {
            Some(id) => {
                tx.execute("UPDATE backup_device SET last_seen=?2, model=coalesce(?3, model) WHERE id=?1", params![id, now, model])?;
                id
            }
            None => {
                let name: String = d.name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
                let name = if name.trim().is_empty() { "iPhone".to_string() } else { name.trim().to_string() };
                let folder = unique_folder(&tx, &folder_name(&name), None)?;
                tx.execute(
                    "INSERT INTO backup_device(install_id, name, folder, model, created_at, last_seen) VALUES(?1,?2,?3,?4,?5,?5)",
                    params![iid, name, folder, model, now],
                )?;
                tx.last_insert_rowid()
            }
        };
        let v = device_json(&tx, id)?;
        tx.commit()?;
        Ok(v)
    })
}

#[derive(Deserialize)]
pub struct DevicePatch {
    pub name: Option<String>,
    pub paused: Option<bool>,
}

pub fn update_device(ctx: &Ctx, id: i64, p: &DevicePatch) -> Result<Value> {
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        device_json(&tx, id)?;
        if let Some(n) = &p.name {
            let name: String = n.trim().chars().filter(|c| !c.is_control()).take(60).collect();
            if name.trim().is_empty() {
                return Err(bad("the name is empty"));
            }
            let folder = unique_folder(&tx, &folder_name(&name), Some(id))?;
            tx.execute("UPDATE backup_device SET name=?2, folder=?3 WHERE id=?1", params![id, name.trim(), folder])?;
        }
        if let Some(p) = p.paused {
            tx.execute("UPDATE backup_device SET paused=?2 WHERE id=?1", params![id, p as i64])?;
        }
        let v = device_json(&tx, id)?;
        tx.commit()?;
        Ok(v)
    })
}

/// Forget a device: its unfinished uploads go away; everything it backed up stays in the library,
/// and its hashes stay known, so the same photos are never sent again.
pub fn forget_device(ctx: &Ctx, id: i64) -> Result<()> {
    let staging: Vec<String> = ctx.db.read(|c| {
        device_json(c, id)?;
        let mut q = c.prepare("SELECT u.staging FROM backup_upload u JOIN backup_asset a ON a.id=u.asset_id WHERE a.device_id=?1 AND a.state IN ('receiving','verifying','failed')")?;
        Ok(q.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?)
    })?;
    for s in staging {
        let _ = std::fs::remove_file(ctx.library.join(s));
    }
    ctx.db.write(|c| {
        c.execute("DELETE FROM backup_device WHERE id=?1", [id])?;
        Ok(())
    })
}

#[derive(Deserialize)]
pub struct ReportIn {
    pub state: String,
    #[serde(default)]
    pub pending: i64,
    #[serde(default)]
    pub pending_bytes: i64,
    #[serde(default)]
    pub issues: i64,
    pub current: Option<String>,
}

/// The phone's heartbeat: what it still has to send, shown on the web. Answers whether the web paused it.
pub fn report(ctx: &Ctx, id: i64, r: &ReportIn) -> Result<Value> {
    let state: String = r.state.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
    let current = r.current.as_deref().map(|s| s.chars().filter(|c| !c.is_control()).take(120).collect::<String>());
    let rep = json!({"state": state, "pending": r.pending.max(0), "pending_bytes": r.pending_bytes.max(0), "issues": r.issues.max(0), "current": current});
    ctx.db.write(|c| {
        let n = c.execute("UPDATE backup_device SET report=?2, report_at=?3, last_seen=?3 WHERE id=?1", params![id, rep.to_string(), db::now()])?;
        if n == 0 {
            return Err(refuse(StatusCode::NOT_FOUND, "this device is not known here"));
        }
        let paused: i64 = c.query_row("SELECT paused FROM backup_device WHERE id=?1", [id], |r| r.get(0))?;
        Ok(json!({"paused": paused != 0}))
    })
}

/// GET /api/backup: where uploads go, the limits the phone must respect, space, and the devices.
pub fn overview(ctx: &Ctx) -> Result<Value> {
    let free = free_bytes(ctx);
    let mode = crate::sorter::mode(ctx);
    ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id FROM backup_device ORDER BY last_seen DESC")?;
        let ids: Vec<i64> = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        let devices: Vec<Value> = ids.iter().map(|i| device_json(c, *i)).collect::<Result<_>>()?;
        let used: i64 = c.query_row(
            "SELECT coalesce(sum(u.size), 0) FROM backup_upload u JOIN backup_asset a ON a.id=u.asset_id WHERE a.state IN ('placed','filed','done')",
            [],
            |r| r.get(0),
        )?;
        Ok(json!({
            "destination": INBOX,
            "sorter_mode": mode,
            "chunk_size": chunk_size(c),
            "max_parallel": CHUNK_WRITES,
            "max_file": MAX_FILE,
            "storage": {"free": free, "floor": free_floor(c), "quota": quota(c), "used": used},
            "devices": devices,
        }))
    })
}

// ---------- dedupe ----------

#[derive(Deserialize, Clone)]
pub struct CheckItem {
    pub key: String,
    pub sha256: Option<String>,
    pub name: Option<String>,
    /// local wall-clock seconds (as the library stores dates)
    pub taken: Option<i64>,
    pub w: Option<i64>,
    pub h: Option<i64>,
    /// "photo" | "video"
    pub kind: Option<String>,
}

#[derive(Deserialize)]
pub struct CheckIn {
    pub device: i64,
    pub items: Vec<CheckItem>,
}

fn stem_key(name: &str) -> String {
    let s = library::stem_of(name).to_lowercase();
    // "IMG_1234 (1)" is still IMG_1234
    match s.rsplit_once(" (") {
        Some((a, b)) if b.ends_with(')') && b[..b.len() - 1].bytes().all(|x| x.is_ascii_digit()) => a.to_string(),
        _ => s,
    }
}

/// For each item: "have" (these exact bytes are in the library or were backed up before), "likely"
/// (the same capture second and size as a library photo: the Nextcloud-era copies), or "missing".
pub fn check(ctx: &Ctx, b: &CheckIn) -> Result<Value> {
    if b.items.len() > 500 {
        return Err(bad("send at most 500 items at a time"));
    }
    ctx.db.read(|c| {
        device_json(c, b.device)?;
        let mut by_sha = c.prepare("SELECT EXISTS (SELECT 1 FROM file WHERE sha256=?1) OR EXISTS (SELECT 1 FROM backup_hash WHERE sha256=?1)")?;
        let mut by_key = c.prepare("SELECT 1 FROM backup_asset WHERE device_id=?1 AND key=?2 AND state IN ('placed','filed','done') LIMIT 1")?;
        // candidates within ±14 h (the phone's time zone may not be the photo's)
        let mut near = c.prepare(
            "SELECT a.taken_at, a.width, a.height, f.rel_path FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main'
             WHERE a.status='present' AND a.taken_at BETWEEN ?1 - 50400 AND ?1 + 50400 AND (a.kind='video') = ?2",
        )?;
        let mut results = Vec::new();
        // a likely match is only claimed while there are as many library photos as phone photos
        // with that capture second and size (bursts)
        let mut claimed: HashMap<(i64, i64, i64), usize> = HashMap::new();
        for it in &b.items {
            let key: String = it.key.chars().take(200).collect();
            if let Some(s) = it.sha256.as_deref().map(str::to_ascii_lowercase) {
                if valid_sha(&s) && by_sha.query_row([&s], |r| r.get::<_, bool>(0))? {
                    results.push(json!({"key": key, "state": "have"}));
                    continue;
                }
            }
            if by_key.exists(params![b.device, key])? {
                results.push(json!({"key": key, "state": "have"}));
                continue;
            }
            let mut state = "missing";
            if let (Some(t), Some(w), Some(h)) = (it.taken, it.w, it.h) {
                let stem = it.name.as_deref().map(stem_key);
                let video = it.kind.as_deref() == Some("video");
                let rows: Vec<(i64, i64, i64, String)> = near.query_map(params![t, video], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
                let fits: Vec<&(i64, i64, i64, String)> = rows.iter().filter(|(at, aw, ah, rel)| {
                    let dims = (*aw == w && *ah == h) || (*aw == h && *ah == w);
                    let d = at - t;
                    let same_stem = stem.as_deref().map(|s| stem_key(library::name_of(rel)) == s).unwrap_or(false);
                    // the exact second, or a whole-quarter-hour time zone shift when the name agrees too
                    dims && (d == 0 || (same_stem && d % 900 == 0))
                }).collect();
                let slot = (t, w.min(h), w.max(h));
                let used = claimed.entry(slot).or_insert(0);
                if fits.len() > *used {
                    *used += 1;
                    state = "likely";
                }
            }
            results.push(json!({"key": key, "state": state}));
        }
        Ok(json!({"results": results}))
    })
}

// ---------- free up space ----------

#[derive(Deserialize)]
pub struct HeldFile {
    pub size: i64,
    pub sha256: String,
}

#[derive(Deserialize)]
pub struct HeldItem {
    pub key: String,
    pub files: Vec<HeldFile>,
}

#[derive(Deserialize)]
pub struct VerifyIn {
    pub device: i64,
    pub items: Vec<HeldItem>,
}

/// Before the phone deletes its copies ("Free up space"): for each file the phone describes (its
/// size and SHA-256, hashed from the bytes on the phone now), does this library hold it right now?
///
/// Unlike `check`, a hash that was only *ever* backed up does not count, nor does a key this device
/// sent, nor a likely match. A file is held when a catalogued file of a present photo (not in
/// Photos' trash, not missing) has those bytes: the same SHA-256 and size, or it is the very file
/// the server stored for that upload after filling in a missing date or place. And the file on disk
/// must still be the one whose SHA-256 the catalogue recorded (same size and modification time).
pub fn verify(ctx: &Ctx, b: &VerifyIn) -> Result<Value> {
    if b.items.len() > 500 {
        return Err(bad("send at most 500 items at a time"));
    }
    ctx.db.read(|c| {
        device_json(c, b.device)?;
        let mut q = c.prepare(
            "SELECT f.rel_path, f.size, f.mtime_ns FROM file f JOIN asset a ON a.id=f.asset_id
             WHERE a.status='present' AND f.sha256 IS NOT NULL AND (
               (f.sha256=?1 AND f.size=?2)
               OR f.sha256 IN (SELECT u.stored_sha256 FROM backup_upload u JOIN backup_asset b ON b.id=u.asset_id
                               WHERE u.sha256=?1 AND u.size=?2 AND u.stored_sha256 IS NOT NULL AND b.state IN ('placed','filed','done'))
               OR (f.rel_path IN (SELECT coalesce(u.final_rel, u.inbox_rel) FROM backup_upload u JOIN backup_asset b ON b.id=u.asset_id
                                  WHERE u.sha256=?1 AND u.size=?2 AND u.stored_sha256 IS NULL AND b.state IN ('placed','filed','done'))
                   AND f.sha256 IN (SELECT sha256 FROM backup_hash)))
             LIMIT 8",
        )?;
        let mut results = Vec::with_capacity(b.items.len());
        for it in &b.items {
            if it.files.is_empty() || it.files.len() > MAX_RESOURCES {
                return Err(bad("an item has between 1 and 5 files"));
            }
            let key: String = it.key.chars().take(200).collect();
            let mut held = Vec::with_capacity(it.files.len());
            for f in &it.files {
                let sha = f.sha256.to_ascii_lowercase();
                if !valid_sha(&sha) || f.size < 1 {
                    return Err(bad("not a valid SHA-256 or size"));
                }
                let rows: Vec<(String, i64, i64)> = q.query_map(params![sha, f.size], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
                let ok = rows.iter().any(|(rel, size, mtime)| {
                    library::stat(&ctx.library.join(rel)).map(|st| st.size == *size && st.mtime_ns == *mtime).unwrap_or(false)
                });
                held.push(ok);
            }
            results.push(json!({"key": key, "held": held}));
        }
        Ok(json!({"results": results}))
    })
}

/// Photos this device backed up that are no longer in the library: in Photos' trash (`trash`, with
/// the library `asset` to restore), deleted for good (`deleted`, the trash was emptied), or
/// `missing` (the file went away outside Photos). The phone shows them as "Deleted in Photos", never
/// frees them, and offers to back them up again or delete them from the phone too.
///
/// A key counts as gone only when none of its uploads leads to a present photo: neither the
/// library photo it became nor any present file with the bytes it sent (moved, re-catalogued).
/// Photos set aside as duplicates (no library photo of their own) are never reported, nor a key
/// being sent again right now.
pub fn gone(ctx: &Ctx, device: i64) -> Result<Value> {
    ctx.db.read(|c| {
        device_json(c, device)?;
        let mut q = c.prepare(
            "SELECT b.key, a.id, a.status FROM backup_asset b LEFT JOIN asset a ON a.id=b.lib_asset
             WHERE b.device_id=?1 AND b.state='done' AND b.lib_asset IS NOT NULL AND (a.id IS NULL OR a.status != 'present')
             ORDER BY b.key, CASE a.status WHEN 'trashed' THEN 0 WHEN 'missing' THEN 1 ELSE 2 END",
        )?;
        let mut held = c.prepare(
            "SELECT EXISTS (SELECT 1 FROM backup_asset b JOIN asset a ON a.id=b.lib_asset WHERE b.device_id=?1 AND b.key=?2 AND a.status='present')
             OR EXISTS (SELECT 1 FROM backup_asset b WHERE b.device_id=?1 AND b.key=?2 AND b.state IN ('receiving','verifying','placed','filed'))
             OR EXISTS (SELECT 1 FROM backup_asset b JOIN backup_upload u ON u.asset_id=b.id
                        JOIN file f ON f.sha256 IN (u.sha256, u.stored_sha256) JOIN asset a ON a.id=f.asset_id
                        WHERE b.device_id=?1 AND b.key=?2 AND a.status='present')",
        )?;
        let rows: Vec<(String, Option<i64>, Option<String>)> =
            q.query_map([device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        let mut out = Vec::new();
        let mut last: Option<&str> = None;
        for (key, asset, status) in &rows {
            // one entry per key: the first is the most restorable (trash, then missing, then deleted)
            if last == Some(key.as_str()) {
                continue;
            }
            last = Some(key.as_str());
            if held.query_row(params![device, key], |r| r.get::<_, bool>(0))? {
                continue;
            }
            let (why, asset) = match status.as_deref() {
                Some("trashed") => ("trash", *asset),
                Some("missing") => ("missing", None),
                _ => ("deleted", None),
            };
            out.push(json!({"key": key, "why": why, "asset": asset}));
        }
        Ok(json!({"gone": out}))
    })
}

// ---------- manifests ----------

#[derive(Deserialize, Clone)]
pub struct ResourceIn {
    /// photo | video | live_video | raw | render
    pub role: String,
    pub name: String,
    pub size: i64,
    pub sha256: String,
}

#[derive(Deserialize, Clone)]
pub struct AssetIn {
    pub device: i64,
    pub key: String,
    /// local wall-clock seconds from the phone's library (used only when the file has no date)
    pub taken: Option<i64>,
    /// minutes east of UTC
    pub tz: Option<i32>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    #[serde(default)]
    pub favorite: bool,
    pub resources: Vec<ResourceIn>,
    /// "Back up again" on the phone for a photo deleted in Photos (`gone`): earlier copies that are
    /// no longer in the library don't count, so it is sent again. Without it, backup stays one-way
    /// (a photo deleted in Photos is never sent again by itself).
    #[serde(default)]
    pub again: bool,
}

fn asset_json(c: &Connection, id: i64) -> Result<Value> {
    let (state, error, device): (String, Option<String>, i64) = c
        .query_row("SELECT state, error, device_id FROM backup_asset WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no such upload"))?;
    let mut q = c.prepare("SELECT id, role, name, size, chunk_size, received, final_rel, inbox_rel FROM backup_upload WHERE asset_id=?1 ORDER BY rowid")?;
    let resources: Vec<Value> = q
        .query_map([id], |r| {
            let size: i64 = r.get(3)?;
            let chunk: i64 = r.get(4)?;
            let rec: Vec<u8> = r.get(5)?;
            let n = chunks_of(size, chunk);
            Ok(json!({
                "upload": r.get::<_, String>(0)?, "role": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "size": size,
                "chunk_size": chunk, "chunks": n, "missing": missing(&rec, n),
                "path": r.get::<_, Option<String>>(6)?.or(r.get::<_, Option<String>>(7)?),
            }))
        })?
        .collect::<Result<_, _>>()?;
    let lib: Option<i64> = c.query_row("SELECT lib_asset FROM backup_asset WHERE id=?1", [id], |r| r.get(0))?;
    Ok(json!({"id": id, "device": device, "state": state, "error": error, "asset_id": lib, "resources": resources}))
}

/// Start (or resume) one photo: validates the manifest, checks space and limits, and creates a
/// sparse staging file per resource. Sending the same manifest again answers what is still missing.
pub fn begin(ctx: &Ctx, a: &AssetIn) -> Result<Value> {
    if a.resources.is_empty() || a.resources.len() > MAX_RESOURCES {
        return Err(bad("a photo has between 1 and 5 files"));
    }
    let key: String = a.key.trim().chars().take(200).collect();
    if key.is_empty() {
        return Err(bad("the key is empty"));
    }
    if let (Some(lat), Some(lon)) = (a.lat, a.lon) {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err(bad("location out of range"));
        }
    }
    let mut roles = HashSet::new();
    let mut exts = HashSet::new();
    let mut res = Vec::new();
    for r in &a.resources {
        let name = clean_name(&r.name)?;
        let ext = library::ext_of(&name).unwrap_or_default();
        if !role_allows(&r.role, &ext) {
            return Err(bad(format!("a {} cannot be a .{ext} file", r.role)));
        }
        if !roles.insert(r.role.clone()) || !exts.insert(ext.clone()) {
            return Err(bad("each file of a photo needs its own role and extension"));
        }
        if r.size < 1 || r.size > MAX_FILE {
            return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "that file is too big to back up"));
        }
        let sha = r.sha256.to_ascii_lowercase();
        if !valid_sha(&sha) {
            return Err(bad("not a valid SHA-256"));
        }
        res.push((r.role.clone(), name, r.size, sha));
    }
    let mut fp: Vec<String> = res.iter().map(|(role, _, _, sha)| format!("{role}:{sha}")).collect();
    fp.sort();
    let fingerprint = fp.join(",");
    let total: i64 = res.iter().map(|r| r.2).sum();
    let free = free_bytes(ctx);
    let dir = staging_dir(ctx);
    std::fs::create_dir_all(&dir).context("staging folder")?;
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        let (paused,): (i64,) = tx
            .query_row("SELECT paused FROM backup_device WHERE id=?1", [a.device], |r| Ok((r.get(0)?,)))
            .optional()?
            .ok_or_else(|| refuse(StatusCode::NOT_FOUND, "this device is not known here"))?;
        tx.execute("UPDATE backup_device SET last_seen=?2 WHERE id=?1", params![a.device, db::now()])?;
        // the same photo again: resume it (or start over after a failure)
        if let Some((id, state)) = tx
            .query_row("SELECT id, state FROM backup_asset WHERE device_id=?1 AND key=?2 AND fingerprint=?3", params![a.device, key, fingerprint], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .optional()?
        {
            // sent before, but its library photo is gone (trash emptied, missing): start over
            let stale = a.again
                && state == "done"
                && !tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM backup_asset b JOIN asset x ON x.id=b.lib_asset WHERE b.id=?1 AND x.status='present')",
                    [id],
                    |r| r.get::<_, bool>(0),
                )?;
            if state != "failed" && !stale {
                let v = asset_json(&tx, id)?;
                tx.commit()?;
                return Ok(v);
            }
            tx.execute("DELETE FROM backup_asset WHERE id=?1", [id])?;
        }
        // every file already here: nothing to send (sending again: only what the library holds now counts)
        let mut q = tx.prepare(if a.again {
            "SELECT EXISTS (SELECT 1 FROM file f JOIN asset x ON x.id=f.asset_id WHERE f.sha256=?1 AND x.status='present')"
        } else {
            "SELECT EXISTS (SELECT 1 FROM file WHERE sha256=?1) OR EXISTS (SELECT 1 FROM backup_hash WHERE sha256=?1)"
        })?;
        let mut all_have = true;
        for r in &res {
            if !q.query_row([&r.3], |x| x.get::<_, bool>(0))? {
                all_have = false;
            }
        }
        drop(q);
        if all_have {
            tx.commit()?;
            return Ok(json!({"id": null, "state": "have", "resources": []}));
        }
        if paused != 0 {
            return Err(refuse(StatusCode::LOCKED, "backup from this device is paused in Photos"));
        }
        let open: i64 = tx.query_row("SELECT count(*) FROM backup_asset WHERE device_id=?1 AND state IN ('receiving','verifying')", [a.device], |r| r.get(0))?;
        if open >= MAX_OPEN_PER_DEVICE {
            return Err(refuse(StatusCode::TOO_MANY_REQUESTS, "too many photos in flight; finish some first"));
        }
        let pending: i64 = tx.query_row(
            "SELECT coalesce(sum(u.size), 0) FROM backup_upload u JOIN backup_asset a ON a.id=u.asset_id WHERE a.state IN ('receiving','verifying')",
            [],
            |r| r.get(0),
        )?;
        if free - pending - total < free_floor(&tx) {
            return Err(refuse(StatusCode::INSUFFICIENT_STORAGE, "the server is almost full; backup is paused until space is freed"));
        }
        if let Some(limit) = quota(&tx) {
            let used: i64 = tx.query_row(
                "SELECT coalesce(sum(u.size), 0) FROM backup_upload u JOIN backup_asset a ON a.id=u.asset_id WHERE a.state != 'failed'",
                [],
                |r| r.get(0),
            )?;
            if used + total > limit {
                return Err(refuse(StatusCode::INSUFFICIENT_STORAGE, "your backup space is full"));
            }
        }
        let chunk = chunk_size(&tx);
        let now = db::now();
        tx.execute(
            "INSERT INTO backup_asset(device_id, key, fingerprint, state, taken, tz, lat, lon, favorite, created_at, updated_at)
             VALUES(?1,?2,?3,'receiving',?4,?5,?6,?7,?8,?9,?9)",
            params![a.device, key, fingerprint, a.taken, a.tz, a.lat, a.lon, a.favorite as i64, now],
        )?;
        let id = tx.last_insert_rowid();
        for (role, name, size, sha) in &res {
            let uid = random_id();
            let ext = library::ext_of(name).unwrap_or_default();
            let staging = format!("{STAGING}/{uid}.{ext}");
            let f = std::fs::OpenOptions::new().write(true).create_new(true).open(ctx.library.join(&staging)).context("staging file")?;
            f.set_len(*size as u64)?;
            tx.execute(
                "INSERT INTO backup_upload(id, asset_id, role, name, size, sha256, chunk_size, received, staging) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![uid, id, role, name, size, sha, chunk, bitmap_new(chunks_of(*size, chunk)), staging],
            )?;
        }
        let v = asset_json(&tx, id)?;
        tx.commit()?;
        Ok(v)
    })
}

pub fn get_asset(ctx: &Ctx, id: i64) -> Result<Value> {
    advance(ctx)?;
    ctx.db.read(|c| asset_json(c, id))
}

// ---------- chunks ----------

/// `sha-256=:<base64>:` (RFC 9530 Content-Digest), possibly among other algorithms.
pub fn parse_digest(h: &str) -> Option<[u8; 32]> {
    use base64::Engine;
    for part in h.split(',') {
        let (alg, v) = part.trim().split_once('=')?;
        if alg.trim().eq_ignore_ascii_case("sha-256") {
            let v = v.trim().strip_prefix(':')?.strip_suffix(':')?;
            let b = base64::engine::general_purpose::STANDARD.decode(v).ok()?;
            return b.try_into().ok();
        }
    }
    None
}

pub struct ChunkDone {
    pub value: Value,
    /// this chunk completed the photo: the caller starts the whole-file check
    pub finalize: Option<i64>,
}

/// Write one chunk at its place. Any order; a chunk sent twice is harmless.
pub fn write_chunk(ctx: &Ctx, upload: &str, index: i64, digest: &[u8; 32], body: &[u8]) -> Result<ChunkDone> {
    if !upload.bytes().all(|b| b.is_ascii_hexdigit()) || upload.len() != 24 {
        return Err(refuse(StatusCode::NOT_FOUND, "no such upload"));
    }
    let row: Option<(i64, String, i64, i64, Vec<u8>, String, i64)> = ctx.db.read(|c| {
        Ok(c.query_row(
            "SELECT u.asset_id, a.state, u.size, u.chunk_size, u.received, u.staging, d.paused FROM backup_upload u
             JOIN backup_asset a ON a.id=u.asset_id JOIN backup_device d ON d.id=a.device_id WHERE u.id=?1",
            [upload],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        ).optional()?)
    })?;
    let Some((asset, state, size, chunk, received, staging, paused)) = row else { return Err(refuse(StatusCode::NOT_FOUND, "no such upload")) };
    let n = chunks_of(size, chunk);
    if index < 0 || index >= n {
        return Err(bad("chunk out of range"));
    }
    if state != "receiving" {
        if state == "failed" {
            return Err(refuse(StatusCode::CONFLICT, "this upload failed; send the photo again"));
        }
        // already complete: a retried chunk
        return Ok(ChunkDone { value: json!({"received": n, "chunks": n, "state": state}), finalize: None });
    }
    if paused != 0 {
        return Err(refuse(StatusCode::LOCKED, "backup from this device is paused in Photos"));
    }
    let expect = (size - index * chunk).min(chunk);
    if body.len() as i64 > expect {
        return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "this chunk is longer than its place"));
    }
    if body.len() as i64 != expect {
        return Err(bad(format!("this chunk must be {expect} bytes")));
    }
    if Sha256::digest(body).as_slice() != digest {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "the chunk arrived damaged; send it again"));
    }
    if !bit(&received, index) {
        let f = std::fs::OpenOptions::new().write(true).open(ctx.library.join(&staging)).context("staging file")?;
        f.write_all_at(body, (index * chunk) as u64)?;
    }
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        let mut rec: Vec<u8> = tx.query_row("SELECT received FROM backup_upload WHERE id=?1", [upload], |r| r.get(0))?;
        rec[(index / 8) as usize] |= 1 << (index % 8);
        tx.execute("UPDATE backup_upload SET received=?2 WHERE id=?1", params![upload, rec])?;
        tx.execute("UPDATE backup_asset SET updated_at=?2 WHERE id=?1", params![asset, db::now()])?;
        let got = (0..n).filter(|i| bit(&rec, *i)).count() as i64;
        // is every file of the photo complete? then claim the whole-file check (once)
        let mut q = tx.prepare("SELECT size, chunk_size, received FROM backup_upload WHERE asset_id=?1")?;
        let all = q
            .query_map([asset], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?)))?
            .collect::<Result<Vec<_>, _>>()?
            .iter()
            .all(|(s, ch, b)| missing(b, chunks_of(*s, *ch)).is_empty());
        drop(q);
        let claimed = all && tx.execute("UPDATE backup_asset SET state='verifying' WHERE id=?1 AND state='receiving'", [asset])? == 1;
        tx.commit()?;
        Ok(ChunkDone {
            value: json!({"received": got, "chunks": n, "state": if claimed { "verifying" } else { "receiving" }}),
            finalize: claimed.then_some(asset),
        })
    })
}

// ---------- completion ----------

struct Up {
    id: String,
    role: String,
    name: String,
    size: i64,
    sha: String,
    staging: String,
}

/// Check every file of a photo whole, place them in the inbox and hand them to the sorter. On any
/// failure the photo is marked failed (the phone sends it again) and its staging files are removed.
pub fn finalize(ctx: &Ctx, asset: i64) -> Result<String> {
    match place(ctx, asset) {
        Ok(rels) => {
            if let Err(e) = crate::sorter::file_now(ctx, &rels) {
                warn!("backup: sorter: {e:#}");
            }
            let _ = advance(ctx);
            Ok("placed".into())
        }
        Err(e) => {
            let msg = match e.downcast_ref::<Refuse>() {
                Some(r) => r.1.clone(),
                None => format!("{e:#}"),
            };
            warn!("backup: photo {asset} failed: {msg}");
            let staging: Vec<String> = ctx.db.read(|c| {
                let mut q = c.prepare("SELECT staging FROM backup_upload WHERE asset_id=?1")?;
                Ok(q.query_map([asset], |r| r.get(0))?.collect::<Result<_, _>>()?)
            })?;
            for s in staging {
                let _ = std::fs::remove_file(ctx.library.join(s));
            }
            ctx.db.write(|c| {
                c.execute("UPDATE backup_asset SET state='failed', error=?2, updated_at=?3 WHERE id=?1", params![asset, msg, db::now()])?;
                Ok(())
            })?;
            Ok("failed".into())
        }
    }
}

fn place(ctx: &Ctx, asset: i64) -> Result<Vec<String>> {
    let (device_id, device_name, folder, taken, tz, lat, lon): (i64, String, String, Option<i64>, Option<i32>, Option<f64>, Option<f64>) = ctx.db.read(|c| {
        Ok(c.query_row(
            "SELECT d.id, d.name, d.folder, a.taken, a.tz, a.lat, a.lon FROM backup_asset a JOIN backup_device d ON d.id=a.device_id WHERE a.id=?1",
            [asset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )?)
    })?;
    let ups: Vec<Up> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, role, name, size, sha256, staging FROM backup_upload WHERE asset_id=?1 ORDER BY rowid")?;
        Ok(q.query_map([asset], |r| Ok(Up { id: r.get(0)?, role: r.get(1)?, name: r.get(2)?, size: r.get(3)?, sha: r.get(4)?, staging: r.get(5)? }))?
            .collect::<Result<_, _>>()?)
    })?;
    // 1. integrity and type, file by file
    for u in &ups {
        let p = ctx.library.join(&u.staging);
        let f = std::fs::File::open(&p).context("staging file")?;
        f.sync_all()?;
        if f.metadata()?.len() as i64 != u.size {
            return Err(bad("the file arrived with the wrong size"));
        }
        if sha256_file(&p)? != u.sha {
            return Err(bad("the file arrived damaged (checksum mismatch)"));
        }
        let mut head = [0u8; 32];
        let n = f.read_at(&mut head, 0)?;
        let ext = library::ext_of(&u.name).unwrap_or_default();
        if !sniff(&head[..n]).map(|k| sniff_matches(k, &ext)).unwrap_or(false) {
            return Err(bad(format!("{} is not the photo or video its name says", u.name)));
        }
    }
    // the main file names the photo and dates its folder
    let main = ups.iter().find(|u| u.role == "photo").or_else(|| ups.iter().find(|u| u.role == "raw")).or_else(|| ups.iter().find(|u| u.role == "video")).unwrap_or(&ups[0]);
    let mut extra_hashes = Vec::new();
    let mut when: Option<i64> = None;
    for u in &ups {
        let p = ctx.library.join(&u.staging);
        let meta = ctx.exif.read(&p).unwrap_or_default();
        let is_video = matches!(u.role.as_str(), "video" | "live_video");
        let t = crate::dates::taken(&meta, &u.name, db::now());
        let dated = matches!(t.src, "exif" | "quicktime" | "createdate" | "filename");
        // 2. fill only what the file lacks: a date and a place from the phone's library
        let mut m = crate::fileops::MetaChange::default();
        if !dated {
            if let Some(at) = taken {
                m.taken_local = Some(local_iso(at));
                m.tz = tz.map(offset_str);
            }
        }
        if meta.lat.is_none() && !u.role.ends_with("video") {
            if let (Some(la), Some(lo)) = (lat, lon) {
                m.gps = Some([la, lo]);
            }
        }
        if m.taken_local.is_some() || m.gps.is_some() {
            let heif = matches!(library::ext_of(&u.name).as_deref(), Some("heic" | "heif" | "avif"));
            match crate::fileops::exif_args(&m, is_video, heif, meta.orientation, meta.rotation) {
                Ok(args) if !args.is_empty() => {
                    let ps = p.to_string_lossy().to_string();
                    let mut all: Vec<&str> = vec!["-q", "-q", "-m", "-overwrite_original", "-P"];
                    all.extend(args.iter().map(String::as_str));
                    all.push(&ps);
                    match ctx.exif.with(|et| et.run(&all)) {
                        Ok(_) => extra_hashes.push((u.id.clone(), sha256_file(&p)?, std::fs::metadata(&p)?.len() as i64)),
                        Err(e) => warn!("backup: could not add metadata to {}: {e:#}", u.name),
                    }
                }
                _ => {}
            }
        }
        if u.id == main.id {
            when = Some(if dated { t.at } else { taken.unwrap_or(t.at) });
        }
    }
    // 3. one free name stem for every file, in Camera Uploads/<device>/YYYY/MM
    let at = when.unwrap_or_else(db::now);
    let dt = time::OffsetDateTime::from_unix_timestamp(at).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let dir_rel = format!("{INBOX}/{folder}/{:04}/{:02}", dt.year(), dt.month() as u8);
    let dir = ctx.library.join(&dir_rel);
    std::fs::create_dir_all(&dir)?;
    let base = library::stem_of(&main.name).trim().to_string();
    let exts: Vec<String> = ups.iter().map(|u| u.name.rsplit_once('.').map(|x| x.1.to_string()).unwrap_or_default()).collect();
    let stem = (0..)
        .map(|n| if n == 0 { base.clone() } else { format!("{base} ({n})") })
        .find(|s| exts.iter().all(|e| !dir.join(format!("{s}.{e}")).exists()))
        .unwrap();
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut rels = Vec::new();
    for (u, e) in ups.iter().zip(&exts) {
        let from = ctx.library.join(&u.staging);
        let to = dir.join(format!("{stem}.{e}"));
        if let Err(err) = library::rename_noreplace(&from, &to) {
            for (f, t) in done.iter().rev() {
                let _ = library::rename_noreplace(t, f);
            }
            return Err(err);
        }
        rels.push(format!("{dir_rel}/{stem}.{e}"));
        done.push((from, to));
    }
    library::fsync_dir(&dir)?;
    let _ = library::fsync_dir(&staging_dir(ctx));
    // 4. record: the photo is safe on the NAS; its hashes are never asked for again
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        let now = db::now();
        for (u, rel) in ups.iter().zip(&rels) {
            tx.execute("UPDATE backup_upload SET inbox_rel=?2 WHERE id=?1", params![u.id, rel])?;
            tx.execute(
                "INSERT OR IGNORE INTO backup_hash(sha256, device_id, device_name, size, at) VALUES(?1,?2,?3,?4,?5)",
                params![u.sha, device_id, device_name, u.size, now],
            )?;
        }
        for (uid, sha, size) in &extra_hashes {
            // what is on disk now, so Free up space can find this file by the phone's hash
            tx.execute("UPDATE backup_upload SET stored_sha256=?2 WHERE id=?1", params![uid, sha])?;
            tx.execute(
                "INSERT OR IGNORE INTO backup_hash(sha256, device_id, device_name, size, at) VALUES(?1,?2,?3,?4,?5)",
                params![sha, device_id, device_name, size, now],
            )?;
        }
        tx.execute("UPDATE backup_asset SET state='placed', error=NULL, placed_at=?2, updated_at=?2 WHERE id=?1", params![asset, now])?;
        tx.commit()?;
        Ok(())
    })?;
    info!("backup: {} file(s) from {device_name} in {dir_rel}", rels.len());
    Ok(rels)
}

fn local_iso(at: i64) -> String {
    let d = time::OffsetDateTime::from_unix_timestamp(at).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", d.year(), d.month() as u8, d.day(), d.hour(), d.minute(), d.second())
}

fn offset_str(min: i32) -> String {
    let s = if min < 0 { '-' } else { '+' };
    format!("{s}{:02}:{:02}", min.abs() / 60, min.abs() % 60)
}

/// Follow placed photos: filed by the sorter (its log names where), then in the catalogue (where a
/// favorite from the phone becomes a Photos favorite). Cheap; runs with the job loop and on reads.
pub fn advance(ctx: &Ctx) -> Result<usize> {
    let placed: Vec<(i64, String, String)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, u.id, u.inbox_rel FROM backup_asset a JOIN backup_upload u ON u.asset_id=a.id WHERE a.state='placed' AND u.inbox_rel IS NOT NULL",
        )?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?)
    })?;
    let mut changed = 0;
    let mut finals: HashMap<i64, Vec<(String, Option<String>)>> = HashMap::new();
    for (aid, uid, rel) in placed {
        let fin: Option<String> = ctx.db.read(|c| {
            Ok(c.query_row("SELECT final_path FROM sorter_log WHERE path=?1 AND applied=1 ORDER BY id DESC LIMIT 1", [&rel], |r| r.get(0)).optional()?.flatten())
        })?;
        let gone = !ctx.library.join(&rel).exists();
        let e = finals.entry(aid).or_default();
        match fin {
            Some(f) => e.push((uid, Some(f))),
            None if gone => e.push((uid, None)),
            None => e.push((String::new(), None)), // still in the inbox
        }
    }
    for (aid, ups) in finals {
        if ups.iter().any(|(u, _)| u.is_empty()) {
            continue;
        }
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (uid, f) in &ups {
                tx.execute("UPDATE backup_upload SET final_rel=?2 WHERE id=?1", params![uid, f])?;
            }
            tx.execute("UPDATE backup_asset SET state='filed', updated_at=?2 WHERE id=?1 AND state='placed'", params![aid, db::now()])?;
            tx.commit()?;
            Ok(())
        })?;
        changed += 1;
    }
    let filed: Vec<(i64, i64, Option<String>)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, a.favorite, (SELECT u.final_rel FROM backup_upload u WHERE u.asset_id=a.id
               ORDER BY CASE u.role WHEN 'photo' THEN 0 WHEN 'raw' THEN 1 WHEN 'video' THEN 2 ELSE 3 END LIMIT 1)
             FROM backup_asset a WHERE a.state='filed'",
        )?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?)
    })?;
    for (aid, fav, rel) in filed {
        let lib: Option<i64> = match &rel {
            Some(r) => ctx.db.read(|c| Ok(c.query_row("SELECT asset_id FROM file WHERE rel_path=?1", [r], |x| x.get(0)).optional()?))?,
            None => None,
        };
        // set aside as a duplicate, or moved by hand: nothing more to follow
        let settled = lib.is_some() || rel.is_none() || rel.as_deref().map(|r| r.starts_with("Duplicates/")).unwrap_or(false);
        if !settled {
            continue;
        }
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            tx.execute("UPDATE backup_asset SET state='done', lib_asset=?2, updated_at=?3 WHERE id=?1", params![aid, lib, db::now()])?;
            if let Some(l) = lib {
                tx.execute("UPDATE backup_hash SET lib_asset=?2 WHERE sha256 IN (SELECT sha256 FROM backup_upload WHERE asset_id=?1)", params![aid, l])?;
                if fav != 0 {
                    tx.execute("UPDATE asset SET favorite=1 WHERE id=?1", [l])?;
                }
            }
            tx.commit()?;
            Ok(())
        })?;
        changed += 1;
    }
    if changed > 0 {
        ctx.bump();
    }
    Ok(changed)
}

/// Where a library photo came from, for Info ("Backed up from …").
pub fn source_of(c: &Connection, asset_id: i64) -> Result<Value> {
    let v = c.query_row(
        "SELECT device_name, at FROM backup_hash WHERE lib_asset=?1
           OR sha256 IN (SELECT sha256 FROM file WHERE asset_id=?1 AND sha256 IS NOT NULL) ORDER BY at LIMIT 1",
        [asset_id],
        |r| Ok(json!({"device": r.get::<_, String>(0)?, "at": r.get::<_, i64>(1)?})),
    ).optional()?;
    Ok(v.unwrap_or(Value::Null))
}

/// After a restart: photos whose check was interrupted are checked again.
pub fn resume(ctx: &Ctx) {
    let ids: Vec<i64> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id FROM backup_asset WHERE state='verifying'")?;
        Ok(q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }).unwrap_or_default();
    for id in ids {
        let _ = finalize(ctx, id);
    }
}

/// Nightly: photos left unfinished for a week are dropped (the phone starts them again if it still
/// wants to), and staging files nothing refers to are removed.
pub fn collect(ctx: &Ctx) -> Result<usize> {
    let cutoff = db::now() - 7 * 86400;
    let stale: Vec<(i64, String)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, u.staging FROM backup_asset a JOIN backup_upload u ON u.asset_id=a.id WHERE (a.state='receiving' AND a.updated_at < ?1) OR a.state='failed'",
        )?;
        Ok(q.query_map([cutoff], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?)
    })?;
    let mut n = 0;
    for (_, s) in &stale {
        if std::fs::remove_file(ctx.library.join(s)).is_ok() {
            n += 1;
        }
    }
    ctx.db.write(|c| {
        c.execute("DELETE FROM backup_asset WHERE state='failed' AND updated_at < ?1", [cutoff])?;
        c.execute("UPDATE backup_asset SET state='failed', error='not finished within a week', updated_at=?2 WHERE state='receiving' AND updated_at < ?1", params![cutoff, db::now()])?;
        Ok(())
    })?;
    let known: HashSet<String> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT staging FROM backup_upload")?;
        Ok(q.query_map([], |r| r.get::<_, String>(0))?.filter_map(|x| x.ok()).collect())
    })?;
    if let Ok(rd) = std::fs::read_dir(staging_dir(ctx)) {
        for e in rd.flatten() {
            let rel = format!("{STAGING}/{}", e.file_name().to_string_lossy());
            let old = e.metadata().and_then(|m| m.modified()).map(|t| t.elapsed().map(|d| d > Duration::from_secs(86400)).unwrap_or(false)).unwrap_or(false);
            if !known.contains(&rel) && old && std::fs::remove_file(e.path()).is_ok() {
                n += 1;
            }
        }
    }
    if n > 0 {
        info!("backup: removed {n} unfinished upload file(s)");
    }
    Ok(n)
}

/// SHA-256 for library files catalogued before it existed, a slice at a time (the job loop).
pub fn backfill_sha256(ctx: &Ctx, budget_bytes: i64) -> Result<usize> {
    let cursor: i64 = ctx.db.read(|c| Ok(db::kv_get(c, "sha256_cursor")?.and_then(|v| v.parse().ok()).unwrap_or(0)))?;
    let rows: Vec<(i64, String, i64)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, rel_path, size FROM file WHERE id > ?1 AND sha256 IS NULL AND role='main' ORDER BY id LIMIT 400")?;
        Ok(q.query_map([cursor], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?)
    })?;
    let (mut spent, mut n, mut last) = (0i64, 0usize, cursor);
    for (id, rel, size) in rows {
        if spent > 0 && spent + size > budget_bytes {
            break;
        }
        spent += size;
        last = id;
        if let Ok(h) = sha256_file(&ctx.library.join(&rel)) {
            ctx.db.write(|c| {
                c.execute("UPDATE file SET sha256=?2 WHERE id=?1", params![id, h])?;
                Ok(())
            })?;
            n += 1;
        }
    }
    if last != cursor {
        ctx.db.write(|c| db::kv_set(c, "sha256_cursor", &last.to_string()))?;
    }
    Ok(n)
}

// ---------- HTTP ----------

/// Behind the gateway (one library per person, ADR 0006 multi-user), backing up needs the person's
/// `library` scope: a person without a library of their own gets 403, never someone else's. A
/// library on its own (the owner's today, the test servers) lets its owner in.
pub struct LibraryScope;

impl axum::extract::FromRequestParts<AppState> for LibraryScope {
    type Rejection = BErr;
    async fn from_request_parts(parts: &mut axum::http::request::Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        if crate::auth::can(st, &parts.headers, "library") {
            Ok(LibraryScope)
        } else {
            Err(BErr(StatusCode::FORBIDDEN, "Your OwnWing role doesn't include a library to back up to.".into()))
        }
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/backup", get(h_overview))
        .route("/api/backup/devices", post(h_register))
        .route("/api/backup/devices/{id}", axum::routing::patch(h_update).delete(h_forget))
        .route("/api/backup/devices/{id}/report", post(h_report))
        .route("/api/backup/devices/{id}/gone", get(h_gone))
        .route("/api/backup/check", post(h_check))
        .route("/api/backup/verify", post(h_verify))
        .route("/api/backup/assets", post(h_begin))
        .route("/api/backup/assets/{id}", get(h_asset))
        .route("/api/backup/uploads/{upload}/{chunk}", put(h_chunk).layer(DefaultBodyLimit::max((64 << 20) + 4096)))
}

async fn h_overview(_o: Owner, _s: LibraryScope, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || {
        let _ = advance(&ctx);
        overview(&ctx)
    }).await.map(Json)
}

async fn h_register(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Json(b): Json<DeviceIn>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || register(&ctx, &b)).await.map(Json)
}

async fn h_update(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<DevicePatch>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || update_device(&ctx, id, &b)).await.map(Json)
}

async fn h_forget(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || forget_device(&ctx, id)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn h_report(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<ReportIn>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || report(&ctx, id, &b)).await.map(Json)
}

async fn h_gone(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || {
        let _ = advance(&ctx);
        gone(&ctx, id)
    }).await.map(Json)
}

async fn h_check(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Json(b): Json<CheckIn>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || check(&ctx, &b)).await.map(Json)
}

async fn h_verify(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Json(b): Json<VerifyIn>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || verify(&ctx, &b)).await.map(Json)
}

async fn h_begin(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Json(b): Json<AssetIn>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || begin(&ctx, &b)).await.map(Json)
}

async fn h_asset(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || get_asset(&ctx, id)).await.map(Json)
}

async fn h_chunk(_o: Owner, _s: LibraryScope, State(st): State<AppState>, Path((upload, chunk)): Path<(String, i64)>, headers: HeaderMap, body: Bytes) -> R<Json<Value>> {
    let digest = headers
        .get("content-digest")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_digest)
        .ok_or_else(|| BErr(StatusCode::BAD_REQUEST, "send the chunk's Content-Digest (sha-256)".into()))?;
    // the disks take a few writes at a time; past that the phone waits and tries again
    let permit = tokio::time::timeout(Duration::from_secs(10), CHUNK_SEM.acquire())
        .await
        .map_err(|_| BErr(StatusCode::TOO_MANY_REQUESTS, "busy; try again shortly".into()))?
        .map_err(|e| BErr::from(anyhow!(e)))?;
    let ctx = st.ctx.clone();
    let done = blocking(move || write_chunk(&ctx, &upload, chunk, &digest, &body)).await;
    drop(permit);
    let done = done?;
    if let Some(asset) = done.finalize {
        let ctx = st.ctx.clone();
        let wake = st.wake_jobs.clone();
        tokio::spawn(async move {
            let Ok(_p) = FINALIZE_SEM.acquire().await else { return };
            let _ = tokio::task::spawn_blocking(move || finalize(&ctx, asset)).await;
            wake();
        });
    }
    Ok(Json(done.value))
}

#[cfg(test)]
mod tests;

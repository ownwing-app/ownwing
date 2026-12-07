//! The built-in sorter: files new iPhone uploads (Photos/Camera Uploads) into the agreed library
//! layout, the job photo_sort.py + organize.py + photo-inbox.sh did before (rules ported from them,
//! 2026-11-25). It reuses the search model instead of a second CLIP model.
//!
//! Per file, first match wins: screenshot by name/EXIF -> Screenshots; camera Make in EXIF -> Camera;
//! camera-style video name (not WhatsApp) -> Camera; otherwise the image model decides photo / meme /
//! screenshot / document (below the confidence floor -> To review; a real photo without camera info ->
//! Photos without camera info). Destination by date taken: Camera/YYYY/YYYY-MM or <Category>/YYYY
//! ("Unknown date" when nothing dates it). An exact copy of a library photo goes to Duplicates.
//!
//! Modes (kv sorter_mode): "shadow" decides and logs but moves nothing (while the old inbox service
//! still runs), "active" moves, "off" does nothing.
use crate::dates;
use crate::db;
use crate::exif::Meta;
use crate::library::{self, Kind};
use crate::scan::Ctx;
use anyhow::{Context, Result};
use regex::Regex;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tracing::{info, warn};

pub const INBOX: &str = "Camera Uploads";
const SETTLE_SECS: i64 = 120;
const LIVE_WAIT_SECS: i64 = 600;

pub const CATEGORIES: &[(&str, &str)] = &[
    ("camera", "Camera"),
    ("received", "Photos without camera info"),
    ("screenshot", "Screenshots"),
    ("meme", "Memes & graphics"),
    ("document", "Documents & receipts"),
    ("unsure", "To review"),
];

pub fn folder_for(cat: &str) -> &'static str {
    CATEGORIES.iter().find(|c| c.0 == cat).map(|c| c.1).unwrap_or("To review")
}

static CAM_VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(vid_\d{8}|pxl_\d{8}|\d{8}_\d{6}|img_\d{4}|mvimg_|video_\d{8})").unwrap());
static WHATSAPP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(^|[-_ ])wa\d{3,}|whatsapp").unwrap());
static SCREEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)screenshot|screen[ _-]?recording|^screen_\d").unwrap());

/// The rule part (no model needed). None = the model decides.
pub fn rule(name: &str, m: &Meta) -> (Option<&'static str>, String) {
    if SCREEN.is_match(name) || m.user_comment.as_deref().map(|c| c.trim().eq_ignore_ascii_case("screenshot")).unwrap_or(false) {
        return (Some("screenshot"), "name/EXIF says screenshot".into());
    }
    if let Some(make) = &m.make {
        return (Some("camera"), format!("camera: {} {}", make, m.model.as_deref().unwrap_or("")).trim().to_string());
    }
    if m.is_video() && CAM_VIDEO.is_match(name) && !WHATSAPP.is_match(name) {
        return (Some("camera"), "camera-style video name".into());
    }
    (None, if WHATSAPP.is_match(name) { "WhatsApp name".into() } else { "no camera info".into() })
}

// Prompt sets ported from photo_sort.py (tuned 2026-11-25 so photos of people near signs/screens stay photos).
const PHOTO: &[&str] = &["a photo of people", "a selfie", "a group photo of friends or family", "a photo of a person posing in front of a banner or a sign",
    "a photo of people at an event or a conference", "a photo of a person in an office", "a photo of a landscape or a city street",
    "a photo of food on a table", "a photo of a room or a building", "a photo of an animal", "a photo of an object",
    "a photo of a laptop or a monitor on a desk", "a photo of a TV screen in a room", "a photo of clothing",
    "a candid snapshot taken with a phone camera", "an old printed family photograph", "a photo taken at night"];
const MEME: &[&str] = &["an internet meme with caption text", "a funny meme", "a cartoon or a comic strip", "a greeting card graphic with decorative text",
    "a quote written on a plain or decorative background", "a sticker on a plain background", "an emoji",
    "a computer-generated illustration", "a digital flyer with text and graphics", "an anime drawing", "a wallpaper graphic"];
const SCREENSHOT: &[&str] = &["a screenshot of a phone screen", "a screenshot of a chat conversation", "a screenshot of a social media post",
    "a screenshot of a website", "a screenshot of a computer screen", "a screenshot of an app"];
const DOCUMENT: &[&str] = &["a photo of a paper document", "a scanned document", "a receipt or an invoice", "an ID card or a passport",
    "handwritten notes on paper", "a printed form with text"];
const MEME_EXTRA: &[&str] = &["an Islamic prayer or dua image with Arabic calligraphy", "a Ramadan or Eid greeting image",
    "an Arabic text quote on a decorative background", "a social media announcement poster with a logo",
    "an event flyer with portrait photos and text", "a club or association promotional graphic"];

/// Prompt embeddings, computed once by photos-ml and kept in memory.
pub struct Prompts {
    stage1: Vec<(usize, Vec<f32>)>, // class index (0 photo, 1 meme, 2 screenshot, 3 document)
    stage2: Vec<(usize, Vec<f32>)>, // 1 meme, 2 screenshot, 3 document
}

static PROMPTS: std::sync::OnceLock<Prompts> = std::sync::OnceLock::new();

fn prompts() -> Result<&'static Prompts> {
    if let Some(p) = PROMPTS.get() {
        return Ok(p);
    }
    let emb = |t: &str| crate::ml::embed_text_en(t);
    let mut stage1 = Vec::new();
    for (ci, set) in [PHOTO, MEME, SCREENSHOT, DOCUMENT].iter().enumerate() {
        for t in set.iter() {
            stage1.push((ci, emb(t)?));
        }
    }
    let mut stage2 = Vec::new();
    for (ci, set) in [(1usize, [MEME, MEME_EXTRA].concat()), (2, SCREENSHOT.to_vec()), (3, DOCUMENT.to_vec())] {
        for t in set.iter() {
            stage2.push((ci, emb(t)?));
        }
    }
    let _ = PROMPTS.set(Prompts { stage1, stage2 });
    Ok(PROMPTS.get().unwrap())
}

/// Temperature and confidence floor, calibrated on the owner's already-sorted folders
/// (docs/decisions/0002-sorter.md).
pub fn params_() -> (f32, f32) {
    let t = std::env::var("PHOTOS_SORT_TEMP").ok().and_then(|v| v.parse().ok()).unwrap_or(50.0);
    let c = std::env::var("PHOTOS_SORT_MIN_CONF").ok().and_then(|v| v.parse().ok()).unwrap_or(0.4);
    (t, c)
}

fn softmax_classes(v: &[f32], set: &[(usize, Vec<f32>)], temp: f32, classes: usize) -> Vec<f32> {
    let logits: Vec<f32> = set.iter().map(|(_, p)| temp * v.iter().zip(p).map(|(a, b)| a * b).sum::<f32>()).collect();
    let m = logits.iter().cloned().fold(f32::MIN, f32::max);
    let ex: Vec<f32> = logits.iter().map(|l| (l - m).exp()).collect();
    let sum: f32 = ex.iter().sum();
    let mut out = vec![0f32; classes];
    for ((ci, _), e) in set.iter().zip(ex) {
        out[*ci] += e / sum;
    }
    out
}

/// The model part: (category, confidence, explanation). The probe learned from the owner's own
/// folders answers when it is trained; the zero-shot prompts are the fallback before that.
pub fn classify(v: &[f32]) -> Result<(&'static str, f32, String)> {
    if let Some(probe) = crate::learn::sorter_probe() {
        let p = probe.predict(v);
        let best = (0..4).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap();
        let what = ["a real photo", "a meme or graphic", "a screenshot", "a document"][best];
        if p[best] < probe.thresholds[best] {
            return Ok(("unsure", p[best], format!("not sure ({:.0}% {what}, learned from your folders)", p[best] * 100.0)));
        }
        let cat = ["received", "meme", "screenshot", "document"][best];
        let why = if best == 0 { format!("looks like {what} ({:.0}%) without camera info, learned from your folders", p[best] * 100.0) } else { format!("looks like {what} ({:.0}%), learned from your folders", p[best] * 100.0) };
        return Ok((cat, p[best], why));
    }
    let p = prompts()?;
    let (temp, min_conf) = params_();
    let s1 = softmax_classes(v, &p.stage1, temp, 4);
    let (best, conf) = s1.iter().enumerate().fold((0, 0f32), |acc, (i, x)| if *x > acc.1 { (i, *x) } else { acc });
    if conf < min_conf {
        return Ok(("unsure", conf, format!("not sure ({:.0}% {})", conf * 100.0, ["photo", "meme", "screenshot", "document"][best])));
    }
    if best == 0 {
        return Ok(("received", conf, format!("looks like a real photo ({:.0}%) without camera info", conf * 100.0)));
    }
    let s2 = softmax_classes(v, &p.stage2, temp, 4);
    let sub = (1..4).max_by(|a, b| s2[*a].total_cmp(&s2[*b])).unwrap();
    let cat = ["received", "meme", "screenshot", "document"][sub];
    Ok((cat, conf, format!("looks like a {} ({:.0}%)", ["photo", "meme or graphic", "screenshot", "document"][sub], conf * 100.0)))
}

/// Where a file with this category and date goes, library-relative.
pub fn dest_folder(cat: &str, taken: &dates::Taken) -> String {
    let base = folder_for(cat);
    if cat == "unsure" {
        return base.to_string();
    }
    if taken.src == "mtime" {
        return format!("{base}/Unknown date");
    }
    let d = time::OffsetDateTime::from_unix_timestamp(taken.at).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    if cat == "camera" {
        format!("{base}/{:04}/{:04}-{:02}", d.year(), d.year(), d.month() as u8)
    } else {
        format!("{base}/{:04}", d.year())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    pub path: String,
    pub category: String,
    pub reason: String,
    pub dest: String,
    pub duplicate_of: Option<String>,
}

fn temp_thumb(ctx: &Ctx, abs: &Path, m: &Meta) -> Result<String> {
    // a 384px still for the model, written under /data so photos-ml can read it
    let rel = format!("sorter-tmp/{}.jpg", blake3::hash(abs.to_string_lossy().as_bytes()).to_hex());
    let out = ctx.data.join(&rel);
    std::fs::create_dir_all(out.parent().unwrap())?;
    let img = if m.is_video() {
        let o = std::process::Command::new("ffmpeg").args(["-v", "error", "-ss", "1", "-i"]).arg(abs)
            .args(["-frames:v", "1", "-vf", "scale=448:-2", "-f", "image2pipe", "-vcodec", "mjpeg", "-"]).output()?;
        let o = if o.stdout.is_empty() {
            std::process::Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(abs).args(["-frames:v", "1", "-vf", "scale=448:-2", "-f", "image2pipe", "-vcodec", "mjpeg", "-"]).output()?
        } else {
            o
        };
        crate::vips::Image::from_buffer(&o.stdout)?.thumbnail_image(448, 448, crate::vips::SIZE_DOWN)?
    } else {
        crate::vips::Image::thumbnail(abs.to_str().context("path")?, 448, 448, crate::vips::SIZE_DOWN)?
    };
    std::fs::write(&out, img.save(".jpg[Q=85]")?)?;
    Ok(rel)
}

/// Decide what to do with one inbox file (no side effects except a temporary thumbnail).
pub fn decide(ctx: &Ctx, rel: &str) -> Result<(Decision, Meta, String)> {
    // only a regular file really inside the library (not a symlink swapped in since the listing)
    let opened = library::open_inside(&ctx.library, rel)?;
    let abs = ctx.library.join(rel);
    let m = ctx.exif.read(&abs)?;
    let name = library::name_of(rel);
    let st = library::stat(&abs)?;
    // the hash is of what was opened
    let mut h = blake3::Hasher::new();
    h.update_reader(std::io::BufReader::with_capacity(1 << 20, &opened.file))?;
    let file_hash = h.finalize().to_hex()[..32].to_string();
    let taken = dates::taken(&m, rel, st.mtime_ns / 1_000_000_000);
    // an exact copy (same bytes, or the same picture with other metadata) already in the library?
    let dup: Option<String> = ctx.db.read(|c| {
        let by_media = match &m.media_hash {
            Some(h) => c.query_row("SELECT f.rel_path FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.media_hash=?1 AND a.status='present' LIMIT 1", [h], |r| r.get(0)).optional()?,
            None => None,
        };
        Ok(match by_media {
            Some(p) => Some(p),
            None => c.query_row("SELECT rel_path FROM file WHERE file_hash=?1 LIMIT 1", [&file_hash], |r| r.get(0)).optional()?,
        })
    })?;
    if let Some(d) = dup {
        return Ok((Decision { path: rel.into(), category: "duplicate".into(), reason: format!("exact copy of {d}"), dest: format!("Duplicates/{INBOX}"), duplicate_of: Some(d) }, m, file_hash));
    }
    let (cat, reason) = match rule(name, &m) {
        (Some(c), why) => (c, why),
        (None, why) => {
            let thumb = temp_thumb(ctx, &abs, &m)?;
            let v = crate::ml::embed_image_path(&thumb);
            let _ = std::fs::remove_file(ctx.data.join(&thumb));
            let (c, _, model_why) = classify(&v?)?;
            (c, format!("{why}; {model_why}"))
        }
    };
    Ok((Decision { path: rel.into(), category: cat.into(), reason, dest: dest_folder(cat, &taken), duplicate_of: None }, m, file_hash))
}

/// What the sorter would do with photos already in the library (review queue, Tidy folder):
/// rules from the catalogue, the model from the stored embedding. Returns (asset, category, dest, reason).
pub fn plan_assets(ctx: &Ctx, ids: &[i64]) -> Result<Vec<(i64, String, String, String, String)>> {
    let rows: Vec<(i64, String, String, Option<String>, Option<String>, i64, Option<i32>, String, Option<Vec<u8>>)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, f.rel_path, a.mime, a.make, a.model, a.taken_at, a.tz_offset, a.taken_src,
                    (SELECT vec FROM embedding e WHERE e.asset_id=a.id AND e.model=?2)
             FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1",
        )?;
        let mut v = Vec::new();
        for id in ids {
            if let Some(r) = q.query_row(params![id, crate::ml::MODEL], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))).optional()? {
                v.push(r);
            }
        }
        Ok(v)
    })?;
    let mut out = Vec::new();
    for (id, rel, mime, make, model, at, tz, src, vec) in rows {
        let m = Meta { mime, make, model, ..Default::default() };
        let name = library::name_of(&rel);
        let (cat, reason) = match rule(name, &m) {
            (Some(c), why) => (c, why),
            (None, why) => match vec {
                Some(v) if v.len() == crate::ml::DIM * 2 => {
                    let (c, _, mw) = classify(&crate::ml::f16_to_f32(&v))?;
                    (c, format!("{why}; {mw}"))
                }
                _ => ("unsure", format!("{why}; not analysed yet")),
            },
        };
        let src: &'static str = match src.as_str() { "exif" => "exif", "quicktime" => "quicktime", "filename" => "filename", "createdate" => "createdate", "folder" => "folder", "similar" => "similar", _ => "mtime" };
        let dest = dest_folder(cat, &dates::Taken { at, tz_offset: tz, src });
        out.push((id, cat.to_string(), dest, reason, library::folder_of(&rel).to_string()));
    }
    Ok(out)
}

pub fn mode(ctx: &Ctx) -> String {
    ctx.db.read(|c| db::kv_get(c, "sorter_mode")).ok().flatten().unwrap_or_else(default_mode)
}

/// "shadow" was for the owner's library while the old inbox service still ran; a person's new
/// library behind the gateway (ADR 0006) has no other sorter, so it files their backups at once.
fn default_mode() -> String {
    let person = crate::auth::behind_gateway() && std::env::var("PHOTOS_LIBRARY_ID").is_ok_and(|id| !id.is_empty() && id != "owner");
    if person { "active".into() } else { "shadow".into() }
}

struct Seen {
    size: i64,
    since: Instant,
}

/// The inbox loop: every 15 s list Camera Uploads; a file is handled once it is complete
/// (not .part/hidden, unchanged for SETTLE seconds); Live Photo halves wait for each other.
/// Prepares the prompt embeddings in the background (they need the image model's text side), so
/// neither the first upload nor the Desk's review waits for the model to load.
pub fn warm_prompts() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if PROMPTS.get().is_some() || STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("sorter-warm".into()).spawn(|| {
        for _ in 0..40 {
            if crate::ml::ml_available() && prompts().is_ok() {
                info!("sorter: prompts ready");
                return;
            }
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

pub fn spawn(ctx: Ctx) {
    warm_prompts();
    std::thread::Builder::new().name("sorter".into()).spawn(move || {
        let mut seen: HashMap<String, Seen> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(15));
            if mode(&ctx) == "off" {
                continue;
            }
            if let Err(e) = sweep(&ctx, &mut seen) {
                warn!("sorter: {e:#}");
            }
        }
    }).unwrap();
}

fn list_inbox(root: &Path) -> Vec<(String, library::Stat)> {
    let mut out = Vec::new();
    let mut stack = vec![root.join(INBOX)];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_owned) else { continue };
            if library::ignored_name(&name) {
                continue;
            }
            let p = e.path();
            // the entry's own type: a symlink (to a file or a folder) is neither, and is skipped
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() && matches!(library::kind_of(&name), Some(Kind::Image | Kind::Video)) {
                if let (Ok(st), Ok(rel)) = (library::stat(&p), p.strip_prefix(root)) {
                    out.push((rel.to_string_lossy().to_string(), st));
                }
            }
        }
    }
    out
}

fn sweep(ctx: &Ctx, seen: &mut HashMap<String, Seen>) -> Result<()> {
    let files = list_inbox(&ctx.library);
    let now = db::now();
    let active = mode(ctx) == "active";
    let present: std::collections::HashSet<String> = files.iter().map(|f| f.0.clone()).collect();
    seen.retain(|k, _| present.contains(k));
    let mut ready = Vec::new();
    for (rel, st) in files {
        let e = seen.entry(rel.clone()).or_insert(Seen { size: st.size, since: Instant::now() });
        if e.size != st.size {
            *e = Seen { size: st.size, since: Instant::now() };
            continue;
        }
        let quiet = (now - st.mtime_ns / 1_000_000_000).min(now - st.ctime_ns / 1_000_000_000);
        // shadow mode only watches, so it may decide as soon as the upload is complete
        let settle = if active { SETTLE_SECS } else { 15 };
        if quiet >= settle && e.since.elapsed() >= Duration::from_secs(10) {
            ready.push(rel);
        }
    }
    if ready.is_empty() {
        return Ok(());
    }
    let _g = SORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    process(ctx, ready, active, true).map(|_| ())
}

/// One sorter at a time: the inbox sweep and the phone backup's `file_now` never move the same file.
static SORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// File files the phone backup just placed in the inbox, without waiting for them to settle (the
/// server wrote them itself and knows they are complete). Only when the sorter files uploads.
pub fn file_now(ctx: &Ctx, rels: &[String]) -> Result<usize> {
    if mode(ctx) != "active" || rels.is_empty() {
        return Ok(0);
    }
    let _g = SORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    process(ctx, rels.to_vec(), true, false)
}

/// Decide, pair Live Photo halves, move (when active) and log. `wait_live`: a lone half waits for
/// its partner (inbox uploads); the backup places both halves together, so it never waits.
fn process(ctx: &Ctx, ready: Vec<String>, active: bool, wait_live: bool) -> Result<usize> {
    let now = db::now();
    let done: std::collections::HashSet<String> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT path FROM sorter_log WHERE path=?1 AND (applied=1 OR ?2=0)")?;
        let mut s = std::collections::HashSet::new();
        for r in &ready {
            if q.exists(params![r, active as i64])? {
                s.insert(r.clone());
            }
        }
        Ok(s)
    })?;
    let batch = crate::fileops::new_batch();
    // decide everything first, so Live Photo halves can be paired
    let mut decisions: Vec<(Decision, Meta)> = Vec::new();
    for rel in ready.into_iter().filter(|r| !done.contains(r)) {
        match decide(ctx, &rel) {
            Ok((d, m, _)) => decisions.push((d, m)),
            Err(e) => warn!("sorter: {rel}: {e:#}"),
        }
    }
    let mut by_live: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, (_, m)) in decisions.iter().enumerate() {
        if let Some(cid) = &m.content_id {
            by_live.entry(cid.clone()).or_default().push(i);
        }
    }
    let mut skip = std::collections::HashSet::new();
    for (cid, idx) in &by_live {
        if idx.len() == 1 {
            // the other half may still be uploading: wait up to 10 minutes for it
            let (d, _) = &decisions[idx[0]];
            let age = library::stat(&ctx.library.join(&d.path)).map(|s| now - s.mtime_ns / 1_000_000_000).unwrap_or(0);
            if age < LIVE_WAIT_SECS && active && wait_live {
                skip.insert(idx[0]);
            }
        } else {
            // both halves go where the photo goes
            let photo = idx.iter().copied().find(|&i| !decisions[i].1.is_video()).unwrap_or(idx[0]);
            let (dest, cat) = (decisions[photo].0.dest.clone(), decisions[photo].0.category.clone());
            for &i in idx {
                decisions[i].0.dest = dest.clone();
                decisions[i].0.category = cat.clone();
                decisions[i].0.reason = format!("{} (Live Photo {})", decisions[i].0.reason, &cid[..8.min(cid.len())]);
            }
        }
    }
    let mut moved = 0;
    for (i, (d, _)) in decisions.iter().enumerate() {
        if skip.contains(&i) {
            continue;
        }
        let mut final_path = None;
        if active {
            match place(ctx, d, &batch) {
                Ok(p) => {
                    final_path = Some(p);
                    moved += 1;
                }
                Err(e) => {
                    warn!("sorter: moving {}: {e:#}", d.path);
                    continue;
                }
            }
        }
        ctx.db.write(|c| {
            c.execute(
                "INSERT INTO sorter_log(path, category, reason, dest, final_path, applied, batch, at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![d.path, d.category, d.reason, d.dest, final_path, active as i64, batch, db::now()],
            )?;
            Ok(())
        })?;
    }
    if active && moved > 0 {
        info!("sorter: filed {moved} new file(s)");
        ctx.bump();
    }
    Ok(moved)
}

/// Move one inbox file to its destination (a free name, never overwriting), logged for undo.
fn place(ctx: &Ctx, d: &Decision, batch: &str) -> Result<String> {
    let folder = if d.category == "duplicate" { format!("Duplicates/{INBOX}") } else { d.dest.clone() };
    let dir: PathBuf = ctx.library.join(&folder);
    std::fs::create_dir_all(&dir)?;
    let name = library::name_of(&d.path);
    let target = library::free_name(&dir, name);
    let rel = target.strip_prefix(&ctx.library).unwrap().to_string_lossy().to_string();
    ctx.expect(&d.path);
    library::rename_noreplace(&ctx.library.join(&d.path), &target)?;
    ctx.db.write(|c| {
        c.execute(
            "INSERT INTO file_op(batch, kind, src, dst, state, detail, created_at, updated_at) VALUES(?1,'sort',?2,?3,'done',?4,?5,?5)",
            params![batch, d.path, rel, serde_json::json!({"category": d.category, "reason": d.reason}).to_string(), db::now()],
        )?;
        Ok(())
    })?;
    Ok(rel)
}

/// Shadow-mode check: for files the old service already filed, does our decision agree?
pub fn shadow_agreement(ctx: &Ctx) -> Result<serde_json::Value> {
    ctx.db.read(|c| {
        let mut q = c.prepare("SELECT path, dest, category FROM sorter_log WHERE applied=0 ORDER BY at DESC LIMIT 500")?;
        let rows: Vec<(String, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        let mut checked = 0;
        let mut agree = 0;
        let mut diffs = Vec::new();
        let mut f = c.prepare("SELECT folder FROM file WHERE rel_path LIKE '%/' || ?1 AND role='main' LIMIT 1")?;
        for (path, dest, cat) in rows {
            let name = library::name_of(&path).to_string();
            if let Some(actual) = f.query_row([&name], |r| r.get::<_, String>(0)).optional()? {
                checked += 1;
                let ok = actual == dest || (cat == "duplicate" && actual.starts_with("Duplicates"));
                if ok {
                    agree += 1;
                } else if diffs.len() < 20 {
                    diffs.push(serde_json::json!({"file": name, "ours": dest, "theirs": actual}));
                }
            }
        }
        Ok(serde_json::json!({"checked": checked, "agree": agree, "differences": diffs}))
    })
}

/// The review queue (photos in To review) with what the model thinks of each one, for the Desk's
/// one-by-one review: likelihoods of photo / meme / screenshot / document (summing to 1) and a
/// suggested category (rules first, as for new uploads).
pub fn review_items(ctx: &Ctx) -> Result<(Vec<serde_json::Value>, bool)> {
    let rows: Vec<(i64, String, String, Option<i64>, i64, i64, Option<i64>, i64, Option<String>, Option<String>, Option<Vec<u8>>, i64)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, f.rel_path, a.kind, a.thumb_key, coalesce(a.width,0), coalesce(a.height,0), a.duration_ms, a.taken_at, a.make, a.mime,
                    (SELECT vec FROM embedding e WHERE e.asset_id=a.id AND e.model=?1), f.size
             FROM file f JOIN asset a ON a.id=f.asset_id
             WHERE f.folder='To review' AND f.role='main' AND a.status='present' AND a.hidden_part=0
             ORDER BY a.taken_at DESC LIMIT 2000",
        )?;
        let v = q.query_map([crate::ml::MODEL], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    // the learned probe when trained; otherwise the prompts, never waited for here: without them yet,
    // the queue comes back at once and the page asks again for the scores a moment later
    let probe = crate::learn::sorter_probe();
    let p = PROMPTS.get();
    if p.is_none() && probe.is_none() {
        warm_prompts();
    }
    let (temp, _) = params_();
    let mut out = Vec::with_capacity(rows.len());
    for (id, rel, kind, key, w, h, dur, taken, make, mime, vec, size) in rows {
        let name = library::name_of(&rel).to_string();
        let m = Meta { mime: mime.clone().unwrap_or_default(), make: make.clone(), ..Default::default() };
        let mut confident = false;
        let scores: Option<[f32; 4]> = match (&vec, p) {
            (Some(v), _) if v.len() == crate::ml::DIM * 2 && probe.is_some() => {
                let pr = probe.as_ref().unwrap();
                let s = pr.predict(&crate::ml::f16_to_f32(v));
                let best = (0..4).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
                confident = s[best] >= pr.thresholds[best];
                Some([s[0], s[1], s[2], s[3]])
            }
            (Some(v), Some(p)) if v.len() == crate::ml::DIM * 2 => {
                let v = crate::ml::f16_to_f32(v);
                let s1 = softmax_classes(&v, &p.stage1, temp, 4);
                let s2 = softmax_classes(&v, &p.stage2, temp, 4);
                let rest: f32 = s2[1..4].iter().sum::<f32>().max(1e-6);
                let other = 1.0 - s1[0];
                Some([s1[0], other * s2[1] / rest, other * s2[2] / rest, other * s2[3] / rest])
            }
            _ => None,
        };
        let (suggest, why) = match rule(&name, &m) {
            (Some(c), why) => (c, why),
            (None, why) => match scores {
                Some(s) => {
                    let best = (0..4).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
                    (["received", "meme", "screenshot", "document"][best], why)
                }
                None => ("received", format!("{why}; not analysed yet")),
            },
        };
        out.push(serde_json::json!({
            "id": id, "name": name, "kind": kind, "key": key.map(crate::thumbs::key_hex), "w": w, "h": h,
            "duration_ms": dur, "taken_at": taken, "make": make, "size": size,
            "scores": scores, "suggest": suggest, "why": why, "confident": confident,
        }));
    }
    Ok((out, p.is_none() && probe.is_none() && crate::ml::ml_available()))
}

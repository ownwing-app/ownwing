//! Smart search and faces: talks to the photos-ml service (OpenVINO on the iGPU), stores what it
//! returns, keeps every embedding in RAM for instant search, and groups faces into people.
use crate::db;
use crate::scan::Ctx;
use crate::thumbs;
use anyhow::{Context, Result, anyhow};
use base64::Engine;
use rayon::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tracing::{info, warn};

pub const MODEL: &str = "siglip2-so400m-patch16-384";
pub const DIM: usize = 1152;

fn ml_url() -> Option<String> {
    std::env::var("PHOTOS_ML_URL").ok().filter(|u| !u.is_empty())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .into()
}

fn b64(s: &str) -> Result<Vec<u8>> {
    Ok(base64::engine::general_purpose::STANDARD.decode(s)?)
}

pub fn f16_to_f32(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|c| half::f16::from_le_bytes([c[0], c[1]]).to_f32()).collect()
}

/// All image embeddings, row-major, for brute-force cosine search (11k x 1152 f32 = 50 MB).
#[derive(Default)]
pub struct Index {
    pub ids: Vec<i64>,
    pub vecs: Vec<f32>,
}

pub type SharedIndex = Arc<RwLock<Index>>;

pub fn load_index(ctx: &Ctx) -> Result<Index> {
    ctx.db.read(|c| {
        let mut q = c.prepare("SELECT e.asset_id, e.vec FROM embedding e JOIN asset a ON a.id=e.asset_id WHERE e.model=?1 AND a.status='present'")?;
        let mut idx = Index::default();
        let mut rows = q.query([MODEL])?;
        while let Some(r) = rows.next()? {
            let v: Vec<u8> = r.get(1)?;
            if v.len() != DIM * 2 {
                continue;
            }
            idx.ids.push(r.get(0)?);
            idx.vecs.extend(f16_to_f32(&v));
        }
        Ok(idx)
    })
}

/// Top matches for a query vector: (asset id, score), best first.
pub fn search(index: &Index, q: &[f32], limit: usize) -> Vec<(i64, f32)> {
    let n = index.ids.len();
    let mut scores: Vec<(i64, f32)> = (0..n)
        .into_par_iter()
        .map(|i| {
            let v = &index.vecs[i * DIM..(i + 1) * DIM];
            let mut s = 0f32;
            for k in 0..DIM {
                s += v[k] * q[k];
            }
            (index.ids[i], s)
        })
        .collect();
    let k = limit.min(n);
    if k == 0 {
        return vec![];
    }
    scores.select_nth_unstable_by(k - 1, |a, b| b.1.total_cmp(&a.1));
    scores.truncate(k);
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores
}

#[derive(Deserialize)]
struct TextResp {
    vector: String,
    lang: String,
    translated: Option<String>,
}

#[derive(Clone)]
pub struct Query {
    pub vector: Vec<f32>,
    pub lang: String,
    pub translated: Option<String>,
}

/// The last 512 query vectors: a repeated search, a change of order or a page reload skips the
/// round trip to photos-ml (and its translation) entirely.
static QUERY_CACHE: std::sync::Mutex<Option<(HashMap<String, Query>, std::collections::VecDeque<String>)>> = std::sync::Mutex::new(None);

pub fn embed_text(text: &str) -> Result<Query> {
    let key = text.trim().to_lowercase();
    if let Some(q) = QUERY_CACHE.lock().unwrap().as_ref().and_then(|(m, _)| m.get(&key).cloned()) {
        return Ok(q);
    }
    let url = ml_url().ok_or_else(|| anyhow!("smart search is not set up (PHOTOS_ML_URL)"))?;
    let r: TextResp = agent().post(&format!("{url}/embed/text")).send_json(serde_json::json!({ "text": text }))?.body_mut().read_json()?;
    let q = Query { vector: f16_to_f32(&b64(&r.vector)?), lang: r.lang, translated: r.translated };
    let mut g = QUERY_CACHE.lock().unwrap();
    let (m, order) = g.get_or_insert_with(Default::default);
    if m.insert(key.clone(), q.clone()).is_none() {
        order.push_back(key);
        while order.len() > 512 {
            if let Some(old) = order.pop_front() {
                m.remove(&old);
            }
        }
    }
    Ok(q)
}

/// English text as-is (no language detection or translation): for the sorter's prompts.
pub fn embed_text_en(text: &str) -> Result<Vec<f32>> {
    let url = ml_url().ok_or_else(|| anyhow!("photos-ml is not configured"))?;
    let r: TextResp = agent().post(&format!("{url}/embed/text")).send_json(serde_json::json!({ "text": text, "lang": "en" }))?.body_mut().read_json()?;
    Ok(f16_to_f32(&b64(&r.vector)?))
}

/// Embed one image under /data (a temporary thumbnail the sorter wrote).
pub fn embed_image_path(rel: &str) -> Result<Vec<f32>> {
    let url = ml_url().ok_or_else(|| anyhow!("photos-ml is not configured"))?;
    #[derive(Deserialize)]
    struct R {
        vectors: Vec<Option<String>>,
    }
    let r: R = agent().post(&format!("{url}/embed/images")).send_json(serde_json::json!({ "paths": [ml_path(rel)] }))?.body_mut().read_json()?;
    let v = r.vectors.into_iter().next().flatten().ok_or_else(|| anyhow!("the image could not be read"))?;
    Ok(f16_to_f32(&b64(&v)?))
}

fn thumb_rel(key: i64, size: &str) -> String {
    let k = thumbs::key_hex(key);
    let ext = if size == "p" { "jpg" } else { "webp" };
    ml_path(&format!("thumbs/{}/{}/{k}-{size}.{ext}", &k[..2], &k[2..4]))
}

/// A path under this library's data folder, as photos-ml sees it under its own /data: a person's
/// library behind the gateway keeps its data in a subfolder there (`PHOTOS_ML_PREFIX`, ADR 0006).
pub fn ml_path(rel: &str) -> String {
    match std::env::var("PHOTOS_ML_PREFIX").ok().map(|p| p.trim_matches('/').to_string()).filter(|p| !p.is_empty()) {
        Some(p) => format!("{p}/{rel}"),
        None => rel.to_string(),
    }
}

/// The version of each analysis stage: raise one to have that stage (only) run again everywhere.
pub const EMBED_V: i64 = 1;
pub const FACES_V: i64 = 1;
pub const OCR_V: i64 = 2; // 2: where each line and word sits, for selecting text on the photo
pub const CAPTION_V: i64 = 1;

/// Descriptions are the heaviest stage: the existing library gets them only at night (or when forced);
/// new photos at once.
fn caption_backfill_allowed() -> bool {
    if std::env::var("PHOTOS_BACKFILL").is_ok_and(|v| v == "1") {
        return true;
    }
    let t = db::now() + crate::dates::local_offset_secs(db::now());
    (1..7).contains(&((t % 86400) / 3600))
}

/// The extra shots of a burst need no description of their own: only each group's best is described.
fn gate_captions(ctx: &Ctx, index: &SharedIndex) -> Result<usize> {
    let groups = crate::dupes::groups(ctx, index)?;
    let extras: Vec<i64> = groups["groups"].as_array().into_iter().flatten()
        .flat_map(|g| g["photos"].as_array().into_iter().flatten().skip(1).filter_map(|p| p["id"].as_i64()))
        .collect();
    if extras.is_empty() {
        return Ok(0);
    }
    let now = db::now();
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        let mut n = 0;
        for id in &extras {
            n += tx.execute(
                "INSERT INTO analysis(asset_id, stage, version, ok, at) SELECT ?1, 'caption', ?2, 2, ?3
                 WHERE NOT EXISTS (SELECT 1 FROM analysis WHERE asset_id=?1 AND stage='caption' AND version>=?2)",
                params![id, CAPTION_V, now],
            )?;
        }
        tx.commit()?;
        Ok(n)
    })
}

const TEXTY: &[&str] = &["a photo of a document or a receipt", "a sign or a poster with writing on it", "a screen showing text", "a page of printed text",
    "a handwritten note", "an ID card or a passport", "a credit card or a bank card", "a menu or a price list", "a whiteboard with writing"];
const PLAIN: &[&str] = &["a photo of people", "a selfie", "a landscape or a city street", "a photo of food", "a photo of a room", "a photo of an animal",
    "a photo of the sky or the sea", "a photo of a car", "a night photo of lights"];
const CARDS: &[&str] = &["an ID card or a passport", "a credit card or a bank card", "a driver's licence"];
const OTHER_DOCS: &[&str] = &["a receipt or an invoice", "a printed form with text", "a page of a book", "handwritten notes on paper", "a screenshot of a phone screen", "a poster"];

struct Gate {
    texty: Vec<Vec<f32>>,
    plain: Vec<Vec<f32>>,
    cards: Vec<Vec<f32>>,
    docs: Vec<Vec<f32>>,
}
static GATE: std::sync::OnceLock<Gate> = std::sync::OnceLock::new();

fn gate() -> Result<&'static Gate> {
    if let Some(g) = GATE.get() {
        return Ok(g);
    }
    let emb = |set: &[&str]| set.iter().map(|t| embed_text_en(t)).collect::<Result<Vec<_>>>();
    let _ = GATE.set(Gate { texty: emb(TEXTY)?, plain: emb(PLAIN)?, cards: emb(CARDS)?, docs: emb(OTHER_DOCS)? });
    Ok(GATE.get().unwrap())
}

fn best(v: &[f32], set: &[Vec<f32>]) -> f32 {
    set.iter().map(|p| dot(v, p)).fold(f32::MIN, f32::max)
}

/// Whether a picture is worth reading for text: the learned sorter calls it something other than a
/// plain photo, or the image model finds it closer to text (signs, screens, papers) than to scenes.
fn worth_reading(v: &[f32], g: &Gate) -> bool {
    if let Some(p) = crate::learn::sorter_probe() {
        if p.predict(v)[0] < 0.7 {
            return true;
        }
    }
    best(v, &g.texty) > best(v, &g.plain)
}

/// Whether the image model sees an ID card, a passport or a bank card rather than another paper.
pub fn card_like(v: &[f32]) -> bool {
    GATE.get().is_some_and(|g| best(v, &g.cards) > best(v, &g.docs) + 0.01)
}

/// How many photos the OCR gate would read, without writing anything: (graphics, other photos read, skipped).
pub fn gate_stats(ctx: &Ctx, index: &SharedIndex) -> Result<(usize, usize, usize)> {
    let rows: Vec<(i64, bool)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main'
                     AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%'))
             FROM asset a WHERE a.status='present' AND a.hidden_part=0 AND a.kind IN ('photo','live')",
        )?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let g = gate()?;
    let ix = index.read().unwrap();
    let pos: HashMap<i64, usize> = ix.ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let (mut graphic, mut read, mut skip) = (0, 0, 0);
    for (id, gr) in rows {
        if gr {
            graphic += 1;
        } else if pos.get(&id).is_some_and(|&i| worth_reading(&ix.vecs[i * DIM..(i + 1) * DIM], g)) {
            read += 1;
        } else {
            skip += 1;
        }
    }
    Ok((graphic, read, skip))
}

/// Before each batch: photos with an embedding but no OCR decision yet are either kept for reading
/// or marked as not worth it (ok = 2), so the model only reads what likely holds text.
fn gate_ocr(ctx: &Ctx, index: &SharedIndex) -> Result<usize> {
    let todo: Vec<i64> = ctx.db.read(|c| {
        let mut q = c.prepare_cached(
            "SELECT a.id FROM asset a WHERE a.status='present' AND a.hidden_part=0 AND a.kind IN ('photo','live')
               AND NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='ocr' AND x.version>=?1)
               AND EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='embed' AND x.ok=1)
               AND NOT EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main'
                               AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%'))
             LIMIT 20000",
        )?;
        let v = q.query_map([OCR_V], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    if todo.is_empty() {
        return Ok(0);
    }
    let g = gate()?;
    let skip: Vec<i64> = {
        let ix = index.read().unwrap();
        let pos: HashMap<i64, usize> = ix.ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        todo.iter().copied().filter(|id| pos.get(id).is_some_and(|&i| !worth_reading(&ix.vecs[i * DIM..(i + 1) * DIM], g))).collect()
    };
    let now = db::now();
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for id in &skip {
            tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'ocr',?2,2,?3)", params![id, OCR_V, now])?;
        }
        tx.commit()?;
        Ok(())
    })?;
    Ok(skip.len())
}

/// Whether the existing library may be worked through now: at night (01:00 to 07:00) or while the
/// NAS is quiet (1-minute load under 2). New photos (added in the last two days) never wait.
pub fn backfill_allowed() -> bool {
    if std::env::var("PHOTOS_BACKFILL").is_ok_and(|v| v == "1") {
        return true; // forced (tests, or the owner wants the whole library done now)
    }
    let t = db::now() + crate::dates::local_offset_secs(db::now());
    let hour = (t % 86400) / 3600;
    let load = std::fs::read_to_string("/proc/loadavg").ok().and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok())).unwrap_or(0.0);
    (1..7).contains(&hour) || load < 2.0
}

/// One pass over the photos that still need a stage: each photo is decoded once by photos-ml and
/// every stage it needs runs on that decode. Stages are gated on what we already know, so no model
/// runs where it cannot pay off (faces: real photos only, never screenshots, memes or documents).
/// Returns (photos done, photos scanned for faces).
pub fn run_analyze(ctx: &Ctx, index: &SharedIndex) -> Result<(usize, usize)> {
    let Some(url) = ml_url() else { return Ok((0, 0)) };
    let (mut done, mut faced) = (0, 0);
    loop {
        let recent_only = !backfill_allowed();
        let since = if recent_only { db::now() - 2 * 86400 } else { 0 };
        if let Err(e) = gate_ocr(ctx, index) {
            warn!("ocr gate: {e:#}");
        }
        if let Err(e) = gate_captions(ctx, index) {
            warn!("caption gate: {e:#}");
        }
        let caption_since = if caption_backfill_allowed() { 0 } else { db::now() - 2 * 86400 };
        struct Want {
            id: i64,
            key: i64,
            embed: bool,
            faces: bool,
            ocr: bool,
            caption: bool,
        }
        let batch: Vec<Want> = ctx.db.read(|c| {
            let mut q = c.prepare_cached(
                "SELECT id, thumb_key, need_embed, need_faces AND NOT graphic, need_ocr AND (graphic OR embedded),
                        need_caption AND NOT graphic AND embedded AND created_at >= ?6 FROM (
                   SELECT a.id, a.thumb_key, a.taken_at, a.created_at,
                     EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main'
                             AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%')) AS graphic,
                     EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='embed' AND x.ok=1) AS embedded,
                     NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='embed' AND x.version>=?1) AS need_embed,
                     (a.kind IN ('photo','live')
                       AND NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='faces' AND x.version>=?2)) AS need_faces,
                     (a.kind IN ('photo','live')
                       AND (NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='ocr' AND x.version>=?4)
                            -- edited or turned since it was read: the lines no longer sit where they were
                            OR EXISTS (SELECT 1 FROM ocr o WHERE o.asset_id=a.id AND o.thumb_key IS NOT a.thumb_key))) AS need_ocr,
                     (a.kind IN ('photo','live')
                       AND NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='caption' AND x.version>=?5)) AS need_caption
                   FROM asset a WHERE a.status='present' AND a.thumbs_ok=1 AND a.hidden_part=0 AND a.created_at >= ?3)
                 WHERE need_embed OR (need_faces AND NOT graphic) OR (need_ocr AND (graphic OR embedded))
                    OR (need_caption AND NOT graphic AND embedded AND created_at >= ?6)
                 ORDER BY taken_at DESC LIMIT 32",
            )?;
            let v = q.query_map(params![EMBED_V, FACES_V, since, OCR_V, CAPTION_V, caption_since], |r| Ok(Want { id: r.get(0)?, key: r.get(1)?, embed: r.get(2)?, faces: r.get(3)?, ocr: r.get(4)?, caption: r.get(5)? }))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })?;
        if batch.is_empty() {
            break;
        }
        // faces need the large preview; an embedding alone reads the smaller, cheaper 'l' thumbnail
        let items: Vec<serde_json::Value> = batch.iter().map(|w| {
            let mut stages = vec![];
            if w.embed {
                stages.push("embed");
            }
            if w.faces {
                stages.push("faces");
            }
            if w.ocr {
                stages.push("ocr");
            }
            if w.caption {
                stages.push("caption");
            }
            // faces and text need the large preview; an embedding alone reads the cheaper 'l' thumbnail
            serde_json::json!({ "path": thumb_rel(w.key, if w.faces || w.ocr || w.caption { "p" } else { "l" }), "stages": stages })
        }).collect();
        #[derive(Deserialize)]
        struct Face {
            #[serde(rename = "box")]
            bx: [f64; 4],
            score: f64,
            vector: String,
        }
        #[derive(Deserialize)]
        struct Line {
            text: String,
            lang: String,
            conf: f64,
            #[serde(default)]
            q: Vec<f32>,
            #[serde(default)]
            w: Vec<[f32; 2]>,
        }
        #[derive(Deserialize, Default)]
        struct Out {
            embed: Option<String>,
            faces: Option<Vec<Face>>,
            ocr: Option<Vec<Line>>,
            caption: Option<String>,
        }
        #[derive(Deserialize)]
        struct R {
            results: Vec<Out>,
        }
        let r: R = agent().post(&format!("{url}/analyze")).send_json(serde_json::json!({ "items": items }))
            .context("photos-ml /analyze")?.body_mut().read_json()?;
        let mut new_ids = Vec::new();
        let mut new_vecs = Vec::new();
        let now = db::now();
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (w, out) in batch.iter().zip(r.results.iter()) {
                if w.embed {
                    let ok = match &out.embed {
                        Some(v) => {
                            let bytes = b64(v)?;
                            tx.execute("INSERT OR REPLACE INTO embedding(asset_id, model, vec) VALUES(?1,?2,?3)", params![w.id, MODEL, bytes])?;
                            new_ids.push(w.id);
                            new_vecs.extend(f16_to_f32(&bytes));
                            1
                        }
                        None => 0,
                    };
                    tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'embed',?2,?3,?4)", params![w.id, EMBED_V, ok, now])?;
                }
                if w.faces {
                    if let Some(faces) = &out.faces {
                        tx.execute("DELETE FROM face WHERE asset_id=?1 AND assigned_by='auto'", [w.id])?;
                        for f in faces {
                            tx.execute(
                                "INSERT INTO face(asset_id, x, y, w, h, score, embedding) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                                params![w.id, f.bx[0], f.bx[1], f.bx[2], f.bx[3], f.score, b64(&f.vector)?],
                            )?;
                        }
                    }
                    tx.execute("UPDATE asset SET faces_ok=1 WHERE id=?1", [w.id])?;
                    tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'faces',?2,?3,?4)",
                        params![w.id, FACES_V, out.faces.is_some() as i64, now])?;
                }
                if w.ocr {
                    if let Some(lines) = &out.ocr {
                        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                        if text.trim().is_empty() {
                            tx.execute("DELETE FROM ocr WHERE asset_id=?1", [w.id])?;
                        } else {
                            let mut langs: Vec<&str> = lines.iter().map(|l| l.lang.as_str()).collect();
                            langs.sort();
                            langs.dedup();
                            let conf = lines.iter().map(|l| l.conf).sum::<f64>() / lines.len().max(1) as f64;
                            // where each line sits, for selecting text on the photo (see /api/asset/{id}/lines)
                            let boxes: Vec<serde_json::Value> = lines.iter().filter(|l| l.q.len() == 8).map(|l| {
                                let mut o = serde_json::json!({"t": l.text, "q": l.q});
                                if !l.w.is_empty() {
                                    o["w"] = serde_json::json!(l.w);
                                }
                                if l.lang == "arabic" {
                                    o["r"] = serde_json::json!(1);
                                }
                                o
                            }).collect();
                            tx.execute("INSERT OR REPLACE INTO ocr(asset_id, text, langs, conf, lines, thumb_key) VALUES(?1,?2,?3,?4,?5,?6)",
                                params![w.id, text, langs.join(","), conf, serde_json::to_string(&boxes)?, w.key])?;
                        }
                        crate::scan::fts_update(&tx, w.id)?;
                        private_check(&tx, w.id, &text, vec_from_db(&tx, w.id)?.as_deref())?;
                    }
                    tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'ocr',?2,?3,?4)",
                        params![w.id, OCR_V, out.ocr.is_some() as i64, now])?;
                }
                if w.caption {
                    if let Some(text) = out.caption.as_deref().filter(|t| !t.trim().is_empty()) {
                        tx.execute("INSERT OR REPLACE INTO caption(asset_id, text, model) VALUES(?1,?2,'florence-2-base')", params![w.id, text])?;
                        crate::scan::fts_update(&tx, w.id)?;
                    }
                    tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'caption',?2,?3,?4)",
                        params![w.id, CAPTION_V, out.caption.is_some() as i64, now])?;
                }
            }
            tx.commit()?;
            Ok(())
        })?;
        // a photo embedded again (a new model version) replaces its old row in the index
        if !new_ids.is_empty() {
            let mut ix = index.write().unwrap();
            let fresh: std::collections::HashSet<i64> = new_ids.iter().copied().collect();
            if ix.ids.iter().any(|id| fresh.contains(id)) {
                let (mut ids, mut vecs) = (Vec::with_capacity(ix.ids.len()), Vec::with_capacity(ix.vecs.len()));
                for (i, id) in ix.ids.iter().enumerate() {
                    if !fresh.contains(id) {
                        ids.push(*id);
                        vecs.extend_from_slice(&ix.vecs[i * DIM..(i + 1) * DIM]);
                    }
                }
                ix.ids = ids;
                ix.vecs = vecs;
            }
            ix.ids.extend(new_ids);
            ix.vecs.extend(new_vecs);
        }
        done += batch.len();
        faced += batch.iter().filter(|w| w.faces).count();
        if done % 320 < 32 {
            info!("analysis: {done} photos done ({faced} scanned for faces)");
        }
    }
    Ok((done, faced))
}

fn vec_from_db(c: &rusqlite::Connection, id: i64) -> Result<Option<Vec<f32>>> {
    let v: Option<Vec<u8>> = c.query_row("SELECT vec FROM embedding WHERE asset_id=?1 AND model=?2", params![id, MODEL], |r| r.get(0)).optional()?;
    Ok(v.filter(|b| b.len() == DIM * 2).map(|b| f16_to_f32(&b)))
}

/// Mark a photo private when its text (and what the image model sees) says it is an ID document or
/// a card. Only Photos' own earlier decisions can change: an owner's choice stays.
fn private_check(c: &rusqlite::Connection, id: i64, text: &str, v: Option<&[f32]>) -> Result<()> {
    let card = v.is_some_and(card_like);
    if let Some(why) = crate::private::reason(text, card) {
        c.execute(
            "UPDATE asset SET private=1, private_by='auto', private_reason=?2 WHERE id=?1 AND (private_by IS NULL OR private_by='auto')",
            params![id, why],
        )?;
    }
    Ok(())
}

fn f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

const ASSIGN_SIM: f32 = 0.55; // join an existing person
const CLUSTER_SIM: f32 = 0.5; // neighbours when forming new people (ArcFace cosine)
const MIN_FACES: usize = 3;

/// Assign new faces to people: first to the nearest existing person, then form new people from
/// dense groups of the rest (DBSCAN with min 3 faces). Faces the owner moved by hand stay put.
pub fn cluster(ctx: &Ctx) -> Result<(usize, usize)> {
    struct F {
        id: i64,
        person: Option<i64>,
        v: Vec<f32>,
        good: bool,
    }
    let faces: Vec<F> = ctx.db.read(|c| {
        // faces the owner placed (or unassigned) by hand are never moved again
        let mut q = c.prepare("SELECT f.id, f.person_id, f.embedding, f.score, f.w, f.h FROM face f JOIN asset a ON a.id=f.asset_id WHERE a.status='present' AND (f.assigned_by='auto' OR f.person_id IS NOT NULL)")?;
        let v = q.query_map([], |r| {
            let w: f64 = r.get(4)?;
            let h: f64 = r.get(5)?;
            let score: f64 = r.get(3)?;
            Ok(F { id: r.get(0)?, person: r.get(1)?, v: f32s(&r.get::<_, Vec<u8>>(2)?), good: score >= 0.65 && w.min(h) >= 0.04 })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    // person centroids
    let mut sums: HashMap<i64, (Vec<f32>, usize)> = HashMap::new();
    for f in faces.iter().filter(|f| f.person.is_some()) {
        let e = sums.entry(f.person.unwrap()).or_insert_with(|| (vec![0.0; f.v.len()], 0));
        for (a, b) in e.0.iter_mut().zip(&f.v) {
            *a += b;
        }
        e.1 += 1;
    }
    let centroids: Vec<(i64, Vec<f32>)> = sums
        .into_iter()
        .map(|(p, (mut v, _))| {
            let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
            v.iter_mut().for_each(|x| *x /= n);
            (p, v)
        })
        .collect();
    let unassigned: Vec<&F> = faces.iter().filter(|f| f.person.is_none()).collect(); // only 'auto' ones reach here
    let joins: Vec<(i64, i64)> = unassigned
        .par_iter()
        .filter_map(|f| {
            centroids.iter().map(|(p, c)| (*p, dot(&f.v, c))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, s)| *s >= ASSIGN_SIM).map(|(p, _)| (f.id, p))
        })
        .collect();
    let joined: std::collections::HashSet<i64> = joins.iter().map(|j| j.0).collect();
    // DBSCAN over the good, still-unassigned faces
    let rest: Vec<&F> = unassigned.iter().copied().filter(|f| f.good && !joined.contains(&f.id)).collect();
    let neigh: Vec<Vec<usize>> = (0..rest.len())
        .into_par_iter()
        .map(|i| (0..rest.len()).filter(|&j| j != i && dot(&rest[i].v, &rest[j].v) >= CLUSTER_SIM).collect())
        .collect();
    let mut label = vec![-1i64; rest.len()];
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    for i in 0..rest.len() {
        if label[i] != -1 || neigh[i].len() + 1 < MIN_FACES {
            continue;
        }
        let cid = clusters.len() as i64;
        let mut members = vec![i];
        label[i] = cid;
        let mut queue: Vec<usize> = neigh[i].clone();
        while let Some(j) = queue.pop() {
            if label[j] == -1 {
                label[j] = cid;
                members.push(j);
                if neigh[j].len() + 1 >= MIN_FACES {
                    queue.extend(neigh[j].iter().copied().filter(|&k| label[k] == -1));
                }
            }
        }
        clusters.push(members);
    }
    let new_people = clusters.len();
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for (fid, p) in &joins {
            tx.execute("UPDATE face SET person_id=?2 WHERE id=?1 AND person_id IS NULL", params![fid, p])?;
        }
        for members in &clusters {
            tx.execute("INSERT INTO person(created_at) VALUES(?1)", [db::now()])?;
            let pid = tx.last_insert_rowid();
            for &m in members {
                tx.execute("UPDATE face SET person_id=?2 WHERE id=?1", params![rest[m].id, pid])?;
            }
            tx.execute("UPDATE person SET cover_face_id=?2 WHERE id=?1", params![pid, rest[members[0]].id])?;
        }
        // people left without faces disappear (unless named: the owner may merge them later)
        tx.execute("DELETE FROM person WHERE name IS NULL AND id NOT IN (SELECT DISTINCT person_id FROM face WHERE person_id IS NOT NULL)", [])?;
        tx.commit()?;
        Ok(())
    })?;
    if !joins.is_empty() || new_people > 0 {
        info!("people: {} faces joined existing people, {} new people", joins.len(), new_people);
    }
    Ok((joins.len(), new_people))
}

/// Re-index people's names into full-text search after naming or merging.
pub fn refresh_person_fts(ctx: &Ctx, person: i64) -> Result<()> {
    let ids: Vec<i64> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT DISTINCT asset_id FROM face WHERE person_id=?1")?;
        let v = q.query_map([person], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for id in ids {
            crate::scan::fts_update(&tx, id)?;
        }
        tx.commit()?;
        Ok(())
    })
}

pub fn ml_available() -> bool {
    ml_url().is_some()
}

#[allow(dead_code)]
pub fn person_of_face(ctx: &Ctx, face: i64) -> Result<Option<i64>> {
    ctx.db.read(|c| Ok(c.query_row("SELECT person_id FROM face WHERE id=?1", [face], |r| r.get(0)).optional()?.flatten()))
}

pub fn warn_once(e: &anyhow::Error) {
    warn!("photos-ml: {e:#}");
}

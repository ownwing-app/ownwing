//! Small models learned from the owner's own library, on the image embeddings Photos already has.
//! No new inference: a multinomial logistic regression over the 1152-d SigLIP2 vectors, trained in
//! seconds on the CPU, stored in the catalogue (model_store) and kept in memory.
//!
//! The sorter's probe learns photo / meme / screenshot / document from the folders the owner has
//! already sorted (Camera and Photos without camera info are photos), with three times the weight
//! for files the owner filed by hand out of To review. A fifth of the library is held out to set,
//! per class, the confidence above which at least 97% of its answers are right
//! (docs/decisions/0005-learned-sorter.md).
use crate::db;
use crate::ml::{DIM, SharedIndex};
use crate::scan::Ctx;
use anyhow::{Result, anyhow};
use rayon::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use tracing::info;

/// Weights for C classes over DIM inputs plus a bias each, row-major (C x (DIM + 1)).
#[derive(Serialize, Deserialize, Clone)]
pub struct Probe {
    pub classes: Vec<String>,
    pub w: Vec<f32>,
    /// per class: the confidence from which answers are trusted without the owner looking
    pub thresholds: Vec<f32>,
}

impl Probe {
    /// Class probabilities for one embedding.
    pub fn predict(&self, v: &[f32]) -> Vec<f32> {
        let c = self.classes.len();
        let logits: Vec<f32> = (0..c).map(|k| logit(&self.w[k * (DIM + 1)..(k + 1) * (DIM + 1)], v)).collect();
        softmax(&logits)
    }
}

fn logit(w: &[f32], v: &[f32]) -> f32 {
    // inputs are scaled up: unit vectors have tiny components, which slows plain gradient descent
    let mut s = w[DIM];
    for k in 0..DIM {
        s += w[k] * v[k] * SCALE;
    }
    s
}
const SCALE: f32 = 20.0;

fn softmax(l: &[f32]) -> Vec<f32> {
    let m = l.iter().cloned().fold(f32::MIN, f32::max);
    let e: Vec<f32> = l.iter().map(|x| (x - m).exp()).collect();
    let s: f32 = e.iter().sum();
    e.into_iter().map(|x| x / s).collect()
}

/// Full-batch training with Adam and L2: x is n x DIM, y the class of each row, wt its weight.
fn fit(x: &[f32], y: &[usize], wt: &[f32], classes: usize, iters: usize) -> Vec<f32> {
    let n = y.len();
    let stride = DIM + 1;
    let mut w = vec![0f32; classes * stride];
    let (mut m, mut v) = (vec![0f32; w.len()], vec![0f32; w.len()]);
    let l2: f32 = std::env::var("PHOTOS_LEARN_L2").ok().and_then(|v| v.parse().ok()).unwrap_or(1e-2);
    let (lr, b1, b2, eps) = (0.02f32, 0.9f32, 0.999f32, 1e-8f32);
    let total: f32 = wt.iter().sum();
    for t in 1..=iters {
        // gradient of the weighted cross-entropy, summed over rows in parallel chunks
        let grad = (0..n)
            .into_par_iter()
            .fold(
                || vec![0f32; classes * stride],
                |mut g, i| {
                    let row = &x[i * DIM..(i + 1) * DIM];
                    let p = softmax(&(0..classes).map(|k| logit(&w[k * stride..(k + 1) * stride], row)).collect::<Vec<_>>());
                    for k in 0..classes {
                        let d = (p[k] - if y[i] == k { 1.0 } else { 0.0 }) * wt[i];
                        let gk = &mut g[k * stride..(k + 1) * stride];
                        for j in 0..DIM {
                            gk[j] += d * row[j] * SCALE;
                        }
                        gk[DIM] += d;
                    }
                    g
                },
            )
            .reduce(|| vec![0f32; classes * stride], |mut a, b| {
                a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
                a
            });
        for j in 0..w.len() {
            let g = grad[j] / total + if j % stride != DIM { l2 * w[j] } else { 0.0 };
            m[j] = b1 * m[j] + (1.0 - b1) * g;
            v[j] = b2 * v[j] + (1.0 - b2) * g * g;
            let mh = m[j] / (1.0 - b1.powi(t as i32));
            let vh = v[j] / (1.0 - b2.powi(t as i32));
            w[j] -= lr * mh / (vh.sqrt() + eps);
        }
    }
    w
}

pub const SORTER: &str = "sorter";
pub const SORTER_CLASSES: [&str; 4] = ["photo", "meme", "screenshot", "document"];
const TARGET_PRECISION: f32 = 0.97;

/// The class a top-level folder stands for, if it is one of the sorted categories.
fn class_of_folder(folder: &str) -> Option<usize> {
    let top = folder.split('/').next().unwrap_or("");
    match top {
        "Camera" | "Photos without camera info" => Some(0),
        "Memes & graphics" => Some(1),
        "Screenshots" => Some(2),
        "Documents & receipts" => Some(3),
        _ => None,
    }
}

static LOADED: RwLock<Option<Probe>> = RwLock::new(None);

/// The sorter's probe, when one has been trained.
pub fn sorter_probe() -> Option<Probe> {
    LOADED.read().unwrap().clone()
}

/// Load the stored probe at start (training happens in the background later).
pub fn load(ctx: &Ctx) -> Result<()> {
    let blob: Option<Vec<u8>> = ctx.db.read(|c| Ok(c.query_row("SELECT blob FROM model_store WHERE name=?1", [SORTER], |r| r.get(0)).optional()?))?;
    if let Some(b) = blob {
        let p: Probe = serde_json::from_slice(&b)?;
        *LOADED.write().unwrap() = Some(p);
    }
    Ok(())
}

/// What the last training measured (shown on the Desk).
pub fn sorter_metrics(ctx: &Ctx) -> Result<Option<Value>> {
    ctx.db.read(|c| {
        Ok(c.query_row("SELECT metrics, trained_at FROM model_store WHERE name=?1", [SORTER], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .optional()?
            .and_then(|(m, at)| serde_json::from_str::<Value>(&m).ok().map(|mut v| {
                v["trained_at"] = json!(at);
                v
            })))
    })
}

/// Train the sorter's probe on the sorted folders, measure it on a held-out fifth, set the
/// per-class thresholds there, then fit again on everything and store it.
pub fn train_sorter(ctx: &Ctx, index: &SharedIndex) -> Result<Value> {
    let t0 = std::time::Instant::now();
    let folders: HashMap<i64, String> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT a.id, f.folder FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.status='present' AND a.hidden_part=0")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<HashMap<_, _>, _>>()?;
        Ok(v)
    })?;
    // files the owner filed by hand out of To review count three times
    let by_hand: HashSet<i64> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT DISTINCT asset_id FROM file_op WHERE kind='move' AND state='done' AND src LIKE 'To review/%' AND asset_id IS NOT NULL")?;
        let v = q.query_map([], |r| r.get(0))?.collect::<Result<HashSet<_>, _>>()?;
        Ok(v)
    })?;
    let (mut x, mut y, mut wt, mut held) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    {
        let ix = index.read().unwrap();
        for (i, id) in ix.ids.iter().enumerate() {
            let Some(c) = folders.get(id).and_then(|f| class_of_folder(f)) else { continue };
            x.extend_from_slice(&ix.vecs[i * DIM..(i + 1) * DIM]);
            y.push(c);
            wt.push(if by_hand.contains(id) { 3.0 } else { 1.0 });
            // a fixed fifth of the library (by id) is never seen while measuring
            held.push(id.wrapping_mul(2654435761) % 5 == 0);
        }
    }
    let n = y.len();
    if n < 200 {
        return Err(anyhow!("not enough sorted photos to learn from yet ({n})"));
    }
    // balance the classes (square-root of inverse frequency, so the rare ones are heard without
    // drowning the photos)
    let mut count = [0f32; 4];
    y.iter().zip(&wt).for_each(|(c, w)| count[*c] += w);
    let cw: Vec<f32> = count.iter().map(|c| (n as f32 / 4.0 / c.max(1.0)).sqrt()).collect();
    let wt: Vec<f32> = y.iter().zip(&wt).map(|(c, w)| w * cw[*c]).collect();

    let pick = |keep: bool| -> (Vec<f32>, Vec<usize>, Vec<f32>) {
        let (mut xs, mut ys, mut ws) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            if held[i] != keep {
                continue;
            }
            xs.extend_from_slice(&x[i * DIM..(i + 1) * DIM]);
            ys.push(y[i]);
            ws.push(wt[i]);
        }
        (xs, ys, ws)
    };
    let (tx, ty, tw) = pick(false);
    let (hx, hy, _) = pick(true);
    let iters: usize = std::env::var("PHOTOS_LEARN_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(600);
    let w = fit(&tx, &ty, &tw, 4, iters);
    let trial = Probe { classes: SORTER_CLASSES.iter().map(|s| s.to_string()).collect(), w, thresholds: vec![0.0; 4] };
    let preds: Vec<(usize, f32)> = (0..hy.len())
        .into_par_iter()
        .map(|i| {
            let p = trial.predict(&hx[i * DIM..(i + 1) * DIM]);
            let best = (0..4).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap();
            (best, p[best])
        })
        .collect();
    let mut confusion = [[0usize; 4]; 4];
    let mut right = 0;
    for (i, (b, _)) in preds.iter().enumerate() {
        confusion[hy[i]][*b] += 1;
        right += (hy[i] == *b) as usize;
    }
    // per class: the lowest confidence at which its answers stay at least 97% right
    let mut thresholds = vec![1.01f32; 4];
    for k in 0..4 {
        let mut mine: Vec<(f32, bool)> = preds.iter().enumerate().filter(|(_, (b, _))| *b == k).map(|(i, (_, p))| (*p, hy[i] == k)).collect();
        mine.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (mut ok, mut seen) = (0usize, 0usize);
        for (p, good) in &mine {
            seen += 1;
            ok += *good as usize;
            if ok as f32 / seen as f32 >= TARGET_PRECISION {
                thresholds[k] = *p;
            }
        }
        // never below an even chance, even for a class the hold-out found easy
        thresholds[k] = thresholds[k].max(0.5);
    }
    let trusted: Vec<&(usize, f32)> = preds.iter().filter(|(b, p)| *p >= thresholds[*b]).collect();
    let trusted_right = preds.iter().enumerate().filter(|(i, (b, p))| *p >= thresholds[*b] && hy[*i] == *b).count();
    let metrics = json!({
        "photos": n,
        "by_hand": by_hand.len(),
        "held_out": hy.len(),
        "accuracy": right as f64 / hy.len().max(1) as f64,
        "trusted_share": trusted.len() as f64 / hy.len().max(1) as f64,
        "trusted_precision": trusted_right as f64 / trusted.len().max(1) as f64,
        "thresholds": thresholds,
        "confusion": confusion,
        "classes": SORTER_CLASSES,
    });
    // the stored probe learns from every sorted photo, with the thresholds measured above
    let w = fit(&x, &y, &wt, 4, iters);
    let probe = Probe { classes: trial.classes, w, thresholds };
    let blob = serde_json::to_vec(&probe)?;
    let m = metrics.to_string();
    ctx.db.write(|c| {
        c.execute(
            "INSERT INTO model_store(name, version, blob, metrics, trained_at) VALUES(?1, 1, ?2, ?3, ?4)
             ON CONFLICT(name) DO UPDATE SET version=version+1, blob=excluded.blob, metrics=excluded.metrics, trained_at=excluded.trained_at",
            params![SORTER, blob, m, db::now()],
        )?;
        Ok(())
    })?;
    *LOADED.write().unwrap() = Some(probe);
    info!(
        "sorter learned from {n} photos in {:.1}s: {:.1}% right on the held-out fifth, {:.0}% trusted at {:.1}% precision",
        t0.elapsed().as_secs_f32(),
        metrics["accuracy"].as_f64().unwrap_or(0.0) * 100.0,
        metrics["trusted_share"].as_f64().unwrap_or(0.0) * 100.0,
        metrics["trusted_precision"].as_f64().unwrap_or(0.0) * 100.0
    );
    Ok(metrics)
}

/// Train again in the background, at most one run at a time (after the owner files photos).
pub fn retrain_soon(ctx: &Ctx, index: &SharedIndex) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (ctx, index) = (ctx.clone(), index.clone());
    std::thread::spawn(move || {
        // let a burst of filing finish first
        std::thread::sleep(std::time::Duration::from_secs(20));
        if let Err(e) = train_sorter(&ctx, &index) {
            tracing::warn!("sorter training: {e:#}");
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

// ---------- the owner's taste, and each photo's score ----------

pub const TASTE: &str = "taste";
const MIN_EACH: usize = 20;

/// Train "would the owner keep this?" from what they did: favourites, photos in albums and shared
/// photos are kept; trashed and archived photos (and those trashed before, kept in taste_sample)
/// are not. Waits until there are at least 20 of each.
pub fn train_taste(ctx: &Ctx, index: &SharedIndex) -> Result<Option<Value>> {
    // trashed photos leave the catalogue after 30 days: their vector stays here as a "not kept"
    ctx.db.write(|c| {
        c.execute(
            "INSERT OR IGNORE INTO taste_sample(asset_id, vec, kept, at)
             SELECT a.id, e.vec, 0, ?2 FROM asset a JOIN embedding e ON e.asset_id=a.id AND e.model=?1 WHERE a.status='trashed'",
            params![crate::ml::MODEL, db::now()],
        )?;
        Ok(())
    })?;
    let (keep, drop): (HashSet<i64>, HashSet<i64>) = ctx.db.read(|c| {
        let ids = |sql: &str| -> rusqlite::Result<HashSet<i64>> {
            let mut q = c.prepare(sql)?;
            let v = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<HashSet<i64>>>();
            v
        };
        let mut keep = ids("SELECT id FROM asset WHERE status='present' AND favorite=1")?;
        keep.extend(ids("SELECT asset_id FROM album_asset")?);
        keep.extend(ids("SELECT aa.asset_id FROM share s JOIN album_asset aa ON aa.album_id=s.album_id")?);
        let mut q = c.prepare("SELECT asset_ids FROM share WHERE asset_ids IS NOT NULL")?;
        for list in q.query_map([], |r| r.get::<_, String>(0))?.flatten() {
            keep.extend(serde_json::from_str::<Vec<i64>>(&list).unwrap_or_default());
        }
        let drop = ids("SELECT id FROM asset WHERE status='present' AND archived=1")?;
        Ok((keep, drop))
    })?;
    let gone: Vec<Vec<f32>> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT vec FROM taste_sample WHERE kept=0")?;
        let v = q.query_map([], |r| r.get::<_, Vec<u8>>(0))?.flatten().filter(|b| b.len() == DIM * 2).map(|b| crate::ml::f16_to_f32(&b)).collect();
        Ok(v)
    })?;
    let (mut x, mut y, mut wt) = (Vec::new(), Vec::new(), Vec::new());
    {
        let ix = index.read().unwrap();
        for (i, id) in ix.ids.iter().enumerate() {
            let label = if keep.contains(id) { 1 } else if drop.contains(id) { 0 } else { continue };
            x.extend_from_slice(&ix.vecs[i * DIM..(i + 1) * DIM]);
            y.push(label);
            wt.push(1.0f32);
        }
    }
    for v in &gone {
        x.extend_from_slice(v);
        y.push(0);
        wt.push(1.0);
    }
    let (pos, neg) = (y.iter().filter(|c| **c == 1).count(), y.iter().filter(|c| **c == 0).count());
    if pos < MIN_EACH || neg < MIN_EACH {
        return Ok(None);
    }
    let cw = [(y.len() as f32 / 2.0 / neg as f32), (y.len() as f32 / 2.0 / pos as f32)];
    let wt: Vec<f32> = y.iter().zip(&wt).map(|(c, w)| w * cw[*c]).collect();
    let w = fit(&x, &y, &wt, 2, 400);
    let probe = Probe { classes: vec!["dropped".into(), "kept".into()], w, thresholds: vec![0.5, 0.5] };
    let metrics = json!({"kept": pos, "dropped": neg});
    ctx.db.write(|c| {
        c.execute(
            "INSERT INTO model_store(name, version, blob, metrics, trained_at) VALUES(?1, 1, ?2, ?3, ?4)
             ON CONFLICT(name) DO UPDATE SET version=version+1, blob=excluded.blob, metrics=excluded.metrics, trained_at=excluded.trained_at",
            params![TASTE, serde_json::to_vec(&probe)?, metrics.to_string(), db::now()],
        )?;
        Ok(())
    })?;
    info!("taste learned from {pos} kept and {neg} dropped photos");
    Ok(Some(metrics))
}

/// The zero-shot "is this a good photo" reading, for when the owner has not shown their taste yet:
/// closeness to a well-composed photo minus closeness to a careless snapshot.
static AESTHETIC: std::sync::OnceLock<(Vec<f32>, Vec<f32>)> = std::sync::OnceLock::new();

fn aesthetic_prompts() -> Result<&'static (Vec<f32>, Vec<f32>)> {
    if let Some(p) = AESTHETIC.get() {
        return Ok(p);
    }
    let good = crate::ml::embed_text_en("a beautiful, well-composed, sharp photograph")?;
    let bad = crate::ml::embed_text_en("a blurry, dark, badly framed accidental snapshot")?;
    let _ = AESTHETIC.set((good, bad));
    Ok(AESTHETIC.get().unwrap())
}

/// asset.score (0..1) for every photo: taste when learned, the zero-shot reading otherwise,
/// blended with sharpness and exposure. Used for memory covers, the Home backdrop and best shots.
pub fn update_scores(ctx: &Ctx, index: &SharedIndex) -> Result<usize> {
    let taste: Option<Probe> = ctx.db.read(|c| {
        Ok(c.query_row("SELECT blob FROM model_store WHERE name=?1", [TASTE], |r| r.get::<_, Vec<u8>>(0)).optional()?.and_then(|b| serde_json::from_slice(&b).ok()))
    })?;
    let prompts = if crate::ml::ml_available() { aesthetic_prompts().ok() } else { None };
    let quality: HashMap<i64, (f32, f32)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT asset_id, sharp, exposure FROM quality")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.collect::<Result<HashMap<_, _>, _>>()?;
        Ok(v)
    })?;
    let scores: Vec<(i64, f32)> = {
        let ix = index.read().unwrap();
        (0..ix.ids.len())
            .into_par_iter()
            .map(|i| {
                let v = &ix.vecs[i * DIM..(i + 1) * DIM];
                let liked = match (&taste, prompts) {
                    (Some(t), _) => t.predict(v)[1],
                    (None, Some((g, b))) => {
                        let d: f32 = v.iter().zip(g).map(|(a, b)| a * b).sum::<f32>() - v.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
                        1.0 / (1.0 + (-d * 60.0).exp())
                    }
                    _ => 0.5,
                };
                let (sharp, exposure) = quality.get(&ix.ids[i]).copied().unwrap_or((0.5, 1.0));
                (ix.ids[i], 0.5 * liked + 0.35 * sharp + 0.15 * exposure)
            })
            .collect()
    };
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare_cached("UPDATE asset SET score=?2 WHERE id=?1")?;
            for (id, s) in &scores {
                st.execute(params![id, s])?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    Ok(scores.len())
}

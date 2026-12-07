//! A picture's technical quality, from its small thumbnail and no model: sharpness (variance of the
//! Laplacian of the luminance) and exposure (how much of it is crushed black or blown white).
//! Used to pick the best shot among near-duplicates, and blended with the owner's taste (learn.rs)
//! into asset.score for memories and Home.
use crate::db;
use crate::scan::Ctx;
use crate::thumbs;
use crate::vips::{Image, SIZE_DOWN};
use anyhow::Result;
use rayon::prelude::*;
use rusqlite::params;
use tracing::info;

pub const QUALITY_V: i64 = 1;

pub struct Quality {
    /// variance of the Laplacian at 256 px, log-scaled to about 0..1
    pub sharp: f32,
    /// 1 = no clipped shadows or highlights, lower as more of the frame is clipped
    pub exposure: f32,
}

/// Measure one picture from its 'm' thumbnail, shrunk to 256 px on the long side.
pub fn measure(ctx: &Ctx, key: i64) -> Result<Quality> {
    let path = thumbs::path_for(&ctx.data, key, "m");
    let img = Image::thumbnail(&path.to_string_lossy(), 256, 256, SIZE_DOWN)?;
    let (w, h, bands, px) = img.pixels()?;
    let (w, h, b) = (w as usize, h as usize, bands as usize);
    let luma: Vec<f32> = px.chunks_exact(b).map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
    let (mut sum, mut sq, mut n) = (0f64, 0f64, 0f64);
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let c = luma[y * w + x];
            let l = luma[(y - 1) * w + x] + luma[(y + 1) * w + x] + luma[y * w + x - 1] + luma[y * w + x + 1] - 4.0 * c;
            sum += l as f64;
            sq += (l * l) as f64;
            n += 1.0;
        }
    }
    let var = if n > 0.0 { sq / n - (sum / n).powi(2) } else { 0.0 };
    // ~10 for a blurred frame, ~1,000+ for a crisp one: log-scale to 0..1
    let sharp = ((var.max(1.0).ln() / 7.5) as f32).clamp(0.0, 1.0);
    let total = luma.len().max(1) as f32;
    let dark = luma.iter().filter(|v| **v < 8.0).count() as f32 / total;
    let bright = luma.iter().filter(|v| **v > 247.0).count() as f32 / total;
    let exposure = (1.0 - 2.0 * (dark + bright)).clamp(0.0, 1.0);
    Ok(Quality { sharp, exposure })
}

/// Measure every photo that has thumbnails but no quality yet (CPU, in parallel, a few ms each).
pub fn run(ctx: &Ctx) -> Result<usize> {
    let mut done = 0;
    loop {
        let todo: Vec<(i64, i64)> = ctx.db.read(|c| {
            let mut q = c.prepare_cached(
                "SELECT a.id, a.thumb_key FROM asset a WHERE a.status='present' AND a.thumbs_ok=1 AND a.hidden_part=0 AND a.kind IN ('photo','live')
                   AND NOT EXISTS (SELECT 1 FROM analysis x WHERE x.asset_id=a.id AND x.stage='quality' AND x.version>=?1)
                 ORDER BY a.taken_at DESC LIMIT 512",
            )?;
            let v = q.query_map([QUALITY_V], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })?;
        if todo.is_empty() {
            break;
        }
        let res: Vec<(i64, Option<Quality>)> = todo.par_iter().map(|(id, key)| (*id, measure(ctx, *key).ok())).collect();
        let now = db::now();
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (id, q) in &res {
                if let Some(q) = q {
                    tx.execute("INSERT OR REPLACE INTO quality(asset_id, sharp, exposure) VALUES(?1,?2,?3)", params![id, q.sharp, q.exposure])?;
                }
                tx.execute("INSERT OR REPLACE INTO analysis(asset_id, stage, version, ok, at) VALUES(?1,'quality',?2,?3,?4)", params![id, QUALITY_V, q.is_some() as i64, now])?;
            }
            tx.commit()?;
            Ok(())
        })?;
        done += todo.len();
    }
    if done > 0 {
        info!("quality measured for {done} photos");
    }
    Ok(done)
}

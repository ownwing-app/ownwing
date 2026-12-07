//! Near-duplicates: the same moment shot several times (bursts, retakes, the same photo saved twice).
//! No new inference: photos are walked in time order and only compared with neighbours taken within
//! WINDOW seconds, on the image embeddings already in memory (or an identical picture hash), so the
//! whole library takes well under a second. Each group gets a best shot: the owner's favourite if
//! any, otherwise the one with the best mix of sharpness, exposure and score.
use crate::ml::{DIM, SharedIndex};
use crate::scan::Ctx;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;

const WINDOW: i64 = 15 * 60;
fn sim_threshold() -> f32 {
    std::env::var("PHOTOS_DUPE_SIM").ok().and_then(|v| v.parse().ok()).unwrap_or(0.955)
}

struct Row {
    id: i64,
    key: i64,
    taken: i64,
    pixel: Option<i64>,
    favorite: bool,
    sharp: f32,
    exposure: f32,
    score: f32,
    w: i64,
    h: i64,
}

/// The groups of the library, best shot first, cached until the library changes.
pub fn groups(ctx: &Ctx, index: &SharedIndex) -> Result<Value> {
    static CACHE: Mutex<Option<(u64, Value)>> = Mutex::new(None);
    let generation = ctx.generation.load(std::sync::atomic::Ordering::Relaxed);
    if let Some((g, v)) = CACHE.lock().unwrap().as_ref() {
        if *g == generation {
            return Ok(v.clone());
        }
    }
    let rows: Vec<Row> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, coalesce(a.thumb_key,0), a.taken_at, a.pixel_hash, a.favorite, coalesce(q.sharp,0.5), coalesce(q.exposure,1), coalesce(a.score,0), a.width, a.height
             FROM asset a LEFT JOIN quality q ON q.asset_id=a.id
             WHERE a.status='present' AND a.hidden_part=0 AND a.kind IN ('photo','live') AND a.thumbs_ok=1 AND a.taken_src != 'mtime'
               AND NOT EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main'
                               AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%'))
             ORDER BY a.taken_at",
        )?;
        let v = q.query_map([], |r| Ok(Row {
            id: r.get(0)?, key: r.get(1)?, taken: r.get(2)?, pixel: r.get(3)?, favorite: r.get::<_, i64>(4)? != 0,
            sharp: r.get(5)?, exposure: r.get(6)?, score: r.get(7)?, w: r.get(8)?, h: r.get(9)?,
        }))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let ix = index.read().unwrap();
    let pos: HashMap<i64, usize> = ix.ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let vec_of = |id: i64| pos.get(&id).map(|&i| &ix.vecs[i * DIM..(i + 1) * DIM]);
    // leader grouping in time order: a photo joins the open group whose first photo it matches best
    // (never a chain of look-alikes drifting across a whole afternoon); groups close after WINDOW
    let mut groups_idx: Vec<Vec<usize>> = Vec::new();
    let mut open: Vec<usize> = Vec::new(); // indexes into groups_idx, by leader time
    let sim_t = sim_threshold();
    for i in 0..rows.len() {
        open.retain(|&g| rows[i].taken - rows[groups_idx[g][0]].taken <= WINDOW);
        let vi = vec_of(rows[i].id);
        let mut best: Option<(usize, f32)> = None;
        for &g in &open {
            let lead = &rows[groups_idx[g][0]];
            let sim = if lead.pixel.is_some() && lead.pixel == rows[i].pixel {
                1.0
            } else {
                match (vi, vec_of(lead.id)) {
                    (Some(a), Some(b)) => a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>(),
                    _ => 0.0,
                }
            };
            if sim >= sim_t && best.is_none_or(|(_, s)| sim > s) {
                best = Some((g, sim));
            }
        }
        match best {
            Some((g, _)) => groups_idx[g].push(i),
            None => {
                groups_idx.push(vec![i]);
                open.push(groups_idx.len() - 1);
            }
        }
    }
    drop(ix);
    let quality = |r: &Row| r.sharp * 0.6 + r.exposure * 0.25 + r.score * 0.15 + (r.w * r.h) as f32 / 48e6 * 0.05;
    let mut out: Vec<(i64, Value)> = Vec::new();
    let mut extra = 0usize;
    for mut members in groups_idx.into_iter().filter(|m| m.len() >= 2) {
        // the best shot first: a favourite, else the best quality
        members.sort_by(|&a, &b| (rows[b].favorite, quality(&rows[b])).partial_cmp(&(rows[a].favorite, quality(&rows[a]))).unwrap_or(std::cmp::Ordering::Equal));
        extra += members.len() - 1;
        let photos: Vec<Value> = members.iter().map(|&m| {
            let r = &rows[m];
            json!({"id": r.id, "key": crate::thumbs::key_hex(r.key), "w": r.w, "h": r.h, "sharp": r.sharp, "favorite": r.favorite})
        }).collect();
        out.push((rows[members[0]].taken, json!({"taken": rows[members[0]].taken, "photos": photos})));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    let v = json!({"groups": out.into_iter().map(|g| g.1).collect::<Vec<_>>(), "extra": extra});
    *CACHE.lock().unwrap() = Some((generation, v.clone()));
    Ok(v)
}

/// The photos most like this one (itself first), for "More like this".
pub fn similar(index: &SharedIndex, id: i64, limit: usize) -> Vec<i64> {
    let ix = index.read().unwrap();
    let Some(i) = ix.ids.iter().position(|x| *x == id) else { return vec![] };
    let q = ix.vecs[i * DIM..(i + 1) * DIM].to_vec();
    let top = crate::ml::search(&ix, &q, limit + 1);
    let mut ids = vec![id];
    ids.extend(top.into_iter().map(|t| t.0).filter(|x| *x != id).take(limit));
    ids
}

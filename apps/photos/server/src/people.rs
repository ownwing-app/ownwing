//! Smarter people, with no new inference: the face vectors and image embeddings already stored.
//! - "Same person?": two people whose average faces are close, but not close enough for Photos to
//!   merge them on its own (0.42 to 0.55, ArcFace cosine). "Not the same" is remembered.
//! - "Maybe this person": faces nobody has been given yet that come close to a person.
//! - Pets: cats and dogs, from the image model's view of every photo.
use crate::ml::{DIM, SharedIndex};
use crate::scan::Ctx;
use anyhow::Result;
use rusqlite::params;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

const LOW: f32 = 0.42;
const HIGH: f32 = 0.55; // ml.rs ASSIGN_SIM: above this, faces join a person by themselves

fn f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.iter_mut().for_each(|x| *x /= n);
    v
}

struct P {
    id: i64,
    name: Option<String>,
    face: i64,
    count: i64,
    centroid: Vec<f32>,
}

fn people(ctx: &Ctx) -> Result<Vec<P>> {
    ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT p.id, p.name, coalesce(p.cover_face_id, max(f.id)), count(DISTINCT f.asset_id), group_concat(f.id)
             FROM person p JOIN face f ON f.person_id=p.id JOIN asset a ON a.id=f.asset_id AND a.status='present'
             WHERE p.hidden=0 GROUP BY p.id HAVING count(DISTINCT f.asset_id) >= 3 OR p.name IS NOT NULL",
        )?;
        let rows: Vec<(i64, Option<String>, i64, i64)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        let mut emb = c.prepare("SELECT embedding FROM face WHERE person_id=?1")?;
        let mut out = Vec::new();
        for (id, name, face, count) in rows {
            let mut sum: Vec<f32> = Vec::new();
            for b in emb.query_map([id], |r| r.get::<_, Vec<u8>>(0))?.flatten() {
                let v = f32s(&b);
                if sum.is_empty() {
                    sum = vec![0.0; v.len()];
                }
                sum.iter_mut().zip(&v).for_each(|(a, b)| *a += b);
            }
            if !sum.is_empty() {
                out.push(P { id, name, face, count, centroid: normalize(sum) });
            }
        }
        Ok(out)
    })
}

fn brief(p: &P) -> Value {
    json!({"id": p.id, "name": p.name, "face": p.face, "count": p.count})
}

/// Pairs of people who are probably the same person, closest first (at most 8).
pub fn merge_suggestions(ctx: &Ctx) -> Result<Value> {
    let ps = people(ctx)?;
    let not: HashSet<(i64, i64)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT a, b FROM person_not_same")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<HashSet<_>, _>>()?;
        Ok(v)
    })?;
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for i in 0..ps.len() {
        for j in i + 1..ps.len() {
            // two named people are the owner's own decision
            if ps[i].name.is_some() && ps[j].name.is_some() {
                continue;
            }
            let key = (ps[i].id.min(ps[j].id), ps[i].id.max(ps[j].id));
            if not.contains(&key) {
                continue;
            }
            let s = dot(&ps[i].centroid, &ps[j].centroid);
            if (LOW..HIGH).contains(&s) {
                pairs.push((s, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(json!({"pairs": pairs.iter().take(8).map(|(s, i, j)| json!({"a": brief(&ps[*i]), "b": brief(&ps[*j]), "sim": s})).collect::<Vec<_>>()}))
}

pub fn not_same(ctx: &Ctx, a: i64, b: i64) -> Result<()> {
    ctx.db.write(|c| {
        c.execute("INSERT OR IGNORE INTO person_not_same(a, b) VALUES(?1, ?2)", params![a.min(b), a.max(b)])?;
        Ok(())
    })
}

/// Faces nobody has been given yet that come close to this person (at most 60, closest first).
pub fn maybe(ctx: &Ctx, person: i64) -> Result<Value> {
    let Some(p) = people(ctx)?.into_iter().find(|p| p.id == person) else { return Ok(json!({"faces": []})) };
    let faces: Vec<(i64, i64, Vec<u8>)> = ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT f.id, f.asset_id, f.embedding FROM face f JOIN asset a ON a.id=f.asset_id AND a.status='present'
             WHERE f.person_id IS NULL AND f.assigned_by='auto' AND f.score >= 0.6
               AND NOT EXISTS (SELECT 1 FROM face_not n WHERE n.face_id=f.id AND n.person_id=?1)",
        )?;
        let v = q.query_map([person], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let mut close: Vec<(f32, i64, i64)> = faces.into_iter().map(|(id, asset, b)| (dot(&f32s(&b), &p.centroid), id, asset)).filter(|(s, _, _)| (LOW..HIGH).contains(s)).collect();
    close.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(json!({"faces": close.iter().take(60).map(|(s, id, asset)| json!({"face": id, "asset": asset, "sim": s})).collect::<Vec<_>>()}))
}

pub fn not_this(ctx: &Ctx, face: i64, person: i64) -> Result<()> {
    ctx.db.write(|c| {
        c.execute("INSERT OR IGNORE INTO face_not(face_id, person_id) VALUES(?1, ?2)", params![face, person])?;
        Ok(())
    })
}

const PETS: &[&str] = &["a photo of a cat", "a photo of a dog", "a cat sleeping", "a dog on a walk", "a kitten", "a puppy"];
const NOT_PETS: &[&str] = &["a photo of a person", "a selfie", "a photo of food", "a landscape", "a photo of a room", "a stuffed toy", "a drawing or a cartoon of an animal", "a photo of a bird", "a screenshot"];
static PET_PROMPTS: std::sync::OnceLock<(Vec<Vec<f32>>, Vec<Vec<f32>>)> = std::sync::OnceLock::new();

/// Photos of cats and dogs, newest first, cached until the library changes.
pub fn pets(ctx: &Ctx, index: &SharedIndex) -> Result<Vec<i64>> {
    static CACHE: Mutex<Option<(u64, Vec<i64>)>> = Mutex::new(None);
    let generation = ctx.generation.load(std::sync::atomic::Ordering::Relaxed);
    if let Some((g, v)) = CACHE.lock().unwrap().as_ref() {
        if *g == generation {
            return Ok(v.clone());
        }
    }
    let (pets, not) = match PET_PROMPTS.get() {
        Some(p) => p,
        None => {
            let emb = |set: &[&str]| set.iter().map(|t| crate::ml::embed_text_en(t)).collect::<Result<Vec<_>>>();
            let _ = PET_PROMPTS.set((emb(PETS)?, emb(NOT_PETS)?));
            PET_PROMPTS.get().unwrap()
        }
    };
    let best = |v: &[f32], set: &[Vec<f32>]| set.iter().map(|p| dot(v, p)).fold(f32::MIN, f32::max);
    let hits: HashSet<i64> = {
        let ix = index.read().unwrap();
        (0..ix.ids.len())
            .filter(|&i| {
                let v = &ix.vecs[i * DIM..(i + 1) * DIM];
                best(v, pets) > best(v, not) + 0.01
            })
            .map(|i| ix.ids[i])
            .collect()
    };
    let taken: HashMap<i64, i64> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, taken_at FROM asset WHERE status='present' AND hidden_part=0 AND private=0 AND kind IN ('photo','live','video')")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<HashMap<_, _>, _>>()?;
        Ok(v)
    })?;
    let mut ids: Vec<i64> = hits.into_iter().filter(|id| taken.contains_key(id)).collect();
    ids.sort_by_key(|id| std::cmp::Reverse(taken[id]));
    *CACHE.lock().unwrap() = Some((generation, ids.clone()));
    Ok(ids)
}

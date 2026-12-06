//! Offline reverse geocoding: GeoNames towns (population >= 500, names in English, French and
//! Arabic) loaded once into a 1-degree grid; each photo with GPS gets the nearest town within 25 km.
//! Built by scripts/build-places.py into models/geo/places.tsv (GeoNames, CC BY 4.0).
use crate::db;
use crate::scan::Ctx;
use anyhow::Result;
use rusqlite::params;
use std::collections::HashMap;
use std::sync::OnceLock;
use tracing::info;

struct Place {
    gid: i64,
    lat: f64,
    lon: f64,
    name: String,
    fr: String,
    ar: String,
    admin1: String,
    country: String,
    pop: f64,
}

struct Grid {
    places: Vec<Place>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

static GRID: OnceLock<Option<Grid>> = OnceLock::new();

fn grid(ctx: &Ctx) -> Option<&'static Grid> {
    GRID.get_or_init(|| {
        let path = std::env::var("PHOTOS_PLACES").map(std::path::PathBuf::from).unwrap_or_else(|_| ctx.data.join("../models/geo/places.tsv"));
        let text = std::fs::read_to_string(&path).ok()?;
        let mut places = Vec::new();
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 9 {
                continue;
            }
            let (Ok(lat), Ok(lon)) = (f[1].parse::<f64>(), f[2].parse::<f64>()) else { continue };
            let i = places.len() as u32;
            cells.entry((lat.floor() as i32, lon.floor() as i32)).or_default().push(i);
            places.push(Place {
                gid: f[0].parse().unwrap_or(0), lat, lon, name: f[3].into(), fr: f[4].into(), ar: f[5].into(),
                admin1: f[6].into(), country: f[7].into(), pop: f[8].parse().unwrap_or(0.0),
            });
        }
        info!("places: {} towns loaded for reverse geocoding", places.len());
        Some(Grid { places, cells })
    }).as_ref()
}

fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, lo1, la2, lo2) = (a.0.to_radians(), a.1.to_radians(), b.0.to_radians(), b.1.to_radians());
    let h = ((la2 - la1) / 2.0).sin().powi(2) + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    6371.0 * 2.0 * h.sqrt().asin()
}

/// Nearest town within 25 km, nudged toward bigger places (a photo in a suburb reads as the city).
fn nearest(g: &Grid, lat: f64, lon: f64) -> Option<&Place> {
    let (cy, cx) = (lat.floor() as i32, lon.floor() as i32);
    let mut best: Option<(&Place, f64)> = None;
    for dy in -1..=1 {
        for dx in -1..=1 {
            for &i in g.cells.get(&(cy + dy, cx + dx)).into_iter().flatten() {
                let p = &g.places[i as usize];
                let d = km((lat, lon), (p.lat, p.lon));
                if d > 25.0 {
                    continue;
                }
                let score = d / (1.0 + (p.pop.max(1.0)).log10() / 3.0);
                if best.is_none_or(|b| score < b.1) {
                    best = Some((p, score));
                }
            }
        }
    }
    best.map(|b| b.0)
}

/// Give every photo with GPS and no place yet its town. Returns how many were placed.
pub fn run(ctx: &Ctx) -> Result<usize> {
    let Some(g) = grid(ctx) else { return Ok(0) };
    let todo: Vec<(i64, f64, f64)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, lat, lon FROM asset WHERE lat IS NOT NULL AND place_id IS NULL AND status='present'")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    if todo.is_empty() {
        return Ok(0);
    }
    let mut placed = 0;
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for (id, lat, lon) in &todo {
            // -1 = looked, nothing near (open sea, wilderness): do not look again
            let pid: i64 = match nearest(g, *lat, *lon) {
                Some(p) => {
                    tx.execute(
                        "INSERT INTO place(geoname_id, name, name_fr, name_ar, admin1, country, lat, lon) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                         ON CONFLICT(geoname_id) DO NOTHING",
                        params![p.gid, p.name, p.fr, p.ar, p.admin1, p.country, p.lat, p.lon],
                    )?;
                    placed += 1;
                    tx.query_row("SELECT id FROM place WHERE geoname_id=?1", [p.gid], |r| r.get(0))?
                }
                None => -1,
            };
            tx.execute("UPDATE asset SET place_id=?2 WHERE id=?1", params![id, pid])?;
            if pid > 0 {
                crate::scan::fts_update(&tx, *id)?;
            }
        }
        tx.commit()?;
        Ok(())
    })?;
    info!("places: {placed} photos placed");
    let _ = db::now();
    Ok(placed)
}

/// Re-place a photo whose location changed (metadata edit).
pub fn reset(ctx: &Ctx, asset: i64) -> Result<()> {
    ctx.db.write(|c| {
        c.execute("UPDATE asset SET place_id=NULL WHERE id=?1", [asset])?;
        Ok(())
    })
}


/// Photos with no date anywhere (only the file time) borrow the date of a matching photo: the same
/// picture (64-bit dHash within 4 bits) elsewhere in the library with a real date. Catalogue only;
/// the owner can write it into the file from the date sheet.
pub fn infer_dates(ctx: &Ctx) -> Result<usize> {
    let (undated, dated): (Vec<(i64, i64)>, Vec<(i64, i64, Option<i32>)>) = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, pixel_hash FROM asset WHERE taken_src='mtime' AND pixel_hash IS NOT NULL AND status='present'")?;
        let u = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        if u.is_empty() {
            return Ok((u, vec![]));
        }
        let mut q = c.prepare("SELECT pixel_hash, taken_at, tz_offset FROM asset WHERE taken_src NOT IN ('mtime','similar') AND pixel_hash IS NOT NULL AND status='present'")?;
        let d = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok((u, d))
    })?;
    let mut found = Vec::new();
    for (id, h) in &undated {
        if *h == 0 {
            continue;
        }
        if let Some((_, at, tz)) = dated.iter().filter(|(dh, _, _)| (*dh ^ *h).count_ones() <= 4).min_by_key(|(dh, _, _)| (*dh ^ *h).count_ones()) {
            found.push((*id, *at, *tz));
        }
    }
    if found.is_empty() {
        return Ok(0);
    }
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for (id, at, tz) in &found {
            tx.execute("UPDATE asset SET taken_at=?2, tz_offset=?3, taken_src='similar' WHERE id=?1 AND taken_src='mtime'", params![id, at, tz])?;
        }
        tx.commit()?;
        Ok(())
    })?;
    info!("dates: {} undated photos dated from a matching photo", found.len());
    Ok(found.len())
}

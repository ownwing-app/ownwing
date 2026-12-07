//! Memories: the library read back as stories. One pass over the catalogue finds the days that
//! happened on this date, trips away from home (from the photos' GPS), seasons, years and the people
//! seen most; the image model adds moments (sunsets, snow, the sea…). Each memory carries up to four
//! cover photos chosen across its time span, favourites and faces first. Cached until the library
//! changes (the moments, which need the model, for a few hours).
use crate::db;
use crate::ml::SharedIndex;
use crate::scan::Ctx;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

struct Row {
    id: i64,
    key: i64,
    color: i64,
    taken: i64,
    favorite: bool,
    video: bool,
    lat: Option<f64>,
    lon: Option<f64>,
    place: Option<i64>,
    faces: i64,
    /// screenshots, memes, documents and the review queue never become memories
    junk: bool,
    thumbs: bool,
    undated: bool,
    live: bool,
    /// 0..1: sharpness, exposure and the owner's taste (learn.rs)
    score: f32,
}

struct Place {
    name: String,
    admin1: Option<String>,
    country: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
}

const THEMES: &[(&str, &str, &str)] = &[
    ("sunsets", "Sunsets", "sunset sky"),
    ("snow", "Snow days", "snow"),
    ("sea", "By the sea", "beach and the sea"),
    ("food", "Good food", "a plate of food"),
    ("night", "City lights", "city lights at night"),
    ("celebrations", "Celebrations", "birthday party celebration"),
    ("mountains", "Mountains", "mountains landscape"),
    ("pets", "Pets", "a cat or a dog"),
    ("flowers", "Flowers", "flowers"),
];

static CACHE: Mutex<Option<(u64, i64, Value)>> = Mutex::new(None);
static THEME_CACHE: Mutex<Option<(i64, usize, Vec<Value>)>> = Mutex::new(None);

pub fn feed(ctx: &Ctx, index: &SharedIndex) -> Result<Value> {
    let generation = ctx.generation.load(std::sync::atomic::Ordering::Relaxed);
    let now = db::now() + crate::dates::local_offset_secs(db::now());
    let today = now.div_euclid(86400);
    if let Some((g, d, v)) = CACHE.lock().unwrap().as_ref()
        && *g == generation
        && *d == today
    {
        return Ok(v.clone());
    }
    let v = build(ctx, index, now)?;
    *CACHE.lock().unwrap() = Some((generation, today, v.clone()));
    Ok(v)
}

fn load(ctx: &Ctx) -> Result<(Vec<Row>, HashMap<i64, Place>, Vec<Value>)> {
    ctx.db.read(|c| {
        let mut q = c.prepare(
            "SELECT a.id, coalesce(a.thumb_key, 0), coalesce(a.avg_color, 8421504), a.taken_at, a.favorite, a.kind = 'video', a.lat, a.lon, a.place_id,
                    (SELECT count(*) FROM face WHERE asset_id = a.id),
                    EXISTS (SELECT 1 FROM file f WHERE f.asset_id = a.id AND f.role = 'main'
                            AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%' OR f.folder LIKE 'To review%')),
                    a.thumbs_ok, a.taken_src = 'mtime', a.kind = 'live', coalesce(a.score, 0.5)
             FROM asset a WHERE a.status = 'present' AND a.hidden_part = 0 AND a.archived = 0 AND a.private = 0 ORDER BY a.taken_at",
        )?;
        let rows: Vec<Row> = q
            .query_map([], |r| {
                Ok(Row {
                    id: r.get(0)?,
                    key: r.get(1)?,
                    color: r.get(2)?,
                    taken: r.get(3)?,
                    favorite: r.get::<_, i64>(4)? != 0,
                    video: r.get::<_, i64>(5)? != 0,
                    lat: r.get(6)?,
                    lon: r.get(7)?,
                    place: r.get(8)?,
                    faces: r.get(9)?,
                    junk: r.get::<_, i64>(10)? != 0,
                    thumbs: r.get::<_, i64>(11)? != 0,
                    undated: r.get::<_, i64>(12)? != 0,
                    live: r.get::<_, i64>(13)? != 0,
                    score: r.get::<_, f64>(14)? as f32,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut q = c.prepare("SELECT id, name, admin1, country, lat, lon FROM place")?;
        let places: HashMap<i64, Place> = q
            .query_map([], |r| {
                // GeoNames keeps several languages in one field ("Morocco / Maroc / المغرب"): the first reads best here
                let first = |v: Option<String>| v.map(|s| s.split(" / ").next().unwrap_or(&s).trim().to_string());
                Ok((r.get(0)?, Place { name: r.get(1)?, admin1: first(r.get(2)?), country: first(r.get(3)?), lat: r.get(4)?, lon: r.get(5)? }))
            })?
            .collect::<Result<_, _>>()?;
        let mut q = c.prepare(
            "SELECT p.id, p.name, count(DISTINCT f.asset_id) AS n, coalesce(p.cover_face_id, max(f.id))
             FROM person p JOIN face f ON f.person_id = p.id JOIN asset a ON a.id = f.asset_id AND a.status = 'present'
             WHERE p.hidden = 0 GROUP BY p.id HAVING n >= 5 ORDER BY p.name IS NULL, n DESC LIMIT 12",
        )?;
        let people: Vec<Value> = q
            .query_map([], |r| {
                Ok(json!({"kind": "person", "id": format!("person-{}", r.get::<_, i64>(0)?), "person": r.get::<_, i64>(0)?,
                    "title": r.get::<_, Option<String>>(1)?, "count": r.get::<_, i64>(2)?, "face": r.get::<_, i64>(3)?}))
            })?
            .collect::<Result<_, _>>()?;
        Ok((rows, places, people))
    })
}

fn build(ctx: &Ctx, index: &SharedIndex, now: i64) -> Result<Value> {
    let (rows, places, people) = load(ctx)?;

    let good: Vec<&Row> = rows.iter().filter(|r| !r.junk && !r.undated).collect();
    let place_name = |id: Option<i64>| id.and_then(|i| places.get(&i)).map(|p| p.name.clone());

    // ---- on this day ----
    let mut on_this_day = Vec::new();
    let today = time::OffsetDateTime::from_unix_timestamp(now)?;
    for back in 1..=15 {
        let year = today.year() - back;
        let Ok(day) = time::Date::from_calendar_date(year, today.month(), today.day().min(28)) else { continue };
        let mid = day.midnight().assume_utc().unix_timestamp();
        let (from, to) = (mid - 86400, mid + 2 * 86400);
        let span = in_range(&good, from, to);
        if span.len() >= 3 {
            let place = mode(span.iter().filter_map(|r| r.place)).and_then(|p| place_name(Some(p)));
            on_this_day.push(memory("on_this_day", format!("day-{year}"), if back == 1 { "A year ago today".into() } else { format!("{back} years ago today") }, &span, from, to, json!({"place": place, "years_ago": back})));
        }
    }

    // ---- trips: days spent far from home, from the photos' GPS ----
    let mut trips = Vec::new();
    let geo: Vec<&Row> = good.iter().copied().filter(|r| r.lat.is_some() && r.lon.is_some()).collect();
    if let Some(home_place) = mode(geo.iter().filter_map(|r| r.place)) {
        let home = places.get(&home_place).and_then(|p| Some((p.lat?, p.lon?))).or_else(|| {
            let at_home: Vec<&&Row> = geo.iter().filter(|r| r.place == Some(home_place)).collect();
            let n = at_home.len().max(1) as f64;
            Some((at_home.iter().map(|r| r.lat.unwrap()).sum::<f64>() / n, at_home.iter().map(|r| r.lon.unwrap()).sum::<f64>() / n))
        });
        if let Some((hlat, hlon)) = home {
            // each day's median distance from home
            let mut by_day: std::collections::BTreeMap<i64, Vec<f64>> = Default::default();
            for r in &geo {
                by_day.entry(r.taken.div_euclid(86400)).or_default().push(km(hlat, hlon, r.lat.unwrap(), r.lon.unwrap()));
            }
            let away: Vec<i64> = by_day
                .iter()
                .filter_map(|(d, v)| {
                    let mut v = v.clone();
                    v.sort_by(f64::total_cmp);
                    (v[v.len() / 2] > 80.0).then_some(*d)
                })
                .collect();
            let home_days: HashSet<i64> = by_day.keys().copied().filter(|d| !away.contains(d)).collect();
            // consecutive away days (short gaps with no GPS allowed, never a day seen at home)
            let mut runs: Vec<(i64, i64)> = Vec::new();
            for d in away {
                if let Some(last) = runs.last_mut()
                    && d - last.1 <= 3
                    && !(last.1 + 1..d).any(|x| home_days.contains(&x))
                {
                    last.1 = d;
                    continue;
                }
                runs.push((d, d));
            }
            for (d0, d1) in runs {
                let (from, to) = (d0 * 86400, (d1 + 1) * 86400);
                let span = in_range(&good, from, to);
                if span.len() < 10 {
                    continue;
                }
                let tp: Vec<i64> = span.iter().filter_map(|r| r.place).filter(|p| *p != home_place).collect();
                let Some(top) = mode(tp.iter().copied()) else { continue };
                let p = &places[&top];
                // one town, or the region / country when the trip moved around
                let share = tp.iter().filter(|x| **x == top).count() as f64 / tp.len().max(1) as f64;
                let title = if share >= 0.55 {
                    p.name.clone()
                } else {
                    let regions: HashSet<Option<&String>> = tp.iter().filter_map(|x| places.get(x)).map(|p| p.admin1.as_ref()).collect();
                    if regions.len() == 1 { p.admin1.clone().unwrap_or(p.name.clone()) } else { p.country.clone().unwrap_or(p.name.clone()) }
                };
                trips.push(memory("trip", format!("trip-{d0}"), title, &span, from, to, json!({"days": d1 - d0 + 1, "country": p.country})));
            }
            trips.reverse();
        }
    }

    // ---- seasons (northern hemisphere) and years ----
    let mut seasons: std::collections::BTreeMap<(i32, u8), Vec<&Row>> = Default::default();
    let mut years: std::collections::BTreeMap<i32, Vec<&Row>> = Default::default();
    for r in &good {
        let Ok(t) = time::OffsetDateTime::from_unix_timestamp(r.taken) else { continue };
        let (y, m) = (t.year(), t.month() as u8);
        let key = match m {
            12 => (y + 1, 0),
            1 | 2 => (y, 0),
            3..=5 => (y, 1),
            6..=8 => (y, 2),
            _ => (y, 3),
        };
        seasons.entry(key).or_default().push(r);
        years.entry(y).or_default().push(r);
    }
    let names = ["Winter", "Spring", "Summer", "Autumn"];
    let mut season_list = Vec::new();
    for ((y, s), span) in seasons.iter().rev() {
        if span.len() < 40 || season_list.len() >= 10 {
            continue;
        }
        let title = if *s == 0 { format!("Winter {}–{:02}", y - 1, y % 100) } else { format!("{} {y}", names[*s as usize]) };
        let (from, to) = (span.first().unwrap().taken.div_euclid(86400) * 86400, (span.last().unwrap().taken.div_euclid(86400) + 1) * 86400);
        season_list.push(memory("season", format!("season-{y}-{s}"), title, span, from, to, json!({"season": names[*s as usize]})));
    }
    let mut year_list = Vec::new();
    for (y, span) in years.iter().rev() {
        if span.len() < 30 {
            continue;
        }
        let from = time::Date::from_calendar_date(*y, time::Month::January, 1)?.midnight().assume_utc().unix_timestamp();
        let to = time::Date::from_calendar_date(*y + 1, time::Month::January, 1)?.midnight().assume_utc().unix_timestamp();
        let places_seen = span.iter().filter_map(|r| r.place).collect::<HashSet<_>>().len();
        year_list.push(memory("year", format!("year-{y}"), format!("{y}"), span, from, to, json!({"places": places_seen})));
    }

    // ---- moments the image model recognises ----
    let moments = themes(index, &rows);

    // a memory needs at least one photo to show
    let has_cover = |m: &Value| m["covers"].as_array().is_some_and(|c| !c.is_empty());
    on_this_day.retain(has_cover);
    trips.retain(has_cover);
    season_list.retain(has_cover);
    year_list.retain(has_cover);
    let featured = on_this_day
        .iter()
        .max_by_key(|m| m["count"].as_i64().unwrap_or(0))
        .or_else(|| trips.first())
        .or_else(|| season_list.first())
        .cloned();
    let shelf = |id: &str, title: &str, items: Vec<Value>| json!({"id": id, "title": title, "memories": items});
    let mut shelves = Vec::new();
    if !on_this_day.is_empty() {
        shelves.push(shelf("on_this_day", "On this day", on_this_day));
    }
    if !trips.is_empty() {
        shelves.push(shelf("trips", "Trips", trips));
    }
    if !moments.is_empty() {
        shelves.push(shelf("moments", "Moments", moments));
    }
    if !people.is_empty() {
        shelves.push(shelf("people", "People", people));
    }
    if !season_list.is_empty() {
        shelves.push(shelf("seasons", "Seasons", season_list));
    }
    if !year_list.is_empty() {
        shelves.push(shelf("years", "Years", year_list));
    }
    Ok(json!({"featured": featured, "shelves": shelves}))
}

fn themes(index: &SharedIndex, rows: &[Row]) -> Vec<Value> {
    if !crate::ml::ml_available() {
        return vec![];
    }
    let len = index.read().unwrap().ids.len();
    if let Some((at, n, v)) = THEME_CACHE.lock().unwrap().as_ref()
        && db::now() - at < 6 * 3600
        && n.abs_diff(len) * 50 < len.max(1)
    {
        return v.clone();
    }
    let by_id: HashMap<i64, &Row> = rows.iter().map(|r| (r.id, r)).collect();
    let mut out = Vec::new();
    for (id, title, query) in THEMES {
        let Ok(qv) = crate::ml::embed_text_en(query) else { return vec![] };
        let ix = index.read().unwrap();
        let top = crate::ml::search(&ix, &qv, 400);
        drop(ix);
        let Some(best) = top.first().map(|t| t.1) else { continue };
        // the same cut as search: keep what is close to the best match
        let floor = (best - 0.06).max(best * 0.6);
        let hits: Vec<&Row> = top.iter().filter(|t| t.1 >= floor).filter_map(|t| by_id.get(&t.0).copied()).filter(|r| !r.junk).collect();
        if hits.len() < 12 {
            continue;
        }
        let covers: Vec<Value> = hits.iter().filter(|r| r.thumbs && !r.video).take(4).map(|r| cover(r)).collect();
        out.push(json!({"kind": "theme", "id": format!("theme-{id}"), "title": title, "query": query, "count": hits.len(), "covers": covers}));
    }
    *THEME_CACHE.lock().unwrap() = Some((db::now(), len, out.clone()));
    out
}

fn in_range<'a>(rows: &[&'a Row], from: i64, to: i64) -> Vec<&'a Row> {
    let i = rows.partition_point(|r| r.taken < from);
    rows[i..].iter().take_while(|r| r.taken < to).copied().collect()
}

fn mode(it: impl Iterator<Item = i64>) -> Option<i64> {
    let mut m: HashMap<i64, usize> = HashMap::new();
    for x in it {
        *m.entry(x).or_default() += 1;
    }
    m.into_iter().max_by_key(|(id, n)| (*n, -id)).map(|(id, _)| id)
}

fn km(a_lat: f64, a_lon: f64, b_lat: f64, b_lon: f64) -> f64 {
    let (p1, p2) = (a_lat.to_radians(), b_lat.to_radians());
    let (dp, dl) = ((b_lat - a_lat).to_radians(), (b_lon - a_lon).to_radians());
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    12742.0 * h.sqrt().asin()
}

fn cover(r: &Row) -> Value {
    json!({"key": format!("{:016x}", r.key as u64), "color": r.color, "id": r.id})
}

/// Up to four covers spread across the span: in each quarter of the time, a favourite first, then
/// the best photo (its score, with a little extra for faces).
fn covers(span: &[&Row]) -> Vec<Value> {
    let pool: Vec<&&Row> = span.iter().filter(|r| r.thumbs && !r.video).collect();
    if pool.is_empty() {
        return vec![];
    }
    let parts = pool.len().min(4);
    (0..parts)
        .filter_map(|k| {
            let (a, b) = (k * pool.len() / parts, (k + 1) * pool.len() / parts);
            let slice = &pool[a..b.max(a + 1)];
            slice.iter().max_by_key(|r| (r.favorite, ((r.score + 0.04 * r.faces.min(3) as f32) * 1000.0) as i64, -((r.taken - slice[slice.len() / 2].taken).abs()))).map(|r| cover(r))
        })
        .collect()
}

fn memory(kind: &str, id: String, title: String, span: &[&Row], from: i64, to: i64, extra: Value) -> Value {
    let mut v = json!({"kind": kind, "id": id, "title": title, "count": span.len(), "from": from, "to": to, "covers": covers(span)});
    if let (Value::Object(m), Value::Object(e)) = (&mut v, extra) {
        m.extend(e);
    }
    v
}

static HOME_CACHE: Mutex<Option<(u64, i64, Value)>> = Mutex::new(None);

/// The home page: photos for the moving backdrop, the last few days, category covers and counts,
/// and the places photographed most.
pub fn home(ctx: &Ctx) -> Result<Value> {
    let generation = ctx.generation.load(std::sync::atomic::Ordering::Relaxed);
    let now = db::now() + crate::dates::local_offset_secs(db::now());
    let today = now.div_euclid(86400);
    if let Some((g, d, v)) = HOME_CACHE.lock().unwrap().as_ref()
        && *g == generation
        && *d == today
    {
        return Ok(v.clone());
    }
    let (rows, places, people) = load(ctx)?;
    let good: Vec<&Row> = rows.iter().filter(|r| !r.junk && !r.undated).collect();
    let showable = |r: &&Row| r.thumbs && !r.video;

    // the backdrop: favourites first, then the best photo of each stretch of time across the years
    let pool: Vec<&Row> = good.iter().copied().filter(showable).collect();
    let mut marquee: Vec<Value> = Vec::new();
    let mut taken = HashSet::new();
    for r in pool.iter().rev().filter(|r| r.favorite).take(12) {
        taken.insert(r.id);
        marquee.push(cover(r));
    }
    let want = 42usize.saturating_sub(marquee.len());
    if !pool.is_empty() && want > 0 {
        let parts = want.min(pool.len());
        for k in (0..parts).rev() {
            let (a, b) = (k * pool.len() / parts, ((k + 1) * pool.len() / parts).max(k * pool.len() / parts + 1));
            if let Some(r) = pool[a..b].iter().filter(|r| !taken.contains(&r.id)).max_by(|x, y| x.score.total_cmp(&y.score)) {
                taken.insert(r.id);
                marquee.push(cover(r));
            }
        }
    }

    // the last few days with photos
    let mut recent_days = Vec::new();
    let mut i = good.len();
    while i > 0 && recent_days.len() < 6 {
        let day = good[i - 1].taken.div_euclid(86400);
        let start = good.partition_point(|r| r.taken < day * 86400);
        let span: Vec<&Row> = good[start..i].to_vec();
        if span.iter().any(showable) {
            let place = mode(span.iter().filter_map(|r| r.place)).and_then(|p| places.get(&p)).map(|p| p.name.clone());
            recent_days.push(json!({"from": day * 86400, "to": (day + 1) * 86400, "count": span.len(), "place": place, "covers": covers(&span)}));
        }
        i = start;
    }

    // categories: counts and covers (the newest photos of each kind)
    let newest = |f: &dyn Fn(&Row) -> bool| -> Value {
        let hits: Vec<&Row> = rows.iter().filter(|r| f(r)).collect();
        let cov: Vec<Value> = hits.iter().rev().filter(|r| r.thumbs).take(4).map(|r| cover(r)).collect();
        json!({"count": hits.len(), "covers": cov})
    };
    let month_ago = now - 30 * 86400;
    let categories = json!({
        "recent": newest(&|r: &Row| !r.junk && r.taken >= month_ago && !r.undated),
        "favorites": newest(&|r: &Row| r.favorite),
        "videos": newest(&|r: &Row| r.video),
        "live": newest(&|r: &Row| r.live),
    });

    // places photographed most (away from screenshots and documents)
    let mut by_place: HashMap<i64, Vec<&Row>> = HashMap::new();
    for r in &good {
        if let Some(p) = r.place {
            by_place.entry(p).or_default().push(r);
        }
    }
    let mut top: Vec<(i64, Vec<&Row>)> = by_place.into_iter().filter(|(_, v)| v.len() >= 8).collect();
    top.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    let top_places: Vec<Value> = top
        .iter()
        .take(14)
        .filter_map(|(id, span)| {
            let p = places.get(id)?;
            // the box around this place's photos, for the map view of the area
            let lats: Vec<f64> = span.iter().filter_map(|r| r.lat).collect();
            let lons: Vec<f64> = span.iter().filter_map(|r| r.lon).collect();
            let (s, n) = (lats.iter().copied().fold(f64::MAX, f64::min), lats.iter().copied().fold(f64::MIN, f64::max));
            let (w, e) = (lons.iter().copied().fold(f64::MAX, f64::min), lons.iter().copied().fold(f64::MIN, f64::max));
            let cov: Vec<Value> = span.iter().rev().filter(|r| r.thumbs && !r.video).max_by_key(|r| (r.favorite, r.faces.min(3))).map(|r| vec![cover(r)]).unwrap_or_default();
            Some(json!({"name": p.name, "country": p.country, "count": span.len(), "s": s, "n": n, "w": w, "e": e, "covers": cov}))
        })
        .collect();

    let v = json!({"marquee": marquee, "recent_days": recent_days, "categories": categories, "places": top_places, "people": people.into_iter().take(10).collect::<Vec<_>>()});
    *HOME_CACHE.lock().unwrap() = Some((generation, today, v.clone()));
    Ok(v)
}

//! A library's side of living together (tools/agent/design/multi-user.md § Family and shared albums).
//! Everything that crosses libraries is the gateway's (`spaces.rs`): a library only ever reads and
//! writes its own catalogue, and moves or copies its own files to a folder the gateway names.
//!
//! - `GET|POST /api/family/auto`: this person's rules for sending their phone's backup to the
//!   family library by itself (taken at home, or with chosen people in them).
//! - `POST /api/internal/export {ids, dest, move}`: copy (or move) photos' files to `dest`.
//! - `POST /api/internal/ingest {paths, album?}`: put files that just arrived in this library's
//!   folder into its catalogue now (and in an album).
//! - `POST /api/internal/family-due`: the backed-up photos the rules send to the family now.
//!
//! `/api/internal/*` answers only the gateway's own calls: its secret and `x-photos-internal: 1`,
//! a header the gateway strips from every request it passes on.
use crate::api::{ApiError, AppState};
use crate::auth::{self, Owner};
use crate::db;
use crate::library;
use crate::scan::{self, Ctx, Found};
use anyhow::{Result, bail};
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const INTERNAL_HEADER: &str = "x-photos-internal";

type R<T> = Result<T, ApiError>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| ApiError::internal(anyhow::anyhow!(e)))?.map_err(ApiError::from)
}

/// Extractor: a call the gateway itself makes (never a person's request passed on).
pub struct Internal;

impl FromRequestParts<AppState> for Internal {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let ok = st.gateway.as_deref().is_some_and(|s| auth::from_gateway(s, &parts.headers))
            && parts.headers.get(INTERNAL_HEADER).is_some_and(|v| v.as_bytes() == b"1");
        if ok { Ok(Internal) } else { Err(ApiError::not_found()) }
    }
}

// ---------- the rules ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Home {
    pub lat: f64,
    pub lon: f64,
    /// metres
    pub radius_m: f64,
}

/// A person's rules: off, or on with a home (a place and a radius) and/or people from their own
/// People. `since`: when they were turned on (photos backed up before stay where they are).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AutoRule {
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub home: Option<Home>,
    #[serde(default)]
    pub people: Vec<i64>,
    #[serde(default, skip_serializing)]
    pub since: i64,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict {
    /// to the family library
    Send,
    /// faces aren't read yet: ask again later
    Wait,
    /// stays in the person's library
    Keep,
}

/// Metres between two points (haversine).
pub fn distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0_f64;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let (dp, dl) = ((lat2 - lat1).to_radians(), (lon2 - lon1).to_radians());
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// What the rules say about one backed-up photo: where it was taken, whether its faces were read
/// yet, and the people found in it.
pub fn judge(rule: &AutoRule, at: Option<(f64, f64)>, faces_read: bool, people_in: &[i64]) -> Verdict {
    if !rule.on {
        return Verdict::Keep;
    }
    if let (Some(h), Some((lat, lon))) = (&rule.home, at)
        && distance_m(h.lat, h.lon, lat, lon) <= h.radius_m
    {
        return Verdict::Send;
    }
    if !rule.people.is_empty() {
        if !faces_read {
            return Verdict::Wait;
        }
        if people_in.iter().any(|p| rule.people.contains(p)) {
            return Verdict::Send;
        }
    }
    Verdict::Keep
}

pub fn rule(c: &rusqlite::Connection) -> Result<AutoRule> {
    Ok(db::kv_get(c, "family_auto")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// Saves the rules; turning them on starts from now.
pub fn set_rule(ctx: &Ctx, mut r: AutoRule) -> Result<AutoRule> {
    if let Some(h) = &r.home
        && (!(-90.0..=90.0).contains(&h.lat) || !(-180.0..=180.0).contains(&h.lon) || !(10.0..=50_000.0).contains(&h.radius_m))
    {
        bail!("location out of range");
    }
    r.people.sort_unstable();
    r.people.dedup();
    ctx.db.write(|c| {
        let old = rule(c)?;
        r.since = if r.on && !old.on { db::now() } else { old.since };
        db::kv_set(c, "family_auto", &serde_json::to_string(&json!({"on": r.on, "home": r.home, "people": r.people, "since": r.since}))?)?;
        Ok(())
    })?;
    Ok(r)
}

/// The photos the phone backed up since the rules were turned on that the rules send to the
/// family now. Each photo is decided once (a photo whose faces aren't read yet waits for them).
pub fn due(ctx: &Ctx) -> Result<Vec<i64>> {
    ctx.db.write(|c| {
        c.execute_batch("CREATE TABLE IF NOT EXISTS family_checked (asset_id INTEGER PRIMARY KEY, sent INTEGER NOT NULL, at INTEGER NOT NULL)")?;
        let r = rule(c)?;
        if !r.on {
            return Ok(vec![]);
        }
        let mut q = c.prepare(
            "SELECT a.id, a.lat, a.lon, a.faces_ok=1 OR EXISTS(SELECT 1 FROM analysis n WHERE n.asset_id=a.id AND n.stage='faces')
               FROM backup_asset b JOIN asset a ON a.id=b.lib_asset
              WHERE b.state='done' AND b.updated_at >= ?1 AND a.status='present' AND a.hidden_part=0
                AND NOT EXISTS(SELECT 1 FROM family_checked f WHERE f.asset_id=a.id)",
        )?;
        let rows: Vec<(i64, Option<f64>, Option<f64>, bool)> = q.query_map([r.since], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?)))?.collect::<Result<_, _>>()?;
        drop(q);
        let mut send = Vec::new();
        for (id, lat, lon, faces) in rows {
            let people: Vec<i64> = {
                let mut q = c.prepare_cached("SELECT DISTINCT person_id FROM face WHERE asset_id=?1 AND person_id IS NOT NULL")?;
                q.query_map([id], |x| x.get(0))?.collect::<Result<_, _>>()?
            };
            let v = judge(&r, lat.zip(lon), faces, &people);
            if v == Verdict::Wait {
                continue;
            }
            c.execute("INSERT OR REPLACE INTO family_checked(asset_id, sent, at) VALUES(?1,?2,?3)", params![id, (v == Verdict::Send) as i64, db::now()])?;
            if v == Verdict::Send {
                send.push(id);
            }
        }
        Ok(send)
    })
}

// ---------- moving and copying across libraries ----------

/// An asset and the ones that travel with it: a Live Photo's video half, a RAW stacked on it.
fn group(c: &rusqlite::Connection, id: i64) -> Result<Vec<i64>> {
    let mut v = vec![id];
    if let Some(Some(l)) = c.query_row("SELECT live_video_id FROM asset WHERE id=?1", [id], |r| r.get::<_, Option<i64>>(0)).optional()? {
        v.push(l);
    }
    let mut q = c.prepare("SELECT id FROM asset WHERE stack_id=?1 AND id<>?1")?;
    for s in q.query_map([id], |r| r.get::<_, i64>(0))? {
        v.push(s?);
    }
    Ok(v)
}

/// Copies (or moves) photos' files into `dest` (made if missing), never over a file there. A moved
/// photo leaves this catalogue. Returns, per photo, where its files are now.
pub fn export(ctx: &Ctx, ids: &[i64], dest: &Path, mv: bool) -> Result<Vec<(i64, Vec<PathBuf>)>> {
    if !dest.is_absolute() {
        bail!("not a valid folder");
    }
    std::fs::create_dir_all(dest)?;
    let mut out = Vec::new();
    for &id in ids {
        let (members, files) = ctx.db.read(|c| {
            let present: bool = c.query_row("SELECT status='present' FROM asset WHERE id=?1", [id], |r| r.get(0)).optional()?.unwrap_or(false);
            if !present {
                return Ok((vec![], vec![]));
            }
            let members = group(c, id)?;
            let mut files = Vec::new();
            for m in &members {
                let mut q = c.prepare_cached("SELECT rel_path FROM file WHERE asset_id=?1 ORDER BY role='sidecar'")?;
                for f in q.query_map([m], |r| r.get::<_, String>(0))? {
                    files.push(f?);
                }
            }
            Ok((members, files))
        })?;
        if files.is_empty() {
            continue;
        }
        let mut placed = Vec::new();
        for rel in &files {
            let src = ctx.library.join(rel);
            let dst = library::free_name(dest, library::name_of(rel));
            if mv {
                ctx.expect(rel);
                if library::rename_noreplace(&src, &dst).is_err() {
                    // another file system: copy, then remove the original
                    std::fs::copy(&src, &dst)?;
                    std::fs::remove_file(&src)?;
                }
            } else {
                library::reflink(&src, &dst)?;
            }
            placed.push(dst);
        }
        if mv {
            ctx.db.write(|c| {
                let tx = c.transaction()?;
                for m in &members {
                    let _ = tx.execute("DELETE FROM fts_asset WHERE rowid=?1", [m]);
                    tx.execute("DELETE FROM asset WHERE id=?1", [m])?;
                }
                tx.commit()?;
                Ok(())
            })?;
        }
        out.push((id, placed));
    }
    if mv && !out.is_empty() {
        ctx.bump();
    }
    Ok(out)
}

/// Files that just arrived in this library's folder (absolute paths inside it): into the
/// catalogue now, and into `album` when given. Returns the photos they are (Live Photo halves
/// count once).
pub fn ingest(ctx: &Ctx, paths: &[PathBuf], album: Option<i64>) -> Result<Vec<i64>> {
    let root = ctx.library.canonicalize()?;
    let mut rels = Vec::new();
    for p in paths {
        let real = p.canonicalize()?;
        let Ok(rel) = real.strip_prefix(&root) else { bail!("that folder is not part of the library") };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if library::kind_of(library::name_of(&rel)).is_some() && library::in_scope(&rel) {
            rels.push(rel);
        }
    }
    // the watcher may have seen some already
    for _ in 0..2 {
        let known = ctx.db.read(scan::load_files)?;
        let new: Vec<Found> = rels
            .iter()
            .filter(|r| !known.contains_key(*r))
            .filter_map(|r| {
                let st = library::stat(&ctx.library.join(r)).ok()?;
                Some(Found { rel: r.clone(), st, kind: library::kind_of(library::name_of(r))? })
            })
            .collect();
        if new.is_empty() {
            break;
        }
        let mut rep = scan::Report::default();
        match scan::reconcile(ctx, vec![], new, vec![], false, &mut rep) {
            Ok(()) => break,
            Err(e) => tracing::warn!("ingest: {e:#} (again)"),
        }
    }
    let ids = ctx.db.write(|c| {
        let tx = c.transaction()?;
        let mut ids = Vec::new();
        for r in &rels {
            let Some((aid, hidden)) = tx.query_row("SELECT a.id, a.hidden_part FROM file f JOIN asset a ON a.id=f.asset_id WHERE f.rel_path=?1 AND f.role='main'", [r], |x| Ok((x.get::<_, i64>(0)?, x.get::<_, i64>(1)? != 0))).optional()? else { continue };
            let id = if hidden { tx.query_row("SELECT id FROM asset WHERE live_video_id=?1", [aid], |x| x.get(0)).optional()?.unwrap_or(aid) } else { aid };
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        if let Some(a) = album {
            for id in &ids {
                tx.execute("INSERT OR IGNORE INTO album_asset(album_id, asset_id, added_at) VALUES(?1,?2,?3)", params![a, id, db::now()])?;
            }
            tx.execute("UPDATE album SET updated_at=?2 WHERE id=?1", params![a, db::now()])?;
        }
        tx.commit()?;
        Ok(ids)
    })?;
    ctx.bump();
    Ok(ids)
}

// ---------- routes ----------

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/family/auto", get(auto_get).post(auto_set))
        .route("/api/internal/export", post(h_export))
        .route("/api/internal/ingest", post(h_ingest))
        .route("/api/internal/family-due", post(h_due))
}

async fn auto_get(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let r = blocking(move || db.read(rule)).await?;
    Ok(Json(json!(r)))
}

async fn auto_set(_o: Owner, State(st): State<AppState>, Json(b): Json<AutoRule>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let r = blocking(move || set_rule(&ctx, b)).await?;
    Ok(Json(json!(r)))
}

#[derive(Deserialize)]
struct ExportBody {
    ids: Vec<i64>,
    dest: PathBuf,
    #[serde(default, rename = "move")]
    mv: bool,
}

async fn h_export(_i: Internal, State(st): State<AppState>, Json(b): Json<ExportBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let out = blocking(move || export(&ctx, &b.ids, &b.dest, b.mv)).await?;
    Ok(Json(json!({"files": out.into_iter().map(|(id, p)| json!({"id": id, "paths": p})).collect::<Vec<_>>()})))
}

#[derive(Deserialize)]
struct IngestBody {
    paths: Vec<PathBuf>,
    album: Option<i64>,
}

async fn h_ingest(_i: Internal, State(st): State<AppState>, Json(b): Json<IngestBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let ids = blocking(move || ingest(&ctx, &b.paths, b.album)).await?;
    (st.wake_jobs)();
    Ok(Json(json!({"ids": ids})))
}

async fn h_due(_i: Internal, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let ids = blocking(move || due(&ctx)).await?;
    Ok(Json(json!({"ids": ids})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(r: f64) -> AutoRule {
        AutoRule { on: true, home: Some(Home { lat: 45.5, lon: -73.6, radius_m: r }), people: vec![], since: 0 }
    }

    #[test]
    fn taken_at_home_goes_to_the_family() {
        let r = home(200.0);
        // about 110 m north of home: inside
        assert_eq!(judge(&r, Some((45.501, -73.6)), false, &[]), Verdict::Send);
        // about 1.1 km away: outside, and no people rule
        assert_eq!(judge(&r, Some((45.51, -73.6)), true, &[]), Verdict::Keep);
        // no place in the photo
        assert_eq!(judge(&r, None, true, &[]), Verdict::Keep);
        // off: nothing moves, wherever it was taken
        assert_eq!(judge(&AutoRule { on: false, ..r }, Some((45.5, -73.6)), true, &[]), Verdict::Keep);
    }

    #[test]
    fn people_rule_waits_for_faces() {
        let r = AutoRule { on: true, home: None, people: vec![3, 7], since: 0 };
        assert_eq!(judge(&r, None, false, &[]), Verdict::Wait, "faces not read yet");
        assert_eq!(judge(&r, None, true, &[1, 7]), Verdict::Send);
        assert_eq!(judge(&r, None, true, &[1, 2]), Verdict::Keep);
        // the place decides before the faces are read
        let both = AutoRule { people: vec![3], ..home(500.0) };
        assert_eq!(judge(&both, Some((45.5, -73.6)), false, &[]), Verdict::Send);
        assert_eq!(judge(&both, Some((40.0, -73.6)), false, &[]), Verdict::Wait);
    }

    #[test]
    fn distances() {
        assert!(distance_m(0.0, 0.0, 0.0, 0.0) < 1e-6);
        let d = distance_m(45.5, -73.6, 45.501, -73.6);
        assert!((d - 111.2).abs() < 1.0, "{d}");
    }
}

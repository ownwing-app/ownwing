//! Scanning the library into the catalogue, and keeping identity across renames and moves.
//!
//! A batch of observations (from a full walk or from the watcher, after its settle window) is
//! reconciled in this order: unchanged files are skipped; same inode + size means a move by another
//! tool; changed bytes at the same path keep their asset only if the picture is the same
//! (`media_hash`); new files are matched to vanished or missing assets by `media_hash`; whatever is
//! left becomes a new asset, and assets that lost their last file become `missing`, behind a guard
//! that refuses to mark more than 5% of the library missing at once.
use crate::db::{self, Db};
use crate::exif::{ExifPool, Meta};
use crate::library::{self, Kind, Stat};
use anyhow::{Context, Result};
use rayon::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tracing::{info, warn};

#[derive(Clone)]
pub struct Ctx {
    pub db: Db,
    pub exif: ExifPool,
    pub library: PathBuf,
    pub appdata: PathBuf,
    pub data: PathBuf,
    /// library-relative paths the app itself is about to change, with when; the watcher ignores
    /// events on them for a few seconds (see watch.rs)
    pub expected: std::sync::Arc<std::sync::Mutex<HashMap<String, std::time::Instant>>>,
    /// bumped whenever the catalogue changes in a way the timeline shows; drives client refresh
    pub generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl Ctx {
    pub fn expect(&self, rel: &str) {
        self.expected.lock().unwrap().insert(rel.to_string(), std::time::Instant::now());
    }
    pub fn is_expected(&self, rel: &str) -> bool {
        let mut g = self.expected.lock().unwrap();
        g.retain(|_, t| t.elapsed() < std::time::Duration::from_secs(10));
        g.contains_key(rel)
    }
    pub fn bump(&self) {
        self.generation.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Re-read one file after the app changed it (metadata write, undo) and update its rows.
pub fn refresh_file(ctx: &Ctx, file_id: i64, asset_id: i64, rel: &str) -> Result<()> {
    let st = library::stat(&ctx.library.join(rel))?;
    let r = read_one(ctx, &Found { rel: rel.to_string(), st, kind: Kind::Image })?;
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        update_asset(&tx, asset_id, &r)?;
        update_file(&tx, file_id, &r)?;
        tx.execute("INSERT OR IGNORE INTO job(kind, asset_id, created_at) SELECT 'thumbs', id, ?2 FROM asset WHERE id=?1 AND thumbs_ok=0", params![asset_id, db::now()])?;
        tx.commit()?;
        Ok(())
    })?;
    ctx.bump();
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Found {
    pub rel: String,
    pub st: Stat,
    pub kind: Kind,
}

#[derive(Debug, Clone)]
pub struct FileRow {
    pub id: i64,
    pub asset_id: i64,
    pub rel: String,
    pub st: Stat,
    pub role: String,
}

#[derive(Debug, Default, serde::Serialize)]
pub struct Report {
    pub seen: usize,
    pub unchanged: usize,
    pub moved: usize,
    pub reattached: usize,
    pub updated: usize,
    pub replaced: usize,
    pub added: usize,
    pub copies: usize,
    pub missing: usize,
    pub sidecars: usize,
    pub errors: usize,
    pub guard_tripped: bool,
}

/// Every in-scope media file and sidecar under the library root.
pub fn walk(root: &Path) -> Result<Vec<Found>> {
    let mut out = Vec::new();
    let mut stack = vec![String::new()];
    while let Some(dir) = stack.pop() {
        let abs = if dir.is_empty() { root.to_path_buf() } else { root.join(&dir) };
        let rd = match std::fs::read_dir(&abs) {
            Ok(r) => r,
            Err(e) => {
                warn!("cannot list {}: {e}", abs.display());
                continue;
            }
        };
        for ent in rd.flatten() {
            let Some(name) = ent.file_name().to_str().map(str::to_owned) else {
                warn!("skipping non-UTF-8 name in {}", abs.display());
                continue;
            };
            let rel = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
            if !library::in_scope(&rel) {
                continue;
            }
            let Ok(ft) = ent.file_type() else { continue };
            if ft.is_dir() {
                stack.push(rel);
            } else if ft.is_file() {
                if let Some(kind) = library::kind_of(&name) {
                    if let Ok(st) = library::stat(&ent.path()) {
                        out.push(Found { rel, st, kind });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

pub fn load_files(c: &Connection) -> Result<HashMap<String, FileRow>> {
    let mut q = c.prepare("SELECT id, asset_id, rel_path, size, mtime_ns, ctime_ns, inode, role FROM file")?;
    let rows = q.query_map([], |r| {
        Ok(FileRow {
            id: r.get(0)?,
            asset_id: r.get(1)?,
            rel: r.get(2)?,
            st: Stat { size: r.get(3)?, mtime_ns: r.get(4)?, ctime_ns: r.get(5)?, inode: r.get(6)? },
            role: r.get(7)?,
        })
    })?;
    let mut m = HashMap::new();
    for r in rows {
        let r = r?;
        m.insert(r.rel.clone(), r);
    }
    Ok(m)
}

fn same_stat(a: &Stat, b: &Stat) -> bool {
    a.size == b.size && a.mtime_ns == b.mtime_ns && a.ctime_ns == b.ctime_ns && a.inode == b.inode
}

/// Full scan: walk everything and reconcile with the catalogue.
pub fn full_scan(ctx: &Ctx, force: bool) -> Result<Report> {
    library::check_root(&ctx.library, true)?;
    let t0 = std::time::Instant::now();
    let found = walk(&ctx.library)?;
    let known = ctx.db.read(load_files)?;
    let on_disk: HashSet<&str> = found.iter().map(|f| f.rel.as_str()).collect();
    let mut rep = Report { seen: found.len(), ..Default::default() };
    let mut changed = Vec::new();
    let mut new = Vec::new();
    for f in &found {
        match known.get(&f.rel) {
            Some(row) if same_stat(&row.st, &f.st) => rep.unchanged += 1,
            Some(row) => changed.push((row.clone(), f.clone())),
            None => new.push(f.clone()),
        }
    }
    let vanished: Vec<FileRow> = known.values().filter(|r| !on_disk.contains(r.rel.as_str())).cloned().collect();
    info!("walk: {} files in {:.1}s ({} unchanged, {} changed, {} new, {} vanished)",
        found.len(), t0.elapsed().as_secs_f32(), rep.unchanged, changed.len(), new.len(), vanished.len());
    reconcile(ctx, changed, new, vanished, force, &mut rep)?;
    ctx.db.write(|c| {
        db::kv_set(c, "last_full_scan", &db::now().to_string())?;
        db::kv_set(c, "last_full_scan_report", &serde_json::to_string(&rep)?)?;
        Ok(())
    })?;
    info!("scan done in {:.1}s: {rep:?}", t0.elapsed().as_secs_f32());
    Ok(rep)
}

struct Read {
    f: Found,
    meta: Meta,
    file_hash: String,
    sha256: String,
}

fn read_one(ctx: &Ctx, f: &Found) -> Result<Read> {
    let abs = ctx.library.join(&f.rel);
    let (file_hash, sha256) = library::hash_file(&abs)?;
    let meta = ctx.exif.read(&abs)?;
    Ok(Read { f: f.clone(), meta, file_hash, sha256 })
}

/// Reconcile a batch of observations with the catalogue (the full scan).
pub fn reconcile(ctx: &Ctx, changed: Vec<(FileRow, Found)>, new: Vec<Found>, vanished: Vec<FileRow>, force: bool, rep: &mut Report) -> Result<()> {
    reconcile_held(ctx, changed, new, vanished, &HashSet::new(), force, rep).map(|_| ())
}

/// Reconcile, keeping vanished files listed in `hold` (by file id) pending instead of marking their
/// assets missing when nothing matched them yet. Returns the ids still held.
pub fn reconcile_held(ctx: &Ctx, mut changed: Vec<(FileRow, Found)>, new: Vec<Found>, vanished: Vec<FileRow>, hold: &HashSet<i64>, force: bool, rep: &mut Report) -> Result<HashSet<i64>> {
    let mut vanished: Vec<FileRow> = vanished;
    let mut new: Vec<Found> = new;

    // 1. Moves by other tools: the inode and size survive a rename on the same file system.
    let mut by_inode: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, v) in vanished.iter().enumerate() {
        by_inode.insert((v.st.inode, v.st.size), i);
    }
    let mut moved: Vec<(FileRow, Found)> = Vec::new();
    let mut taken_v: HashSet<usize> = HashSet::new();
    new.retain(|f| match by_inode.get(&(f.st.inode, f.st.size)) {
        Some(&i) if !taken_v.contains(&i) => {
            taken_v.insert(i);
            moved.push((vanished[i].clone(), f.clone()));
            false
        }
        _ => true,
    });
    let mut keep_v = Vec::new();
    for (i, v) in vanished.into_iter().enumerate() {
        if !taken_v.contains(&i) {
            keep_v.push(v);
        }
    }
    vanished = keep_v;
    if !moved.is_empty() {
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (row, f) in &moved {
                tx.execute(
                    "UPDATE file SET rel_path=?1, folder=?2, size=?3, mtime_ns=?4, ctime_ns=?5, inode=?6, seen_at=?7 WHERE id=?8",
                    params![f.rel, library::folder_of(&f.rel), f.st.size, f.st.mtime_ns, f.st.ctime_ns, f.st.inode, db::now(), row.id],
                )?;
                if row.role == "main" {
                    fts_update(&tx, row.asset_id)?;
                }
            }
            tx.commit()?;
            Ok(())
        })?;
        rep.moved += moved.len();
        // a moved file whose bytes also changed is re-read below
        for (row, f) in moved {
            if row.st.mtime_ns != f.st.mtime_ns || row.st.ctime_ns != f.st.ctime_ns {
                let mut row = row;
                row.rel = f.rel.clone();
                changed.push((row, f));
            }
        }
    }
    let mut changed = changed;

    // 2. Sidecars attach to the photo with the same name stem in the same folder.
    let (sidecars, media): (Vec<Found>, Vec<Found>) = new.into_iter().partition(|f| f.kind == Kind::Sidecar);
    changed.retain(|(row, _)| row.role == "main");

    // 3. Read metadata + hashes in parallel, in chunks so progress is committed as it goes.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(workers()).build()?;
    for chunk in changed.chunks(400) {
        let reads: Vec<(FileRow, Result<Read>)> = pool.install(|| chunk.par_iter().map(|(row, f)| (row.clone(), read_one(ctx, f))).collect());
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (row, r) in reads {
                match r {
                    Ok(r) => {
                        let old_hash: Option<String> = tx.query_row("SELECT media_hash FROM asset WHERE id=?1", [row.asset_id], |x| x.get(0)).optional()?.flatten();
                        if old_hash.is_some() && old_hash == r.meta.media_hash {
                            update_asset(&tx, row.asset_id, &r)?;
                            update_file(&tx, row.id, &r)?;
                            rep.updated += 1;
                        } else {
                            // a different picture now lives at this path: the old asset lost its file
                            tx.execute("DELETE FROM file WHERE id=?1", [row.id])?;
                            orphan_if_fileless(&tx, row.asset_id)?;
                            let id = insert_asset(&tx, &r)?;
                            insert_file(&tx, id, &r)?;
                            rep.replaced += 1;
                        }
                    }
                    Err(e) => {
                        warn!("read {}: {e:#}", row.rel);
                        rep.errors += 1;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        })?;
    }

    // 4. Orphans that new files may belong to: assets whose files vanished in this batch, plus
    //    assets already missing. Matched by picture hash.
    let vanished_assets: HashSet<i64> = vanished.iter().filter(|v| v.role == "main").map(|v| v.asset_id).collect();
    let mut orphans: HashMap<String, Vec<i64>> = ctx.db.read(|c| {
        let mut m: HashMap<String, Vec<i64>> = HashMap::new();
        let mut q = c.prepare("SELECT id, media_hash FROM asset WHERE status='missing' AND media_hash IS NOT NULL")?;
        for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, h) = r?;
            m.entry(h).or_default().push(id);
        }
        let mut q = c.prepare("SELECT media_hash FROM asset WHERE id=?1")?;
        for id in &vanished_assets {
            if let Some(Some(h)) = q.query_row([id], |r| r.get::<_, Option<String>>(0)).optional()? {
                m.entry(h).or_default().push(*id);
            }
        }
        Ok(m)
    })?;
    let mut reattached_assets: HashSet<i64> = HashSet::new();

    for chunk in media.chunks(400) {
        let reads: Vec<(Found, Result<Read>)> = pool.install(|| chunk.par_iter().map(|f| (f.clone(), read_one(ctx, f))).collect());
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for (f, r) in reads {
                let r = match r {
                    Ok(r) => r,
                    Err(e) => {
                        warn!("read {}: {e:#}", f.rel);
                        rep.errors += 1;
                        continue;
                    }
                };
                let orphan = r.meta.media_hash.as_ref().and_then(|h| orphans.get_mut(h)).and_then(|v| v.pop());
                if let Some(aid) = orphan {
                    // the same picture reappeared elsewhere: a move or copy+delete by another tool
                    tx.execute("DELETE FROM file WHERE asset_id=?1 AND role='main'", [aid])?;
                    insert_file(&tx, aid, &r)?;
                    update_asset(&tx, aid, &r)?;
                    tx.execute("UPDATE asset SET status='present', missing_since=NULL WHERE id=?1 AND status='missing'", [aid])?;
                    reattached_assets.insert(aid);
                    rep.reattached += 1;
                } else {
                    let is_copy = match &r.meta.media_hash {
                        Some(h) => tx.query_row("SELECT 1 FROM asset WHERE media_hash=?1 AND status='present' LIMIT 1", [h], |_| Ok(())).optional()?.is_some(),
                        None => false,
                    };
                    let id = insert_asset(&tx, &r)?;
                    insert_file(&tx, id, &r)?;
                    if is_copy {
                        rep.copies += 1;
                    }
                    rep.added += 1;
                }
            }
            tx.commit()?;
            Ok(())
        })?;
        info!("indexed {}/{} new files", rep.added + rep.reattached, media.len());
    }

    // 5. What vanished and did not come back. Guard against a missing mount or a mass deletion.
    let held: HashSet<i64> = vanished.iter().filter(|v| hold.contains(&v.id) && !reattached_assets.contains(&v.asset_id)).map(|v| v.id).collect();
    let vanished: Vec<FileRow> = vanished.into_iter().filter(|v| !held.contains(&v.id)).collect();
    let present: i64 = ctx.db.read(|c| Ok(c.query_row("SELECT count(*) FROM asset WHERE status='present'", [], |r| r.get(0))?))?;
    let losing: HashSet<i64> = vanished.iter().filter(|v| v.role == "main" && !reattached_assets.contains(&v.asset_id)).map(|v| v.asset_id).collect();
    let limit = std::cmp::max(20, present / 20) as usize;
    if losing.len() > limit && !force {
        warn!("guard: {} of {} assets would go missing at once (limit {}); not applying. Run a forced scan once the cause is known.", losing.len(), present, limit);
        rep.guard_tripped = true;
        ctx.db.write(|c| db::kv_set(c, "scan_guard", &serde_json::json!({"at": db::now(), "would_miss": losing.len(), "present": present}).to_string()))?;
    } else {
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for v in &vanished {
                if reattached_assets.contains(&v.asset_id) {
                    continue; // its file row was already replaced
                }
                tx.execute("DELETE FROM file WHERE id=?1", [v.id])?;
                if v.role == "main" && orphan_if_fileless(&tx, v.asset_id)? {
                    rep.missing += 1;
                }
            }
            db::kv_set(&tx, "scan_guard", "")?;
            tx.commit()?;
            Ok(())
        })?;
    }

    // 6. Sidecars, Live Photo pairs, thumbnail jobs.
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for s in &sidecars {
            let folder = library::folder_of(&s.rel);
            let stem = library::stem_of(library::name_of(&s.rel)).to_lowercase();
            let mut q = tx.prepare_cached("SELECT asset_id, rel_path FROM file WHERE folder=?1 AND role='main'")?;
            let owner = q.query_map([folder], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
                .filter_map(|x| x.ok())
                .find(|(_, rel)| library::stem_of(library::name_of(rel)).to_lowercase() == stem)
                .map(|x| x.0);
            if let Some(aid) = owner {
                tx.execute(
                    "INSERT INTO file(asset_id, rel_path, folder, size, mtime_ns, ctime_ns, inode, role, seen_at) VALUES(?1,?2,?3,?4,?5,?6,?7,'sidecar',?8)
                     ON CONFLICT(rel_path) DO UPDATE SET asset_id=excluded.asset_id, size=excluded.size, mtime_ns=excluded.mtime_ns, ctime_ns=excluded.ctime_ns, inode=excluded.inode",
                    params![aid, s.rel, folder, s.st.size, s.st.mtime_ns, s.st.ctime_ns, s.st.inode, db::now()],
                )?;
                rep.sidecars += 1;
            }
        }
        pair_live_photos(&tx)?;
        stack_raw_pairs(&tx)?;
        tx.execute(
            "INSERT OR IGNORE INTO job(kind, asset_id, created_at) SELECT 'thumbs', id, ?1 FROM asset WHERE status='present' AND thumbs_ok=0",
            [db::now()],
        )?;
        tx.commit()?;
        Ok(())
    })?;
    Ok(held)
}

pub fn workers() -> usize {
    std::env::var("PHOTOS_WORKERS").ok().and_then(|v| v.parse().ok()).unwrap_or(6)
}

pub fn thumb_key(media_or_file_hash: &str, orientation: i64) -> i64 {
    let h = blake3::hash(format!("{media_or_file_hash}:{orientation}").as_bytes());
    i64::from_le_bytes(h.as_bytes()[..8].try_into().unwrap()) & i64::MAX
}

fn asset_fields(r: &Read) -> (crate::dates::Taken, i64, i64) {
    let taken = crate::dates::taken(&r.meta, &r.f.rel, r.f.st.mtime_ns / 1_000_000_000);
    let (w, h) = r.meta.display_dims();
    (taken, w, h)
}

fn orientation_key(m: &Meta) -> i64 {
    if m.is_video() { 100 + m.rotation.rem_euclid(360) } else { m.orientation }
}

fn insert_asset(tx: &Connection, r: &Read) -> Result<i64> {
    let (t, w, h) = asset_fields(r);
    let m = &r.meta;
    let hash = m.media_hash.clone().unwrap_or_else(|| r.file_hash.clone());
    let now = db::now();
    tx.execute(
        "INSERT INTO asset(kind, taken_at, tz_offset, taken_src, width, height, orientation, duration_ms, mime, make, model, lens,
           fnumber, exposure, iso, focal, lat, lon, alt, description, video_codec, media_hash, thumb_key, live_id, created_at, updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?25)",
        params![
            if m.is_video() { "video" } else { "photo" }, t.at, t.tz_offset, t.src, w, h, m.orientation,
            m.duration.map(|d| (d * 1000.0) as i64), m.mime, m.make, m.model, m.lens, m.fnumber, m.exposure, m.iso, m.focal,
            m.lat, m.lon, m.alt, m.description, m.codec, hash, thumb_key(&hash, orientation_key(m)), m.content_id, now
        ],
    )?;
    let id = tx.last_insert_rowid();
    Ok(id)
}

fn update_asset(tx: &Connection, id: i64, r: &Read) -> Result<()> {
    let (t, w, h) = asset_fields(r);
    let m = &r.meta;
    let hash = m.media_hash.clone().unwrap_or_else(|| r.file_hash.clone());
    let key = thumb_key(&hash, orientation_key(m));
    tx.execute(
        "UPDATE asset SET taken_at=?2, tz_offset=?3, taken_src=?4, width=?5, height=?6, orientation=?7, duration_ms=?8, mime=?9,
           make=?10, model=?11, lens=?12, fnumber=?13, exposure=?14, iso=?15, focal=?16, lat=?17, lon=?18, alt=?19, description=?20,
           video_codec=?21, media_hash=?22, live_id=?23, updated_at=?24,
           place_id = CASE WHEN lat IS ?17 AND lon IS ?18 THEN place_id ELSE NULL END,
           thumbs_ok = CASE WHEN thumb_key=?25 THEN thumbs_ok ELSE 0 END, thumb_key=?25
         WHERE id=?1",
        params![
            id, t.at, t.tz_offset, t.src, w, h, m.orientation, m.duration.map(|d| (d * 1000.0) as i64), m.mime,
            m.make, m.model, m.lens, m.fnumber, m.exposure, m.iso, m.focal, m.lat, m.lon, m.alt, m.description,
            m.codec, hash, m.content_id, db::now(), key
        ],
    )?;
    fts_update(tx, id)?;
    Ok(())
}

fn insert_file(tx: &Connection, asset_id: i64, r: &Read) -> Result<()> {
    let f = &r.f;
    tx.execute(
        "INSERT INTO file(asset_id, rel_path, folder, size, mtime_ns, ctime_ns, inode, file_hash, sha256, role, seen_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?10,'main',?9)
         ON CONFLICT(rel_path) DO UPDATE SET asset_id=excluded.asset_id, size=excluded.size, mtime_ns=excluded.mtime_ns,
           ctime_ns=excluded.ctime_ns, inode=excluded.inode, file_hash=excluded.file_hash, sha256=excluded.sha256, role='main', seen_at=excluded.seen_at",
        params![asset_id, f.rel, library::folder_of(&f.rel), f.st.size, f.st.mtime_ns, f.st.ctime_ns, f.st.inode, r.file_hash, db::now(), r.sha256],
    )?;
    fts_update(tx, asset_id)?;
    Ok(())
}

fn update_file(tx: &Connection, file_id: i64, r: &Read) -> Result<()> {
    let f = &r.f;
    tx.execute(
        "UPDATE file SET size=?2, mtime_ns=?3, ctime_ns=?4, inode=?5, file_hash=?6, sha256=?8, seen_at=?7 WHERE id=?1",
        params![file_id, f.st.size, f.st.mtime_ns, f.st.ctime_ns, f.st.inode, r.file_hash, db::now(), r.sha256],
    )?;
    Ok(())
}

/// Mark the asset missing if it has no main file left. Returns true if it changed.
fn orphan_if_fileless(tx: &Connection, asset_id: i64) -> Result<bool> {
    let n = tx.execute(
        "UPDATE asset SET status='missing', missing_since=?2 WHERE id=?1 AND status='present'
           AND NOT EXISTS (SELECT 1 FROM file WHERE asset_id=?1 AND role='main')",
        params![asset_id, db::now()],
    )?;
    Ok(n > 0)
}

/// A Live Photo is a still and a short MOV sharing an Apple ContentIdentifier (or, failing that, the
/// same name in the same folder). The still shows; the MOV becomes its hidden motion part.
pub fn pair_live_photos(tx: &Connection) -> Result<usize> {
    let n = tx.execute(
        "UPDATE asset AS p SET kind='live', live_video_id=v.id
         FROM asset AS v
         WHERE p.live_id IS NOT NULL AND v.live_id = p.live_id AND p.kind != 'video' AND v.kind='video'
           AND p.status='present' AND v.status='present' AND (p.live_video_id IS NULL OR p.live_video_id != v.id)",
        [],
    )?;
    let m = tx.execute(
        "UPDATE asset AS p SET kind='live', live_video_id=v.id
         FROM file AS pf, file AS vf, asset AS v
         WHERE pf.asset_id=p.id AND pf.role='main' AND vf.asset_id=v.id AND vf.role='main'
           AND p.kind='photo' AND v.kind='video' AND p.live_video_id IS NULL AND v.duration_ms <= 3500
           AND p.status='present' AND v.status='present'
           AND pf.folder = vf.folder
           AND lower(substr(pf.rel_path, 1, length(pf.rel_path) - instr(reverse_ext(pf.rel_path), '.')))
             = lower(substr(vf.rel_path, 1, length(vf.rel_path) - instr(reverse_ext(vf.rel_path), '.')))",
        [],
    ).unwrap_or(0);
    tx.execute("UPDATE asset SET hidden_part = (id IN (SELECT live_video_id FROM asset WHERE live_video_id IS NOT NULL AND status='present'))
                WHERE kind='video' AND hidden_part != (id IN (SELECT live_video_id FROM asset WHERE live_video_id IS NOT NULL AND status='present'))", [])?;
    Ok(n + m)
}

/// RAW + JPEG/HEIC of the same shot (same folder, same name stem) form a stack: the processed file
/// shows in the library, the RAW rides along (stack_id = the shown asset, hidden from the grid).
pub fn stack_raw_pairs(tx: &Connection) -> Result<usize> {
    let n = tx.execute(
        "UPDATE asset AS r SET stack_id = j.id, hidden_part = 1
         FROM file AS rf, file AS jf, asset AS j
         WHERE rf.asset_id = r.id AND rf.role='main' AND lower(rf.rel_path) LIKE '%.dng'
           AND jf.asset_id = j.id AND jf.role='main' AND jf.folder = rf.folder AND j.id != r.id
           AND (lower(jf.rel_path) LIKE '%.jpg' OR lower(jf.rel_path) LIKE '%.jpeg' OR lower(jf.rel_path) LIKE '%.heic')
           AND lower(substr(jf.rel_path, 1, length(jf.rel_path) - instr(reverse_ext(jf.rel_path), '.')))
             = lower(substr(rf.rel_path, 1, length(rf.rel_path) - instr(reverse_ext(rf.rel_path), '.')))
           AND r.status='present' AND j.status='present' AND (r.stack_id IS NULL OR r.stack_id != j.id)",
        [],
    )?;
    // a RAW whose partner went away shows on its own again
    tx.execute(
        "UPDATE asset SET stack_id=NULL, hidden_part=0 WHERE stack_id IS NOT NULL AND kind='photo'
           AND NOT EXISTS (SELECT 1 FROM asset j WHERE j.id=asset.stack_id AND j.status='present')",
        [],
    )?;
    Ok(n)
}

/// Full-text row for an asset: file name, folder, caption (place and people are added later).
pub fn fts_update(tx: &Connection, asset_id: i64) -> Result<()> {
    tx.execute("DELETE FROM fts_asset WHERE rowid=?1", [asset_id])?;
    tx.execute(&format!("INSERT INTO fts_asset(rowid, name, folder, description, place, people, text, caption) {FTS_SELECT} WHERE a.id=?1 LIMIT 1"), [asset_id])
        .context("fts update")?;
    Ok(())
}

/// What full-text search knows of a photo: its file name and folder, caption, place names (fr/en/ar),
/// the people in it, the text read in it, and its written description.
const FTS_SELECT: &str = "SELECT a.id, f.rel_path, f.folder, coalesce(a.description,''),
                coalesce((SELECT name || ' ' || coalesce(name_fr,'') || ' ' || coalesce(name_ar,'') || ' ' || coalesce(admin1,'') || ' ' || coalesce(country,'') FROM place WHERE id=a.place_id), ''),
                coalesce((SELECT group_concat(p.name, ' ') FROM face fc JOIN person p ON p.id=fc.person_id WHERE fc.asset_id=a.id AND p.name IS NOT NULL), ''),
                coalesce((SELECT text FROM ocr WHERE asset_id=a.id), ''),
                coalesce((SELECT text FROM caption WHERE asset_id=a.id), '')
         FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main'";

/// Refill full-text search for the whole library after its table was made again (a few seconds).
pub fn rebuild_fts(ctx: &Ctx) -> Result<()> {
    let todo = ctx.db.read(|c| Ok(crate::db::kv_get(c, "fts_rebuild")?.as_deref() == Some("1")))?;
    if !todo {
        return Ok(());
    }
    let t0 = std::time::Instant::now();
    let n = ctx.db.write(|c| {
        let tx = c.transaction()?;
        tx.execute("DELETE FROM fts_asset", [])?;
        let n = tx.execute(&format!("INSERT INTO fts_asset(rowid, name, folder, description, place, people, text, caption) {FTS_SELECT} WHERE a.status != 'missing' GROUP BY a.id"), [])?;
        crate::db::kv_set(&tx, "fts_rebuild", "0")?;
        tx.commit()?;
        Ok(n)
    })?;
    tracing::info!("full-text search rebuilt for {n} photos in {:.1}s", t0.elapsed().as_secs_f32());
    Ok(())
}

/// SQL helper: reverse_ext(s) = s reversed (to find the last '.').
pub fn register_functions(c: &Connection) -> Result<()> {
    use rusqlite::functions::FunctionFlags;
    c.create_scalar_function("reverse_ext", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| {
        let s: String = ctx.get(0)?;
        Ok(s.chars().rev().collect::<String>())
    })?;
    Ok(())
}

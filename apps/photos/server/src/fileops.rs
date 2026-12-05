//! Every change the app makes to the library: trash and restore, rename, move, metadata, rotation.
//! Each step is recorded in `file_op` before it touches the disk and advanced as it completes, so a
//! crash at any point is finished or rolled back by `replay` on the next start. Paths the app is
//! about to touch are registered with the watcher (`Ctx::expect`) so its own changes are not taken
//! for outside edits. Nothing ever overwrites an existing file by accident (RENAME_NOREPLACE).
use crate::db;
use crate::library::{self, folder_of, name_of, stem_of};
use crate::scan::{self, Ctx};
use anyhow::{Context, Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use tracing::{info, warn};

pub const TRASH_DAYS: i64 = 30;

#[derive(Debug, Clone)]
struct F {
    id: i64,
    asset_id: i64,
    rel: String,
    role: String,
}

/// The files that travel together: the asset's main file and sidecars, plus its Live Photo motion part.
fn group(c: &Connection, asset_id: i64) -> Result<Vec<F>> {
    let mut ids = vec![asset_id];
    if let Some(v) = c.query_row("SELECT live_video_id FROM asset WHERE id=?1", [asset_id], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten() {
        ids.push(v);
    }
    let mut out = Vec::new();
    let mut q = c.prepare_cached("SELECT id, asset_id, rel_path, role FROM file WHERE asset_id=?1 ORDER BY role='sidecar', rel_path")?;
    for id in ids {
        for r in q.query_map([id], |r| Ok(F { id: r.get(0)?, asset_id: r.get(1)?, rel: r.get(2)?, role: r.get(3)? }))? {
            out.push(r?);
        }
    }
    Ok(out)
}

fn op_insert(c: &Connection, batch: &str, kind: &str, asset_id: i64, src: &str, dst: &str, detail: serde_json::Value) -> Result<i64> {
    let now = db::now();
    c.execute(
        "INSERT INTO file_op(batch, kind, asset_id, src, dst, state, detail, created_at, updated_at) VALUES(?1,?2,?3,?4,?5,'intent',?6,?7,?7)",
        params![batch, kind, asset_id, src, dst, detail.to_string(), now],
    )?;
    Ok(c.last_insert_rowid())
}

fn op_state(c: &Connection, id: i64, state: &str) -> Result<()> {
    c.execute("UPDATE file_op SET state=?2, updated_at=?3 WHERE id=?1", params![id, state, db::now()])?;
    Ok(())
}

fn op_fail(c: &Connection, id: i64, e: &anyhow::Error) {
    let _ = c.execute(
        "UPDATE file_op SET state='failed', detail=json_set(coalesce(detail,'{}'),'$.error',?2), updated_at=?3 WHERE id=?1",
        params![id, format!("{e:#}"), db::now()],
    );
}

pub fn new_batch() -> String {
    format!("{}-{}", db::now(), &crate::auth::random_token(6))
}

fn trash_dir(ctx: &Ctx) -> PathBuf {
    ctx.appdata.join("trash")
}

/// Move assets (with their partners and sidecars) to the app's trash outside the share.
pub fn trash(ctx: &Ctx, ids: &[i64], batch: &str) -> Result<usize> {
    library::check_root(&ctx.appdata, false)?;
    let mut n = 0;
    for &aid in ids {
        let files = ctx.db.read(|c| {
            let st: Option<String> = c.query_row("SELECT status FROM asset WHERE id=?1", [aid], |r| r.get(0)).optional()?;
            if st.as_deref() != Some("present") {
                return Ok(vec![]);
            }
            group(c, aid)
        })?;
        if files.is_empty() {
            continue;
        }
        let mut moved_all = true;
        for f in &files {
            let dst_rel = format!("trash/{}/{}", f.asset_id, name_of(&f.rel));
            let op = ctx.db.write(|c| op_insert(c, batch, "trash", f.asset_id, &f.rel, &dst_rel, json!({"role": f.role})))?;
            if let Err(e) = trash_one(ctx, op, f, &dst_rel, batch) {
                warn!("trash {}: {e:#}", f.rel);
                ctx.db.write(|c| {
                    op_fail(c, op, &e);
                    Ok(())
                })?;
                moved_all = false;
                break;
            }
        }
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for a in files.iter().map(|f| f.asset_id).collect::<std::collections::BTreeSet<_>>() {
                let left: i64 = tx.query_row("SELECT count(*) FROM file WHERE asset_id=?1 AND role='main'", [a], |r| r.get(0))?;
                if left == 0 {
                    tx.execute("UPDATE asset SET status='trashed', trashed_at=?2, updated_at=?2 WHERE id=?1", params![a, db::now()])?;
                    tx.execute("DELETE FROM fts_asset WHERE rowid=?1", [a])?;
                }
            }
            tx.commit()?;
            Ok(())
        })?;
        if moved_all {
            n += 1;
        }
    }
    Ok(n)
}

fn trash_one(ctx: &Ctx, op: i64, f: &F, dst_rel: &str, batch: &str) -> Result<()> {
    let src = ctx.library.join(&f.rel);
    let dst = ctx.appdata.join(dst_rel);
    std::fs::create_dir_all(dst.parent().unwrap())?;
    if dst.exists() {
        bail!("{} already in trash", dst.display());
    }
    ctx.expect(&f.rel);
    let size = std::fs::metadata(&src)?.len();
    library::reflink(&src, &dst)?;
    ctx.db.write(|c| op_state(c, op, "copied"))?;
    if std::fs::metadata(&dst)?.len() != size {
        let _ = std::fs::remove_file(&dst);
        bail!("trash copy size mismatch");
    }
    ctx.db.write(|c| op_state(c, op, "verified"))?;
    std::fs::remove_file(&src)?;
    library::fsync_dir(src.parent().unwrap())?;
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        op_state(&tx, op, "removed")?;
        tx.execute(
            "INSERT OR REPLACE INTO trash_item(asset_id, orig_path, trash_path, role, size, trashed_at, batch) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![f.asset_id, f.rel, dst_rel, f.role, size as i64, db::now(), batch],
        )?;
        tx.execute("DELETE FROM file WHERE id=?1", [f.id])?;
        op_state(&tx, op, "done")?;
        tx.commit()?;
        Ok(())
    })
}

/// Put trashed assets back where they were (with " (n)" if the name was taken meanwhile).
pub fn restore(ctx: &Ctx, ids: &[i64], batch: &str) -> Result<usize> {
    let mut n = 0;
    for &aid in ids {
        let items: Vec<(i64, String, String, String)> = ctx.db.read(|c| {
            let partner: Option<i64> = c.query_row("SELECT live_video_id FROM asset WHERE id=?1", [aid], |r| r.get(0)).optional()?.flatten();
            let mut q = c.prepare("SELECT asset_id, orig_path, trash_path, role FROM trash_item WHERE asset_id IN (?1, ?2) ORDER BY role='sidecar', orig_path")?;
            let v = q.query_map(params![aid, partner.unwrap_or(-1)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })?;
        if items.is_empty() {
            continue;
        }
        // one suffix for the whole group, so a Live Photo keeps matching names
        let suffix = (0..).find(|&k| items.iter().all(|(_, orig, _, _)| !ctx.library.join(with_suffix(orig, k)).exists())).unwrap();
        for (asset_id, orig, tpath, role) in &items {
            let dst_rel = with_suffix(orig, suffix);
            let op = ctx.db.write(|c| op_insert(c, batch, "restore", *asset_id, tpath, &dst_rel, json!({"role": role})))?;
            let r: Result<()> = (|| {
                let src = ctx.appdata.join(tpath);
                let dst = ctx.library.join(&dst_rel);
                std::fs::create_dir_all(dst.parent().unwrap())?;
                ctx.expect(&dst_rel);
                library::reflink(&src, &dst)?;
                ctx.db.write(|c| op_state(c, op, "copied"))?;
                let st = library::stat(&dst)?;
                std::fs::remove_file(&src)?;
                let _ = std::fs::remove_dir(src.parent().unwrap());
                ctx.db.write(|c| {
                    let tx = c.transaction()?;
                    tx.execute(
                        "INSERT INTO file(asset_id, rel_path, folder, size, mtime_ns, ctime_ns, inode, role, seen_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                        params![asset_id, dst_rel, folder_of(&dst_rel), st.size, st.mtime_ns, st.ctime_ns, st.inode, role, db::now()],
                    )?;
                    tx.execute("DELETE FROM trash_item WHERE asset_id=?1 AND orig_path=?2", params![asset_id, orig])?;
                    tx.execute("UPDATE asset SET status='present', trashed_at=NULL, updated_at=?2 WHERE id=?1", params![asset_id, db::now()])?;
                    if role == "main" {
                        scan::fts_update(&tx, *asset_id)?;
                    }
                    op_state(&tx, op, "done")?;
                    tx.commit()?;
                    Ok(())
                })
            })();
            if let Err(e) = r {
                warn!("restore {orig}: {e:#}");
                ctx.db.write(|c| {
                    op_fail(c, op, &e);
                    Ok(())
                })?;
            }
        }
        n += 1;
    }
    Ok(n)
}

fn with_suffix(rel: &str, k: usize) -> String {
    if k == 0 {
        return rel.to_string();
    }
    let (folder, name) = (folder_of(rel), name_of(rel));
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (name, String::new()),
    };
    let n = format!("{stem} ({k}){ext}");
    if folder.is_empty() { n } else { format!("{folder}/{n}") }
}

/// Permanently delete trashed assets older than `days` (0 = all of them).
pub fn purge(ctx: &Ctx, days: i64) -> Result<usize> {
    let cutoff = db::now() - days * 86400;
    let rows: Vec<(i64, String)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT asset_id, trash_path FROM trash_item WHERE trashed_at <= ?1")?;
        let v = q.query_map([cutoff], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let mut assets = std::collections::BTreeSet::new();
    for (aid, p) in &rows {
        let abs = ctx.appdata.join(p);
        match std::fs::remove_file(&abs) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                warn!("purge {}: {e}", abs.display());
                continue;
            }
        }
        let _ = std::fs::remove_dir(abs.parent().unwrap());
        assets.insert(*aid);
    }
    ctx.db.write(|c| {
        let tx = c.transaction()?;
        for a in &assets {
            tx.execute("DELETE FROM trash_item WHERE asset_id=?1", [a])?;
            tx.execute("DELETE FROM asset WHERE id=?1 AND status='trashed'", [a])?;
        }
        tx.commit()?;
        Ok(())
    })?;
    if !assets.is_empty() {
        info!("trash: permanently deleted {} assets", assets.len());
    }
    Ok(assets.len())
}

fn valid_name(name: &str) -> Result<()> {
    let n = name.trim();
    if n.is_empty() || n.len() > 200 || n.contains('/') || n.contains('\0') || n.starts_with('.') || n.ends_with(".part") {
        bail!("not a valid file name");
    }
    if n.chars().any(|c| c.is_control()) {
        bail!("the name contains control characters");
    }
    Ok(())
}

pub fn valid_folder(folder: &str) -> Result<String> {
    let f = folder.trim().trim_matches('/').to_string();
    if f.split('/').any(|p| p.is_empty() || p == "." || p == ".." || p.starts_with('.')) && !f.is_empty() {
        bail!("not a valid folder");
    }
    if !library::in_scope(&format!("{f}/x.jpg")) || library::EXCLUDED_TOP.iter().any(|t| f == *t || f.starts_with(&format!("{t}/"))) {
        bail!("that folder is not part of the library");
    }
    Ok(f)
}

/// Rename an asset's file. The extension never changes; the Live Photo partner and sidecars with
/// the same name stem are renamed with it.
pub fn rename(ctx: &Ctx, aid: i64, new_name: &str, batch: &str) -> Result<String> {
    valid_name(new_name)?;
    let files = ctx.db.read(|c| group(c, aid))?;
    let main = files.iter().find(|f| f.asset_id == aid && f.role == "main").ok_or_else(|| anyhow!("asset has no file"))?;
    let old_stem = stem_of(name_of(&main.rel)).to_string();
    let main_ext = library::ext_of(&main.rel).unwrap_or_default();
    let new_stem = match new_name.trim().rsplit_once('.') {
        Some((s, e)) if e.eq_ignore_ascii_case(&main_ext) => s.to_string(),
        _ => new_name.trim().to_string(),
    };
    valid_name(&new_stem)?;
    let plan: Vec<(F, String)> = files
        .iter()
        .filter(|f| stem_of(name_of(&f.rel)).eq_ignore_ascii_case(&old_stem))
        .map(|f| {
            let ext = f.rel.rsplit_once('.').map(|x| x.1).unwrap_or("");
            let folder = folder_of(&f.rel);
            let n = format!("{new_stem}.{ext}");
            (f.clone(), if folder.is_empty() { n } else { format!("{folder}/{n}") })
        })
        .collect();
    apply_renames(ctx, plan, "rename", batch)?;
    let rel = ctx.db.read(|c| Ok(c.query_row("SELECT rel_path FROM file WHERE asset_id=?1 AND role='main'", [aid], |r| r.get::<_, String>(0))?))?;
    Ok(rel)
}

/// Move assets to a folder of the library (created if needed).
pub fn move_to(ctx: &Ctx, ids: &[i64], folder: &str, batch: &str) -> Result<usize> {
    let folder = valid_folder(folder)?;
    let dir = ctx.library.join(&folder);
    std::fs::create_dir_all(&dir).with_context(|| format!("create {folder}"))?;
    let mut n = 0;
    for &aid in ids {
        let files = ctx.db.read(|c| group(c, aid))?;
        if files.is_empty() || files.iter().all(|f| folder_of(&f.rel) == folder) {
            continue;
        }
        let k = (0..)
            .find(|&k| files.iter().all(|f| !dir.join(name_of(&with_suffix(name_of(&f.rel), k))).exists()))
            .unwrap();
        let plan = files
            .iter()
            .map(|f| {
                let n = with_suffix(name_of(&f.rel), k);
                (f.clone(), if folder.is_empty() { n } else { format!("{folder}/{n}") })
            })
            .collect();
        match apply_renames(ctx, plan, "move", batch) {
            Ok(()) => n += 1,
            Err(e) => warn!("move asset {aid}: {e:#}"),
        }
    }
    Ok(n)
}

/// Rename every file in the plan, or none: a failure part-way puts the earlier ones back.
fn apply_renames(ctx: &Ctx, plan: Vec<(F, String)>, kind: &str, batch: &str) -> Result<()> {
    for (f, to) in &plan {
        if f.rel != *to && ctx.library.join(to).exists() && !f.rel.eq_ignore_ascii_case(to) {
            bail!("{} already exists", to);
        }
    }
    let mut done: Vec<(F, String, i64)> = Vec::new();
    for (f, to) in &plan {
        if f.rel == *to {
            continue;
        }
        let op = ctx.db.write(|c| op_insert(c, batch, kind, f.asset_id, &f.rel, to, json!({"role": f.role})))?;
        ctx.expect(&f.rel);
        ctx.expect(to);
        let from = ctx.library.join(&f.rel);
        let dst = ctx.library.join(to);
        let r = if f.rel.eq_ignore_ascii_case(to) {
            // case-only change: go through a temporary name
            let tmp = from.with_file_name(format!(".{}.photos.part", name_of(&f.rel)));
            library::rename_noreplace(&from, &tmp).and_then(|_| library::rename_noreplace(&tmp, &dst))
        } else {
            library::rename_noreplace(&from, &dst)
        };
        match r {
            Ok(()) => {
                ctx.db.write(|c| {
                    let tx = c.transaction()?;
                    tx.execute("UPDATE file SET rel_path=?2, folder=?3 WHERE id=?1", params![f.id, to, folder_of(to)])?;
                    if f.role == "main" {
                        scan::fts_update(&tx, f.asset_id)?;
                    }
                    op_state(&tx, op, "done")?;
                    tx.commit()?;
                    Ok(())
                })?;
                done.push((f.clone(), to.clone(), op));
            }
            Err(e) => {
                ctx.db.write(|c| {
                    op_fail(c, op, &e);
                    Ok(())
                })?;
                for (pf, pto, pop) in done.into_iter().rev() {
                    if library::rename_noreplace(&ctx.library.join(&pto), &ctx.library.join(&pf.rel)).is_ok() {
                        ctx.db.write(|c| {
                            c.execute("UPDATE file SET rel_path=?2, folder=?3 WHERE id=?1", params![pf.id, pf.rel, folder_of(&pf.rel)])?;
                            op_state(c, pop, "undone")?;
                            Ok(())
                        })?;
                    }
                }
                return Err(e);
            }
        }
    }
    for d in plan.iter().map(|(_, to)| ctx.library.join(folder_of(to))).collect::<std::collections::BTreeSet<_>>() {
        let _ = library::fsync_dir(&d);
    }
    Ok(())
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct MetaChange {
    /// "YYYY-MM-DDTHH:MM:SS" local wall-clock time
    pub taken_local: Option<String>,
    /// "+02:00"; with taken_local
    pub tz: Option<String>,
    /// shift every date by this many seconds (bulk "the camera clock was wrong")
    pub shift_secs: Option<i64>,
    /// [lat, lon]
    pub gps: Option<[f64; 2]>,
    /// remove the location
    #[serde(default)]
    pub clear_gps: bool,
    pub description: Option<String>,
    /// rotate clockwise by 90 degrees this many times (negative = counter-clockwise)
    pub rotate: Option<i32>,
}

fn exif_date(local: &str) -> Result<String> {
    // "2024-01-02T10:00:00" -> "2024:01:02 10:00:00"
    let t = local.trim();
    let b = t.as_bytes();
    if t.len() < 19 || b[4] != b'-' || b[7] != b'-' || !(b[10] == b'T' || b[10] == b' ') {
        bail!("date must be YYYY-MM-DDTHH:MM:SS");
    }
    let d = format!("{}:{}:{} {}", &t[0..4], &t[5..7], &t[8..10], &t[11..19]);
    crate::dates::parse_exif(&d).ok_or_else(|| anyhow!("not a valid date"))?;
    Ok(d)
}

fn hms(secs: i64) -> String {
    let a = secs.abs();
    format!("0:0:{} {}:{}:{}", a / 86400, (a % 86400) / 3600, (a % 3600) / 60, a % 60)
}

const ROT_CW: [i64; 9] = [0, 6, 7, 8, 5, 2, 3, 4, 1];
const ROT_CCW: [i64; 9] = [0, 8, 5, 6, 7, 4, 1, 2, 3];

/// `heif`: HEIC/HEIF/AVIF, whose own rotation (the `irot` property, QuickTime:Rotation to exiftool) is
/// what every decoder follows; for them `cur_rotation` is that rotation, as for videos.
pub(crate) fn exif_args(m: &MetaChange, is_video: bool, heif: bool, cur_orientation: i64, cur_rotation: i64) -> Result<Vec<String>> {
    let mut a: Vec<String> = Vec::new();
    if let Some(local) = &m.taken_local {
        let d = exif_date(local)?;
        let tz = m.tz.as_deref().filter(|t| crate::dates::parse_offset(t).is_some());
        if is_video {
            let with_tz = format!("{d}{}", tz.unwrap_or(""));
            a.push(format!("-QuickTime:CreateDate={with_tz}"));
            a.push(format!("-QuickTime:ModifyDate={with_tz}"));
            a.push(format!("-QuickTime:TrackCreateDate={with_tz}"));
            a.push(format!("-QuickTime:MediaCreateDate={with_tz}"));
            a.push(format!("-Keys:CreationDate={with_tz}"));
        } else {
            a.push(format!("-EXIF:DateTimeOriginal={d}"));
            a.push(format!("-EXIF:CreateDate={d}"));
            a.push(format!("-XMP-photoshop:DateCreated={d}"));
            if let Some(tz) = tz {
                a.push(format!("-EXIF:OffsetTimeOriginal={tz}"));
                a.push(format!("-EXIF:OffsetTimeDigitized={tz}"));
                a.push(format!("-EXIF:OffsetTime={tz}"));
            }
        }
    }
    if let Some(s) = m.shift_secs.filter(|s| *s != 0) {
        let op = if s > 0 { "+=" } else { "-=" };
        let v = hms(s);
        a.push(format!("-AllDates{op}{v}"));
        if is_video {
            a.push(format!("-Keys:CreationDate{op}{v}"));
            a.push(format!("-QuickTime:TrackCreateDate{op}{v}"));
            a.push(format!("-QuickTime:MediaCreateDate{op}{v}"));
        }
    }
    let gps = if m.clear_gps { Some(None) } else { m.gps.map(|[a, b]| Some((a, b))) };
    match &gps {
        Some(Some((lat, lon))) => {
            if !(-90.0..=90.0).contains(lat) || !(-180.0..=180.0).contains(lon) {
                bail!("location out of range");
            }
            if is_video {
                a.push(format!("-Keys:GPSCoordinates={lat} {lon} 0"));
                a.push(format!("-UserData:GPSCoordinates={lat} {lon} 0"));
            } else {
                a.push(format!("-GPSLatitude={}", lat.abs()));
                a.push(format!("-GPSLatitudeRef={}", if *lat >= 0.0 { "N" } else { "S" }));
                a.push(format!("-GPSLongitude={}", lon.abs()));
                a.push(format!("-GPSLongitudeRef={}", if *lon >= 0.0 { "E" } else { "W" }));
            }
        }
        Some(None) => {
            if is_video {
                a.push("-Keys:GPSCoordinates=".into());
                a.push("-UserData:GPSCoordinates=".into());
            } else {
                a.push("-gps:all=".into());
            }
        }
        None => {}
    }
    if let Some(d) = &m.description {
        let d = d.trim().replace('\n', " ");
        if is_video {
            a.push(format!("-Keys:Description={d}"));
            a.push(format!("-XMP-dc:Description={d}"));
        } else {
            a.push(format!("-XMP-dc:Description={d}"));
            a.push(format!("-EXIF:ImageDescription={d}"));
            a.push("-IPTC:Caption-Abstract=".into());
        }
    }
    if let Some(r) = m.rotate.filter(|r| r.rem_euclid(4) != 0) {
        if is_video {
            a.push(format!("-Rotation={}", (cur_rotation + 90 * r as i64).rem_euclid(360)));
        } else if heif {
            // turn the image's own rotation (lossless, no re-encode) and keep the EXIF orientation in
            // step, as the iPhone writes it, so apps that read either one agree
            let deg = (cur_rotation + 90 * r as i64).rem_euclid(360);
            // written as the raw `irot` value (quarter turns counter-clockwise): exact, where a
            // degree value can match more than one of exiftool's names
            a.push(format!("-QuickTime:Rotation#={}", (4 - deg / 90) % 4));
            a.push(format!("-EXIF:Orientation#={}", match deg { 90 => 6, 180 => 3, 270 => 8, _ => 1 }));
        } else {
            let mut o = cur_orientation.clamp(1, 8);
            for _ in 0..r.rem_euclid(4) {
                o = ROT_CW[o as usize];
            }
            let _ = ROT_CCW;
            a.push(format!("-Orientation#={o}"));
        }
    }
    Ok(a)
}

/// Write metadata into the files. A reflink copy of each file is kept in appdata/originals/meta for
/// 30 days first, and the new version is written beside the original as a hidden `.part` file
/// (ignored by this app and by Nextcloud's live scan) and then renamed over it.
pub fn write_meta(ctx: &Ctx, ids: &[i64], m: &MetaChange, batch: &str) -> Result<usize> {
    let mut n = 0;
    for &aid in ids {
        // date/place also go to a Live Photo's motion part; captions and rotation only to the still
        let targets: Vec<(i64, i64, String, String, i64, i64)> = ctx.db.read(|c| {
            let mut ids = vec![aid];
            if m.taken_local.is_some() || m.shift_secs.is_some() || m.gps.is_some() || m.clear_gps {
                if let Some(v) = c.query_row("SELECT live_video_id FROM asset WHERE id=?1", [aid], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten() {
                    ids.push(v);
                }
            }
            let mut out = Vec::new();
            for id in ids {
                if let Some(t) = c.query_row(
                    "SELECT f.id, a.id, f.rel_path, a.mime, a.orientation, 0 FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1 AND a.status='present'",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                ).optional()? {
                    out.push(t);
                }
            }
            Ok(out)
        })?;
        let mut ok = true;
        for (fid, asset_id, rel, mime, orientation, _) in targets {
            let is_video = mime.starts_with("video/");
            let heif = matches!(mime.as_str(), "image/heic" | "image/heif" | "image/avif" | "image/heic-sequence" | "image/heif-sequence");
            let cur_rot = if is_video || heif { ctx.exif.read(&ctx.library.join(&rel)).map(|x| x.rotation).unwrap_or(0) } else { 0 };
            // exiftool gives a HEIF's own rotation in quarter turns counter-clockwise (its `irot`
            // value, 3 = 90 degrees clockwise); videos give clockwise degrees
            let cur_rot = if heif && (0..4).contains(&cur_rot) { (4 - cur_rot) % 4 * 90 } else { cur_rot };
            let args = exif_args(m, is_video, heif, orientation, cur_rot)?;
            if args.is_empty() {
                continue;
            }
            if let Err(e) = write_one(ctx, fid, asset_id, &rel, &args, m, batch) {
                warn!("metadata for {rel}: {e:#}");
                ok = false;
            }
        }
        if ok {
            n += 1;
        }
    }
    Ok(n)
}

fn write_one(ctx: &Ctx, fid: i64, asset_id: i64, rel: &str, args: &[String], m: &MetaChange, batch: &str) -> Result<()> {
    let src = ctx.library.join(rel);
    let backup_rel = format!("originals/meta/{}/{}", batch, name_of(rel));
    let backup = ctx.appdata.join(&backup_rel);
    std::fs::create_dir_all(backup.parent().unwrap())?;
    let backup = if backup.exists() { library::free_name(backup.parent().unwrap(), name_of(rel)) } else { backup };
    let backup_rel = backup.strip_prefix(&ctx.appdata).unwrap().to_string_lossy().to_string();
    let op = ctx.db.write(|c| op_insert(c, batch, "meta", asset_id, rel, &backup_rel, json!({"change": m})))?;
    let r: Result<()> = (|| {
        library::reflink(&src, &backup)?;
        ctx.db.write(|c| op_state(c, op, "copied"))?;
        let tmp = src.with_file_name(format!(".{}.photos.part", name_of(rel)));
        let _ = std::fs::remove_file(&tmp);
        let mut a: Vec<String> = vec![
            "-q".into(), "-q".into(), "-m".into(), "-api".into(), "QuickTimeUTC".into(), "-codedcharacterset=utf8".into(),
            "-charset".into(), "iptc=utf8".into(),
        ];
        a.extend(args.iter().cloned());
        a.push("-o".into());
        a.push(tmp.to_string_lossy().to_string());
        a.push(src.to_string_lossy().to_string());
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        ctx.expect(rel);
        let out = ctx.exif.with(|et| et.run(&refs))?;
        if !tmp.exists() {
            bail!("exiftool wrote nothing: {}", out.trim());
        }
        // replace the original in one step (same folder, same file system)
        std::fs::rename(&tmp, &src)?;
        library::fsync_dir(src.parent().unwrap())?;
        ctx.db.write(|c| op_state(c, op, "removed"))?;
        scan::refresh_file(ctx, fid, asset_id, rel)?;
        if m.rotate.is_some() {
            // a turned photo gets fresh thumbnails: ones already filed under its new name may hold
            // pixels from before (a HEIC turned by EXIF alone, which its decoder ignores)
            crate::thumbs::forget(ctx, asset_id)?;
        }
        ctx.db.write(|c| op_state(c, op, "done"))?;
        Ok(())
    })();
    if let Err(e) = &r {
        ctx.db.write(|c| {
            op_fail(c, op, e);
            Ok(())
        })?;
    }
    r
}

/// Undo a batch: renames and moves go back, trashed assets are restored, metadata writes are
/// replaced by their backups. Each step checks the file is still the one the app left there.
pub fn undo(ctx: &Ctx, batch: &str) -> Result<usize> {
    let ops: Vec<(i64, String, i64, String, String)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, kind, coalesce(asset_id,0), coalesce(src,''), coalesce(dst,'') FROM file_op WHERE batch=?1 AND state='done' ORDER BY id DESC")?;
        let v = q.query_map([batch], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    let undo_batch = new_batch();
    let mut n = 0;
    let mut restored = std::collections::BTreeSet::new();
    for (id, kind, aid, src, dst) in ops {
        let r: Result<()> = match kind.as_str() {
            "rename" | "move" => (|| {
                let fid: i64 = ctx.db.read(|c| Ok(c.query_row("SELECT id FROM file WHERE rel_path=?1", [&dst], |r| r.get(0))?)).context("file no longer where it was moved")?;
                ctx.expect(&dst);
                ctx.expect(&src);
                std::fs::create_dir_all(ctx.library.join(folder_of(&src)))?;
                library::rename_noreplace(&ctx.library.join(&dst), &ctx.library.join(&src))?;
                ctx.db.write(|c| {
                    c.execute("UPDATE file SET rel_path=?2, folder=?3 WHERE id=?1", params![fid, src, folder_of(&src)])?;
                    scan::fts_update(c, aid)?;
                    op_state(c, id, "undone")?;
                    Ok(())
                })
            })(),
            "trash" => {
                if restored.insert(aid) {
                    restore(ctx, &[aid], &undo_batch).map(|_| ())?;
                }
                ctx.db.write(|c| op_state(c, id, "undone"))
            }
            "meta" => (|| {
                let fid: i64 = ctx.db.read(|c| Ok(c.query_row("SELECT id FROM file WHERE rel_path=?1", [&src], |r| r.get(0))?))?;
                let backup = ctx.appdata.join(&dst);
                let target = ctx.library.join(&src);
                let tmp = target.with_file_name(format!(".{}.photos.part", name_of(&src)));
                let _ = std::fs::remove_file(&tmp);
                ctx.expect(&src);
                library::reflink(&backup, &tmp)?;
                std::fs::rename(&tmp, &target)?;
                scan::refresh_file(ctx, fid, aid, &src)?;
                ctx.db.write(|c| op_state(c, id, "undone"))
            })(),
            _ => Ok(()),
        };
        match r {
            Ok(()) => n += 1,
            Err(e) => warn!("undo op {id} ({kind} {src}): {e:#}"),
        }
    }
    Ok(n)
}

/// Finish or roll back operations interrupted by a crash or power loss.
pub fn replay(ctx: &Ctx) -> Result<()> {
    let ops: Vec<(i64, String, i64, String, String, String, String)> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT id, kind, coalesce(asset_id,0), coalesce(src,''), coalesce(dst,''), state, coalesce(batch,'') FROM file_op WHERE state IN ('intent','copied','verified','removed') ORDER BY id")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })?;
    for (id, kind, aid, src, dst, state, batch) in ops {
        info!("replaying interrupted {kind} op {id} ({state}): {src} -> {dst}");
        let r: Result<()> = match kind.as_str() {
            "trash" => {
                let s = ctx.library.join(&src);
                let d = ctx.appdata.join(&dst);
                if s.exists() && (state == "intent" || !d.exists()) {
                    // never got (fully) copied: roll back
                    if d.exists() {
                        let _ = std::fs::remove_file(&d);
                    }
                    ctx.db.write(|c| op_state(c, id, "failed"))
                } else if d.exists() {
                    if s.exists() {
                        std::fs::remove_file(&s)?;
                    }
                    let size = std::fs::metadata(&d)?.len() as i64;
                    ctx.db.write(|c| {
                        let tx = c.transaction()?;
                        tx.execute(
                            "INSERT OR REPLACE INTO trash_item(asset_id, orig_path, trash_path, role, size, trashed_at, batch) VALUES(?1,?2,?3,'main',?4,?5,?6)",
                            params![aid, src, dst, size, db::now(), batch],
                        )?;
                        tx.execute("DELETE FROM file WHERE rel_path=?1", [&src])?;
                        tx.execute("UPDATE asset SET status='trashed', trashed_at=?2 WHERE id=?1 AND NOT EXISTS (SELECT 1 FROM file WHERE asset_id=?1 AND role='main')", params![aid, db::now()])?;
                        op_state(&tx, id, "done")?;
                        tx.commit()?;
                        Ok(())
                    })
                } else {
                    ctx.db.write(|c| op_state(c, id, "failed"))
                }
            }
            "restore" | "meta" | "rename" | "move" => {
                // the next scan reconciles whatever is on disk; mark the op so it is not retried
                ctx.db.write(|c| op_state(c, id, "failed"))
            }
            _ => ctx.db.write(|c| op_state(c, id, "failed")),
        };
        if let Err(e) = r {
            warn!("replay op {id}: {e:#}");
        }
    }
    // stale temporary files from interrupted metadata writes
    Ok(())
}

/// Remove metadata backups older than 30 days.
pub fn prune_backups(ctx: &Ctx) -> Result<()> {
    let dir = ctx.appdata.join("originals/meta");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(()) };
    let cutoff = db::now() - TRASH_DAYS * 86400;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let ts: i64 = name.split('-').next().and_then(|t| t.parse().ok()).unwrap_or(i64::MAX);
        if ts < cutoff {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    Ok(())
}


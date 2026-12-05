//! Thumbnails with libvips: one decode per asset (shrink-on-load), then every size from that.
//!   p  2560 px long edge, JPEG q85 (viewer preview; JPEG because phones decode it in hardware)
//!   l  720 px tall WebP, m 360 px tall WebP, s 128 px tall WebP (grid at each density)
//! plus a thumbhash, the average colour and a 64-bit dHash. Files are named by the asset's
//! thumb_key, which only changes when the picture or its orientation changes, so they are cached
//! forever by browsers. The embedded colour profile (Display P3 on iPhones) is kept.
use crate::scan::Ctx;
use anyhow::{Context, Result, anyhow, bail};
use crate::vips::{Image, SIZE_DOWN, SIZE_FORCE};
use rusqlite::{OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const GRID: &[(&str, i32)] = &[("l", 720), ("m", 360), ("s", 128)];
pub const PREVIEW: i32 = 2560;

pub fn key_hex(key: i64) -> String {
    format!("{:016x}", key as u64)
}

pub fn path_for(data: &Path, key: i64, size: &str) -> PathBuf {
    let k = key_hex(key);
    let ext = if size == "p" { "jpg" } else { "webp" };
    data.join("thumbs").join(&k[..2]).join(&k[2..4]).join(format!("{k}-{size}.{ext}"))
}

struct Src {
    rel: String,
    mime: String,
    orientation: i64,
    duration_ms: Option<i64>,
    key: i64,
}

/// Decode the asset once, bounded to the preview size, upright. The file is opened the safe way
/// (`library::open_inside`: no symlink, inside the library) and read only through that open file:
/// ffmpeg and exiftool get it as their stdin and read `/proc/self/fd/0`, libvips its fd path.
fn load(ctx: &Ctx, s: &Src) -> Result<Image> {
    let f = crate::library::open_inside(&ctx.library, &s.rel)?;
    let abs = "/proc/self/fd/0";
    let ext = crate::library::ext_of(&s.rel).unwrap_or_default();
    if s.mime.starts_with("video/") {
        let at = match s.duration_ms {
            Some(d) if d > 2500 => "1",
            _ => "0",
        };
        let out = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-ss", at, "-i"]).arg(abs)
            .args(["-frames:v", "1", "-vf", "scale='min(2560,iw)':-2", "-f", "image2pipe", "-vcodec", "mjpeg", "-q:v", "3", "-"])
            .stdin(f.file.try_clone()?)
            .output()
            .context("ffmpeg")?;
        if out.stdout.is_empty() {
            bail!("ffmpeg produced no frame: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        return Image::from_buffer(&out.stdout)?.thumbnail_image(PREVIEW, PREVIEW, SIZE_DOWN);
    }
    if ext == "dng" {
        // Apple ProRAW and most DNGs embed a full-size rendered JPEG; it is what the camera showed
        let out = Command::new("exiftool").args(["-b", "-JpgFromRaw"]).arg(abs).stdin(f.file.try_clone()?).output()?;
        let jpg = if out.stdout.len() > 1000 { out.stdout } else { Command::new("exiftool").args(["-b", "-PreviewImage"]).arg(abs).stdin(f.file.try_clone()?).output()?.stdout };
        if jpg.len() > 1000 {
            let img = Image::from_buffer(&jpg)?;
            let own = img.orientation();
            let img = img.thumbnail_image(PREVIEW, PREVIEW, SIZE_DOWN)?;
            // thumbnail_image honours the preview's own orientation; otherwise apply the DNG's
            return if own > 1 { Ok(img) } else { img.orient(s.orientation) };
        }
    }
    let fd = f.fd_path();
    let p = fd.to_str().ok_or_else(|| anyhow!("non-UTF-8 path"))?;
    // thumbnail applies EXIF orientation; animated/multi-page formats load their first page only
    let src = if matches!(ext.as_str(), "gif" | "webp" | "tif" | "tiff") { format!("{p}[n=1]") } else { p.to_string() };
    // decoded now, while the file is open (libvips reads lazily)
    Image::thumbnail(&src, PREVIEW, PREVIEW, SIZE_DOWN)?.materialize()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn dhash(img: &Image) -> Result<i64> {
    let small = img.thumbnail_image(9, 8, SIZE_FORCE)?;
    let (w, h, px) = small.rgba()?;
    if w != 9 || h != 8 {
        bail!("dhash resize gave {w}x{h}");
    }
    let lum = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        299 * px[i] as u32 + 587 * px[i + 1] as u32 + 114 * px[i + 2] as u32
    };
    let mut bits: u64 = 0;
    for y in 0..8 {
        for x in 0..8 {
            bits = (bits << 1) | (lum(x, y) > lum(x + 1, y)) as u64;
        }
    }
    Ok(bits as i64)
}

/// Generate every size for one asset and record the derived values.
/// Drop an asset's thumbnails so they are made again (on the next request or by the worker).
pub fn forget(ctx: &Ctx, asset_id: i64) -> Result<()> {
    let key: Option<i64> = ctx.db.read(|c| Ok(c.query_row("SELECT thumb_key FROM asset WHERE id=?1", [asset_id], |r| r.get(0)).optional()?.flatten()))?;
    if let Some(k) = key {
        for size in ["s", "m", "l", "p"] {
            let _ = std::fs::remove_file(path_for(&ctx.data, k, size));
        }
    }
    ctx.db.write(|c| {
        c.execute("UPDATE asset SET thumbs_ok=0 WHERE id=?1", [asset_id])?;
        c.execute("INSERT OR IGNORE INTO job(kind, asset_id, created_at) VALUES('thumbs', ?1, ?2)", rusqlite::params![asset_id, crate::db::now()])?;
        Ok(())
    })
}

pub fn generate(ctx: &Ctx, asset_id: i64) -> Result<()> {
    let s = ctx.db.read(|c| {
        Ok(c.query_row(
            "SELECT f.rel_path, a.mime, a.orientation, a.duration_ms, a.thumb_key FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1",
            [asset_id],
            |r| Ok(Src { rel: r.get(0)?, mime: r.get(1)?, orientation: r.get(2)?, duration_ms: r.get(3)?, key: r.get::<_, Option<i64>>(4)?.unwrap_or(0) }),
        ).optional()?)
    })?;
    let Some(s) = s else { return Ok(()) };
    let base = load(ctx, &s)?.materialize()?;
    let (bw, bh) = (base.width(), base.height());

    let p = path_for(&ctx.data, s.key, "p");
    if !p.exists() {
        write_atomic(&p, &base.save(".jpg[Q=85,keep=icc,optimize_coding=true]")?)?;
    }
    for (name, h) in GRID {
        let path = path_for(&ctx.data, s.key, name);
        if path.exists() {
            continue;
        }
        let img = base.thumbnail_image(h * 6, *h, SIZE_DOWN)?;
        let q = if *h <= 128 { 70 } else { 78 };
        write_atomic(&path, &img.save(&format!(".webp[Q={q},keep=icc,effort=2]"))?)?;
    }

    let tiny = base.thumbnail_image(100, 100, SIZE_DOWN)?;
    let (tw, th, px) = tiny.rgba()?;
    let hash = thumbhash::rgba_to_thumb_hash(tw, th, &px);
    let n = (tw * th) as u64;
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    for c in px.chunks_exact(4) {
        r += c[0] as u64;
        g += c[1] as u64;
        b += c[2] as u64;
    }
    let avg = ((r / n) << 16 | (g / n) << 8 | (b / n)) as i64;
    let dh = dhash(&tiny)?;

    ctx.db.write(|c| {
        // the decoded size is the truth for display (EXIF dimensions are sometimes wrong or missing)
        let (fw, fh): (i64, i64) = c.query_row("SELECT width, height FROM asset WHERE id=?1", [asset_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let ratio_ok = fw > 0 && fh > 0 && ((fw as f64 / fh as f64) - (bw as f64 / bh as f64)).abs() < 0.02;
        let (w, h) = if ratio_ok { (fw, fh) } else { (bw as i64, bh as i64) };
        c.execute(
            "UPDATE asset SET thumbhash=?2, avg_color=?3, pixel_hash=?4, width=?5, height=?6, thumbs_ok=1 WHERE id=?1",
            params![asset_id, hash, avg, dh, w, h],
        )?;
        c.execute("DELETE FROM job WHERE kind='thumbs' AND asset_id=?1", [asset_id])?;
        Ok(())
    })?;
    Ok(())
}

/// Work through every queued thumbnail job with a bounded pool of threads.
pub fn run_queue(ctx: &Ctx) -> Result<(usize, usize)> {
    use rayon::prelude::*;
    let ids: Vec<i64> = ctx.db.read(|c| {
        let mut q = c.prepare("SELECT asset_id FROM job WHERE kind='thumbs' AND state='queued' ORDER BY asset_id DESC")?;
        let v = q.query_map([], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
        Ok(v)
    })?;
    let total = ids.len();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(crate::scan::workers()).build()?;
    let done = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicUsize::new(0);
    let t0 = std::time::Instant::now();
    pool.install(|| {
        ids.par_iter().for_each(|&id| {
            if let Err(e) = generate(ctx, id) {
                failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                tracing::warn!("thumbs for asset {id}: {e:#}");
                let msg = format!("{e:#}");
                let _ = ctx.db.write(|c| {
                    c.execute("UPDATE job SET state='failed', attempts=attempts+1, error=?2 WHERE kind='thumbs' AND asset_id=?1", params![id, msg])?;
                    Ok(())
                });
            }
            let d = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if d % 250 == 0 {
                tracing::info!("thumbs {d}/{total} ({:.1}/s)", d as f64 / t0.elapsed().as_secs_f64());
            }
        })
    });
    Ok((total, failed.into_inner()))
}

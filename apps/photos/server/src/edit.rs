//! Photo edits written into the real file, the original always recoverable.
//!
//! The first edit keeps a reflink copy of the untouched file in appdata/originals/<asset>/; every
//! later edit renders again from that original (edits never stack up losses), and Revert puts it
//! back. The result keeps the file's name, format and metadata (date, place, Apple ContentIdentifier
//! so a Live Photo stays paired), with Orientation reset since the pixels are now upright. RAW (DNG)
//! files are never overwritten: the edit becomes a JPEG beside them.
use crate::db;
use crate::library::{self, folder_of, name_of};
use crate::scan::{self, Ctx};
use crate::vips::Image;
use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Edit {
    /// normalised crop of the straightened image: [x, y, w, h] in 0..1
    pub crop: Option<[f64; 4]>,
    /// quarter turns clockwise
    #[serde(default)]
    pub turns: i32,
    /// small rotation in degrees (-45..45)
    #[serde(default)]
    pub straighten: f64,
    /// each -1..1
    #[serde(default)]
    pub exposure: f64,
    #[serde(default)]
    pub contrast: f64,
    #[serde(default)]
    pub highlights: f64,
    #[serde(default)]
    pub shadows: f64,
    #[serde(default)]
    pub warmth: f64,
    #[serde(default)]
    pub saturation: f64,
    #[serde(default)]
    pub auto: bool,
    /// mirror left to right (after the quarter turns)
    #[serde(default)]
    pub flip: bool,
    /// each -1..1: lift shadows and hold highlights; mid-tone brightness; black point;
    /// saturation weighted toward muted colours; green (-) to magenta (+); dark (+) or light (-) edges
    #[serde(default)]
    pub brilliance: f64,
    #[serde(default)]
    pub brightness: f64,
    #[serde(default)]
    pub blacks: f64,
    #[serde(default)]
    pub vibrance: f64,
    #[serde(default)]
    pub tint: f64,
    #[serde(default)]
    pub vignette: f64,
    /// a named look (see `FILTERS`) layered under the adjustments, at `filter_amount` (0..1)
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default = "one")]
    pub filter_amount: f64,
}

fn one() -> f64 {
    1.0
}

/// The looks, as amounts added to the adjustments: exposure, contrast, highlights, shadows, saturation,
/// vibrance, warmth, tint, blacks, vignette, and how far toward black and white (mono).
#[derive(Clone, Copy, Default)]
struct Look {
    exposure: f64,
    contrast: f64,
    highlights: f64,
    shadows: f64,
    saturation: f64,
    vibrance: f64,
    warmth: f64,
    tint: f64,
    blacks: f64,
    vignette: f64,
    mono: f64,
}

pub const FILTERS: &[&str] = &["vivid", "vivid-warm", "vivid-cool", "dramatic", "dramatic-warm", "dramatic-cool", "mono", "silvertone", "noir"];

fn look(name: &str) -> Look {
    let vivid = Look { contrast: 0.12, saturation: 0.12, vibrance: 0.4, ..Default::default() };
    let dramatic = Look { contrast: 0.32, highlights: -0.35, shadows: -0.15, saturation: -0.18, blacks: 0.15, vignette: 0.18, ..Default::default() };
    match name {
        "vivid" => vivid,
        "vivid-warm" => Look { warmth: 0.38, tint: 0.05, ..vivid },
        "vivid-cool" => Look { warmth: -0.38, ..vivid },
        "dramatic" => dramatic,
        "dramatic-warm" => Look { warmth: 0.32, ..dramatic },
        "dramatic-cool" => Look { warmth: -0.32, ..dramatic },
        "mono" => Look { mono: 1.0, contrast: 0.08, ..Default::default() },
        "silvertone" => Look { mono: 1.0, contrast: 0.18, highlights: -0.25, shadows: 0.12, warmth: 0.06, ..Default::default() },
        "noir" => Look { mono: 1.0, contrast: 0.55, blacks: 0.3, highlights: -0.1, vignette: 0.3, ..Default::default() },
        _ => Look::default(),
    }
}

/// The adjustments with the filter folded in: what the renderer actually applies.
fn effective(e: &Edit) -> (Edit, f64) {
    let mut o = e.clone();
    let mut mono = 0.0;
    if let Some(f) = e.filter.as_deref().filter(|f| FILTERS.contains(f)) {
        let l = look(f);
        let a = e.filter_amount.clamp(0.0, 1.0);
        o.exposure += l.exposure * a;
        o.contrast += l.contrast * a;
        o.highlights += l.highlights * a;
        o.shadows += l.shadows * a;
        o.saturation += l.saturation * a;
        o.vibrance += l.vibrance * a;
        o.warmth += l.warmth * a;
        o.tint += l.tint * a;
        o.blacks += l.blacks * a;
        o.vignette += l.vignette * a;
        mono = l.mono * a;
    }
    // brilliance: lift the shadows, hold the highlights, a touch of contrast
    o.shadows += o.brilliance * 0.55;
    o.highlights -= o.brilliance * 0.4;
    o.contrast += o.brilliance * 0.08;
    (o, mono)
}

/// Largest axis-aligned rectangle inside a w x h image rotated by `deg`.
fn inscribed(w: f64, h: f64, deg: f64) -> (f64, f64) {
    let a = deg.to_radians().abs();
    let (sin, cos) = (a.sin(), a.cos());
    let (long, short) = if w >= h { (w, h) } else { (h, w) };
    let (wr, hr) = if short <= 2.0 * sin * cos * long || (sin - cos).abs() < 1e-10 {
        let x = 0.5 * short;
        if w >= h { (x / sin, x / cos) } else { (x / cos, x / sin) }
    } else {
        let cos2 = cos * cos - sin * sin;
        ((w * cos - h * sin) / cos2, (h * cos - w * sin) / cos2)
    };
    (wr.abs(), hr.abs())
}

/// Tone curve for one 8-bit value.
fn tone(v: f64, e: &Edit, lv: (f64, f64, f64)) -> f64 {
    let (black, white, gamma) = lv;
    let mut x = ((v / 255.0 - black) / (white - black).max(1e-3)).clamp(0.0, 1.0);
    x = x.powf(gamma);
    x *= 2f64.powf(e.exposure * 1.5); // up to about 1.5 stops either way
    // black point: deepen (+) or lift (-) the blacks
    if e.blacks > 0.0 {
        let bp = e.blacks * 0.15;
        x = ((x - bp) / (1.0 - bp)).max(0.0);
    } else if e.blacks < 0.0 {
        let l = -e.blacks * 0.12;
        x = x * (1.0 - l) + l;
    }
    // brightness: a mid-tone gamma that keeps black and white where they are
    if e.brightness.abs() > 1e-3 {
        x = x.clamp(0.0, 1.0).powf(1.0 / (1.0 + e.brightness * 0.6));
    }
    let c = 1.0 + e.contrast * 0.6;
    x = (x - 0.5) * c + 0.5;
    // shadows lift the darks, highlights pull the brights, both fading toward the mid-tones
    x += e.shadows * 0.35 * (1.0 - x).powi(3) * x.clamp(0.0, 1.0).sqrt();
    x += e.highlights * 0.35 * x.powi(3) * (1.0 - x).clamp(0.0, 1.0).sqrt();
    (x.clamp(0.0, 1.0)) * 255.0
}

/// Levels for auto-enhance: black and white points at 0.4% / 99.6% of luma, gamma toward a 0.46 mean.
fn auto_levels(px: &[u8], bands: usize) -> (f64, f64, f64) {
    let mut hist = [0u64; 256];
    for c in px.chunks_exact(bands) {
        let y = (0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64) as usize;
        hist[y.min(255)] += 1;
    }
    let n: u64 = hist.iter().sum();
    let at = |q: f64| {
        let target = (n as f64 * q) as u64;
        let mut acc = 0;
        for (i, h) in hist.iter().enumerate() {
            acc += h;
            if acc >= target {
                return i as f64 / 255.0;
            }
        }
        1.0
    };
    let (b, w) = (at(0.004).min(0.2), at(0.996).max(0.8));
    let mean: f64 = hist.iter().enumerate().map(|(i, h)| ((i as f64 / 255.0 - b) / (w - b)).clamp(0.0, 1.0) * *h as f64).sum::<f64>() / n.max(1) as f64;
    let gamma = if mean > 0.02 && mean < 0.98 { (0.46f64.ln() / mean.ln()).clamp(0.7, 1.4) } else { 1.0 };
    (b, w, gamma)
}

/// The adjustments after geometry: the tone LUT per channel, then warmth, tint, saturation,
/// vibrance, mono and the vignette per pixel. The editors' on-device previews port exactly this
/// (checked against `packages/contracts/photos/edit-golden.json`, made by the test below).
struct Shade {
    lut: [u8; 256],
    sat: f64,
    vib: f64,
    warm: f64,
    tint: f64,
    vig: f64,
    mono: f64,
    cx: f64,
    cy: f64,
    inv_diag: f64,
}

impl Shade {
    /// `e` and `mono` as `effective()` gives them, `lv` the levels, `w` x `h` the cropped image.
    fn new(e: &Edit, mono: f64, lv: (f64, f64, f64), w: f64, h: f64) -> Shade {
        let mut lut = [0u8; 256];
        for (v, o) in lut.iter_mut().enumerate() {
            *o = tone(v as f64, e, lv).round() as u8;
        }
        let (cx, cy) = (w / 2.0, h / 2.0);
        Shade {
            lut,
            sat: (1.0 + e.saturation + if e.auto { 0.06 } else { 0.0 }).max(0.0),
            vib: e.vibrance,
            warm: e.warmth * 14.0,
            tint: e.tint * 10.0,
            vig: e.vignette.clamp(-1.0, 1.0),
            mono,
            cx,
            cy,
            inv_diag: 1.0 / (cx * cx + cy * cy).sqrt().max(1.0),
        }
    }

    /// One pixel (its first three bands) at column `xcol`, row `yrow`.
    fn pixel(&self, c: &mut [u8], xcol: usize, yrow: usize) {
        let (lut, warm, tint, vib, vig) = (&self.lut, self.warm, self.tint, self.vib, self.vig);
        let mut r = lut[c[0] as usize] as f64 + warm + tint * 0.5;
        let mut g = lut[c[1] as usize] as f64 + warm * 0.25 - tint;
        let mut bl = lut[c[2] as usize] as f64 - warm + tint * 0.5;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        // vibrance boosts muted colours more than saturated ones (and spares skin a little)
        let mut s = self.sat;
        if vib.abs() > 1e-3 {
            let mx = r.max(g).max(bl);
            let mn = r.min(g).min(bl);
            let cur = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
            s *= 1.0 + vib * (1.0 - cur) * 0.9;
        }
        s *= 1.0 - self.mono;
        r = y + (r - y) * s;
        g = y + (g - y) * s;
        bl = y + (bl - y) * s;
        if vig.abs() > 1e-3 {
            let dy = (yrow as f64 - self.cy) * self.inv_diag;
            let dx = (xcol as f64 - self.cx) * self.inv_diag;
            let d = (dx * dx + dy * dy).sqrt();
            let t = ((d - 0.35) / 0.65).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            if vig > 0.0 {
                let k = 1.0 - vig * 0.65 * t;
                r *= k;
                g *= k;
                bl *= k;
            } else {
                let k = -vig * 0.6 * t;
                r += (255.0 - r) * k;
                g += (255.0 - g) * k;
                bl += (255.0 - bl) * k;
            }
        }
        c[0] = r.clamp(0.0, 255.0) as u8;
        c[1] = g.clamp(0.0, 255.0) as u8;
        c[2] = bl.clamp(0.0, 255.0) as u8;
    }
}

/// Render the edit from `src` into an encoded file for `ext`.
pub fn render(src: &std::path::Path, e: &Edit, ext: &str) -> Result<Vec<u8>> {
    render_image(Image::open_upright(src.to_str().context("path")?)?, e, ext)
}

/// Render the edit from an image already in memory.
fn render_image(mut img: Image, e: &Edit, ext: &str) -> Result<Vec<u8>> {
    let icc = img.icc();
    if e.turns.rem_euclid(4) != 0 {
        img = img.rot(90 * e.turns.rem_euclid(4))?;
    }
    if e.flip {
        img = img.flip(true)?;
    }
    if e.straighten.abs() > 0.05 {
        let (w, h) = (img.width() as f64, img.height() as f64);
        let r = img.rotate_any(e.straighten.clamp(-45.0, 45.0))?;
        let (iw, ih) = inscribed(w, h, e.straighten);
        let (rw, rh) = (r.width() as f64, r.height() as f64);
        img = r.crop(((rw - iw) / 2.0) as i32, ((rh - ih) / 2.0) as i32, iw as i32, ih as i32)?;
    }
    if let Some([x, y, w, h]) = e.crop {
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let (w, h) = (w.clamp(0.01, 1.0 - x), h.clamp(0.01, 1.0 - y));
        img = img.crop((x * iw) as i32, (y * ih) as i32, (w * iw).max(1.0) as i32, (h * ih).max(1.0) as i32)?;
    }
    let (e, mono) = effective(e);
    let e = &e;
    let adjusting = e.auto
        || mono > 1e-3
        || [e.exposure, e.contrast, e.highlights, e.shadows, e.warmth, e.saturation, e.brightness, e.blacks, e.vibrance, e.tint, e.vignette].iter().any(|v| v.abs() > 1e-3);
    if adjusting {
        let (w, h, bands, mut px) = img.materialize()?.pixels()?;
        let b = bands as usize;
        if b < 3 {
            bail!("this picture has no colour channels to adjust");
        }
        let lv = if e.auto { auto_levels(&px, b) } else { (0.0, 1.0, 1.0) };
        let shade = Shade::new(e, mono, lv, w as f64, h as f64);
        let row = w as usize * b;
        px.par_chunks_mut(row).enumerate().for_each(|(yrow, line)| {
            for (xcol, c) in line.chunks_exact_mut(b).enumerate() {
                shade.pixel(c, xcol, yrow);
            }
        });
        img = Image::from_pixels(&px, w, h, bands)?;
        if let Some(icc) = &icc {
            img.set_icc(icc);
        }
    }
    let suffix = match ext {
        "png" => ".png[compression=6,keep=icc]",
        "webp" => ".webp[Q=95,keep=icc]",
        "heic" | "heif" => ".heic[Q=92,keep=icc]",
        "avif" => ".avif[Q=80,keep=icc]",
        "tif" | "tiff" => ".tif[compression=deflate,keep=icc]",
        _ => ".jpg[Q=95,keep=icc,optimize_coding=true]",
    };
    img.save(suffix)
}

/// Apply (or replace) the edit for one asset and write it into its file.
pub fn apply(ctx: &Ctx, asset: i64, e: &Edit) -> Result<String> {
    let (fid, rel, kind): (i64, String, String) = ctx.db.read(|c| {
        Ok(c.query_row("SELECT f.id, f.rel_path, a.kind FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1 AND a.status='present'", [asset], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?)
    })?;
    if kind == "video" {
        bail!("videos cannot be edited here yet");
    }
    let ext = library::ext_of(&rel).unwrap_or_default();
    let abs = ctx.library.join(&rel);
    let existing: Option<String> = ctx.db.read(|c| Ok(c.query_row("SELECT original_path FROM edit WHERE asset_id=?1", [asset], |r| r.get(0)).optional()?))?;
    let raw = ext == "dng";
    // keep the untouched original once (RAW files stay in place: the edit goes to a new JPEG)
    let original = match &existing {
        Some(p) => ctx.appdata.join(p),
        None if raw => abs.clone(),
        None => {
            let rel_o = format!("originals/{asset}/{}", name_of(&rel));
            let o = ctx.appdata.join(&rel_o);
            std::fs::create_dir_all(o.parent().unwrap())?;
            if !o.exists() {
                library::reflink(&abs, &o)?;
            }
            o
        }
    };
    let src = if raw {
        // DNG: render from its embedded full-size JPEG
        let mut jpg = std::process::Command::new("exiftool").args(["-b", "-JpgFromRaw"]).arg(&original).output()?.stdout;
        if jpg.len() < 1000 {
            jpg = std::process::Command::new("exiftool").args(["-b", "-PreviewImage"]).arg(&original).output()?.stdout;
        }
        if jpg.len() < 1000 {
            bail!("this RAW file has no rendered image inside to edit");
        }
        let tmp = ctx.data.join(format!("edit-tmp-{asset}.jpg"));
        std::fs::write(&tmp, jpg)?;
        tmp
    } else {
        original.clone()
    };
    let bytes = render(&src, e, if raw { "jpg" } else { &ext })?;
    if raw {
        let _ = std::fs::remove_file(&src);
    }
    let target_rel = if raw {
        let dir = ctx.library.join(folder_of(&rel));
        let stem = library::stem_of(name_of(&rel));
        let p = library::free_name(&dir, &format!("{stem}.jpg"));
        p.strip_prefix(&ctx.library).unwrap().to_string_lossy().to_string()
    } else {
        rel.clone()
    };
    let target = ctx.library.join(&target_rel);
    let tmp = target.with_file_name(format!(".{}.photos.part", name_of(&target_rel)));
    std::fs::write(&tmp, &bytes)?;
    // carry the current metadata over (later date/caption edits included); the pixels are upright now
    let o = abs.to_string_lossy().to_string();
    let t = tmp.to_string_lossy().to_string();
    let args = ["-q", "-q", "-m", "-overwrite_original", "-tagsFromFile", o.as_str(), "-all:all", "-icc_profile", "-Orientation#=1", t.as_str()];
    ctx.exif.with(|et| et.run(&args))?;
    if !raw {
        ctx.expect(&target_rel); // the same file changes: our own write
    }
    std::fs::rename(&tmp, &target)?;
    library::fsync_dir(target.parent().unwrap())?;
    let ops = serde_json::to_string(e)?;
    if raw {
        // the JPEG is a new file: index it now (the watcher would too, a few seconds later)
        let st = library::stat(&target)?;
        let found = scan::Found { rel: target_rel.clone(), st, kind: library::Kind::Image };
        let mut rep = scan::Report::default();
        scan::reconcile(ctx, vec![], vec![found], vec![], false, &mut rep)?;
        ctx.db.write(|c| {
            c.execute("INSERT INTO file_op(batch, kind, asset_id, src, dst, state, detail, created_at, updated_at) VALUES(?1,'edit',?2,?3,?4,'done',?5,?6,?6)",
                params![crate::fileops::new_batch(), asset, rel, target_rel, ops, db::now()])?;
            Ok(())
        })?;
    } else {
        let orig_rel = original.strip_prefix(&ctx.appdata).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        ctx.db.write(|c| {
            c.execute(
                "INSERT INTO edit(asset_id, ops, original_path, updated_at) VALUES(?1,?2,?3,?4) ON CONFLICT(asset_id) DO UPDATE SET ops=excluded.ops, updated_at=excluded.updated_at",
                params![asset, ops, orig_rel, db::now()],
            )?;
            c.execute("INSERT INTO file_op(batch, kind, asset_id, src, dst, state, detail, created_at, updated_at) VALUES(?1,'edit',?2,?3,?4,'done',?5,?6,?6)",
                params![crate::fileops::new_batch(), asset, orig_rel, rel, ops, db::now()])?;
            Ok(())
        })?;
        scan::refresh_file(ctx, fid, asset, &rel)?;
    }
    Ok(target_rel)
}

/// Put the original back.
pub fn revert(ctx: &Ctx, asset: i64) -> Result<()> {
    let (fid, rel, orig): (i64, String, String) = ctx.db.read(|c| {
        Ok(c.query_row(
            "SELECT f.id, f.rel_path, e.original_path FROM edit e JOIN file f ON f.asset_id=e.asset_id AND f.role='main' WHERE e.asset_id=?1",
            [asset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ).optional()?.ok_or_else(|| anyhow!("this photo has no edits"))?)
    })?;
    let original = ctx.appdata.join(&orig);
    let target = ctx.library.join(&rel);
    let tmp = target.with_file_name(format!(".{}.photos.part", name_of(&rel)));
    let _ = std::fs::remove_file(&tmp);
    library::reflink(&original, &tmp)?;
    // original pixels, but keep metadata changed since (date, place, caption); not its orientation
    let (cur, t) = (target.to_string_lossy().to_string(), tmp.to_string_lossy().to_string());
    let args = ["-q", "-q", "-m", "-overwrite_original", "-tagsFromFile", cur.as_str(), "-all:all", "--Orientation", t.as_str()];
    ctx.exif.with(|et| et.run(&args))?;
    ctx.expect(&rel);
    std::fs::rename(&tmp, &target)?;
    ctx.db.write(|c| {
        c.execute("DELETE FROM edit WHERE asset_id=?1", [asset])?;
        c.execute("INSERT INTO file_op(batch, kind, asset_id, src, dst, state, created_at, updated_at) VALUES(?1,'revert',?2,?3,?4,'done',?5,?5)",
            params![crate::fileops::new_batch(), asset, orig, rel, db::now()])?;
        Ok(())
    })?;
    scan::refresh_file(ctx, fid, asset, &rel)?;
    // the kept original stays until the asset is deleted, so Revert can be repeated safely
    Ok(())
}

pub fn current(ctx: &Ctx, asset: i64) -> Result<Option<Edit>> {
    ctx.db.read(|c| {
        let ops: Option<String> = c.query_row("SELECT ops FROM edit WHERE asset_id=?1", [asset], |r| r.get(0)).optional()?;
        Ok(ops.and_then(|o| serde_json::from_str(&o).ok()))
    })
}

/// A quick look at an edit, rendered from the 2560 px preview (crop is shown by the editor itself);
/// `small` renders a 360 px one for the filter strip.
pub fn preview(ctx: &Ctx, asset: i64, e: &Edit, small: bool) -> Result<Vec<u8>> {
    let key: i64 = ctx.db.read(|c| Ok(c.query_row("SELECT thumb_key FROM asset WHERE id=?1", [asset], |r| r.get(0))?))?;
    // the preview thumbnail of an already-edited photo shows the edit; render from the kept original
    let orig: Option<String> = ctx.db.read(|c| Ok(c.query_row("SELECT original_path FROM edit WHERE asset_id=?1", [asset], |r| r.get(0)).optional()?))?;
    let mut e = e.clone();
    e.crop = None;
    let src = match orig {
        Some(o) => {
            let p = ctx.data.join(format!("edit-preview-{asset}.jpg"));
            if !p.exists() {
                let img = Image::thumbnail(ctx.appdata.join(o).to_str().unwrap_or_default(), 1600, 1600, crate::vips::SIZE_DOWN)?;
                std::fs::write(&p, img.save(".jpg[Q=90]")?)?;
            }
            p
        }
        None => crate::thumbs::path_for(&ctx.data, key, "p"),
    };
    if small {
        let img = Image::thumbnail(src.to_str().unwrap_or_default(), 360, 360, crate::vips::SIZE_DOWN)?;
        return render_image(img, &e, "jpg");
    }
    render(&src, &e, "jpg")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// Fixed input colours for the per-pixel vectors (numbers only).
    const COLORS: [[u8; 3]; 20] = [
        [0, 0, 0], [255, 255, 255], [128, 128, 128], [40, 40, 40], [215, 215, 215],
        [220, 40, 30], [40, 180, 60], [30, 60, 200], [224, 172, 140], [120, 170, 230],
        [70, 110, 40], [240, 220, 60], [120, 50, 160], [250, 140, 20], [8, 6, 10],
        [250, 248, 245], [90, 130, 125], [110, 70, 40], [240, 170, 190], [0, 200, 220],
    ];
    /// Positions on a 400 x 300 (cropped) image: centre, right edge, top edge, a corner, in between.
    const SIZE: (usize, usize) = (400, 300);
    const POSITIONS: [[usize; 2]; 5] = [[200, 150], [399, 150], [200, 0], [0, 0], [100, 75]];

    /// Synthetic RGB pixels for auto levels, from a fixed LCG: `lo..hi` spread with a little colour.
    fn synthetic(seed: u32, lo: f64, hi: f64, n: usize) -> Vec<u8> {
        let mut s = seed;
        let mut next = || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            (s >> 8) as f64 / (1u32 << 24) as f64
        };
        let mut px = Vec::with_capacity(n * 3);
        for _ in 0..n {
            let base = lo + (hi - lo) * next().powf(1.3);
            for _ in 0..3 {
                px.push((base + (next() - 0.5) * 30.0).clamp(0.0, 255.0) as u8);
            }
        }
        px
    }

    fn auto_images() -> Vec<(&'static str, Vec<u8>)> {
        vec![("dark", synthetic(7, 4.0, 150.0, 600)), ("bright", synthetic(11, 90.0, 250.0, 600)), ("flat", synthetic(13, 70.0, 170.0, 600))]
    }

    fn cases() -> Vec<(String, Value, Option<usize>)> {
        let mut v: Vec<(String, Value, Option<usize>)> = vec![("none".into(), json!({}), None)];
        for k in ["exposure", "brilliance", "highlights", "shadows", "contrast", "brightness", "blacks", "saturation", "vibrance", "warmth", "tint", "vignette"] {
            for a in [0.6, -0.6] {
                v.push((format!("{k} {a:+}"), json!({ k: a }), None));
            }
        }
        v.push(("light mix".into(), json!({"exposure": 0.3, "contrast": 0.4, "shadows": 0.5, "highlights": -0.5, "warmth": 0.2, "saturation": 0.3}), None));
        v.push(("soft mix".into(), json!({"brilliance": 0.7, "brightness": -0.4, "blacks": -0.5, "vibrance": 0.8, "tint": -0.6, "vignette": -0.7}), None));
        v.push(("hard mix".into(), json!({"exposure": -1.0, "contrast": 1.0, "blacks": 1.0, "vignette": 1.0, "saturation": -1.0}), None));
        v.push(("bright mix".into(), json!({"exposure": 1.0, "highlights": 1.0, "shadows": -1.0, "brightness": 1.0, "vibrance": -1.0, "warmth": -1.0, "tint": 1.0}), None));
        v.push(("filter + adjustments".into(), json!({"filter": "vivid-warm", "filter_amount": 0.7, "exposure": 0.2, "vignette": -0.3}), None));
        for f in FILTERS {
            for a in [1.0, 0.5] {
                v.push((format!("filter {f} {a}"), json!({"filter": f, "filter_amount": a}), None));
            }
        }
        v.push(("unknown filter".into(), json!({"filter": "sepia", "filter_amount": 1.0}), None));
        for i in 0..3 {
            v.push((format!("auto {}", auto_images()[i].0), json!({"auto": true}), Some(i)));
        }
        v.push(("auto + saturation".into(), json!({"auto": true, "saturation": 0.3, "exposure": -0.2}), Some(0)));
        v.push(("auto + noir".into(), json!({"auto": true, "filter": "noir"}), Some(1)));
        v
    }

    /// The reference vectors, computed by the real renderer functions above.
    fn golden() -> Value {
        let images = auto_images();
        let mut out = Vec::new();
        for (name, edit, img) in cases() {
            let e: Edit = serde_json::from_value(edit.clone()).unwrap();
            let (eff, mono) = effective(&e);
            let adjusting = eff.auto
                || mono > 1e-3
                || [eff.exposure, eff.contrast, eff.highlights, eff.shadows, eff.warmth, eff.saturation, eff.brightness, eff.blacks, eff.vibrance, eff.tint, eff.vignette].iter().any(|v| v.abs() > 1e-3);
            let lv = match img {
                Some(i) if eff.auto => auto_levels(&images[i].1, 3),
                _ => (0.0, 1.0, 1.0),
            };
            let shade = Shade::new(&eff, mono, lv, SIZE.0 as f64, SIZE.1 as f64);
            let pixels: Vec<Vec<[u8; 3]>> = POSITIONS
                .iter()
                .map(|[x, y]| {
                    COLORS
                        .iter()
                        .map(|c| {
                            let mut p = *c;
                            if adjusting {
                                shade.pixel(&mut p, *x, *y);
                            }
                            p
                        })
                        .collect()
                })
                .collect();
            out.push(json!({
                "name": name,
                "edit": edit,
                "auto_image": img,
                "adjusting": adjusting,
                "levels": [lv.0, lv.1, lv.2],
                "lut": shade.lut.to_vec(),
                "out": pixels,
            }));
        }
        json!({
            "about": "Reference vectors for the Photos editor's on-device preview, computed by apps/photos/server/src/edit.rs (test edit::tests::golden_vectors). For each case: the edit as sent to the server; adjusting (false = the server leaves the pixels untouched); levels [black, white, gamma] ((0,1,1) unless auto; with auto, auto_levels() of auto_images[auto_image], RGB triples, 3 bands); the 256-entry tone LUT; out[p][c] = the per-pixel step (LUT, warmth, tint, saturation, vibrance, mono, vignette, clamp, truncate) on colors[c] at positions[p] of a size[0] x size[1] cropped image. Clients must match within 1.",
            "size": [SIZE.0, SIZE.1],
            "positions": POSITIONS,
            "colors": COLORS,
            "auto_images": images.iter().map(|(n, px)| json!({"name": n, "pixels": px})).collect::<Vec<_>>(),
            "cases": out,
        })
    }

    /// Equal, floats within 1e-9 (a JSON round trip may move the last digit).
    fn close(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-9,
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| close(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| close(p, q))),
            _ => a == b,
        }
    }

    /// One case per line: readable diffs, small file.
    fn encode(v: &Value) -> String {
        let mut s = String::from("{\n");
        for k in ["about", "size", "positions", "colors"] {
            s += &format!("  {}: {},\n", json!(k), v[k]);
        }
        s += "  \"auto_images\": [\n";
        let imgs = v["auto_images"].as_array().unwrap();
        for (i, im) in imgs.iter().enumerate() {
            s += &format!("    {}{}\n", im, if i + 1 < imgs.len() { "," } else { "" });
        }
        s += "  ],\n  \"cases\": [\n";
        let cases = v["cases"].as_array().unwrap();
        for (i, c) in cases.iter().enumerate() {
            s += &format!("    {}{}\n", c, if i + 1 < cases.len() { "," } else { "" });
        }
        s += "  ]\n}\n";
        s
    }

    /// packages/contracts/photos/edit-golden.json matches the renderer. `EDIT_GOLDEN_OUT=<path>` writes it there
    /// instead (scripts/dev.sh mounts packages/contracts/ read-only): copy that file into packages/contracts/photos/.
    #[test]
    fn golden_vectors() {
        let v = golden();
        let text = encode(&v);
        assert!(close(&serde_json::from_str::<Value>(&text).unwrap(), &v));
        if let Ok(out) = std::env::var("EDIT_GOLDEN_OUT") {
            std::fs::write(&out, &text).unwrap();
            return;
        }
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/contracts/photos/edit-golden.json");
        let have: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap();
        assert!(close(&have, &v), "packages/contracts/photos/edit-golden.json is stale: regenerate it (see this test's comment)");
    }
}

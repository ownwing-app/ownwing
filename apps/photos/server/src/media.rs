//! Derived media served to the viewer: full-resolution JPEGs for formats browsers cannot show
//! (HEIC outside Safari, DNG, TIFF) and H.264 proxies for videos a browser cannot play (HEVC
//! outside Safari), encoded on the Arc iGPU through VA-API when available.
use crate::scan::Ctx;
use crate::thumbs::key_hex;
use crate::vips::{Image, SIZE_DOWN};
use anyhow::{Context, Result, bail};
use rusqlite::params;
use std::path::PathBuf;
use std::process::Command;
use tracing::{info, warn};

pub fn full_path(ctx: &Ctx, key: i64) -> PathBuf {
    let k = key_hex(key);
    ctx.data.join("full").join(&k[..2]).join(format!("{k}.jpg"))
}

pub fn proxy_path(ctx: &Ctx, key: i64) -> PathBuf {
    let k = key_hex(key);
    ctx.data.join("video").join(&k[..2]).join(format!("{k}.mp4"))
}

/// A share link's copy of a photo when its downloads are off: re-encoded, no metadata at all.
pub fn shared_path(ctx: &Ctx, key: i64) -> PathBuf {
    let k = key_hex(key);
    ctx.data.join("shared").join(&k[..2]).join(format!("{k}.jpg"))
}

/// Formats every current browser displays natively.
pub fn browser_image(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif" | "bmp")
}

/// The `Content-Type` a library file is served with, from its extension and only for image and
/// video types. Never from what exiftool reads in the bytes (`asset.mime`): a web page or an SVG
/// named `.png` would come back as `text/html` or `image/svg+xml` and run on Photos' origin. None:
/// not a type Photos shows; served as `application/octet-stream`, as an attachment.
pub fn content_type(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "tif" | "tiff" => "image/tiff",
        "dng" => "image/x-adobe-dng",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "m4v" => "video/x-m4v",
        "3gp" => "video/3gpp",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        _ => return None,
    })
}

/// Codecs every current browser plays (H.264 in MP4/MOV).
pub fn browser_video(codec: Option<&str>) -> bool {
    matches!(codec.map(|c| c.to_ascii_lowercase()), Some(c) if c.starts_with("avc") || c == "h264")
}

/// The whole picture of a library image, upright, encoded with `suffix`. The file is opened the
/// safe way (`library::open_inside`) and read only through that open file. `srgb`: colours turned
/// into sRGB first (for a copy that keeps no ICC profile).
fn render_full(ctx: &Ctx, rel: &str, srgb: bool, suffix: &str) -> Result<Vec<u8>> {
    let f = crate::library::open_inside(&ctx.library, rel)?;
    let ext = crate::library::ext_of(rel).unwrap_or_default();
    let img = if ext == "dng" {
        // exiftool gets the open file as its stdin and reads it back by /proc/self/fd/0
        let o = Command::new("exiftool").args(["-b", "-JpgFromRaw", "/proc/self/fd/0"]).stdin(f.file.try_clone()?).output()?;
        if o.stdout.len() < 1000 {
            bail!("no embedded image in DNG");
        }
        Image::from_buffer(&o.stdout)?
    } else {
        let p = f.fd_path();
        let p = p.to_str().context("path")?;
        if srgb { Image::thumbnail_srgb(p, 10_000_000, 10_000_000, SIZE_DOWN)? } else { Image::thumbnail(p, 10_000_000, 10_000_000, SIZE_DOWN)? }
    };
    // libvips decodes lazily: `f` stays open until the pixels are written
    let bytes = img.save(suffix)?;
    drop(f);
    Ok(bytes)
}

fn write_new(out: &std::path::Path, bytes: &[u8]) -> Result<()> {
    std::fs::create_dir_all(out.parent().unwrap())?;
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}

/// Full-size upright JPEG for an image the browser cannot decode itself.
pub fn full_jpeg(ctx: &Ctx, rel: &str, key: i64) -> Result<PathBuf> {
    let out = full_path(ctx, key);
    if out.exists() {
        return Ok(out);
    }
    write_new(&out, &render_full(ctx, rel, false, ".jpg[Q=90,keep=icc,optimize_coding=true]")?)?;
    Ok(out)
}

/// Full-size upright JPEG for a share link whose downloads are off: decoded and encoded again, in
/// sRGB, with no metadata kept (no EXIF, place, camera, dates, XMP or ICC), so the original file
/// and what it says never leave through the link.
pub fn shared_jpeg(ctx: &Ctx, rel: &str, key: i64) -> Result<PathBuf> {
    let out = shared_path(ctx, key);
    if out.exists() {
        return Ok(out);
    }
    write_new(&out, &render_full(ctx, rel, true, ".jpg[Q=90,keep=none,optimize_coding=true]")?)?;
    Ok(out)
}

/// Transcode a video to a 1080p H.264 MP4 the browser can play, on the iGPU when possible.
pub fn make_proxy(ctx: &Ctx, asset_id: i64) -> Result<()> {
    let (rel, key): (String, i64) = ctx.db.read(|c| {
        Ok(c.query_row("SELECT f.rel_path, a.thumb_key FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1", [asset_id], |r| Ok((r.get(0)?, r.get(1)?)))?)
    })?;
    let out = proxy_path(ctx, key);
    if out.exists() {
        return done(ctx, asset_id);
    }
    std::fs::create_dir_all(out.parent().unwrap())?;
    let tmp = out.with_extension("tmp.mp4");
    // the video opened the safe way (no symlink, inside the library); ffmpeg gets that open file as
    // its stdin and reads it back through /proc/self/fd/0 (seekable, unlike a pipe), never by name
    let src_file = crate::library::open_inside(&ctx.library, &rel)?;
    let src = "/proc/self/fd/0";
    let t0 = std::time::Instant::now();
    let vaapi = std::path::Path::new("/dev/dri/renderD128").exists();
    let mut ok = false;
    if vaapi {
        let st = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-hwaccel", "vaapi", "-hwaccel_device", "/dev/dri/renderD128", "-hwaccel_output_format", "vaapi", "-i"])
            .arg(src)
            .args(["-vf", "scale_vaapi=w='min(1920,iw)':h=-2:format=nv12", "-c:v", "h264_vaapi", "-qp", "23", "-c:a", "aac", "-b:a", "128k",
                   "-movflags", "+faststart", "-map_metadata", "-1"])
            .arg(&tmp)
            .stdin(src_file.file.try_clone()?)
            .status();
        ok = matches!(st, Ok(s) if s.success());
        if !ok {
            warn!("VA-API transcode failed for {rel}; falling back to the CPU");
        }
    }
    if !ok {
        let st = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"]).arg(src)
            .args(["-vf", "scale='min(1920,iw)':-2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-c:a", "aac", "-b:a", "128k",
                   "-movflags", "+faststart", "-map_metadata", "-1", "-pix_fmt", "yuv420p", "-threads", "4"])
            .arg(&tmp)
            .stdin(src_file.file.try_clone()?)
            .status()?;
        if !st.success() {
            let _ = std::fs::remove_file(&tmp);
            bail!("ffmpeg failed");
        }
    }
    std::fs::rename(&tmp, &out)?;
    info!("video proxy for {rel} in {:.1}s", t0.elapsed().as_secs_f32());
    done(ctx, asset_id)
}

fn done(ctx: &Ctx, asset_id: i64) -> Result<()> {
    ctx.db.write(|c| {
        c.execute("DELETE FROM job WHERE kind='proxy' AND asset_id=?1", params![asset_id])?;
        Ok(())
    })
}

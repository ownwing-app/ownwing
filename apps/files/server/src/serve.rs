//! Sending files: ranges (video seeking, resumable downloads), folders as a streamed ZIP, and
//! thumbnails. People's files never run as the app (ADR 0007): only safe types are shown inline,
//! everything goes out with `nosniff` and a `sandbox` CSP, and code or HTML is shown as text.
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::LazyLock;

use anyhow::Result;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rustix::fs::{AtFlags, FileType, OFlags};
use tokio::sync::Semaphore;

use crate::names;
use crate::space::{Node, Space, open_beneath};

/// Types a browser may show inline from Files' own origin.
fn inline_safe(mime: &str) -> bool {
    matches!(mime, "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/avif" | "image/bmp" | "application/pdf" | "text/plain")
        || mime.starts_with("video/")
        || mime.starts_with("audio/")
}

/// RFC 6266 `Content-Disposition` with a UTF-8 file name.
pub fn disposition(kind: &str, name: &str) -> String {
    let ascii: String = name.chars().map(|c| if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' { c } else { '_' }).collect();
    format!("{kind}; filename=\"{ascii}\"; filename*=UTF-8''{}", names::pct_encode(name))
}

fn safety(h: &mut HeaderMap) {
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("content-security-policy", HeaderValue::from_static("sandbox; default-src 'none'; img-src 'self' data:; media-src 'self'; style-src 'unsafe-inline'"));
    h.insert("cross-origin-resource-policy", HeaderValue::from_static("same-origin"));
}

/// One file, inline when safe (`download` forces a save), with single-range support.
pub fn file(node: &Node, mut f: std::fs::File, headers: &HeaderMap, download: bool) -> Result<Response> {
    let len = f.metadata()?.len();
    let etag = format!("\"{}\"", node.ver);
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    let textual = matches!(node.kind, "text" | "code") || node.mime.starts_with("text/");
    let (ctype, inline) = if textual {
        ("text/plain; charset=utf-8".to_string(), true)
    } else {
        (node.mime.clone(), inline_safe(&node.mime))
    };
    let range = headers.get(header::RANGE).and_then(|v| v.to_str().ok()).and_then(|r| parse_range(r, len));
    let (status, start, end) = match range {
        Some(Ok((s, e))) => (StatusCode::PARTIAL_CONTENT, s, e),
        Some(Err(())) => {
            let mut r = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
            r.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes */{len}"))?);
            return Ok(r);
        }
        None => (StatusCode::OK, 0, len.saturating_sub(1)),
    };
    let count = if len == 0 { 0 } else { end - start + 1 };
    f.seek(SeekFrom::Start(start))?;
    let file = tokio::fs::File::from_std(f);
    use tokio::io::AsyncReadExt;
    let stream = tokio_util::io::ReaderStream::with_capacity(file.take(count), 256 << 10);
    let mut r = Response::new(Body::from_stream(stream));
    *r.status_mut() = status;
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(&ctype).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(count));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::ETAG, HeaderValue::from_str(&etag)?);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    let kind = if download || !inline { "attachment" } else { "inline" };
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition(kind, &node.name))?);
    if status == StatusCode::PARTIAL_CONTENT {
        h.insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes {start}-{end}/{len}"))?);
    }
    safety(h);
    Ok(r)
}

/// `bytes=a-b`, `bytes=a-`, `bytes=-n` (one range); Err when it can't be satisfied.
pub fn parse_range(r: &str, len: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = r.strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None; // several ranges: send the whole file
    }
    let (a, b) = spec.split_once('-')?;
    let (s, e) = match (a.trim(), b.trim()) {
        ("", n) => {
            let n: u64 = n.parse().ok()?;
            if n == 0 || len == 0 {
                return Some(Err(()));
            }
            (len.saturating_sub(n), len - 1)
        }
        (a, "") => (a.parse().ok()?, len.saturating_sub(1)),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len.saturating_sub(1))),
    };
    if s >= len || s > e {
        return Some(Err(()));
    }
    Some(Ok((s, e)))
}

// ---------- ZIP (stored, ZIP64 when needed, streamed: nothing is staged on disk) ----------

struct Sink {
    tx: tokio::sync::mpsc::Sender<std::io::Result<Bytes>>,
    buf: Vec<u8>,
    written: u64,
}

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        self.written += b.len() as u64;
        if self.buf.len() >= 256 << 10 {
            self.flush()?;
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if !self.buf.is_empty() {
            let chunk = Bytes::from(std::mem::take(&mut self.buf));
            self.tx.blocking_send(Ok(chunk)).map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "download stopped"))?;
        }
        Ok(())
    }
}

struct Central {
    name: Vec<u8>,
    crc: u32,
    size: u64,
    offset: u64,
    dos: (u16, u16),
    dir: bool,
}

fn dos_time(mtime_s: i64) -> (u16, u16) {
    // UTC civil time from Unix seconds (Howard Hinnant's days_from_civil inverse)
    let days = mtime_s.div_euclid(86_400);
    let secs = mtime_s.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    if y < 1980 {
        return (0, (1 << 5) | 1);
    }
    let time = ((secs / 3600) << 11 | ((secs % 3600) / 60) << 5 | (secs % 60) / 2) as u16;
    let date = (((y - 1980) << 9) | (m << 5) | d) as u16;
    (time, date)
}

/// What one ZIP may hold (`/api/zip`, `FILES_ZIP_MAX_ITEMS`, `FILES_ZIP_MAX_GB`): one request can't
/// keep a thread and the disks busy for ever.
#[derive(Clone, Copy, Debug)]
pub struct ZipLimits {
    pub items: u64,
    pub bytes: u64,
}

/// Files and folders counted so far, against the limits.
struct Tally {
    items: u64,
    bytes: u64,
    lim: ZipLimits,
}

/// The error a walk stops with once a ZIP would hold more than its limits.
#[derive(Debug)]
pub struct TooBig;

impl std::fmt::Display for TooBig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("over the ZIP limits")
    }
}
impl std::error::Error for TooBig {}

impl Tally {
    fn new(lim: ZipLimits) -> Self {
        Tally { items: 0, bytes: 0, lim }
    }
    fn count(&mut self, bytes: u64) -> std::io::Result<()> {
        self.items += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if self.items > self.lim.items || self.bytes > self.lim.bytes {
            return Err(std::io::Error::other(TooBig));
        }
        Ok(())
    }
}

/// The names a ZIP takes from a folder: everything but `.`/`..`, names that aren't UTF-8 and hidden
/// ones, sorted.
fn listing(dir: &OwnedFd) -> std::io::Result<Vec<String>> {
    let mut kids = vec![];
    let mut d = rustix::fs::Dir::read_from(dir)?;
    while let Some(e) = d.next() {
        let e = e?;
        if let Ok(n) = e.file_name().to_str()
            && n != "."
            && n != ".."
            && !names::hidden(n)
        {
            kids.push(n.to_string());
        }
    }
    kids.sort();
    Ok(kids)
}

/// What a ZIP holds: each item as (its folder's handle, its name on disk, its name in the ZIP), and
/// the one folder its walk never enters, the Vault, unless this request has it open (or it is the
/// server's own work: OwnWing ID's export). The walk reads the disk, not the index, so the Vault's
/// gate in `Space::node` can't see what it reaches: it is told the Vault's folder by what it is on
/// disk (device and inode), which holds wherever the Vault is and whatever it is called.
pub struct ZipSet {
    items: Vec<(OwnedFd, String, String)>,
    skip: Option<(u64, u64)>,
}

impl ZipSet {
    /// The only way to make one: the Vault left out unless it is open here.
    pub fn new(s: &Space, c: &rusqlite::Connection, items: Vec<(OwnedFd, String, String)>) -> Result<Self> {
        let skip = match crate::vault::id(c) {
            Some(v) if !crate::vault::readable() => {
                let (b, rel) = crate::vault::internal(|| s.locate(c, v))?;
                // a Vault that isn't on disk has nothing to leave out
                s.open_at(b, &rel, OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW).ok().and_then(|fd| rustix::fs::fstat(&fd).ok()).map(|st| (st.st_dev as u64, st.st_ino as u64))
            }
            _ => None,
        };
        Ok(ZipSet { items, skip })
    }

    fn skipped(&self, st: &rustix::fs::Stat) -> bool {
        self.skip == Some((st.st_dev as u64, st.st_ino as u64))
    }
}

/// Counts what a ZIP of `name` (beneath `dir`) holds, walking it as [`Zip::walk`] will.
fn measure_walk(set: &ZipSet, dir: &OwnedFd, name: &str, depth: usize, t: &mut Tally) -> std::io::Result<()> {
    let st = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
    match FileType::from_raw_mode(st.st_mode) {
        FileType::RegularFile => t.count(st.st_size as u64),
        FileType::Directory if depth < 256 && !set.skipped(&st) => {
            t.count(0)?;
            let sub = open_beneath(dir, name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW)?;
            for k in listing(&sub)? {
                measure_walk(set, &sub, &k, depth + 1, t)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// How many files and folders, and how many bytes, a ZIP of `set` holds: `Ok(None)` when that is
/// more than `lim` (the walk stops there).
pub fn measure(set: &ZipSet, lim: ZipLimits) -> std::io::Result<Option<(u64, u64)>> {
    let mut t = Tally::new(lim);
    for (dir, name, _) in &set.items {
        match measure_walk(set, dir, name, 0, &mut t) {
            Ok(()) => {}
            Err(e) if e.get_ref().is_some_and(|x| x.is::<TooBig>()) => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(Some((t.items, t.bytes)))
}

struct Zip {
    out: Sink,
    /// the Vault's folder, never entered ([`ZipSet`])
    skip: Option<(u64, u64)>,
    entries: Vec<Central>,
    /// the limits again while streaming: the disk may have grown since it was measured
    tally: Tally,
}

impl Zip {
    fn add(&mut self, path: &str, dir: bool, src: Option<std::fs::File>, mtime_s: i64) -> std::io::Result<()> {
        let name = if dir { format!("{path}/") } else { path.to_string() }.into_bytes();
        let offset = self.out.written;
        let dos = dos_time(mtime_s);
        let zip64 = offset >= 0xFFFF_FFFF || !dir;
        // local header: sizes follow in a data descriptor (bit 3), names are UTF-8 (bit 11)
        let mut h = Vec::with_capacity(30 + name.len() + 20);
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&(if zip64 { 45u16 } else { 20u16 }).to_le_bytes());
        h.extend_from_slice(&((1u16 << 3) | (1 << 11)).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes()); // stored
        h.extend_from_slice(&dos.0.to_le_bytes());
        h.extend_from_slice(&dos.1.to_le_bytes());
        h.extend_from_slice(&0u32.to_le_bytes()); // crc (in the descriptor)
        let sz = if zip64 { 0xFFFF_FFFFu32 } else { 0 };
        h.extend_from_slice(&sz.to_le_bytes());
        h.extend_from_slice(&sz.to_le_bytes());
        h.extend_from_slice(&(name.len() as u16).to_le_bytes());
        h.extend_from_slice(&(if zip64 { 20u16 } else { 0 }).to_le_bytes());
        h.extend_from_slice(&name);
        if zip64 {
            h.extend_from_slice(&1u16.to_le_bytes());
            h.extend_from_slice(&16u16.to_le_bytes());
            h.extend_from_slice(&0u64.to_le_bytes());
            h.extend_from_slice(&0u64.to_le_bytes());
        }
        self.out.write_all(&h)?;
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u64;
        if let Some(mut f) = src {
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                crc.update(&buf[..n]);
                self.out.write_all(&buf[..n])?;
                size += n as u64;
            }
        }
        let crc = crc.finalize();
        let mut d = vec![];
        d.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
        d.extend_from_slice(&crc.to_le_bytes());
        if zip64 {
            d.extend_from_slice(&size.to_le_bytes());
            d.extend_from_slice(&size.to_le_bytes());
        } else {
            d.extend_from_slice(&(size as u32).to_le_bytes());
            d.extend_from_slice(&(size as u32).to_le_bytes());
        }
        self.out.write_all(&d)?;
        self.entries.push(Central { name, crc, size, offset, dos, dir });
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        let cd_start = self.out.written;
        for e in &self.entries {
            let big = e.size >= 0xFFFF_FFFF || e.offset >= 0xFFFF_FFFF || !e.dir;
            let mut extra = vec![];
            if big {
                extra.extend_from_slice(&1u16.to_le_bytes());
                extra.extend_from_slice(&24u16.to_le_bytes());
                extra.extend_from_slice(&e.size.to_le_bytes());
                extra.extend_from_slice(&e.size.to_le_bytes());
                extra.extend_from_slice(&e.offset.to_le_bytes());
            }
            let mut h = vec![];
            h.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            h.extend_from_slice(&((3u16 << 8) | 45).to_le_bytes()); // made by Unix, 4.5
            h.extend_from_slice(&(if big { 45u16 } else { 20 }).to_le_bytes());
            h.extend_from_slice(&((1u16 << 3) | (1 << 11)).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&e.dos.0.to_le_bytes());
            h.extend_from_slice(&e.dos.1.to_le_bytes());
            h.extend_from_slice(&e.crc.to_le_bytes());
            let s = if big { 0xFFFF_FFFFu32 } else { e.size as u32 };
            h.extend_from_slice(&s.to_le_bytes());
            h.extend_from_slice(&s.to_le_bytes());
            h.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
            h.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // comment
            h.extend_from_slice(&0u16.to_le_bytes()); // disk
            h.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            let mode: u32 = if e.dir { 0o040755 } else { 0o100644 };
            h.extend_from_slice(&((mode << 16) | if e.dir { 0x10 } else { 0 }).to_le_bytes());
            h.extend_from_slice(&(if big { 0xFFFF_FFFFu32 } else { e.offset as u32 }).to_le_bytes());
            h.extend_from_slice(&e.name);
            h.extend_from_slice(&extra);
            self.out.write_all(&h)?;
        }
        let cd_end = self.out.written;
        let n = self.entries.len() as u64;
        let cd_size = cd_end - cd_start;
        // ZIP64 end records, always (every reader handles them; sizes past 4 GB need them)
        let mut z = vec![];
        z.extend_from_slice(&0x0606_4b50u32.to_le_bytes());
        z.extend_from_slice(&44u64.to_le_bytes());
        z.extend_from_slice(&((3u16 << 8) | 45).to_le_bytes());
        z.extend_from_slice(&45u16.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&cd_size.to_le_bytes());
        z.extend_from_slice(&cd_start.to_le_bytes());
        z.extend_from_slice(&0x0706_4b50u32.to_le_bytes());
        z.extend_from_slice(&0u32.to_le_bytes());
        z.extend_from_slice(&cd_end.to_le_bytes());
        z.extend_from_slice(&1u32.to_le_bytes());
        z.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        z.extend_from_slice(&(n.min(0xFFFF) as u16).to_le_bytes());
        z.extend_from_slice(&(n.min(0xFFFF) as u16).to_le_bytes());
        z.extend_from_slice(&(cd_size.min(0xFFFF_FFFF) as u32).to_le_bytes());
        z.extend_from_slice(&(cd_start.min(0xFFFF_FFFF) as u32).to_le_bytes());
        z.extend_from_slice(&0u16.to_le_bytes());
        self.out.write_all(&z)?;
        self.out.flush()
    }

    /// Adds `name` (beneath `dir`) and, for a folder, everything inside it. Symlinks are skipped, and
    /// so is the Vault's folder when the set leaves it out.
    fn walk(&mut self, dir: &OwnedFd, name: &str, path: &str, depth: usize) -> std::io::Result<()> {
        let st = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        match FileType::from_raw_mode(st.st_mode) {
            FileType::RegularFile => {
                self.tally.count(st.st_size as u64)?;
                let fd = open_beneath(dir, name, OFlags::RDONLY | OFlags::NOFOLLOW)?;
                self.add(path, false, Some(std::fs::File::from(fd)), st.st_mtime as i64)
            }
            FileType::Directory if depth < 256 && self.skip != Some((st.st_dev as u64, st.st_ino as u64)) => {
                self.tally.count(0)?;
                self.add(path, true, None, st.st_mtime as i64)?;
                let sub = open_beneath(dir, name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW)?;
                for k in listing(&sub)? {
                    self.walk(&sub, &k, &format!("{path}/{k}"), depth + 1)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// Streams a ZIP of a set ([`ZipSet`]). Measure it first ([`measure`]): a stream that passes `lim`
/// stops with an error.
pub fn zip(set: ZipSet, filename: &str, lim: ZipLimits) -> Response {
    let ZipSet { items, skip } = set;
    let (tx, rx) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        let mut z = Zip { out: Sink { tx, buf: vec![], written: 0 }, skip, entries: vec![], tally: Tally::new(lim) };
        let mut used = std::collections::HashSet::new();
        for (dir, name, shown) in items {
            // two items with one name (from different folders) keep both
            let mut shown_name = shown.clone();
            let mut n = 2;
            while !used.insert(names::fold(&shown_name)) {
                shown_name = names::numbered(&shown, n, false);
                n += 1;
            }
            if let Err(e) = z.walk(&dir, &name, &shown_name, 0) {
                tracing::warn!("zip: {e}");
                let _ = z.out.tx.blocking_send(Err(e));
                return;
            }
        }
        if let Err(e) = z.finish() {
            tracing::debug!("zip: {e}");
        }
    });
    let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
    let mut r = Response::new(Body::from_stream(stream));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition("attachment", filename)).unwrap_or(HeaderValue::from_static("attachment")));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    safety(h);
    r
}

// ---------- thumbnails ----------

/// Thumbnails being made at once (CPU; libvips and ffmpeg are multi-threaded already).
static THUMBS: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

pub fn thumb_px(size: &str) -> Option<u32> {
    match size {
        "s" => Some(320),
        "m" => Some(720),
        "l" => Some(2048),
        _ => None,
    }
}

/// The cached thumbnail of a node (made now when missing), as WebP. None when it can't be made.
pub async fn thumbnail(dir: PathBuf, node: Node, src: std::fs::File, size: &str) -> Option<PathBuf> {
    let px = thumb_px(size)?;
    let out = dir.join(format!("{}-{}-{size}.webp", node.id, node.ver));
    if out.exists() {
        return Some(out);
    }
    let _permit = THUMBS.acquire().await.ok()?;
    if out.exists() {
        return Some(out);
    }
    let tmp = dir.join(format!(".{}-{}-{size}.{}.webp", node.id, node.ver, crate::session::random_token(4)));
    let ok = match node.kind {
        // a frame a second in (or the first one for very short clips)
        "video" => frame(&src, px, &tmp, &["1", "0"], None).await,
        // libvips's own loaders only (JPEG, PNG, WebP, GIF, TIFF, HEIF): the ones it marks untrusted
        // (SVG, FITS, OpenEXR, …) are blocked and the image has no ImageMagick (Dockerfile); what
        // they can't read is tried as a BMP by ffmpeg (that demuxer only), which every video reaches
        "image" => vips(&src, px, &tmp, true).await || frame(&src, px, &tmp, &["0"], Some("bmp_pipe")).await,
        // PDFs need poppler, which libvips marks untrusted: only a file that is a PDF gets there
        "pdf" => is_pdf(&src) && vips(&src, px, &tmp, false).await,
        _ => false,
    };
    if ok && tmp.exists() {
        std::fs::rename(&tmp, &out).ok()?;
        Some(out)
    } else {
        let _ = std::fs::remove_file(&tmp);
        None
    }
}

/// A WebP of the file by `vipsthumbnail`; `trusted_only` blocks the loaders libvips marks untrusted.
async fn vips(src: &std::fs::File, px: u32, tmp: &std::path::Path, trusted_only: bool) -> bool {
    let Ok(f) = src.try_clone() else { return false };
    let mut cmd = tokio::process::Command::new("vipsthumbnail");
    cmd.arg("/proc/self/fd/0").args(["--size", &format!("{px}x{px}>"), "-o"]).arg(format!("{}[Q=74,strip]", tmp.display()));
    if trusted_only {
        cmd.env("VIPS_BLOCK_UNTRUSTED", "1");
    }
    run(&mut cmd, f).await && tmp.metadata().is_ok_and(|m| m.len() > 0)
}

/// A WebP of one frame by ffmpeg, trying each start time (seconds) in turn; `format` forces the
/// input's demuxer instead of letting ffmpeg guess.
async fn frame(src: &std::fs::File, px: u32, tmp: &std::path::Path, at: &[&str], format: Option<&str>) -> bool {
    for at in at {
        let Ok(f) = src.try_clone() else { return false };
        let mut cmd = tokio::process::Command::new("ffmpeg");
        cmd.args(["-v", "error", "-ss", at]);
        if let Some(fmt) = format {
            cmd.args(["-f", fmt]);
        }
        let ok = run(
            cmd.args(["-i", "/proc/self/fd/0", "-frames:v", "1", "-vf"])
                .arg(format!("scale='min({px},iw)':'min({px},ih)':force_original_aspect_ratio=decrease"))
                .args(["-c:v", "libwebp", "-quality", "72", "-y"])
                .arg(tmp),
            f,
        )
        .await
            && tmp.metadata().is_ok_and(|m| m.len() > 0);
        if ok {
            return true;
        }
    }
    false
}

/// Whether the file is a PDF: `%PDF-` in its first 1024 bytes (where readers look for it).
fn is_pdf(f: &std::fs::File) -> bool {
    use std::os::unix::fs::FileExt;
    let mut head = [0u8; 1024];
    let n = f.read_at(&mut head, 0).unwrap_or(0);
    head[..n].windows(5).any(|w| w == b"%PDF-")
}

/// Runs a tool with the file as its stdin (it reads `/proc/self/fd/0`: the very file Files opened
/// beneath the person's folder, never a path it could be tricked into), for at most 60 s.
async fn run(cmd: &mut tokio::process::Command, input: std::fs::File) -> bool {
    cmd.stdin(std::process::Stdio::from(input)).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let Ok(child) = cmd.spawn() else { return false };
    match tokio::time::timeout(std::time::Duration::from_secs(60), child.wait_with_output()).await {
        Ok(Ok(o)) if o.status.success() => true,
        Ok(Ok(o)) => {
            tracing::debug!("thumbnail: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""));
            false
        }
        _ => false,
    }
}

//! OwnWing ID's service calls about one person (packages/contracts/workspace/README.md § A service call):
//! what their Photos takes (`GET /api/usage`), everything of theirs as a ZIP (`POST /api/export`)
//! and erasing them (`POST /api/erase`). Each carries `X-OwnWing-Service: <event token>` whose
//! `evt` is the route's; anyone else gets 401. The gateway answers them for everyone (gateway.rs);
//! a library on its own answers for its owner only ([`routes`]).
use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rustix::fs::{AtFlags, FileType, Mode, OFlags};
use serde_json::json;
use tracing::warn;

use crate::api::AppState;
use crate::ownwing_id::OwnWingId;
use crate::signin::json_err;

/// The header OwnWing ID's service calls carry.
pub const HEADER: &str = "x-ownwing-service";

/// The person a service call is about, when OwnWing ID made it for `evt`; else the 401 to answer.
pub fn caller(id: &OwnWingId, h: &HeaderMap, evt: &str) -> Result<String, Response> {
    let refused = || json_err(StatusCode::UNAUTHORIZED, &crate::lang::t("photos.api.service_only", "Only OwnWing ID can ask this.", &[]));
    let Some(token) = h.get(HEADER).and_then(|v| v.to_str().ok()).map(str::trim).filter(|t| !t.is_empty()) else { return Err(refused()) };
    id.check_service(token, evt, crate::db::now()).map_err(|e| {
        warn!("OwnWing ID service call ({evt}) refused: {e}");
        refused()
    })
}

/// The owner is never erased (packages/contracts/workspace § Export and erase).
pub fn owner_refused() -> Response {
    json_err(StatusCode::FORBIDDEN, &crate::lang::t("photos.api.owner_never_erased", "The owner's library is never erased.", &[]))
}

pub fn usage(client: &str, bytes: u64, items: u64) -> Response {
    Json(json!({ "app": client, "bytes": bytes, "items": items })).into_response()
}

pub fn erased(client: &str) -> Response {
    Json(json!({ "app": client, "erased": true })).into_response()
}

/// The bytes of every file under `root` (symlinks aren't followed), leaving out the folders in
/// `skip` (other people's things kept inside the owner's data folder). 0 when it doesn't exist.
pub fn dir_bytes(root: &Path, skip: &[PathBuf]) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        if skip.iter().any(|s| s == &d) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.path().symlink_metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else if m.is_file() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

/// [`dir_bytes`] of several folders, each counted once even when one is inside another.
pub fn folders_bytes(roots: &[PathBuf], skip: &[PathBuf]) -> u64 {
    let mut total = 0u64;
    for (i, r) in roots.iter().enumerate() {
        // inside another one (counted there), or the same folder named twice
        if roots.iter().enumerate().any(|(j, o)| j != i && r.starts_with(o) && (o != r || j < i)) {
            continue;
        }
        total = total.saturating_add(dir_bytes(r, skip));
    }
    total
}

/// A catalogue file with its write-ahead log, when it isn't inside a folder already counted.
pub fn catalog_bytes(catalog: &Path) -> u64 {
    ["", "-wal", "-shm"]
        .iter()
        .filter_map(|x| std::fs::symlink_metadata(format!("{}{x}", catalog.display())).ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// What a catalogue counts as the person's things: the photos and videos in their library.
pub fn count_items(c: &rusqlite::Connection) -> rusqlite::Result<u64> {
    c.query_row("SELECT count(*) FROM asset WHERE status='present' AND hidden_part=0", [], |r| r.get::<_, i64>(0)).map(|n| n.max(0) as u64)
}

/// [`count_items`] of a catalogue on disk (another process's: opened read-only); 0 without one.
pub fn items_of(catalog: &Path) -> u64 {
    if !catalog.is_file() {
        return 0;
    }
    let r = rusqlite::Connection::open_with_flags(catalog, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX).and_then(|c| count_items(&c));
    r.unwrap_or_else(|e| {
        warn!("usage: {}: {e}", catalog.display());
        0
    })
}

/// Whether anything under `root` is a file (a ZIP of nothing is a 204).
fn has_files(root: &Path) -> bool {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            match e.path().symlink_metadata() {
                Ok(m) if m.is_file() => return true,
                Ok(m) if m.is_dir() => stack.push(e.path()),
                _ => {}
            }
        }
    }
    false
}

/// `POST /api/export`'s answer: the folder `root`'s files as they are, inside `top/` in a ZIP
/// streamed as it is read (stored, ZIP64), or 204 when it holds no file.
pub async fn export(root: PathBuf, top: &'static str) -> Response {
    let r2 = root.clone();
    if !tokio::task::spawn_blocking(move || has_files(&r2)).await.unwrap_or(false) {
        return StatusCode::NO_CONTENT.into_response();
    }
    let (tx, mut rx) = tokio::sync::mpsc::channel::<std::io::Result<Bytes>>(8);
    tokio::task::spawn_blocking(move || {
        let mut z = Zip { out: Sink { tx, buf: vec![], written: 0 }, entries: vec![] };
        let r = rustix::fs::open(&root, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).map_err(std::io::Error::from).and_then(|fd| {
            z.add(top, true, None, 0)?;
            z.walk_dir(&fd, top, 0)
        });
        match r {
            Ok(()) => {
                if let Err(e) = z.finish() {
                    tracing::debug!("export: {e}");
                }
            }
            Err(e) => {
                warn!("export of {}: {e}", root.display());
                let _ = z.out.tx.blocking_send(Err(e));
            }
        }
    });
    let stream = futures_util::stream::poll_fn(move |cx| rx.poll_recv(cx));
    let mut r = Response::new(Body::from_stream(stream));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"photos.zip\""));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

// ---------- a library on its own: its owner only ----------

/// `/api/usage`, `/api/export`, `/api/erase` for a library on its own (test servers): it holds the
/// owner's library only, so anyone else has nothing here, and the owner is never erased.
pub fn routes() -> Router<AppState> {
    Router::new().route("/api/usage", get(alone_usage)).route("/api/export", post(alone_export)).route("/api/erase", post(alone_erase))
}

async fn alone_usage(State(st): State<AppState>, h: HeaderMap) -> Response {
    let sub = match caller(&st.ownwing_id, &h, "usage") {
        Ok(s) => s,
        Err(r) => return r,
    };
    if sub != "owner" {
        return usage(&st.ownwing_id.client, 0, 0);
    }
    let ctx = st.ctx.clone();
    let counted = tokio::task::spawn_blocking(move || {
        let roots = [ctx.library.clone(), ctx.data.clone(), ctx.appdata.clone()];
        let mut bytes = folders_bytes(&roots, &[]);
        let catalog = ctx.db.path().to_path_buf();
        if !roots.iter().any(|s| catalog.starts_with(s)) {
            bytes = bytes.saturating_add(catalog_bytes(&catalog));
        }
        let items = ctx.db.read(|c| Ok(count_items(c)?))?;
        anyhow::Ok((bytes, items))
    })
    .await;
    match counted {
        Ok(Ok((bytes, items))) => usage(&st.ownwing_id.client, bytes, items),
        Ok(Err(e)) => crate::api::ApiError::internal(e).into_response(),
        Err(e) => crate::api::ApiError::internal(anyhow::anyhow!(e)).into_response(),
    }
}

async fn alone_export(State(st): State<AppState>, h: HeaderMap) -> Response {
    match caller(&st.ownwing_id, &h, "export") {
        Ok(sub) if sub == "owner" => export(st.ctx.library.clone(), "Photos").await,
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(r) => r,
    }
}

async fn alone_erase(State(st): State<AppState>, h: HeaderMap) -> Response {
    match caller(&st.ownwing_id, &h, "erase") {
        Ok(sub) if sub == "owner" => owner_refused(),
        // nothing of anyone else is kept here
        Ok(_) => erased(&st.ownwing_id.client),
        Err(r) => r,
    }
}

// ---------- the ZIP (stored, ZIP64, streamed: nothing is staged on disk) ----------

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
            self.tx.blocking_send(Ok(chunk)).map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "export stopped"))?;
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

/// MS-DOS time and date of Unix seconds (UTC); before 1980 is 1980-01-01.
fn dos_time(mtime_s: i64) -> (u16, u16) {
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
    let time = (((secs / 3600) << 11) | (((secs % 3600) / 60) << 5) | ((secs % 60) / 2)) as u16;
    let date = (((y - 1980) << 9) | (m << 5) | d) as u16;
    (time, date)
}

struct Zip {
    out: Sink,
    entries: Vec<Central>,
}

impl Zip {
    fn add(&mut self, path: &str, dir: bool, src: Option<std::fs::File>, mtime_s: i64) -> std::io::Result<()> {
        use std::io::Read;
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

    /// Everything inside the open folder `dir`, shown in the ZIP under `path`. Each name is opened
    /// beneath its folder's handle without following symlinks (a link is left out), so nothing
    /// outside the folder ends up in the ZIP.
    fn walk_dir(&mut self, dir: &OwnedFd, path: &str, depth: usize) -> std::io::Result<()> {
        let mut names = vec![];
        let mut d = rustix::fs::Dir::read_from(dir)?;
        while let Some(e) = d.next() {
            let e = e?;
            let n = e.file_name().to_bytes();
            if n != b"." && n != b".." {
                names.push(n.to_vec());
            }
        }
        names.sort();
        for raw in names {
            let st = match rustix::fs::statat(dir.as_fd(), raw.as_slice(), AtFlags::SYMLINK_NOFOLLOW) {
                Ok(st) => st,
                // gone since it was listed (the library changes while it is read)
                Err(e) if e == rustix::io::Errno::NOENT => continue,
                Err(e) => return Err(e.into()),
            };
            let shown = format!("{path}/{}", String::from_utf8_lossy(&raw));
            match FileType::from_raw_mode(st.st_mode) {
                FileType::RegularFile => {
                    let fd = match rustix::fs::openat(dir.as_fd(), raw.as_slice(), OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty()) {
                        Ok(fd) => fd,
                        Err(e) if e == rustix::io::Errno::NOENT => continue,
                        Err(e) => return Err(e.into()),
                    };
                    self.add(&shown, false, Some(std::fs::File::from(fd)), st.st_mtime as i64)?;
                }
                FileType::Directory if depth < 256 => {
                    let sub = match rustix::fs::openat(dir.as_fd(), raw.as_slice(), OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty()) {
                        Ok(fd) => fd,
                        Err(e) if e == rustix::io::Errno::NOENT => continue,
                        Err(e) => return Err(e.into()),
                    };
                    self.add(&shown, true, None, st.st_mtime as i64)?;
                    self.walk_dir(&sub, &shown, depth + 1)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_skip_links_and_other_peoples_folders() {
        let root = std::env::temp_dir().join(format!("photos-service-{}", crate::auth::random_token(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::create_dir_all(root.join("libraries/u_abcdefgh23")).unwrap();
        std::fs::write(root.join("a/one"), [0u8; 10]).unwrap();
        std::fs::write(root.join("a/b/two"), [0u8; 5]).unwrap();
        std::fs::write(root.join("libraries/u_abcdefgh23/theirs"), [0u8; 100]).unwrap();
        std::os::unix::fs::symlink(root.join("libraries"), root.join("a/link")).unwrap();
        assert_eq!(dir_bytes(&root, &[root.join("libraries")]), 15);
        assert_eq!(dir_bytes(&root, &[]), 115);
        assert_eq!(dir_bytes(&root.join("nothing"), &[]), 0);
        assert!(has_files(&root) && !has_files(&root.join("nothing")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn dos_times() {
        assert_eq!(dos_time(0), (0, (1 << 5) | 1), "before 1980");
        // 2025-08-15 12:34:56 UTC
        let (t, d) = dos_time(1_755_261_296);
        assert_eq!((d >> 9, (d >> 5) & 15, d & 31), (45, 8, 15));
        assert_eq!((t >> 11, (t >> 5) & 63, (t & 31) * 2), (12, 34, 56));
    }
}

//! What belongs to the library, and the low-level file-system operations the app relies on.
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Top-level folders that are not part of the library: the sorter's inbox and the set-aside copies.
pub const EXCLUDED_TOP: &[&str] = &["Camera Uploads", "Duplicates"];

pub const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "bmp", "tif", "tiff", "dng", "avif"];
pub const VIDEO_EXT: &[&str] = &["mp4", "mov", "m4v", "3gp", "avi", "mkv", "webm"];
pub const SIDECAR_EXT: &[&str] = &["aae"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Video,
    Sidecar,
}

pub fn ext_of(name: &str) -> Option<String> {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())
}

pub fn kind_of(name: &str) -> Option<Kind> {
    let e = ext_of(name)?;
    if IMAGE_EXT.contains(&e.as_str()) {
        Some(Kind::Image)
    } else if VIDEO_EXT.contains(&e.as_str()) {
        Some(Kind::Video)
    } else if SIDECAR_EXT.contains(&e.as_str()) {
        Some(Kind::Sidecar)
    } else {
        None
    }
}

/// Names that are never library content: hidden files, uploads in progress, exiftool and office
/// temp files, OS junk.
pub fn ignored_name(name: &str) -> bool {
    name.starts_with('.')
        || name.ends_with(".part")
        || name.contains("_exiftool_tmp")
        || name.starts_with("~$")
        || matches!(name, "Thumbs.db" | "desktop.ini" | "@eaDir")
}

/// Is this library-relative path (forward slashes) inside the library scope?
pub fn in_scope(rel: &str) -> bool {
    if rel.is_empty() {
        return true;
    }
    let mut parts = rel.split('/');
    let top = parts.next().unwrap_or("");
    if EXCLUDED_TOP.contains(&top) {
        return false;
    }
    !rel.split('/').any(ignored_name)
}

pub fn folder_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|x| x.0).unwrap_or("")
}
pub fn name_of(rel: &str) -> &str {
    rel.rsplit_once('/').map(|x| x.1).unwrap_or(rel)
}
pub fn stem_of(name: &str) -> &str {
    name.rsplit_once('.').map(|x| x.0).unwrap_or(name)
}

#[derive(Debug, Clone, Copy)]
pub struct Stat {
    pub size: i64,
    pub mtime_ns: i64,
    pub ctime_ns: i64,
    pub inode: i64,
}

pub fn stat(path: &Path) -> Result<Stat> {
    let m = std::fs::symlink_metadata(path)?;
    Ok(Stat {
        size: m.len() as i64,
        mtime_ns: m.mtime() * 1_000_000_000 + m.mtime_nsec(),
        ctime_ns: m.ctime() * 1_000_000_000 + m.ctime_nsec(),
        inode: m.ino() as i64,
    })
}

const BTRFS_MAGIC: i64 = 0x9123683E;

/// The library and appdata roots must be the real Btrfs volumes, never an empty directory left
/// behind by a missing mount (the guard against "everything vanished" after a bad boot).
pub fn check_root(root: &Path, need_entries: bool) -> Result<()> {
    let st = rustix::fs::statfs(root).with_context(|| format!("statfs {}", root.display()))?;
    if st.f_type as i64 != BTRFS_MAGIC && !std::env::var("PHOTOS_ALLOW_NON_BTRFS").is_ok_and(|v| !v.trim().is_empty()) {
        bail!("{} is not on Btrfs (type {:#x}): the volume is probably not mounted", root.display(), st.f_type);
    }
    if need_entries && std::fs::read_dir(root)?.next().is_none() {
        bail!("{} is empty: the volume is probably not mounted", root.display());
    }
    Ok(())
}

/// rename(2) that refuses to replace an existing target (RENAME_NOREPLACE).
pub fn rename_noreplace(from: &Path, to: &Path) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)
        .with_context(|| format!("rename {} -> {}", from.display(), to.display()))?;
    Ok(())
}

/// Copy `from` to a new file `to`, sharing the same extents where the file system can (a Btrfs or
/// XFS reflink: instant, no extra space) and copying the bytes where it can't: ext4, APFS, tmpfs
/// (`PHOTOS_ALLOW_NON_BTRFS`), or the library and appdata on two different file systems.
/// Fails if `to` exists.
pub fn reflink(from: &Path, to: &Path) -> Result<()> {
    use rustix::io::Errno;
    let mut src = File::open(from).with_context(|| format!("open {}", from.display()))?;
    let mut dst = std::fs::OpenOptions::new().write(true).create_new(true).open(to)
        .with_context(|| format!("create {}", to.display()))?;
    let copied = match rustix::fs::ioctl_ficlone(&dst, &src) {
        Ok(()) => Ok(()),
        // no reflinks here, or not between these two file systems: copy the bytes
        Err(Errno::OPNOTSUPP | Errno::XDEV | Errno::INVAL | Errno::NOTTY | Errno::NOSYS) => std::io::copy(&mut src, &mut dst).map(|_| ()).map_err(anyhow::Error::from),
        Err(e) => Err(e.into()),
    };
    if let Err(e) = copied {
        drop(dst);
        let _ = std::fs::remove_file(to);
        bail!("copy {} -> {}: {e}", from.display(), to.display());
    }
    let m = src.metadata()?;
    dst.set_permissions(m.permissions())?;
    let times = std::fs::FileTimes::new().set_modified(m.modified()?).set_accessed(m.accessed()?);
    dst.set_times(times)?;
    dst.sync_all()?;
    Ok(())
}

pub fn fsync_dir(dir: &Path) -> Result<()> {
    File::open(dir)?.sync_all()?;
    Ok(())
}

/// The file's blake3 (32 hex, change and copy detection) and SHA-256 (64 hex, what the phone's
/// backup can compute) in one read.
pub fn hash_file(path: &Path) -> Result<(String, String)> {
    use sha2::Digest;
    use std::io::Read;
    let mut f = File::open(path)?;
    let (mut b, mut s) = (blake3::Hasher::new(), sha2::Sha256::new());
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        b.update(&buf[..n]);
        s.update(&buf[..n]);
    }
    let sha: String = s.finalize().iter().map(|x| format!("{x:02x}")).collect();
    Ok((b.finalize().to_hex()[..32].to_string(), sha))
}

pub fn blake3_file(path: &Path) -> Result<String> {
    let mut h = blake3::Hasher::new();
    let f = File::open(path)?;
    h.update_reader(std::io::BufReader::with_capacity(1 << 20, f))?;
    Ok(h.finalize().to_hex()[..32].to_string())
}

/// A library file opened for reading the safe way (see [`open_inside`]). Keep it alive while the
/// file is read through [`Opened::fd_path`].
#[derive(Debug)]
pub struct Opened {
    pub file: File,
}

impl Opened {
    /// A path to exactly this opened file (`/proc/self/fd/N`): opening it again in this process
    /// reaches the same inode, whatever happens to the name meanwhile. For libvips and ServeFile,
    /// which take paths; a child process gets the file as its stdin instead (`/proc/self/fd/0`).
    pub fn fd_path(&self) -> PathBuf {
        use std::os::fd::AsRawFd;
        PathBuf::from(format!("/proc/self/fd/{}", self.file.as_raw_fd()))
    }
}

/// Opens `root/rel` for reading only if it is a regular file that really lies inside `root`:
/// - `rel` must be a plain relative path (no `..`, no root, no `.`);
/// - the last component is opened with `O_NOFOLLOW` (a photo swapped for a symlink is refused);
/// - `O_NONBLOCK`, so a FIFO put in a photo's place can't hang the opener (then refused: not a file);
/// - the kernel's own path of what was opened must be under the canonical `root` (a symlinked
///   parent folder pointing elsewhere is refused). Checked on the open file, so no swap between
///   the check and the read can change what is read.
pub fn open_inside(root: &Path, rel: &str) -> Result<Opened> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Component;
    let r = Path::new(rel);
    if rel.is_empty() || !r.components().all(|c| matches!(c, Component::Normal(_))) {
        bail!("not a library path: {rel}");
    }
    let path = root.join(r);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(&path)
        .with_context(|| format!("open {}", path.display()))?;
    if !file.metadata()?.is_file() {
        bail!("not a regular file: {}", path.display());
    }
    // where the opened file really is, as the kernel resolved it (not the path asked for)
    use std::os::fd::AsRawFd;
    let real = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).context("where the opened file is")?;
    let root = root.canonicalize().with_context(|| format!("canonicalize {}", root.display()))?;
    if !real.starts_with(&root) {
        bail!("{} is outside the library", path.display());
    }
    Ok(Opened { file })
}

/// `dst` if free, else `dst (1)`, `dst (2)`… (the convention organize.py used).
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    (1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scope() {
        assert!(in_scope("Camera/2024/2024-01/IMG_1.jpg"));
        assert!(!in_scope("Camera Uploads/2024/07/IMG_1.jpg"));
        assert!(!in_scope("Duplicates/Mi 8/x.jpg"));
        assert!(!in_scope("Camera/.trash/x.jpg"));
        assert!(!in_scope("Camera/x.jpg.part"));
        assert!(!in_scope("Camera/x.jpg_exiftool_tmp"));
        assert_eq!(kind_of("A.HEIC"), Some(Kind::Image));
        assert_eq!(kind_of("A.MOV"), Some(Kind::Video));
        assert_eq!(kind_of("A.AAE"), Some(Kind::Sidecar));
        assert_eq!(kind_of("notes.txt"), None);
    }
    #[test]
    fn noreplace() {
        let d = std::env::temp_dir().join(format!("photos-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a"), b"a").unwrap();
        std::fs::write(d.join("b"), b"b").unwrap();
        assert!(rename_noreplace(&d.join("a"), &d.join("b")).is_err());
        assert_eq!(std::fs::read(d.join("b")).unwrap(), b"b");
        rename_noreplace(&d.join("a"), &d.join("c")).unwrap();
        assert_eq!(free_name(&d, "b").file_name().unwrap(), "b (1)");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A reflink where the file system has them, the bytes copied where it hasn't (the CI runner's
    /// ext4, a tmpfs, two file systems); never over an existing file.
    #[test]
    fn reflink_or_copy() {
        let d = std::env::temp_dir().join(format!("photos-test-reflink-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a"), b"pixels").unwrap();
        reflink(&d.join("a"), &d.join("b")).unwrap();
        assert_eq!(std::fs::read(d.join("b")).unwrap(), b"pixels");
        assert!(reflink(&d.join("a"), &d.join("b")).is_err(), "never over an existing file");
        assert_eq!(std::fs::read(d.join("b")).unwrap(), b"pixels");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A photo swapped for a symlink (or a folder for a symlinked folder) is never read through.
    #[test]
    fn symlinks_are_refused() {
        use std::io::Read;
        use std::os::unix::fs::symlink;
        let d = std::env::temp_dir().join(format!("photos-open-{}-{}", std::process::id(), line!()));
        let (lib, outside) = (d.join("lib"), d.join("outside"));
        std::fs::create_dir_all(lib.join("Camera")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(lib.join("Camera/IMG_1.jpg"), b"mine").unwrap();
        std::fs::write(outside.join("catalog.db"), b"someone else's").unwrap();
        let mut s = String::new();
        open_inside(&lib, "Camera/IMG_1.jpg").unwrap().file.read_to_string(&mut s).unwrap();
        assert_eq!(s, "mine");
        // the last component is a symlink: to a file outside, and even to one inside
        symlink(outside.join("catalog.db"), lib.join("Camera/IMG_2.jpg")).unwrap();
        symlink(lib.join("Camera/IMG_1.jpg"), lib.join("Camera/IMG_3.jpg")).unwrap();
        assert!(open_inside(&lib, "Camera/IMG_2.jpg").is_err());
        assert!(open_inside(&lib, "Camera/IMG_3.jpg").is_err());
        // a parent folder that is a symlink to elsewhere
        symlink(&outside, lib.join("Elsewhere")).unwrap();
        assert!(open_inside(&lib, "Elsewhere/catalog.db").is_err());
        // a path that climbs out, an absolute one, a folder, a FIFO
        assert!(open_inside(&lib, "../outside/catalog.db").is_err());
        assert!(open_inside(&lib, "/etc/passwd").is_err());
        assert!(open_inside(&lib, "Camera").is_err());
        let fifo = std::ffi::CString::new(lib.join("Camera/IMG_4.jpg").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert!(open_inside(&lib, "Camera/IMG_4.jpg").is_err(), "a FIFO is refused without hanging");
        // what was opened is read through its fd path, whatever the name becomes afterwards
        let o = open_inside(&lib, "Camera/IMG_1.jpg").unwrap();
        std::fs::remove_file(lib.join("Camera/IMG_1.jpg")).unwrap();
        symlink(outside.join("catalog.db"), lib.join("Camera/IMG_1.jpg")).unwrap();
        assert_eq!(std::fs::read(o.fd_path()).unwrap(), b"mine");
        std::fs::remove_dir_all(&d).unwrap();
    }
}

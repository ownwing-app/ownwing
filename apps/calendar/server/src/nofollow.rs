//! The person's folders on disk, reached without following a symbolic link. A person can make
//! links in their own folder (over SMB, say): one named like a calendar, a list or an `.ics` that
//! points into someone else's folder would otherwise hand their files over. So below a person's
//! folder every step is a handle: a folder opened with `openat2(RESOLVE_NO_SYMLINKS)`, a file with
//! `O_NOFOLLOW`, a write and a rename relative to the folder's handle. A link is not there for the
//! store (`NotFound`): never read, never listed, never written through, and removing a folder
//! removes a link inside it, never what it points to. (Files does the same in `space.rs`.)

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{self as rfs, AtFlags, FileType, Mode, OFlags, ResolveFlags};
use rustix::io::Errno;

/// A link (`ELOOP`), or a file where a folder was expected (`ENOTDIR`), is simply not there.
fn not_there(e: Errno) -> io::Error {
    if e == Errno::LOOP || e == Errno::NOTDIR || e == Errno::XDEV {
        io::Error::from(io::ErrorKind::NotFound)
    } else {
        e.into()
    }
}

/// The folder `name` right in `base`, never through a link; made first when `create`.
pub fn dir_in(base: impl AsFd, name: &str, create: bool) -> io::Result<OwnedFd> {
    if create {
        match rfs::mkdirat(base.as_fd(), name, Mode::from_raw_mode(0o777)) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(e) => return Err(not_there(e)),
        }
    }
    rfs::openat2(
        base.as_fd(),
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(not_there)
}

/// What `name` in `dir` is, without following it (`None` when nothing is there).
fn kind(dir: impl AsFd, name: &str) -> io::Result<Option<rfs::Stat>> {
    match rfs::statat(dir.as_fd(), name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(st) => Ok(Some(st)),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Whether `name` in `dir` is there (a link counts: it occupies the name).
pub fn exists(dir: impl AsFd, name: &str) -> bool {
    kind(dir, name).ok().flatten().is_some()
}

/// Whether `name` in `dir` is a plain file (not a link).
pub fn is_file(dir: impl AsFd, name: &str) -> bool {
    kind(dir, name).ok().flatten().is_some_and(|st| FileType::from_raw_mode(st.st_mode) == FileType::RegularFile)
}

/// A plain file's bytes; a link, a folder or anything else that isn't a plain file is `NotFound`.
pub fn read(dir: impl AsFd, name: &str) -> io::Result<Vec<u8>> {
    // O_NONBLOCK: a FIFO someone made would otherwise hang the open
    let fd = rfs::openat(dir.as_fd(), name, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC, Mode::empty()).map_err(not_there)?;
    if FileType::from_raw_mode(rfs::fstat(&fd)?.st_mode) != FileType::RegularFile {
        return Err(io::ErrorKind::NotFound.into());
    }
    let mut v = Vec::new();
    File::from(fd).read_to_end(&mut v)?;
    Ok(v)
}

/// One entry of a folder, as it is (a link is neither a file nor a folder).
pub struct Entry {
    pub name: String,
    pub file: bool,
    pub dir: bool,
    /// nanoseconds since 1970
    pub mtime: i64,
    pub size: i64,
}

/// A folder's entries, links included but marked as neither.
pub fn list(dir: impl AsFd) -> io::Result<Vec<Entry>> {
    let dir = dir.as_fd();
    let mut out = Vec::new();
    for e in rfs::Dir::read_from(dir)? {
        let e = e?;
        let Ok(name) = e.file_name().to_str() else { continue };
        if name == "." || name == ".." {
            continue;
        }
        let Some(st) = kind(dir, name)? else { continue };
        let t = FileType::from_raw_mode(st.st_mode);
        out.push(Entry {
            name: name.to_string(),
            file: t == FileType::RegularFile,
            dir: t == FileType::Directory,
            mtime: st.st_mtime as i64 * 1_000_000_000 + st.st_mtime_nsec as i64,
            size: st.st_size as i64,
        });
    }
    Ok(out)
}

/// Writes `name` in `dir` whole: a temporary file beside it, then a rename (which replaces a link
/// of that name, never what it points to).
pub fn write_atomic(dir: impl AsFd, name: &str, data: &[u8]) -> io::Result<()> {
    let dir = dir.as_fd();
    let tmp = format!("{name}.tmp{}", std::process::id());
    let fd = rfs::openat(dir, &tmp, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::from_raw_mode(0o666)).map_err(not_there)?;
    let mut f = File::from(fd);
    if let Err(e) = f.write_all(data) {
        let _ = rfs::unlinkat(dir, &tmp, AtFlags::empty());
        return Err(e);
    }
    drop(f);
    rfs::renameat(dir, &tmp, dir, name)?;
    Ok(())
}

/// Removes `name` from `dir` (a link itself, never its target); nothing there is fine.
pub fn remove(dir: impl AsFd, name: &str) -> io::Result<()> {
    match rfs::unlinkat(dir.as_fd(), name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Removes `name` from `dir` and everything under it, going down by handles only: a link on the way
/// is removed as a link, so nothing outside is ever touched.
pub fn remove_tree(dir: impl AsFd, name: &str) -> io::Result<()> {
    let dir = dir.as_fd();
    let Some(st) = kind(dir, name)? else { return Ok(()) };
    if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
        return remove(dir, name);
    }
    let d = dir_in(dir, name, false)?;
    for e in list(&d)? {
        if e.dir {
            remove_tree(&d, &e.name)?;
        } else {
            remove(&d, &e.name)?;
        }
    }
    drop(d);
    rfs::unlinkat(dir, name, AtFlags::REMOVEDIR)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn links_are_never_followed() {
        let root = std::env::temp_dir().join(format!("nofollow-{}", crate::store::random_id()));
        let mine = root.join("mine");
        let theirs = root.join("theirs");
        std::fs::create_dir_all(theirs.join("cal")).unwrap();
        std::fs::write(theirs.join("cal/secret.ics"), "secret").unwrap();
        std::fs::create_dir_all(mine.join("cal")).unwrap();
        symlink(theirs.join("cal"), mine.join("linked")).unwrap();
        symlink(theirs.join("cal/secret.ics"), mine.join("cal/stolen.ics")).unwrap();
        let base: OwnedFd = File::open(&mine).unwrap().into();
        // a linked folder and a linked file aren't there
        assert_eq!(dir_in(&base, "linked", false).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(dir_in(&base, "linked", true).unwrap_err().kind(), io::ErrorKind::NotFound);
        let cal = dir_in(&base, "cal", false).unwrap();
        assert_eq!(read(&cal, "stolen.ics").unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!is_file(&cal, "stolen.ics") && exists(&cal, "stolen.ics"));
        let l = list(&cal).unwrap();
        assert!(l.iter().all(|e| !e.file && !e.dir));
        // writing over the link replaces the link, the target stays
        write_atomic(&cal, "stolen.ics", b"mine").unwrap();
        assert_eq!(read(&cal, "stolen.ics").unwrap(), b"mine");
        assert_eq!(std::fs::read(theirs.join("cal/secret.ics")).unwrap(), b"secret");
        // removing a tree with a link in it removes the link only
        symlink(theirs.join("cal"), mine.join("cal/inner")).unwrap();
        remove_tree(&base, "cal").unwrap();
        remove_tree(&base, "linked").unwrap();
        assert!(!mine.join("cal").exists() && !mine.join("linked").exists());
        assert_eq!(std::fs::read(theirs.join("cal/secret.ics")).unwrap(), b"secret");
        let _ = std::fs::remove_dir_all(&root);
    }
}

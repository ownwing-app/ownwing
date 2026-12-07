//! Changes to the drive. Each changes the real files first (never overwriting: `RENAME_NOREPLACE`,
//! "(2)" names), then the index, then tells open pages which folders changed.
use crate::lang::t;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, RenameFlags};

use crate::names;
use crate::scan::drop_subtree;
use crate::space::{Base, Node, ROOT, Space, io_refusal, now_ms, open_beneath, refuse};

fn rename_noreplace(from_dir: &OwnedFd, from: &str, to_dir: &OwnedFd, to: &str) -> Result<()> {
    rustix::fs::renameat_with(from_dir, from, to_dir, to, RenameFlags::NOREPLACE).map_err(|e| match e {
        rustix::io::Errno::EXIST => refuse(409, t("files.err.name_taken_there", "Something named \"{name}\" is already there.", &[("name", to.into())])),
        e => io_refusal(e.into(), "That item"),
    })
}

/// A new folder. `keep`: take "name (2)" when the name is used, rather than refusing.
pub fn mkdir(space: &Space, c: &Connection, parent: i64, name: &str, keep: bool, by: &str) -> Result<Node> {
    let name = names::clean(name).map_err(|m| refuse(400, m))?;
    space.live_folder(c, parent)?;
    space.writable(c, parent)?;
    space.top_name_ok(parent, &name)?;
    let dir = space.open_folder(c, parent)?;
    let name = if keep {
        space.free_name(c, &dir, parent, &name, true)?
    } else if space.taken(c, &dir, parent, &name, None)? {
        return Err(refuse(409, t("files.err.name_taken_here", "Something named \"{name}\" is already here.", &[("name", name.as_str().into())])));
    } else {
        name
    };
    rustix::fs::mkdirat(&dir, name.as_str(), Mode::from_raw_mode(0o750)).map_err(|e| match e {
        rustix::io::Errno::EXIST => refuse(409, t("files.err.name_taken_here", "Something named \"{name}\" is already here.", &[("name", name.as_str().into())])),
        e => io_refusal(e.into(), "The folder"),
    })?;
    let id = space.insert_from_disk(c, &dir, parent, &name, Some(by))?;
    space.touch_folder(c, parent);
    space.node(c, id)
}

/// The folders from `parent` down through `dirs`, made when missing (folder uploads).
pub fn ensure_dirs(space: &Space, c: &Connection, parent: i64, dirs: &[String], by: &str) -> Result<i64> {
    space.writable(c, parent)?;
    let mut cur = parent;
    for d in dirs {
        let d = names::clean(d).map_err(|m| refuse(400, m))?;
        space.top_name_ok(cur, &d)?;
        let existing: Option<(i64, bool)> = c
            .query_row("SELECT id, folder FROM node WHERE parent=?1 AND fold=?2 AND trashed_at IS NULL AND missing_since IS NULL", params![cur, names::fold(&d)], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        cur = match existing {
            Some((id, true)) => id,
            Some((_, false)) => return Err(refuse(409, t("files.err.file_in_the_way", "A file named \"{name}\" is in the way of that folder.", &[("name", d.as_str().into())]))),
            None => {
                let dir = space.open_folder(c, cur)?;
                match rustix::fs::mkdirat(&dir, d.as_str(), Mode::from_raw_mode(0o750)) {
                    Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                    Err(e) => return Err(io_refusal(e.into(), "The folder")),
                }
                let st = rustix::fs::statat(&dir, d.as_str(), AtFlags::SYMLINK_NOFOLLOW)?;
                if FileType::from_raw_mode(st.st_mode) != FileType::Directory {
                    return Err(refuse(409, t("files.err.item_in_the_way", "\"{name}\" is in the way of that folder.", &[("name", d.as_str().into())])));
                }
                let id = space.insert_from_disk(c, &dir, cur, &d, Some(by))?;
                space.touch_folder(c, cur);
                id
            }
        };
    }
    Ok(cur)
}

pub fn rename(space: &Space, c: &Connection, id: i64, name: &str) -> Result<Node> {
    if id == ROOT {
        return Err(refuse(400, t("files.err.my_drive_can_t_be_renamed", "My Drive can't be renamed.", &[])));
    }
    let name = names::clean(name).map_err(|m| refuse(400, m))?;
    let n = space.node(c, id)?;
    if space.is_gone(c, id)? {
        return Err(refuse(409, t("files.err.restore_it_from_the_trash_first", "Restore it from the trash first.", &[])));
    }
    space.writable(c, id)?;
    if n.name == name {
        return Ok(n);
    }
    space.not_app_root(&n)?;
    let parent = n.parent.unwrap_or(ROOT);
    space.top_name_ok(parent, &name)?;
    let dir = space.open_folder(c, parent)?;
    if space.taken(c, &dir, parent, &name, Some(id))? {
        return Err(refuse(409, t("files.err.name_taken_here", "Something named \"{name}\" is already here.", &[("name", name.as_str().into())])));
    }
    rename_noreplace(&dir, &n.name, &dir, &name)?;
    c.execute("UPDATE node SET name=?2, fold=?3, mime=CASE WHEN folder=1 THEN NULL ELSE ?4 END WHERE id=?1", params![id, name, names::fold(&name), crate::space::mime_of(&name)])?;
    space.touch_folder(c, parent);
    space.node(c, id)
}

/// Star, colour, emoji: the index only.
pub fn mark(space: &Space, c: &Connection, id: i64, starred: Option<bool>, color: Option<Option<String>>, emoji: Option<Option<String>>) -> Result<Node> {
    space.node(c, id)?;
    if let Some(s) = starred {
        c.execute("UPDATE node SET starred=?2 WHERE id=?1", params![id, s])?;
    }
    if let Some(col) = color {
        let ok = col.as_deref().is_none_or(|v| matches!(v, "red" | "orange" | "yellow" | "green" | "teal" | "blue" | "iris" | "pink" | "grey"));
        if !ok {
            return Err(refuse(400, t("files.err.unknown_colour", "Unknown colour.", &[])));
        }
        c.execute("UPDATE node SET color=?2 WHERE id=?1", params![id, col])?;
    }
    if let Some(e) = emoji {
        if e.as_deref().is_some_and(|v| v.chars().count() > 8 || v.chars().any(|ch| ch.is_ascii_alphanumeric() || ch.is_control())) {
            return Err(refuse(400, t("files.err.pick_a_single_emoji", "Pick a single emoji.", &[])));
        }
        c.execute("UPDATE node SET emoji=?2 WHERE id=?1", params![id, e])?;
    }
    space.node(c, id)
}

pub fn opened(space: &Space, c: &Connection, id: i64) -> Result<()> {
    space.node(c, id)?;
    c.execute("UPDATE node SET opened_at=?2 WHERE id=?1", params![id, now_ms()])?;
    Ok(())
}

/// Moves items into a folder; a name already used there becomes "name (2)". Returns the moved
/// items (with their final names) and the folders that changed.
pub fn move_to(space: &Space, c: &Connection, ids: &[i64], to: i64) -> Result<(Vec<Node>, Vec<i64>)> {
    space.live_folder(c, to)?;
    space.writable(c, to)?;
    let to_dir = space.open_folder(c, to)?;
    let mut moved = vec![];
    let mut folders = vec![to];
    for &id in ids {
        if id == ROOT {
            return Err(refuse(400, t("files.err.my_drive_can_t_be_moved", "My Drive can't be moved.", &[])));
        }
        let n = space.node(c, id)?;
        if space.is_gone(c, id)? {
            return Err(refuse(409, t("files.err.item_in_trash", "\"{name}\" is in the trash.", &[("name", n.name.as_str().into())])));
        }
        space.writable(c, id)?;
        let from = n.parent.unwrap_or(ROOT);
        if from == to {
            moved.push(n);
            continue;
        }
        space.not_app_root(&n)?;
        space.top_name_ok(to, &n.name)?;
        if n.folder && space.is_within(c, to, id)? {
            return Err(refuse(400, t("files.err.cant_move_inside_itself", "\"{name}\" can't go inside itself.", &[("name", n.name.as_str().into())])));
        }
        let from_dir = space.open_folder(c, from)?;
        let name = space.free_name(c, &to_dir, to, &n.name, n.folder)?;
        rename_noreplace(&from_dir, &n.name, &to_dir, &name)?;
        c.execute("UPDATE node SET parent=?2, name=?3, fold=?4 WHERE id=?1", params![id, to, name, names::fold(&name)])?;
        space.touch_folder(c, from);
        folders.push(from);
        moved.push(space.node(c, id)?);
    }
    space.touch_folder(c, to);
    Ok((moved, folders))
}

/// Copies items into a folder (reflinks on Btrfs: instant, no extra space until changed).
pub fn copy_to(space: &Space, c: &Connection, ids: &[i64], to: i64, by: &str) -> Result<Vec<Node>> {
    space.live_folder(c, to)?;
    space.writable(c, to)?;
    let to_dir = space.open_folder(c, to)?;
    let mut out = vec![];
    for &id in ids {
        let n = space.node(c, id)?;
        if n.folder && space.is_within(c, to, id)? {
            return Err(refuse(400, t("files.err.cant_copy_inside_itself", "\"{name}\" can't be copied inside itself.", &[("name", n.name.as_str().into())])));
        }
        space.top_name_ok(to, &n.name)?;
        let (base, rel) = space.locate(c, id)?;
        let name = space.free_name(c, &to_dir, to, &n.name, n.folder)?;
        copy_tree(space.base(base), &rel, &to_dir, &name, 0)?;
        let new = space.insert_from_disk(c, &to_dir, to, &name, Some(by))?;
        if n.folder {
            crate::scan::reconcile_tree(space, c, new)?;
        }
        out.push(space.node(c, new)?);
    }
    space.touch_folder(c, to);
    Ok(out)
}

fn copy_tree(src_base: &OwnedFd, rel: &str, dst_dir: &OwnedFd, name: &str, depth: usize) -> Result<()> {
    if depth > 256 {
        return Err(refuse(400, t("files.err.folders_nest_too_deep_to_copy", "Folders nest too deep to copy.", &[])));
    }
    let src = open_beneath(src_base, rel, OFlags::RDONLY | OFlags::NOFOLLOW).map_err(|e| io_refusal(e, "That item"))?;
    let st = rustix::fs::fstat(&src)?;
    match FileType::from_raw_mode(st.st_mode) {
        FileType::Directory => {
            rustix::fs::mkdirat(dst_dir, name, Mode::from_raw_mode(0o750))?;
            let dst = open_beneath(dst_dir, name, OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW)?;
            let mut d = rustix::fs::Dir::read_from(&src)?;
            while let Some(e) = d.next() {
                let e = e?;
                let Ok(child) = e.file_name().to_str() else { continue };
                if child == "." || child == ".." || names::hidden(child) {
                    continue;
                }
                let s = rustix::fs::statat(&src, child, AtFlags::SYMLINK_NOFOLLOW)?;
                let ft = FileType::from_raw_mode(s.st_mode);
                if ft != FileType::RegularFile && ft != FileType::Directory {
                    continue; // symlinks and devices are never copied
                }
                let child_rel = if rel.is_empty() { child.to_string() } else { format!("{rel}/{child}") };
                copy_tree(src_base, &child_rel, &dst, child, depth + 1)?;
            }
        }
        FileType::RegularFile => {
            let out = rustix::fs::openat(dst_dir, name, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW, Mode::from_raw_mode(0o640))?;
            if rustix::fs::ioctl_ficlone(&out, &src).is_err() {
                let mut r = std::fs::File::from(src);
                let mut w = std::fs::File::from(out);
                let mut buf = vec![0u8; 1 << 20];
                loop {
                    let n = r.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    w.write_all(&buf[..n])?;
                }
                keep_mtime(&w, &st)?;
                return Ok(());
            }
            keep_mtime(&out, &st)?;
        }
        _ => {}
    }
    Ok(())
}

fn keep_mtime<F: std::os::fd::AsFd>(fd: F, st: &rustix::fs::Stat) -> Result<()> {
    let t = rustix::fs::Timestamps {
        last_access: rustix::fs::Timespec { tv_sec: st.st_atime as _, tv_nsec: st.st_atime_nsec as _ },
        last_modification: rustix::fs::Timespec { tv_sec: st.st_mtime as _, tv_nsec: st.st_mtime_nsec as _ },
    };
    rustix::fs::futimens(fd, &t)?;
    Ok(())
}

/// Moves items to the trash: one rename each into `.files/trash/<id>`. Returns the folders changed.
pub fn trash(space: &Space, c: &Connection, ids: &[i64]) -> Result<Vec<i64>> {
    let mut folders = vec![];
    for &id in ids {
        if id == ROOT {
            return Err(refuse(400, t("files.err.my_drive_can_t_go_to_the_trash", "My Drive can't go to the trash.", &[])));
        }
        let n = space.node(c, id)?;
        if space.is_gone(c, id)? {
            continue;
        }
        space.writable(c, id)?;
        space.not_app_root(&n)?;
        let parent = n.parent.unwrap_or(ROOT);
        let dir = space.open_folder(c, parent)?;
        rename_noreplace(&dir, &n.name, space.base(Base::Trash), &id.to_string())?;
        c.execute("UPDATE node SET trashed_at=?2, trashed_from=?3 WHERE id=?1", params![id, now_ms(), parent])?;
        set_gone(c, id, true)?;
        space.touch_folder(c, parent);
        folders.push(parent);
    }
    Ok(folders)
}

fn set_gone(c: &Connection, id: i64, gone: bool) -> Result<()> {
    c.execute(
        "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id) UPDATE node SET gone=?2 WHERE id IN (SELECT id FROM sub)",
        params![id, gone],
    )?;
    Ok(())
}

/// Puts trashed items back where they were (or in My Drive when that folder is gone), keeping
/// both names when the place is taken. Returns the restored items and the folders changed.
pub fn restore(space: &Space, c: &Connection, ids: &[i64]) -> Result<(Vec<Node>, Vec<i64>)> {
    let mut out = vec![];
    let mut folders = vec![];
    for &id in ids {
        let (trashed, from): (Option<i64>, Option<i64>) =
            c.query_row("SELECT trashed_at, trashed_from FROM node WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(crate::space::not_found)?;
        if trashed.is_none() {
            continue;
        }
        let n = space.node(c, id)?;
        // never back into a folder Files only reads (a read-only app folder), nor as a name kept at the top
        let to = from.filter(|f| space.live_folder(c, *f).is_ok() && space.writable(c, *f).is_ok()).unwrap_or(ROOT);
        space.top_name_ok(to, &n.name)?;
        let dir = space.open_folder(c, to)?;
        let name = space.free_name(c, &dir, to, &n.name, n.folder)?;
        rename_noreplace(space.base(Base::Trash), &id.to_string(), &dir, &name)?;
        c.execute("UPDATE node SET trashed_at=NULL, trashed_from=NULL, parent=?2, name=?3, fold=?4 WHERE id=?1", params![id, to, name, names::fold(&name)])?;
        set_gone(c, id, false)?;
        space.touch_folder(c, to);
        folders.push(to);
        out.push(space.node(c, id)?);
    }
    Ok((out, folders))
}

/// Deletes a trashed item for good, files and all.
pub fn purge(space: &Space, c: &Connection, id: i64) -> Result<()> {
    let trashed: Option<i64> = c.query_row("SELECT trashed_at FROM node WHERE id=?1", [id], |r| r.get(0)).optional()?.ok_or_else(crate::space::not_found)?;
    if trashed.is_none() {
        return Err(refuse(409, t("files.err.only_items_in_the_trash_can_be_deleted", "Only items in the trash can be deleted for good.", &[])));
    }
    let name = std::ffi::CString::new(id.to_string())?;
    remove_tree(space.base(Base::Trash), &name, 0)?;
    drop_subtree(c, id)?;
    Ok(())
}

/// Empties the trash, or only what was trashed before `before` (auto-empty). Returns how many.
pub fn empty_trash(space: &Space, c: &Connection, before: Option<i64>) -> Result<usize> {
    let ids: Vec<i64> = {
        let mut q = c.prepare("SELECT id FROM node WHERE trashed_at IS NOT NULL AND trashed_at < ?1")?;
        q.query_map([before.unwrap_or(i64::MAX)], |r| r.get(0))?.filter_map(Result::ok).collect()
    };
    for id in &ids {
        purge(space, c, *id)?;
    }
    Ok(ids.len())
}

/// Removes `name` beneath `dir` and everything inside it, never following a symlink.
pub fn remove_tree(dir: &OwnedFd, name: &std::ffi::CStr, depth: usize) -> Result<()> {
    let st = match rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(s) => s,
        Err(rustix::io::Errno::NOENT) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if FileType::from_raw_mode(st.st_mode) == FileType::Directory && depth < 512 {
        let sub = rustix::fs::openat2(dir, name, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty(), rustix::fs::ResolveFlags::BENEATH)?;
        let mut d = rustix::fs::Dir::read_from(&sub)?;
        let mut children: Vec<std::ffi::CString> = vec![];
        while let Some(e) = d.next() {
            let e = e?;
            let n = e.file_name();
            if n.to_bytes() != b"." && n.to_bytes() != b".." {
                children.push(n.to_owned());
            }
        }
        for ch in children {
            remove_tree(&sub, &ch, depth + 1)?;
        }
        rustix::fs::unlinkat(dir, name, AtFlags::REMOVEDIR)?;
    } else {
        rustix::fs::unlinkat(dir, name, AtFlags::empty())?;
    }
    Ok(())
}

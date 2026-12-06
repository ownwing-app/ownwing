//! The sync planner: a pure function from three views of the drive to the actions that bring them
//! together.
//!
//! - **remote**: what Files has now (the mirror in `db`, the folders left out already taken away);
//! - **synced**: what the local side was last made to match (the base);
//! - **local**: what is on this computer now (a scan; a placeholder's size and time are ours, never edits).
//!
//! The rules, per item (by Files' id, through the base):
//!
//! | server | here | action |
//! |---|---|---|
//! | new | nothing at that path | create it here (a placeholder, or the file) |
//! | new | the same folder, or the same file (size, time) | adopt it |
//! | new | something else at that path | conflict: ours becomes a copy named with the device |
//! | changed | unchanged | update it here |
//! | unchanged | changed | upload the change |
//! | changed | changed | conflict: ours becomes the copy, theirs comes down |
//! | renamed or moved | — | move it here (what's inside comes along) |
//! | gone | unchanged | delete it here |
//! | gone | changed, or a folder with something new inside | keep it: it goes up again as new |
//! | unchanged | deleted | to the server's trash (a folder: only when nothing inside changed there) |
//! | changed | deleted | the server's copy comes back |
//! | — | new, not in the base | a new folder, or an upload |
//!
//! A rename here is a delete and a new item (Windows' and the Mac's own callbacks name renames: the
//! apps call `Engine::moved_here` for those, which keeps the item).
use std::collections::{HashMap, HashSet};

use crate::db::Synced;
use crate::files::Node;

/// A remote item with its path from My Drive.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteItem {
    pub node: Node,
    pub path: String,
}

/// A local item, as the platform sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalEntry {
    /// relative to the sync root, `/`-separated
    pub path: String,
    pub folder: bool,
    pub size: i64,
    pub mtime: i64,
    /// its content isn't on this computer (a Cloud Files placeholder): never a local edit
    pub placeholder: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// new on the server: a folder, a file or its placeholder
    CreateLocal { node: Node, path: String },
    /// already the same on both sides: recorded as synced
    Adopt { node: Node, path: String },
    /// changed on the server, not here
    UpdateLocal { node: Node, path: String },
    /// renamed or moved on the server (the path is before any update of the same item)
    MoveLocal { id: i64, from: String, to: String },
    /// gone from the server (or left out), unchanged here
    DeleteLocal { id: i64, path: String, folder: bool },
    /// gone from the server but changed here: forget the base; the local item goes up as new
    Forget { id: i64 },
    /// a new folder here
    CreateRemoteFolder { path: String },
    /// a new file here
    UploadNew { path: String },
    /// changed here, not on the server
    UploadChange { id: i64, path: String },
    /// deleted here, unchanged on the server
    TrashRemote { id: i64, path: String },
    /// changed on both sides (or one name made on both): the local item at `here` is renamed to
    /// `copy` and uploaded as new, then the server's `node` comes down at `path`
    Conflict { node: Node, path: String, here: String, copy: String },
}

/// The name of a conflicting copy: `template` with `{name}` (the name without its extension) and
/// `{device}`, then the extension: "Report (Alex's MacBook).pdf".
pub fn conflict_name(name: &str, device: &str, template: &str) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    format!("{}{ext}", template.replace("{name}", stem).replace("{device}", device))
}

/// Paths compare without case: Files keeps one name per folder ignoring case, and so do the Mac's
/// and Windows' file systems.
fn key(path: &str) -> String {
    path.to_lowercase()
}

fn parent_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

fn under(path: &str, folder: &str) -> bool {
    path.len() > folder.len() && path.starts_with(folder) && path.as_bytes()[folder.len()] == b'/'
}

fn with_parent(path: &str, copy_name: &str) -> String {
    match parent_of(path) {
        "" => copy_name.to_string(),
        p => format!("{p}/{copy_name}"),
    }
}

/// Close enough to be the same file (FAT and some copies round times to 2 s).
fn same_file(l: &LocalEntry, n: &Node) -> bool {
    !l.folder && !n.folder && l.size == n.size && (l.mtime - n.mtime).abs() <= 2000
}

/// Brings remote, synced and local together. `ignored`: local paths left alone (the folders left
/// out, and what's under them). `device` and `template` name conflicting copies.
pub fn plan(remote: &[RemoteItem], synced: &[Synced], local: &[LocalEntry], ignored: &[String], device: &str, template: &str) -> Vec<Action> {
    let mut out = vec![];
    let local_at: HashMap<String, &LocalEntry> = local.iter().map(|l| (key(&l.path), l)).collect();
    let synced_of: HashMap<i64, &Synced> = synced.iter().map(|s| (s.id, s)).collect();
    let remote_ids: HashSet<i64> = remote.iter().map(|r| r.node.id).collect();
    // paths whose local item is accounted for
    let mut claimed: HashSet<String> = HashSet::new();
    // (from, to): folders moved on the server; what's inside moves with them
    let mut moves: Vec<(String, String)> = vec![];
    let mut taken_names: HashSet<String> = local.iter().map(|l| key(&l.path)).collect();
    let mut copy_for = |path: &str| -> String {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut n = 1;
        loop {
            let t = if n == 1 { device.to_string() } else { format!("{device} {n}") };
            let candidate = with_parent(path, &conflict_name(name, &t, template));
            if taken_names.insert(key(&candidate)) {
                return candidate;
            }
            n += 1;
        }
    };

    let mut remote_sorted: Vec<&RemoteItem> = remote.iter().collect();
    remote_sorted.sort_by(|a, b| a.path.cmp(&b.path));
    // a server folder deleted here: trashed only when nothing under it changed there
    let changed_under = |folder: &str| {
        remote.iter().any(|r| under(&r.path, folder) && synced_of.get(&r.node.id).is_none_or(|s| s.ver != r.node.ver && !r.node.folder))
    };
    let mut trashed: Vec<String> = vec![];

    for r in &remote_sorted {
        if trashed.iter().any(|t| under(&r.path, t)) {
            continue;
        }
        match synced_of.get(&r.node.id) {
            Some(s) => {
                // where the base path is after the moves of the folders above it
                let effective = moves.iter().filter(|(f, _)| under(&s.path, f)).max_by_key(|(f, _)| f.len()).map(|(f, t)| format!("{t}{}", &s.path[f.len()..])).unwrap_or_else(|| s.path.clone());
                let Some(l) = local_at.get(&key(&s.path)) else {
                    // deleted here
                    if s.folder {
                        if changed_under(&r.path) {
                            out.push(Action::CreateLocal { node: r.node.clone(), path: r.path.clone() });
                        } else {
                            out.push(Action::TrashRemote { id: r.node.id, path: s.path.clone() });
                            trashed.push(r.path.clone());
                        }
                    } else if r.node.ver != s.ver {
                        out.push(Action::CreateLocal { node: r.node.clone(), path: r.path.clone() });
                    } else {
                        out.push(Action::TrashRemote { id: r.node.id, path: s.path.clone() });
                    }
                    continue;
                };
                claimed.insert(key(&s.path));
                if effective != r.path {
                    out.push(Action::MoveLocal { id: r.node.id, from: effective.clone(), to: r.path.clone() });
                    if s.folder {
                        moves.push((s.path.clone(), r.path.clone()));
                    }
                }
                if !s.folder && !r.node.folder {
                    let local_changed = !l.placeholder && (l.size != s.local_size || l.mtime != s.local_mtime);
                    let remote_changed = r.node.ver != s.ver;
                    match (local_changed, remote_changed) {
                        (true, true) => out.push(Action::Conflict { node: r.node.clone(), path: r.path.clone(), here: r.path.clone(), copy: copy_for(&r.path) }),
                        (false, true) => out.push(Action::UpdateLocal { node: r.node.clone(), path: r.path.clone() }),
                        (true, false) => out.push(Action::UploadChange { id: r.node.id, path: r.path.clone() }),
                        (false, false) => {}
                    }
                }
            }
            None => {
                claimed.insert(key(&r.path));
                match local_at.get(&key(&r.path)) {
                    // a local item still tied to another synced id is that one's (handled below)
                    Some(l) if !synced.iter().any(|s| key(&s.path) == key(&r.path) && remote_ids.contains(&s.id)) => {
                        if (l.folder && r.node.folder) || same_file(l, &r.node) {
                            out.push(Action::Adopt { node: r.node.clone(), path: r.path.clone() });
                        } else if !l.folder && !r.node.folder {
                            out.push(Action::Conflict { node: r.node.clone(), path: r.path.clone(), here: l.path.clone(), copy: copy_for(&l.path) });
                        } else {
                            // a file and a folder with one name: the local one steps aside
                            out.push(Action::Conflict { node: r.node.clone(), path: r.path.clone(), here: l.path.clone(), copy: copy_for(&l.path) });
                        }
                    }
                    _ => out.push(Action::CreateLocal { node: r.node.clone(), path: r.path.clone() }),
                }
            }
        }
    }

    // gone from the server
    let mut deleted: Vec<String> = vec![];
    let mut gone: Vec<&Synced> = synced.iter().filter(|s| !remote_ids.contains(&s.id)).collect();
    gone.sort_by(|a, b| a.path.cmp(&b.path));
    for s in gone {
        if deleted.iter().any(|d| under(&s.path, d)) || trashed.iter().any(|t| under(&s.path, t)) {
            continue;
        }
        let Some(l) = local_at.get(&key(&s.path)) else {
            out.push(Action::Forget { id: s.id });
            continue;
        };
        if s.folder {
            // something new or changed inside stays, and the folder with it
            let dirty = local.iter().filter(|x| under(&x.path, &s.path)).any(|x| match synced.iter().find(|y| y.path == x.path) {
                None => true,
                Some(y) => !x.folder && !x.placeholder && (x.size != y.local_size || x.mtime != y.local_mtime),
            });
            if dirty {
                out.push(Action::Forget { id: s.id });
                continue;
            }
            out.push(Action::DeleteLocal { id: s.id, path: s.path.clone(), folder: true });
            claimed.insert(key(&s.path));
            for x in local.iter().filter(|x| under(&x.path, &s.path)) {
                claimed.insert(key(&x.path));
            }
            deleted.push(s.path.clone());
        } else if !l.placeholder && (l.size != s.local_size || l.mtime != s.local_mtime) {
            out.push(Action::Forget { id: s.id });
        } else {
            out.push(Action::DeleteLocal { id: s.id, path: s.path.clone(), folder: false });
            claimed.insert(key(&s.path));
        }
    }

    // new here
    let mut fresh: Vec<&LocalEntry> = local.iter().filter(|l| !claimed.contains(&key(&l.path))).collect();
    fresh.sort_by(|a, b| a.path.cmp(&b.path));
    for l in fresh {
        if ignored.iter().any(|i| l.path == *i || under(&l.path, i)) || l.placeholder {
            continue;
        }
        // still tied to a synced item the loops above kept (a move's old place is handled there)
        if synced.iter().any(|s| key(&s.path) == key(&l.path) && remote_ids.contains(&s.id)) {
            continue;
        }
        out.push(if l.folder { Action::CreateRemoteFolder { path: l.path.clone() } } else { Action::UploadNew { path: l.path.clone() } });
    }
    out
}

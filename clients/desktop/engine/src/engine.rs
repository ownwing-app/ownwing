//! The engine: keeps the remote mirror fresh, plans, and carries out the plan on a `LocalSide`
//! (Windows' placeholders, a plain folder), or answers a File Provider item by item (the Mac).
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::db::{Db, Synced};
use crate::files::{Files, NewUpload, Node, ROOT};
use crate::planner::{self, Action, LocalEntry, RemoteItem};
use crate::{Error, Result};

pub trait ReadSeekSend: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeekSend for T {}

/// Writes a file's content (the engine downloads into it); how many bytes.
pub type Fill<'a> = &'a mut dyn FnMut(&mut dyn Write) -> Result<u64>;

/// The computer's side of the sync, as each platform has it.
pub trait LocalSide: Send + Sync {
    /// Everything under the sync root (paths `/`-separated, relative), the platform's own files left out.
    fn scan(&self) -> Result<Vec<LocalEntry>>;
    /// Whether a file's content comes down now: a plain folder, always; Cloud Files, only when it
    /// is kept on this device (pinned) or already was there.
    fn wants_content(&self, path: &str) -> bool;
    fn create_folder(&self, path: &str, node: &Node) -> Result<()>;
    /// Writes the file (`fill` given) or its placeholder (None), with the node's time; returns its
    /// local (mtime, size) as they are now.
    fn put_file(&self, path: &str, node: &Node, fill: Option<Fill>) -> Result<(i64, i64)>;
    fn remove(&self, path: &str, folder: bool) -> Result<()>;
    fn rename(&self, from: &str, to: &str) -> Result<()>;
    /// The file to upload, its size and time.
    fn open(&self, path: &str) -> Result<(Box<dyn ReadSeekSend>, u64, i64)>;
    /// The item matches `node` now (uploaded or adopted): the platform marks it in sync; its
    /// local (mtime, size).
    fn mark_synced(&self, path: &str, node: &Node) -> Result<(i64, i64)>;
}

/// What a sync pass did.
#[derive(Default, Debug, Clone, serde::Serialize)]
pub struct Report {
    pub downloaded: usize,
    pub placeholders: usize,
    pub uploaded: usize,
    pub deleted_here: usize,
    pub trashed: usize,
    pub moved: usize,
    pub conflicts: usize,
    /// (path, message)
    pub errors: Vec<(String, String)>,
    pub paused: bool,
}

pub struct Engine {
    pub files: Files,
    pub db: Db,
    device: String,
    /// the conflicting copy's name, `{name}` and `{device}` (the app's own words, translated)
    template: String,
    /// folders the change stream named since the last refresh
    dirty: Mutex<HashSet<i64>>,
    /// list everything (with ETags) on the next refresh
    full: AtomicBool,
}

fn parent_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    }
}

impl Engine {
    pub fn new(files: Files, db: Db, device: &str, template: &str) -> Self {
        Engine { files, db, device: device.into(), template: template.into(), dirty: Mutex::new(HashSet::new()), full: AtomicBool::new(true) }
    }

    // --- settings ---

    pub fn paused(&self) -> bool {
        self.db.paused().unwrap_or(false)
    }

    pub fn pause(&self) -> Result<()> {
        self.db.set_paused(true)
    }

    pub fn resume(&self) -> Result<()> {
        self.full.store(true, Ordering::SeqCst);
        self.db.set_paused(false)
    }

    /// The folders left out (selective sync). Their local copies go at the next pass, unless
    /// something in them changed here.
    pub fn set_excluded(&self, ids: &[i64]) -> Result<()> {
        self.full.store(true, Ordering::SeqCst);
        self.db.set_excluded(ids)
    }

    // --- the remote mirror ---

    /// The change stream named these folders (Files' `changed` event).
    pub fn note_changed(&self, folders: &[i64]) {
        self.dirty.lock().unwrap().extend(folders.iter().copied().filter(|f| *f != 0));
    }

    /// One folder, now (the File Provider opening it): its children as Files has them, recorded.
    /// Items gone from it leave the mirror (with what was under them).
    pub fn refresh_folder(&self, id: i64) -> Result<Vec<Node>> {
        let Some(l) = self.files.children(id, None)? else { return self.db.remote_children(id) };
        let now: HashSet<i64> = l.items.iter().map(|n| n.id).collect();
        for old in self.db.remote_children(id)? {
            if !now.contains(&old.id) {
                self.db.remove_remote(old.id)?;
            }
        }
        if id == ROOT {
            let mut root = l.folder.clone();
            root.parent = None;
            root.name = String::new();
            self.db.put_remote(&root)?;
        }
        for n in &l.items {
            self.db.put_remote(n)?;
        }
        self.db.set_etag(id, l.etag.as_deref())?;
        let excluded: HashSet<i64> = self.db.excluded()?.into_iter().collect();
        Ok(l.items.into_iter().filter(|n| !excluded.contains(&n.id)).collect())
    }

    /// Everything again at the next refresh (after a reconnect: events may have been missed).
    pub fn note_all(&self) {
        self.full.store(true, Ordering::SeqCst);
    }

    /// Brings the mirror up to date: every folder on a full pass (a 304 for those unchanged), else
    /// those the change stream named (listed without their ETag: the stream is the authority), and any
    /// folder new or changed on the way. Returns how many items changed.
    pub fn refresh_remote(&self) -> Result<usize> {
        let full = self.full.swap(false, Ordering::SeqCst);
        let named: HashSet<i64> = std::mem::take(&mut *self.dirty.lock().unwrap());
        let excluded: HashSet<i64> = self.db.excluded()?.into_iter().collect();
        let mut queue: Vec<i64> = if full { vec![ROOT] } else { named.iter().copied().collect() };
        let mut seen = HashSet::new();
        let mut changed = 0;
        // (id, the folder it was missing from): taken out at the end unless it turned up elsewhere
        let mut missing: Vec<(i64, i64)> = vec![];
        while let Some(f) = queue.pop() {
            if !seen.insert(f) {
                continue;
            }
            if f != ROOT && (excluded.contains(&f) || self.db.remote(f)?.is_none()) {
                continue;
            }
            let etag = if named.contains(&f) { None } else { self.db.etag(f)? };
            let listing = match self.files.children(f, etag.as_deref()) {
                Ok(l) => l,
                Err(Error::Http { status: 404, .. }) if f != ROOT => {
                    changed += self.db.remove_remote(f)?.len();
                    continue;
                }
                Err(e) => {
                    // listed again next time
                    self.dirty.lock().unwrap().insert(f);
                    return Err(e);
                }
            };
            match listing {
                None => {
                    if full {
                        queue.extend(self.db.remote_children(f)?.into_iter().filter(|n| n.folder).map(|n| n.id));
                    }
                }
                Some(l) => {
                    if f == ROOT {
                        let mut root = l.folder.clone();
                        root.parent = None;
                        root.name = String::new();
                        self.db.put_remote(&root)?;
                    }
                    let now: HashSet<i64> = l.items.iter().map(|n| n.id).collect();
                    for old in self.db.remote_children(f)? {
                        if !now.contains(&old.id) {
                            missing.push((old.id, f));
                        }
                    }
                    for n in &l.items {
                        let fresh = self.db.put_remote(n)?;
                        changed += usize::from(fresh);
                        if n.folder && (full || fresh || !self.db.listed(n.id)?) {
                            queue.push(n.id);
                        }
                    }
                    self.db.set_etag(f, l.etag.as_deref())?;
                }
            }
        }
        for (id, from) in missing {
            if self.db.remote(id)?.is_some_and(|n| n.parent == Some(from)) {
                changed += self.db.remove_remote(id)?.len();
            }
        }
        Ok(changed)
    }

    /// The mirror with paths, the folders left out (and what's under them) taken away.
    pub fn remote_items(&self) -> Result<Vec<RemoteItem>> {
        let all = self.db.remote_all()?;
        let by_id: HashMap<i64, &Node> = all.iter().map(|n| (n.id, n)).collect();
        let excluded: HashSet<i64> = self.db.excluded()?.into_iter().collect();
        let mut out = vec![];
        'items: for n in &all {
            if n.id == ROOT {
                continue;
            }
            let mut parts = vec![n.name.as_str()];
            let mut at = n;
            loop {
                if excluded.contains(&at.id) {
                    continue 'items;
                }
                match at.parent {
                    Some(ROOT) => break,
                    Some(p) => match by_id.get(&p) {
                        Some(parent) => {
                            parts.push(parent.name.as_str());
                            at = parent;
                        }
                        None => continue 'items,
                    },
                    None => continue 'items,
                }
            }
            parts.reverse();
            out.push(RemoteItem { node: n.clone(), path: parts.join("/") });
        }
        Ok(out)
    }

    /// The local paths of the folders left out.
    pub fn ignored_paths(&self) -> Result<Vec<String>> {
        let mut out = vec![];
        for id in self.db.excluded()? {
            if let Some(p) = self.db.remote_path(id)? {
                out.push(p);
            }
        }
        Ok(out)
    }

    // --- a pass ---

    /// Refresh, scan, plan, act. Nothing while paused. Each action's failure is reported and the
    /// others go on; the next pass tries again.
    pub fn sync_once(&self, local: &dyn LocalSide) -> Result<Report> {
        let mut report = Report::default();
        if self.paused() {
            report.paused = true;
            return Ok(report);
        }
        self.refresh_remote()?;
        let actions = planner::plan(&self.remote_items()?, &self.db.synced_all()?, &local.scan()?, &self.ignored_paths()?, &self.device, &self.template);
        for a in &actions {
            if self.paused() {
                report.paused = true;
                break;
            }
            if let Err(e) = self.execute(a, local, &mut report) {
                if matches!(e, Error::SignedOut) {
                    return Err(e);
                }
                report.errors.push((action_path(a), e.to_string()));
            }
        }
        Ok(report)
    }

    fn parent_id(&self, path: &str) -> Result<i64> {
        let (parent, _) = parent_path(path);
        if parent.is_empty() {
            return Ok(ROOT);
        }
        self.db.synced_at(parent)?.filter(|s| s.folder).map(|s| s.id).ok_or_else(|| Error::Protocol(format!("{parent} isn't on the server yet")))
    }

    fn record(&self, node: &Node, path: &str, local: (i64, i64)) -> Result<()> {
        self.db.put_remote(node)?;
        self.db.put_synced(&Synced { id: node.id, path: path.into(), folder: node.folder, ver: node.ver.clone(), size: node.size, local_mtime: local.0, local_size: local.1 })
    }

    fn bring_down(&self, node: &Node, path: &str, local: &dyn LocalSide, report: &mut Report) -> Result<()> {
        if node.folder {
            local.create_folder(path, node)?;
            return self.record(node, path, (0, 0));
        }
        let got = if local.wants_content(path) {
            report.downloaded += 1;
            let id = node.id;
            local.put_file(path, node, Some(&mut |w: &mut dyn Write| self.files.download(id, 0, None, w)))?
        } else {
            report.placeholders += 1;
            local.put_file(path, node, None)?
        };
        self.record(node, path, got)
    }

    /// Uploads the local file at `path` as a new file in its folder; a name the server changed
    /// (taken there) is followed here.
    fn upload_new(&self, path: &str, local: &dyn LocalSide, report: &mut Report) -> Result<Node> {
        let parent = self.parent_id(path)?;
        let (_, name) = parent_path(path);
        let (mut src, size, mtime) = local.open(path)?;
        let resume = self.db.upload_id(path)?;
        let u = NewUpload { parent, name, size, mtime: Some(mtime), replace: false };
        let node = self.files.upload(&u, &mut src, resume.as_deref(), &mut |id| { let _ = self.db.set_upload(path, Some(id)); }, &mut |_| {})?;
        drop(src);
        self.db.set_upload(path, None)?;
        report.uploaded += 1;
        let path = if node.name != name {
            let (p, _) = parent_path(path);
            let to = if p.is_empty() { node.name.clone() } else { format!("{p}/{}", node.name) };
            local.rename(path, &to)?;
            to
        } else {
            path.to_string()
        };
        let got = local.mark_synced(&path, &node)?;
        self.record(&node, &path, got)?;
        Ok(node)
    }

    pub fn execute(&self, a: &Action, local: &dyn LocalSide, report: &mut Report) -> Result<()> {
        match a {
            Action::CreateLocal { node, path } | Action::UpdateLocal { node, path } => self.bring_down(node, path, local, report),
            Action::Adopt { node, path } => {
                let got = if node.folder { (0, 0) } else { local.mark_synced(path, node)? };
                self.record(node, path, got)
            }
            Action::MoveLocal { from, to, .. } => {
                local.rename(from, to)?;
                self.db.move_synced(from, to)?;
                report.moved += 1;
                Ok(())
            }
            Action::DeleteLocal { id, path, folder } => {
                local.remove(path, *folder)?;
                self.db.remove_synced(*id)?;
                report.deleted_here += 1;
                Ok(())
            }
            Action::Forget { id } => self.db.remove_synced(*id),
            Action::CreateRemoteFolder { path } => {
                let parent = self.parent_id(path)?;
                let (_, name) = parent_path(path);
                let node = match self.files.mkdir(parent, name) {
                    Ok(n) => n,
                    // made there meanwhile: the same folder
                    Err(Error::Http { status: 409, .. }) => self.files.children(parent, None)?.and_then(|l| l.items.into_iter().find(|n| n.folder && n.name.eq_ignore_ascii_case(name))).ok_or_else(|| Error::Protocol("409 without the folder".into()))?,
                    Err(e) => return Err(e),
                };
                self.record(&node, path, (0, 0))
            }
            Action::UploadNew { path } => self.upload_new(path, local, report).map(|_| ()),
            Action::UploadChange { id, path } => {
                let base = self.db.synced(*id)?.ok_or_else(|| Error::Protocol("no base".into()))?;
                let now = self.files.node(*id)?;
                if now.ver != base.ver {
                    // it changed there after all: both are kept
                    let copy = planner::conflict_name(&now.name, &self.device, &self.template);
                    return self.execute(&Action::Conflict { node: now, path: path.clone(), here: path.clone(), copy: sibling(path, &copy) }, local, report);
                }
                let (_, name) = parent_path(path);
                let (mut src, size, mtime) = local.open(path)?;
                let u = NewUpload { parent: now.parent.unwrap_or(ROOT), name, size, mtime: Some(mtime), replace: true };
                let resume = self.db.upload_id(path)?;
                let node = self.files.upload(&u, &mut src, resume.as_deref(), &mut |uid| { let _ = self.db.set_upload(path, Some(uid)); }, &mut |_| {})?;
                drop(src);
                self.db.set_upload(path, None)?;
                report.uploaded += 1;
                // the old one went to the trash: the new file has its own id
                self.db.remove_synced(*id)?;
                if node.id != *id {
                    self.db.remove_remote(*id)?;
                }
                let got = local.mark_synced(path, &node)?;
                self.record(&node, path, got)
            }
            Action::TrashRemote { id, .. } => {
                match self.files.trash(*id) {
                    Ok(()) | Err(Error::Http { status: 404, .. }) => {}
                    Err(e) => return Err(e),
                }
                self.db.remove_remote(*id)?;
                self.db.remove_synced(*id)?;
                report.trashed += 1;
                Ok(())
            }
            Action::Conflict { node, path, here, copy } => {
                report.conflicts += 1;
                local.rename(here, copy)?;
                self.db.remove_synced(node.id)?;
                self.upload_new(copy, local, report)?;
                self.bring_down(node, path, local, report)
            }
        }
    }

    // --- item by item (the File Provider, Cloud Files' callbacks) ---

    /// A file's bytes from Files (hydration: all of it, or a range).
    pub fn download(&self, id: i64, offset: u64, len: Option<u64>, out: &mut dyn Write) -> Result<u64> {
        self.files.download(id, offset, len, out)
    }

    /// A new item made here (the File Provider's `createItem`): a folder, or a file uploaded from
    /// `src`. A name taken there comes back changed.
    pub fn create_item(&self, parent: i64, name: &str, src: Option<(&mut dyn crate::files::ReadSeek, u64, i64)>) -> Result<Node> {
        let node = match src {
            None => self.files.mkdir(parent, name)?,
            Some((r, size, mtime)) => self.files.upload(&NewUpload { parent, name, size, mtime: Some(mtime), replace: false }, r, None, &mut |_| {}, &mut |_| {})?,
        };
        self.db.put_remote(&node)?;
        Ok(node)
    }

    /// An item changed here (the File Provider's `modifyItem`): renamed, moved, and/or new content
    /// from `src`. `base_ver`: the version the change was made on; when the server has another, the
    /// new content is kept as a conflicting copy beside it and the server's item stays.
    pub fn modify_item(&self, id: i64, base_ver: &str, name: Option<&str>, parent: Option<i64>, src: Option<(&mut dyn crate::files::ReadSeek, u64, i64)>) -> Result<Node> {
        let mut node = self.files.node(id)?;
        if let Some(p) = parent.filter(|p| Some(*p) != node.parent) {
            node = self.files.move_to(id, p)?;
        }
        if let Some(n) = name.filter(|n| *n != node.name) {
            node = self.files.rename(id, n)?;
        }
        if let Some((r, size, mtime)) = src {
            let parent = node.parent.unwrap_or(ROOT);
            if node.ver != base_ver {
                let copy = planner::conflict_name(&node.name, &self.device, &self.template);
                let c = self.files.upload(&NewUpload { parent, name: &copy, size, mtime: Some(mtime), replace: false }, r, None, &mut |_| {}, &mut |_| {})?;
                self.db.put_remote(&c)?;
            } else {
                let fresh = self.files.upload(&NewUpload { parent, name: &node.name, size, mtime: Some(mtime), replace: true }, r, None, &mut |_| {}, &mut |_| {})?;
                if fresh.id != id {
                    self.db.remove_remote(id)?;
                }
                node = fresh;
            }
        }
        self.db.put_remote(&node)?;
        Ok(node)
    }

    /// Deleted here (the File Provider's `deleteItem`): to Files' trash, unless it changed there
    /// since `base_ver` (then it stays, and comes back here).
    pub fn delete_item(&self, id: i64, base_ver: Option<&str>) -> Result<bool> {
        let node = match self.files.node(id) {
            Ok(n) => n,
            Err(Error::Http { status: 404, .. }) => {
                self.db.remove_remote(id)?;
                return Ok(true);
            }
            Err(e) => return Err(e),
        };
        if !node.folder && base_ver.is_some_and(|v| v != node.ver) {
            return Ok(false);
        }
        self.files.trash(id)?;
        self.db.remove_remote(id)?;
        Ok(true)
    }
}

fn sibling(path: &str, name: &str) -> String {
    match parent_path(path).0 {
        "" => name.to_string(),
        p => format!("{p}/{name}"),
    }
}

fn action_path(a: &Action) -> String {
    match a {
        Action::CreateLocal { path, .. }
        | Action::Adopt { path, .. }
        | Action::UpdateLocal { path, .. }
        | Action::DeleteLocal { path, .. }
        | Action::CreateRemoteFolder { path }
        | Action::UploadNew { path }
        | Action::UploadChange { path, .. }
        | Action::TrashRemote { path, .. }
        | Action::Conflict { path, .. } => path.clone(),
        Action::MoveLocal { to, .. } => to.clone(),
        Action::Forget { id } => id.to_string(),
    }
}

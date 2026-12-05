//! A plain folder as the local side: every file downloaded (no placeholders). The tests' side, and a
//! fallback for a system without Cloud Files or a File Provider.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use crate::Result;
use crate::engine::{Fill, LocalSide, ReadSeekSend};
use crate::files::Node;
use crate::planner::LocalEntry;

/// Names a sync never sends: the systems' own files, and ours.
pub fn skipped(name: &str) -> bool {
    name.starts_with(".ownwing") || name.starts_with("~$") || matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini" | "Icon\r") || name.ends_with(".tmp")
}

pub struct FolderMirror {
    pub root: PathBuf,
}

fn mtime_ms(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl FolderMirror {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FolderMirror { root: root.into() }
    }

    fn at(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.root.clone(), |p, part| p.join(part))
    }

    fn stat(&self, path: &str) -> Result<(i64, i64)> {
        let m = fs::metadata(self.at(path))?;
        Ok((mtime_ms(&m), m.len() as i64))
    }

    fn walk(&self, dir: &Path, rel: &str, out: &mut Vec<LocalEntry>) -> Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            // My Drive's top never holds names starting with . # @ (packages/contracts/files § Rules)
            if skipped(&name) || (rel.is_empty() && name.starts_with(['.', '#', '@'])) {
                continue;
            }
            let m = e.metadata()?;
            let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            if m.is_dir() {
                out.push(LocalEntry { path: path.clone(), folder: true, size: 0, mtime: 0, placeholder: false });
                self.walk(&e.path(), &path, out)?;
            } else if m.is_file() {
                out.push(LocalEntry { path, folder: false, size: m.len() as i64, mtime: mtime_ms(&m), placeholder: false });
            }
        }
        Ok(())
    }
}

impl LocalSide for FolderMirror {
    fn scan(&self) -> Result<Vec<LocalEntry>> {
        let mut out = vec![];
        fs::create_dir_all(&self.root)?;
        self.walk(&self.root, "", &mut out)?;
        Ok(out)
    }

    fn wants_content(&self, _path: &str) -> bool {
        true
    }

    fn create_folder(&self, path: &str, _node: &Node) -> Result<()> {
        fs::create_dir_all(self.at(path))?;
        Ok(())
    }

    fn put_file(&self, path: &str, node: &Node, fill: Option<Fill>) -> Result<(i64, i64)> {
        let dest = self.at(path);
        let dir = dest.parent().unwrap_or(&self.root).to_path_buf();
        fs::create_dir_all(&dir)?;
        // into a partial file beside it, then into place: never half a file under the real name
        let part = dir.join(format!(".ownwing-{}.part", node.id));
        {
            let mut f = fs::File::create(&part)?;
            if let Some(fill) = fill {
                fill(&mut f)?;
            }
            f.flush()?;
            f.set_modified(UNIX_EPOCH + Duration::from_millis(node.mtime.max(0) as u64))?;
        }
        fs::rename(&part, &dest)?;
        self.stat(path)
    }

    fn remove(&self, path: &str, folder: bool) -> Result<()> {
        let p = self.at(path);
        let r = if folder { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        match r {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => Ok(r?),
        }
    }

    fn rename(&self, from: &str, to: &str) -> Result<()> {
        let to = self.at(to);
        if let Some(d) = to.parent() {
            fs::create_dir_all(d)?;
        }
        fs::rename(self.at(from), to)?;
        Ok(())
    }

    fn open(&self, path: &str) -> Result<(Box<dyn ReadSeekSend>, u64, i64)> {
        let f = fs::File::open(self.at(path))?;
        let m = f.metadata()?;
        Ok((Box::new(f), m.len(), mtime_ms(&m)))
    }

    fn mark_synced(&self, path: &str, _node: &Node) -> Result<(i64, i64)> {
        self.stat(path)
    }
}

//! Live view of outside changes (Nextcloud, SMB, the terminal). inotify watches every folder below
//! the library root; the root itself is re-listed every 5 s because some NAS ACLs refuse an inotify
//! watch on it for uid 1000 (tested 2026-11-25). Events are collected until 3 s of quiet (30 s at
//! most), then reconciled like a scan. A file that vanished is held 30 s before its asset is
//! marked missing, so copy-then-delete in either order keeps its identity. A queue overflow
//! falls back to a full scan.
use crate::library;
use crate::scan::{self, Ctx, FileRow, Found};
use anyhow::Result;
use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};
use tracing::{info, warn};

enum Msg {
    Path(String),
    Dir(String),
    Overflow,
}

const QUIET: Duration = Duration::from_secs(3);
const MAX_WAIT: Duration = Duration::from_secs(30);
const HOLD_VANISHED: Duration = Duration::from_secs(30);
const ROOT_POLL: Duration = Duration::from_secs(5);

pub fn spawn(ctx: Ctx, on_change: impl Fn() + Send + 'static) {
    std::thread::Builder::new().name("watch".into()).spawn(move || loop {
        if let Err(e) = run(&ctx, &on_change) {
            warn!("watcher stopped: {e:#}; restarting in 30 s");
        }
        std::thread::sleep(Duration::from_secs(30));
    }).unwrap();
}

fn mask() -> WatchMask {
    WatchMask::CLOSE_WRITE | WatchMask::MOVED_FROM | WatchMask::MOVED_TO | WatchMask::CREATE | WatchMask::DELETE | WatchMask::ATTRIB
        | WatchMask::DELETE_SELF | WatchMask::DONT_FOLLOW
}

fn list_dirs(root: &std::path::Path, start: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![start.to_string()];
    while let Some(d) = stack.pop() {
        if !d.is_empty() {
            out.push(d.clone());
        }
        let abs = if d.is_empty() { root.to_path_buf() } else { root.join(&d) };
        if let Ok(rd) = std::fs::read_dir(abs) {
            for e in rd.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    if let Some(n) = e.file_name().to_str() {
                        let rel = if d.is_empty() { n.to_string() } else { format!("{d}/{n}") };
                        if library::in_scope(&rel) {
                            stack.push(rel);
                        }
                    }
                }
            }
        }
    }
    out
}

fn run(ctx: &Ctx, on_change: &dyn Fn()) -> Result<()> {
    // wait for the volume (a boot can bring the app up before the data drive is mounted)
    let mut n = 0;
    while let Err(e) = library::check_root(&ctx.library, true) {
        if n % 20 == 0 {
            warn!("watcher waiting for the library: {e:#}");
        }
        n += 1;
        std::thread::sleep(Duration::from_secs(15));
    }
    let mut ino = Inotify::init()?;
    let mut wds: HashMap<WatchDescriptor, String> = HashMap::new();
    let add = |ino: &mut Inotify, wds: &mut HashMap<WatchDescriptor, String>, rel: &str| {
        match ino.watches().add(ctx.library.join(rel), mask()) {
            Ok(wd) => {
                wds.insert(wd, rel.to_string());
            }
            Err(e) => warn!("cannot watch {rel}: {e}"),
        }
    };
    for d in list_dirs(&ctx.library, "") {
        add(&mut ino, &mut wds, &d);
    }
    info!("watching {} folders", wds.len());

    let (tx, rx) = mpsc::channel::<Msg>();
    let wd_map = std::sync::Arc::new(std::sync::Mutex::new(wds));
    let reader_map = wd_map.clone();
    let mut reader_ino = ino;
    let mut watches = reader_ino.watches();
    std::thread::Builder::new().name("inotify".into()).spawn(move || {
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let events = match reader_ino.read_events_blocking(&mut buf) {
                Ok(e) => e,
                Err(e) => {
                    warn!("inotify read: {e}");
                    return;
                }
            };
            for ev in events {
                if ev.mask.contains(EventMask::Q_OVERFLOW) {
                    let _ = tx.send(Msg::Overflow);
                    continue;
                }
                let dir = match reader_map.lock().unwrap().get(&ev.wd) {
                    Some(d) => d.clone(),
                    None => continue,
                };
                if ev.mask.contains(EventMask::IGNORED) {
                    reader_map.lock().unwrap().remove(&ev.wd);
                    continue;
                }
                let Some(name) = ev.name.and_then(|n| n.to_str()) else { continue };
                let rel = if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") };
                if ev.mask.contains(EventMask::ISDIR) {
                    if ev.mask.intersects(EventMask::CREATE | EventMask::MOVED_TO | EventMask::MOVED_FROM | EventMask::DELETE) {
                        let _ = tx.send(Msg::Dir(rel));
                    }
                } else if !ev.mask.contains(EventMask::CREATE) {
                    // files: act on close-after-write and renames, never on a file still being written
                    let _ = tx.send(Msg::Path(rel));
                }
            }
        }
    })?;

    let mut dirty: HashSet<String> = HashSet::new();
    let mut dirs: HashSet<String> = HashSet::new();
    let mut first: Option<Instant> = None;
    let mut last = Instant::now();
    let mut pending: HashMap<i64, (FileRow, Instant)> = HashMap::new();
    let mut root_snapshot = root_list(ctx);
    let mut last_poll = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Msg::Path(p)) => {
                dirty.insert(p);
                first.get_or_insert_with(Instant::now);
                last = Instant::now();
            }
            Ok(Msg::Dir(d)) => {
                dirs.insert(d);
                first.get_or_insert_with(Instant::now);
                last = Instant::now();
            }
            Ok(Msg::Overflow) => {
                warn!("inotify queue overflowed; running a full scan");
                if let Err(e) = scan::full_scan(ctx, false) {
                    warn!("scan: {e:#}");
                }
                dirty.clear();
                dirs.clear();
                first = None;
                on_change();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => anyhow::bail!("inotify reader ended"),
        }
        if last_poll.elapsed() >= ROOT_POLL {
            last_poll = Instant::now();
            let now = root_list(ctx);
            for (name, is_dir) in now.symmetric_difference(&root_snapshot) {
                if *is_dir { dirs.insert(name.clone()) } else { dirty.insert(name.clone()) };
                first.get_or_insert_with(Instant::now);
                last = Instant::now();
            }
            root_snapshot = now;
        }
        let due_pending = pending.values().any(|(_, t)| t.elapsed() >= HOLD_VANISHED);
        let settled = first.is_some() && (last.elapsed() >= QUIET || first.unwrap().elapsed() >= MAX_WAIT);
        if !(settled || due_pending) {
            continue;
        }
        // new folders get watched (and their files scanned); gone folders are checked from the catalogue
        for d in dirs.drain() {
            let abs = ctx.library.join(&d);
            if abs.is_dir() && library::in_scope(&d) {
                for sub in list_dirs(&ctx.library, &d) {
                    if let Ok(wd) = watches.add(ctx.library.join(&sub), mask()) {
                        wd_map.lock().unwrap().insert(wd, sub.clone());
                    }
                }
                for f in scan::walk(&abs).unwrap_or_default() {
                    dirty.insert(format!("{d}/{}", f.rel));
                }
            }
            let prefix = format!("{d}/");
            if let Ok(rows) = ctx.db.read(move |c| {
                let mut q = c.prepare("SELECT rel_path FROM file WHERE rel_path >= ?1 AND rel_path < ?2")?;
                let v = q.query_map([prefix.clone(), format!("{}\u{10FFFF}", prefix)], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
                Ok(v)
            }) {
                dirty.extend(rows);
            }
        }
        let batch: Vec<String> = dirty.drain().filter(|p| !ctx.is_expected(p)).collect();
        first = None;
        if let Err(e) = process(ctx, batch, &mut pending) {
            warn!("watch batch: {e:#}");
        }
        on_change();
    }
}

fn root_list(ctx: &Ctx) -> HashSet<(String, bool)> {
    let mut s = HashSet::new();
    if let Ok(rd) = std::fs::read_dir(&ctx.library) {
        for e in rd.flatten() {
            if let Some(n) = e.file_name().to_str() {
                if library::in_scope(n) {
                    let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    if is_dir || library::kind_of(n).is_some() {
                        s.insert((n.to_string(), is_dir));
                    }
                }
            }
        }
    }
    s
}

fn process(ctx: &Ctx, paths: Vec<String>, pending: &mut HashMap<i64, (FileRow, Instant)>) -> Result<()> {
    if paths.is_empty() && pending.is_empty() {
        return Ok(());
    }
    let known: HashMap<String, FileRow> = ctx.db.read({
        let paths = paths.clone();
        move |c| {
            let mut q = c.prepare_cached("SELECT id, asset_id, rel_path, size, mtime_ns, ctime_ns, inode, role FROM file WHERE rel_path=?1")?;
            let mut m = HashMap::new();
            for p in &paths {
                if let Ok(r) = q.query_row([p], |r| {
                    Ok(FileRow {
                        id: r.get(0)?,
                        asset_id: r.get(1)?,
                        rel: r.get(2)?,
                        st: library::Stat { size: r.get(3)?, mtime_ns: r.get(4)?, ctime_ns: r.get(5)?, inode: r.get(6)? },
                        role: r.get(7)?,
                    })
                }) {
                    m.insert(p.clone(), r);
                }
            }
            Ok(m)
        }
    })?;
    let mut changed = Vec::new();
    let mut new = Vec::new();
    for p in &paths {
        let abs = ctx.library.join(p);
        let in_scope = library::in_scope(p);
        let kind = library::kind_of(library::name_of(p));
        match (abs.is_file() && in_scope, kind, known.get(p)) {
            (true, Some(kind), Some(row)) => {
                pending.remove(&row.id);
                let st = library::stat(&abs)?;
                if st.size != row.st.size || st.mtime_ns != row.st.mtime_ns || st.ctime_ns != row.st.ctime_ns || st.inode != row.st.inode {
                    changed.push((row.clone(), Found { rel: p.clone(), st, kind }));
                }
            }
            (true, Some(kind), None) => new.push(Found { rel: p.clone(), st: library::stat(&abs)?, kind }),
            (false, _, Some(row)) => {
                pending.entry(row.id).or_insert_with(|| (row.clone(), Instant::now()));
            }
            _ => {}
        }
    }
    let vanished: Vec<FileRow> = pending.values().map(|(r, _)| r.clone()).collect();
    let hold: HashSet<i64> = pending.iter().filter(|(_, (_, t))| t.elapsed() < HOLD_VANISHED).map(|(id, _)| *id).collect();
    if changed.is_empty() && new.is_empty() && hold.len() == vanished.len() {
        return Ok(());
    }
    let mut rep = scan::Report::default();
    let held = scan::reconcile_held(ctx, changed, new, vanished, &hold, false, &mut rep)?;
    pending.retain(|id, _| held.contains(id));
    if rep.added + rep.moved + rep.reattached + rep.updated + rep.replaced + rep.missing > 0 {
        info!("outside changes: {} new, {} moved, {} re-attached, {} updated, {} replaced, {} missing",
            rep.added, rep.moved, rep.reattached, rep.updated, rep.replaced, rep.missing);
        ctx.bump();
    }
    Ok(())
}

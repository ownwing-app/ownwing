//! Background work: thumbnails, video proxies (and, later, embeddings and faces) from the job
//! table, plus the daily schedule: catalogue backup 01:00, full rescan 01:30, trash and backup
//! pruning. Runs on its own threads at low priority so browsing stays fast.
use crate::db;
use crate::fileops;
use crate::media;
use crate::scan::{self, Ctx};
use crate::thumbs;
use anyhow::Result;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tracing::{info, warn};

/// The hour of the nightly upkeep until the owner picks another (Settings › Trash and upkeep).
pub const NIGHTLY_HOUR: i64 = 1;

#[derive(Clone)]
pub struct Waker(Arc<(Mutex<bool>, Condvar)>);
impl Waker {
    pub fn new() -> Self {
        Waker(Arc::new((Mutex::new(false), Condvar::new())))
    }
    pub fn wake(&self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
    fn wait(&self, d: Duration) {
        let g = self.0.0.lock().unwrap();
        let (mut g, _) = self.0.1.wait_timeout_while(g, d, |w| !*w).unwrap();
        *g = false;
    }
}

fn lower_priority() {
    // SAFETY: setpriority on the calling thread only
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

pub fn spawn(ctx: Ctx, waker: Waker, index: crate::ml::SharedIndex) {
    let c = ctx.clone();
    let w = waker.clone();
    let index2 = index.clone();
    std::thread::Builder::new().name("jobs".into()).spawn(move || {
        lower_priority();
        loop {
            if let Err(e) = run_once(&c) {
                warn!("jobs: {e:#}");
            }
            // phone backups: follow what the sorter filed; hash older files for the phone's dedupe
            if let Err(e) = crate::backup::advance(&c) {
                warn!("backup: {e:#}");
            }
            if let Err(e) = crate::backup::backfill_sha256(&c, 2 << 30) {
                warn!("sha256 backfill: {e:#}");
            }
            if let Ok(n) = crate::geo::infer_dates(&c) {
                if n > 0 {
                    c.bump();
                }
            }
            match crate::geo::run(&c) {
                Ok(n) if n > 0 => c.bump(),
                Ok(_) => {}
                Err(e) => warn!("places: {e:#}"),
            }
            // sharpness and exposure for best shots (CPU, from the thumbnails, no model); new
            // measurements refresh every photo's score (a few hundred ms for the whole library)
            match crate::quality::run(&c) {
                Ok(n) if n > 0 => {
                    if let Err(e) = crate::learn::update_scores(&c, &index) {
                        warn!("scores: {e:#}");
                    }
                }
                Ok(_) => {}
                Err(e) => warn!("quality: {e:#}"),
            }
            // smart search and faces: after thumbnails, never blocking them
            if crate::ml::ml_available() {
                match crate::ml::run_analyze(&c, &index) {
                    Ok((n, faced)) => {
                        if n > 0 {
                            info!("analysed {n} photos");
                        }
                        if faced > 0 {
                            if let Err(e) = crate::ml::cluster(&c) {
                                warn!("clustering: {e:#}");
                            }
                            c.bump();
                        }
                    }
                    Err(e) => {
                        // the ML service restarts itself when stuck; give it a minute before more work
                        crate::ml::warn_once(&e);
                        w.wait(Duration::from_secs(60));
                        continue;
                    }
                }
            }
            w.wait(Duration::from_secs(30));
        }
    }).unwrap();
    std::thread::Builder::new().name("schedule".into()).spawn(move || {
        lower_priority();
        loop {
            std::thread::sleep(Duration::from_secs(60));
            let t = db::now() + crate::dates::local_offset_secs(db::now());
            let (day, hm) = ((t / 86400).to_string(), (t % 86400) / 60);
            // once a day from the owner's hour (01:00 by default); a day missed while the NAS was off
            // is caught up at the next start
            let last = ctx.db.read(|c| db::kv_get(c, "last_nightly_day")).ok().flatten().unwrap_or_default();
            let hour = ctx.db.read(|c| Ok(db::setting(c, "nightly_hour", NIGHTLY_HOUR, 0, 23))).unwrap_or(NIGHTLY_HOUR);
            if hm >= hour * 60 && last != day {
                let _ = ctx.db.write(|c| db::kv_set(c, "last_nightly_day", &day));
                if let Err(e) = nightly(&ctx) {
                    warn!("nightly: {e:#}");
                }
                if let Err(e) = crate::learn::train_sorter(&ctx, &index2) {
                    warn!("sorter training: {e:#}");
                }
                if let Err(e) = crate::learn::train_taste(&ctx, &index2).and_then(|_| crate::learn::update_scores(&ctx, &index2)) {
                    warn!("taste and scores: {e:#}");
                }
                waker.wake();
            }
        }
    }).unwrap();
}

fn run_once(ctx: &Ctx) -> Result<()> {
    let (n, failed) = thumbs::run_queue(ctx)?;
    if n > 0 {
        info!("thumbnails: {n} done, {failed} failed");
        ctx.bump();
    }
    // proxies: the one a viewer is waiting for (run_after = -1) first
    loop {
        let next: Option<i64> = ctx.db.read(|c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row("SELECT asset_id FROM job WHERE kind='proxy' AND state='queued' ORDER BY run_after, asset_id DESC LIMIT 1", [], |r| r.get(0)).optional()?)
        })?;
        let Some(id) = next else { break };
        if let Err(e) = media::make_proxy(ctx, id) {
            warn!("proxy for asset {id}: {e:#}");
            let msg = format!("{e:#}");
            ctx.db.write(|c| {
                c.execute("UPDATE job SET state='failed', attempts=attempts+1, error=?2 WHERE kind='proxy' AND asset_id=?1", rusqlite::params![id, msg])?;
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// Queue proxies for videos browsers other than Safari cannot play.
pub fn queue_proxies(ctx: &Ctx) -> Result<usize> {
    ctx.db.write(|c| {
        Ok(c.execute(
            "INSERT OR IGNORE INTO job(kind, asset_id, created_at) SELECT 'proxy', id, ?1 FROM asset
             WHERE kind='video' AND status='present' AND (video_codec IS NULL OR (lower(video_codec) NOT LIKE 'avc%' AND lower(video_codec) != 'h264'))",
            [db::now()],
        )?)
    })
}

pub fn backup(ctx: &Ctx) -> Result<()> {
    let dir = ctx.appdata.join("db-backups");
    std::fs::create_dir_all(&dir)?;
    let t = db::now() + crate::dates::local_offset_secs(db::now());
    let d = time::OffsetDateTime::from_unix_timestamp(t)?;
    let name = format!("catalog-{:04}-{:02}-{:02}.db", d.year(), d.month() as u8, d.day());
    ctx.db.backup_to(&dir.join(&name))?;
    // keep 14 daily, 8 Sunday copies, and 10 pre-bulk copies
    let mut daily: Vec<_> = Vec::new();
    let mut bulk: Vec<_> = Vec::new();
    for e in std::fs::read_dir(&dir)?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("catalog-before-bulk-") {
            bulk.push(e.path());
        } else if n.starts_with("catalog-") && n.ends_with(".db") {
            daily.push((n, e.path()));
        }
    }
    daily.sort();
    let mut keep_weekly = 0;
    for (i, (n, p)) in daily.iter().rev().enumerate() {
        if i < 14 {
            continue;
        }
        let sunday = n.get(8..18).and_then(|s| time::Date::parse(s, time::macros::format_description!("[year]-[month]-[day]")).ok())
            .is_some_and(|d| d.weekday() == time::Weekday::Sunday);
        if sunday && keep_weekly < 8 {
            keep_weekly += 1;
            continue;
        }
        let _ = std::fs::remove_file(p);
    }
    bulk.sort();
    for p in bulk.iter().rev().skip(10) {
        let _ = std::fs::remove_file(p);
    }
    info!("catalogue backed up to {}", dir.join(name).display());
    Ok(())
}

fn nightly(ctx: &Ctx) -> Result<()> {
    backup(ctx)?;
    let rep = scan::full_scan(ctx, false)?;
    info!("nightly scan: {rep:?}");
    let days = ctx.db.read(|c| Ok(db::setting(c, "trash_days", fileops::TRASH_DAYS, 1, 365)))?;
    fileops::purge(ctx, days)?;
    fileops::prune_backups(ctx)?;
    crate::backup::collect(ctx)?;
    // missing assets whose files never came back in 30 days are forgotten
    ctx.db.write(|c| {
        let n = c.execute("DELETE FROM asset WHERE status='missing' AND missing_since < ?1", [db::now() - 30 * 86400])?;
        if n > 0 {
            info!("forgot {n} assets missing for 30 days");
        }
        Ok(())
    })?;
    queue_proxies(ctx)?;
    ctx.bump();
    Ok(())
}

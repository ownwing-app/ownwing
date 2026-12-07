//! Photos: a fast, file-first photo library for one NAS. See docs/architecture.md.
mod agent;
mod api;
mod auth;
mod backup;
mod dates;
mod db;
mod dupes;
mod edit;
mod exif;
mod family;
mod fileops;
mod gateway;
mod geo;
mod ownwing_id;
#[allow(dead_code)] // a copy of packages/sdk/rust/src/i18n.rs, kept by `tools/scripts/i18n/i18n build`
mod i18n;
mod jobs;
mod lang;
mod learn;
mod library;
mod mcp;
mod media;
mod memories;
mod ml;
mod notify;
mod page;
mod people;
mod private;
mod quality;
mod query;
mod reasons;
mod scan;
mod service;
mod shares;
mod signin;
mod spaces;
mod sorter;
mod thumbs;
mod vips;
mod watch;

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use serde_json::Value;
use tracing::{info, warn};

fn env_path(k: &str, default: &str) -> PathBuf {
    PathBuf::from(std::env::var(k).unwrap_or_else(|_| default.to_string()))
}

fn context() -> Result<scan::Ctx> {
    let data = env_path("PHOTOS_DATA", "/data");
    std::fs::create_dir_all(&data)?;
    let catalog = std::env::var("PHOTOS_CATALOG").map(PathBuf::from).unwrap_or_else(|_| data.join("catalog.db"));
    let db = db::Db::open(&catalog, 8)?;
    let exif = exif::ExifPool::new(scan::workers())?;
    Ok(scan::Ctx {
        db,
        exif,
        library: env_path("PHOTOS_LIBRARY", "/photos"),
        appdata: env_path("PHOTOS_APPDATA", "/appdata"),
        data,
        expected: Default::default(),
        generation: Default::default(),
    })
}

fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).with_target(false).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("serve");
    let app = libvips::VipsApp::new("photos", false).context("init libvips")?;
    app.concurrency_set(1); // parallelism comes from our worker pools, one file per thread
    app.cache_set_max(0);
    match cmd {
        "index" => {
            let ctx = context()?;
            let rep = scan::full_scan(&ctx, args.iter().any(|a| a == "--force"))?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
        "thumbs" => {
            let ctx = context()?;
            let (n, failed) = thumbs::run_queue(&ctx)?;
            println!("thumbnails: {n} queued, {failed} failed");
        }
        "backup" => jobs::backup(&context()?)?,
        "search" => {
            // photos search "words" [n]: what the image model returns, for testing
            let ctx = context()?;
            let q = args.get(1).cloned().unwrap_or_default();
            let n: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(12);
            let qv = ml::embed_text(&q)?;
            let ix = ml::load_index(&ctx)?;
            println!("lang={} translated={:?} index={}", qv.lang, qv.translated, ix.ids.len());
            for (id, s) in ml::search(&ix, &qv.vector, n) {
                let p: String = ctx.db.read(|c| Ok(c.query_row("SELECT rel_path FROM file WHERE asset_id=?1 AND role='main'", [id], |r| r.get(0))?))?;
                println!("{s:.4}  {p}");
            }
        }
        "undo" => {
            // photos undo BATCH...: the Undo button from the command line (with the app stopped)
            let ctx = context()?;
            for b in &args[1..] {
                let n = fileops::undo(&ctx, b)?;
                println!("{b}: {n} undone");
            }
        }
        "learn" => {
            // photos learn: train the sorter's probe on the sorted folders now and print what it measured
            let ctx = context()?;
            let ix: ml::SharedIndex = Arc::new(std::sync::RwLock::new(ml::load_index(&ctx)?));
            println!("{}", serde_json::to_string_pretty(&learn::train_sorter(&ctx, &ix)?)?);
        }
        "ocr-gate" => {
            // photos ocr-gate: how many photos the OCR gate would read (dry run, needs photos-ml)
            let ctx = context()?;
            learn::load(&ctx)?;
            let ix: ml::SharedIndex = Arc::new(std::sync::RwLock::new(ml::load_index(&ctx)?));
            let (g, r, s) = ml::gate_stats(&ctx, &ix)?;
            println!("graphics read: {g}; other photos read: {r}; skipped: {s}");
        }
        "dupes" => {
            // photos dupes: measure quality where missing, then report the near-duplicate groups
            let ctx = context()?;
            quality::run(&ctx)?;
            let ix: ml::SharedIndex = Arc::new(std::sync::RwLock::new(ml::load_index(&ctx)?));
            let t0 = std::time::Instant::now();
            let g = dupes::groups(&ctx, &ix)?;
            let groups = g["groups"].as_array().cloned().unwrap_or_default();
            let mut sizes = std::collections::BTreeMap::new();
            for x in &groups {
                *sizes.entry(x["photos"].as_array().map_or(0, |p| p.len())).or_insert(0) += 1;
            }
            println!("{} groups, {} photos beyond the best of each, sizes {:?}, in {:.2}s", groups.len(), g["extra"], sizes, t0.elapsed().as_secs_f32());
            let mut big: Vec<&Value> = groups.iter().collect();
            big.sort_by_key(|x| std::cmp::Reverse(x["photos"].as_array().map_or(0, |p| p.len())));
            for x in big.iter().take(3) {
                let ids: Vec<i64> = x["photos"].as_array().unwrap().iter().filter_map(|p| p["id"].as_i64()).collect();
                let list = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
                let (folders, span): (String, i64) = ctx.db.read(|c| Ok(c.query_row(&format!(
                    "SELECT group_concat(DISTINCT f.folder), max(a.taken_at)-min(a.taken_at) FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id IN ({list})"), [], |r| Ok((r.get(0)?, r.get(1)?)))?))?;
                println!("  {} photos over {} min in {}", ids.len(), span / 60, folders);
            }
        }
        "ask" => {
            // photos ask "question": how a question is read, and how many photos match its filters
            let ctx = context()?;
            for q in &args[1..] {
                let now = db::now() + dates::local_offset_secs(db::now());
                let p = query::parse(&ctx, q, now)?;
                let n: i64 = if p.has_filters() { ctx.db.read(|c| Ok(c.query_row(&format!("SELECT count(*) FROM asset a WHERE {}", p.sql()), [], |r| r.get(0))?))? } else { -1 };
                let chips: Vec<String> = p.chips.iter().map(|c| format!("{}:{} [{}]", c.kind, c.label, c.source)).collect();
                println!("{q:45} -> {chips:?} rest={:?} matching={n}", p.rest);
            }
        }
        "scores" => {
            // photos scores: train the taste model if there is enough to learn from, then score every photo
            let ctx = context()?;
            let ix: ml::SharedIndex = Arc::new(std::sync::RwLock::new(ml::load_index(&ctx)?));
            println!("taste: {:?}", learn::train_taste(&ctx, &ix)?);
            let t0 = std::time::Instant::now();
            let n = learn::update_scores(&ctx, &ix)?;
            println!("scored {n} photos in {:.2}s", t0.elapsed().as_secs_f32());
        }
        "verify-copy" => {
            // photos verify-copy ROOT: every file the catalogue knows is at ROOT/<rel_path> with the same
            // size and (where the catalogue has one) the same blake3: before a library is switched to a
            // copy of itself (ADR 0006). Exit status 1 on any difference.
            let ctx = context()?;
            let root = PathBuf::from(args.get(1).context("usage: photos verify-copy ROOT")?);
            let rows: Vec<(String, i64, Option<String>)> = ctx.db.read(|c| {
                let mut q = c.prepare("SELECT rel_path, size, file_hash FROM file")?;
                let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
                Ok(v)
            })?;
            use rayon::prelude::*;
            let bad: Vec<String> = rows
                .par_iter()
                .filter_map(|(rel, size, hash)| {
                    let p = root.join(rel);
                    match std::fs::metadata(&p) {
                        Err(_) => Some(format!("missing: {rel}")),
                        Ok(m) if m.len() as i64 != *size => Some(format!("size differs: {rel}")),
                        Ok(_) => match hash.as_deref().map(|h| (h, library::blake3_file(&p))) {
                            None => None,
                            Some((h, Ok(got))) if got == h => None,
                            Some((_, Ok(_))) => Some(format!("content differs: {rel}")),
                            Some((_, Err(e))) => Some(format!("unreadable: {rel}: {e:#}")),
                        },
                    }
                })
                .collect();
            let hashed = rows.iter().filter(|r| r.2.is_some()).count();
            println!("{} files checked ({hashed} by content), {} problems", rows.len(), bad.len());
            for b in bad.iter().take(50) {
                println!("  {b}");
            }
            if !bad.is_empty() {
                std::process::exit(1);
            }
        }
        "serve" => serve()?,
        // one sign-in in front of every person's own library (ADR 0006)
        "gateway" => gateway::run()?,
        _ => eprintln!("usage: photos <serve | index [--force] | thumbs | backup | search WORDS [N] | undo BATCH... | learn>"),
    }
    Ok(())
}

fn serve() -> Result<()> {
    let ctx = context()?;
    let bind = std::env::var("PHOTOS_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let web = env_path("PHOTOS_WEB", "/app/web");
    // review mode: a read-only look at a catalogue copy (no scans, jobs, watcher or sorter)
    let review = std::env::var("PHOTOS_REVIEW").is_ok();
    if !review {
        fileops::replay(&ctx)?;
    }
    let waker = jobs::Waker::new();
    // catch up on whatever changed while the app was down, then keep watching
    if !review {
        let ctx = ctx.clone();
        let waker = waker.clone();
        std::thread::Builder::new().name("startup-scan".into()).spawn(move || {
            while let Err(e) = library::check_root(&ctx.library, true) {
                warn!("waiting for the library: {e:#}");
                std::thread::sleep(std::time::Duration::from_secs(15));
            }
            match scan::full_scan(&ctx, false) {
                Ok(r) => info!("startup scan: {} new, {} moved, {} missing", r.added, r.moved + r.reattached, r.missing),
                Err(e) => warn!("startup scan: {e:#}"),
            }
            let _ = jobs::queue_proxies(&ctx);
            ctx.bump();
            waker.wake();
            let w = waker.clone();
            watch::spawn(ctx.clone(), move || w.wake());
        })?;
    }
    let index: ml::SharedIndex = std::sync::Arc::new(std::sync::RwLock::new(ml::load_index(&ctx)?));
    info!("search index: {} photos", index.read().unwrap().ids.len());
    if let Err(e) = scan::rebuild_fts(&ctx) {
        warn!("full-text search rebuild: {e:#}");
    }
    if let Err(e) = learn::load(&ctx) {
        warn!("learned models: {e:#}");
    }
    if !review {
        jobs::spawn(ctx.clone(), waker.clone(), index.clone());
        sorter::spawn(ctx.clone());
        // phone backups whose whole-file check was cut by a restart are checked again
        let c3 = ctx.clone();
        std::thread::Builder::new().name("backup-resume".into()).spawn(move || backup::resume(&c3))?;
        // the sorter's probe is trained once at first start; afterwards nightly and after filing
        if learn::sorter_probe().is_none() {
            learn::retrain_soon(&ctx, &index);
        }
        // scores once at start when none exist yet (afterwards nightly and with new quality)
        let (c2, i2) = (ctx.clone(), index.clone());
        std::thread::spawn(move || {
            let none: bool = c2.db.read(|c| Ok(c.query_row("SELECT NOT EXISTS (SELECT 1 FROM asset WHERE score IS NOT NULL)", [], |r| r.get(0))?)).unwrap_or(false);
            if none {
                std::thread::sleep(std::time::Duration::from_secs(30));
                match learn::update_scores(&c2, &i2) {
                    Ok(n) => info!("scores set for {n} photos"),
                    Err(e) => warn!("scores: {e:#}"),
                }
            }
        });
    }
    let w = waker.clone();
    let state = api::AppState {
        ctx,
        throttle: Arc::new(shares::Throttle::new()),
        ownwing_id: Arc::new(ownwing_id::OwnWingId::from_env()),
        secure_cookies: std::env::var("PHOTOS_INSECURE_COOKIES").is_err(),
        gateway: auth::gateway_secret_from_env().map(Arc::from),
        started: db::now(),
        wake_jobs: Arc::new(move || w.wake()),
        index,
    };
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).max_blocking_threads(32).enable_all().build()?;
    rt.block_on(async move {
        let app = api::router(state, web);
        let stop = async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
            info!("shutting down");
        };
        // `unix:<path>`: one person's library behind the gateway (gateway.rs)
        if let Some(path) = bind.strip_prefix("unix:") {
            let _ = std::fs::remove_file(path);
            let listener = tokio::net::UnixListener::bind(path)?;
            info!("Photos listening on {bind}");
            axum::serve(listener, app).with_graceful_shutdown(stop).await?;
        } else {
            let listener = tokio::net::TcpListener::bind(&bind).await?;
            info!("Photos listening on {bind}");
            // the peer's address: the share-password throttle counts per client
            axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).with_graceful_shutdown(stop).await?;
        }
        Ok::<_, anyhow::Error>(())
    })
}

//! HTTP API and static app. JSON everywhere except the timeline index (compact binary) and media.
use crate::auth::{self, Owner};
use crate::db;
use crate::fileops::{self, MetaChange};
use crate::library;
use crate::media;
use crate::scan::Ctx;
use crate::thumbs;
use anyhow::anyhow;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response, sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use crate::lang;
use tower::ServiceExt;
use tower_http::compression::predicate::Predicate;
use tower_http::services::ServeFile;

#[derive(Clone)]
pub struct AppState {
    pub ctx: Ctx,
    /// wrong share-link passwords, per link and per client address
    pub throttle: Arc<crate::shares::Throttle>,
    pub ownwing_id: Arc<crate::ownwing_id::OwnWingId>,
    pub secure_cookies: bool,
    /// behind the gateway (ADR 0006): the secret it gave this process, which every request it
    /// passes carries (`auth::gateway_user`); None for a library on its own
    pub gateway: Option<Arc<str>>,
    pub started: i64,
    pub wake_jobs: Arc<dyn Fn() + Send + Sync>,
    pub index: crate::ml::SharedIndex,
}

pub struct ApiError(StatusCode, String);
impl ApiError {
    pub fn unauthorized() -> Self {
        ApiError(StatusCode::UNAUTHORIZED, lang::t("photos.api.sign_in_first", "sign in first", &[]))
    }
    /// The detail (paths, vips or ffmpeg output) goes to the log only; the client gets a plain
    /// message, public links included.
    pub fn internal(e: anyhow::Error) -> Self {
        tracing::warn!("api error: {e:#}");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, lang::t("photos.api.internal", "Something went wrong on the server. Try again in a moment.", &[]))
    }
    pub fn bad(msg: impl Into<String>) -> Self {
        ApiError(StatusCode::BAD_REQUEST, msg.into())
    }
    pub fn not_found() -> Self {
        ApiError(StatusCode::NOT_FOUND, lang::t("photos.api.not_found", "not found", &[]))
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}
impl From<anyhow::Error> for ApiError {
    /// A refusal the person can act on is answered with its own message only (not the context
    /// around it, which may name paths); anything else is internal.
    fn from(e: anyhow::Error) -> Self {
        const BAD: &[&str] = &["not a valid", "already exists", "not part of the library", "must be", "out of range", "is not right", "use at least"];
        match e.chain().map(|c| c.to_string()).find(|m| BAD.iter().any(|b| m.contains(b))) {
            Some(m) => ApiError::bad(refusal(&m)),
            None => ApiError::internal(e),
        }
    }
}
/// A refusal a module worded in English (`bail!("not a valid folder")`), in the request's language.
/// The English stays the match key here; unknown ones go out as they are.
fn refusal(m: &str) -> String {
    match m {
        "not a valid file name" => lang::t("photos.api.bad_file_name", "not a valid file name", &[]),
        "not a valid folder" => lang::t("photos.api.bad_folder", "not a valid folder", &[]),
        "that folder is not part of the library" => lang::t("photos.api.folder_outside", "that folder is not part of the library", &[]),
        "date must be YYYY-MM-DDTHH:MM:SS" => lang::t("photos.api.date_format", "date must be YYYY-MM-DDTHH:MM:SS", &[]),
        "not a valid date" => lang::t("photos.api.bad_date", "not a valid date", &[]),
        "location out of range" => lang::t("photos.api.location_range", "location out of range", &[]),
        _ => match m.strip_suffix(" already exists") {
            Some(name) => lang::t("photos.api.exists", "{name} already exists", &[("name", name.into())]),
            None => m.to_string(),
        },
    }
}

type R<T> = Result<T, ApiError>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> R<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| ApiError::internal(anyhow!(e)))?.map_err(ApiError::from)
}

pub fn router(st: AppState, web_dir: std::path::PathBuf) -> Router {
    if st.gateway.is_none() {
        // a library on its own answers in its owner's language (a gateway passes each person's per request)
        if let Ok(Some(l)) = st.ctx.db.read(|c| db::kv_get(c, "ownwing_locale")) {
            lang::set_account(Some(&l));
        }
    }
    let index = web_dir.join("index.html");
    let spa = tower_http::services::ServeDir::new(&web_dir)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(ServeFile::new(index));
    let mut app = Router::new()
        .route("/api/session", get(session))
        .route("/api/status", get(status))
        .route("/api/events", get(events))
        .route("/api/timeline", get(timeline))
        .route("/api/thumbhashes", post(thumbhashes))
        .route("/api/assets/brief", post(briefs))
        .route("/api/asset/{id}", get(asset))
        .route("/api/asset/{id}/lines", get(asset_lines))
        .route("/api/assets/flags", post(set_flags))
        .route("/api/similar", get(similar_groups))
        .route("/api/assets/trash", post(trash))
        .route("/api/assets/restore", post(restore))
        .route("/api/assets/move", post(move_assets))
        .route("/api/assets/meta", post(meta))
        .route("/api/asset/{id}/rename", post(rename))
        .route("/api/asset/{id}/edit", get(get_edit).post(save_edit))
        .route("/api/asset/{id}/revert", post(revert_edit))
        .route("/api/asset/{id}/edit/preview", post(preview_edit))
        .route("/api/trash/empty", post(empty_trash))
        .route("/api/folders", get(folders).post(create_folder))
        .route("/api/albums", get(albums).post(create_album))
        .route("/api/albums/{id}", get(album).patch(update_album).delete(delete_album))
        .route("/api/albums/{id}/assets", post(album_add).delete(album_remove))
        .route("/api/search", get(search))
        .route("/api/daylabels", get(daylabels))
        .route("/api/map", get(map_points))
        .route("/map/{*path}", get(map_file))
        .route("/api/memories", get(memories))
        .route("/api/memories/feed", get(memories_feed))
        .route("/api/home", get(home_feed))
        .route("/api/settings", get(settings_get).post(settings_set))
        .route("/api/settings/rescan", post(settings_rescan))
        .route("/api/people", get(people))
        .route("/api/people/merge", post(merge_people))
        .route("/api/people/suggestions", get(people_suggestions))
        .route("/api/people/not-same", post(people_not_same))
        .route("/api/people/{id}/maybe", get(person_maybe))
        .route("/api/faces/{id}/not", post(face_not))
        .route("/api/people/{id}", get(person).patch(update_person))
        .route("/api/faces/{id}/assign", post(assign_face))
        .route("/api/face/{id}", get(face_crop))
        .route("/api/sorter", get(sorter_status).post(sorter_mode))
        .route("/api/sorter/plan", post(sorter_plan))
        .route("/api/sorter/file", post(sorter_file))
        .route("/api/sorter/review", get(sorter_review))
        .route("/api/shares", get(shares).post(create_share))
        .route("/api/shares/{id}", axum::routing::delete(delete_share))
        .route("/api/public/{token}", get(public_info))
        .route("/api/public/{token}/unlock", post(public_unlock))
        .route("/api/public/{token}/timeline", get(public_timeline))
        .route("/api/public/{token}/t/{key}/{size}", get(public_thumb))
        .route("/api/public/{token}/full/{id}", get(public_full))
        .route("/api/public/{token}/video/{id}", get(public_video))
        .route("/api/public/{token}/original/{id}", get(public_original))
        .route("/api/ops", get(ops))
        .route("/api/ops/undo", post(undo))
        .route("/t/{key}/{size}", get(thumb))
        .route("/api/original/{id}", get(original))
        .route("/api/full/{id}", get(full))
        .route("/api/video/{id}", get(video));
    // sign-in (signin.rs) only for a library on its own: behind the gateway, the gateway signs
    // people in and the library has no sessions or sign-in routes at all
    if st.gateway.is_none() {
        let store = crate::signin::LibrarySignin { db: st.ctx.db.clone(), ownwing_id: st.ownwing_id.clone(), secure: st.secure_cookies };
        app = app.merge(crate::signin::routes(Arc::new(store)));
        // OwnWing's service calls (storage, export, erase): the gateway answers them for everyone
        app = app.merge(crate::service::routes());
    }
    let mut app = app.merge(crate::backup::routes()).merge(crate::family::routes()).merge(crate::agent::routes()).fallback_service(spa);
    if st.gateway.is_none() {
        // a browser's write comes from Photos' own pages (auth.rs); behind the gateway, the gateway checks
        app = app.layer(axum::middleware::from_fn_with_state(st.clone(), crate::auth::same_app));
    }
    app.layer(axum::middleware::from_fn(app_headers))
        .layer(axum::middleware::from_fn_with_state(st.clone(), crate::agent::record))
        .layer(axum::middleware::from_fn_with_state(st.clone(), crate::lang::layer))
        .layer(tower_http::compression::CompressionLayer::new().br(true).gzip(true).compress_when(
            tower_http::compression::predicate::SizeAbove::new(512)
                .and(tower_http::compression::predicate::NotForContentType::IMAGES)
                .and(tower_http::compression::predicate::NotForContentType::new("video/")),
        ))
        .with_state(st)
}

/// The app's own answers (its pages, its files, the API) get a CSP: its own scripts only (the theme's
/// too: `web/public/theme.js`, never inline), its own connections, blob: for the grid's and the map's
/// workers and for local previews; never framed by another site, no plugins, no other base. Media
/// keep their own, stricter one (`media_headers`), the gateway's pages theirs (page.rs).
pub(crate) const APP_CSP: &str = "default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; script-src 'self'; worker-src 'self' blob:; connect-src 'self'; font-src 'self' data:; manifest-src 'self'; object-src 'none'; frame-ancestors 'self'; base-uri 'none'; form-action 'self'";

async fn app_headers(req: Request, next: axum::middleware::Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(APP_CSP));
    }
    if !h.contains_key(header::X_CONTENT_TYPE_OPTIONS) {
        h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    }
    res
}

/// Where this library is on the NAS, as Settings shows it (`PHOTOS_LIBRARY_LABEL`; the gateway sets
/// it for each person's library).
fn library_label() -> String {
    // the label the deploy gives (the gateway sets one per person); otherwise the folder itself
    std::env::var("PHOTOS_LIBRARY_LABEL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("PHOTOS_LIBRARY").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "your library folder".into())
}

/// A public link's token. Behind the gateway, a person's tokens start with their library
/// (`<sub>~`), so the gateway knows where a link points; the owner's stay plain, as before.
fn share_token(behind_gateway: bool) -> String {
    let t = auth::random_token(18);
    match std::env::var("PHOTOS_LIBRARY_ID").ok().filter(|id| behind_gateway && !id.is_empty() && id != "owner") {
        Some(id) => format!("{id}~{t}"),
        None => t,
    }
}

// ---------- session (sign-in itself is signin.rs; behind the gateway, the gateway's) ----------

/// GET /api/session: whether this browser or phone is signed in, and for whom.
async fn session(State(st): State<AppState>, headers: HeaderMap) -> R<Json<Value>> {
    if let Some(secret) = st.gateway.as_deref() {
        return Ok(Json(json!({"signed_in": auth::gateway_user(secret, &headers).is_some()})));
    }
    let db = st.ctx.db.clone();
    let tok = auth::cookie_token(&headers);
    let v = blocking(move || {
        db.read(|c| {
            let ok = tok.map(|t| auth::check_session(c, &t)).transpose()?.unwrap_or(false);
            let mut v = json!({"signed_in": ok});
            if ok {
                // the owner's light or dark (from OwnWing) and who they are, for the page
                v["theme"] = json!(crate::ownwing_id::theme_of(db::kv_get(c, "ownwing_theme")?.as_deref()));
                v["locale"] = json!(db::kv_get(c, "ownwing_locale")?.filter(|l| !l.is_empty()));
                v["user"] = json!({ "name": db::kv_get(c, "ownwing_name")?, "username": db::kv_get(c, "ownwing_username")? });
            }
            Ok(v)
        })
    })
    .await?;
    Ok(Json(v))
}

// ---------- status & live updates ----------

async fn status(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let generation = st.ctx.generation.load(Ordering::Relaxed);
    let v = blocking(move || {
        db.read(|c| {
            let count = |sql: &str| -> anyhow::Result<i64> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
            Ok(json!({
                "photos": count("SELECT count(*) FROM asset WHERE status='present' AND hidden_part=0 AND kind!='video'")?,
                "videos": count("SELECT count(*) FROM asset WHERE status='present' AND hidden_part=0 AND kind='video'")?,
                "favorites": count("SELECT count(*) FROM asset WHERE status='present' AND favorite=1")?,
                "archived": count("SELECT count(*) FROM asset WHERE status='present' AND archived=1")?,
                "trashed": count("SELECT count(*) FROM asset WHERE status='trashed'")?,
                "missing": count("SELECT count(*) FROM asset WHERE status='missing'")?,
                "jobs": {
                    "thumbs": count("SELECT count(*) FROM job WHERE kind='thumbs' AND state='queued'")?,
                    "proxy": count("SELECT count(*) FROM job WHERE kind='proxy' AND state='queued'")?,
                    "embed": count("SELECT count(*) FROM job WHERE kind='embed' AND state='queued'")?,
                    "faces": count("SELECT count(*) FROM job WHERE kind='faces' AND state='queued'")?,
                    "failed": count("SELECT count(*) FROM job WHERE state='failed'")?,
                },
                "last_scan": db::kv_get(c, "last_full_scan")?.and_then(|v| v.parse::<i64>().ok()),
                "scan_guard": db::kv_get(c, "scan_guard")?.filter(|v| !v.is_empty()).and_then(|v| serde_json::from_str::<Value>(&v).ok()),
                "generation": generation,
            }))
        })
    })
    .await?;
    Ok(Json(v))
}

/// Live change events. `X-Accel-Buffering: no` makes Nginx (NPM) pass them through at once even when
/// the proxy host has buffering on; the 20 s keep-alive stays under Nginx's default 60 s read timeout.
async fn events(_o: Owner, State(st): State<AppState>) -> impl IntoResponse {
    let ctx = st.ctx.clone();
    let stream = futures_util::stream::unfold(u64::MAX, move |last| {
        let ctx = ctx.clone();
        async move {
            loop {
                let g = ctx.generation.load(Ordering::Relaxed);
                if g != last {
                    return Some((Ok::<_, std::convert::Infallible>(sse::Event::default().event("change").data(g.to_string())), g));
                }
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            }
        }
    });
    ([("x-accel-buffering", "no")], sse::Sse::new(stream).keep_alive(sse::KeepAlive::new().interval(std::time::Duration::from_secs(20))))
}

// ---------- timeline ----------

#[derive(Deserialize)]
struct TimelineQ {
    view: Option<String>,
    folder: Option<String>,
    album: Option<i64>,
    person: Option<i64>,
    from: Option<i64>,
    to: Option<i64>,
    s: Option<f64>,
    n: Option<f64>,
    w: Option<f64>,
    e: Option<f64>,
    /// view=similar: the photo to find others like
    id: Option<i64>,
}

/// Binary index: 32-byte little-endian records, newest first:
/// id u32 | thumb key u64 | taken i64 (local wall-clock seconds) | w u16 | h u16 | duration s u16 |
/// flags u8 (1 video, 2 live, 4 favorite, 8 archived, 16 trashed, 32 no thumbnail) | 0 u8 | colour u32
async fn timeline(_o: Owner, State(st): State<AppState>, headers: HeaderMap, Query(q): Query<TimelineQ>) -> R<Response> {
    let view = q.view.clone().unwrap_or_else(|| "library".into());
    let etag = format!("W/\"{}-{}-{}-{}-{}\"", st.started, st.ctx.generation.load(Ordering::Relaxed), view, q.folder.as_deref().unwrap_or(""), q.album.unwrap_or(0) * 1_000_000 + q.person.unwrap_or(0) + q.from.unwrap_or(0) + (q.s.unwrap_or(0.0) * 1e4 + q.w.unwrap_or(0.0) * 1e2 + q.n.unwrap_or(0.0) + q.e.unwrap_or(0.0)) as i64);
    let etag = etag.replace(|c: char| !c.is_ascii() || c.is_control(), "_");
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    let db = st.ctx.db.clone();
    // "more like this": the nearest photos in the image index, in that order; pets: cats and dogs
    if view == "similar" || view == "pets" {
        let ids = if view == "pets" {
            let (ctx, index) = (st.ctx.clone(), st.index.clone());
            blocking(move || crate::people::pets(&ctx, &index)).await?
        } else {
            crate::dupes::similar(&st.index, q.id.unwrap_or(0), 120)
        };
        let buf = blocking(move || {
            db.read(|c| {
                let mut stmt = c.prepare_cached(&format!("SELECT {RECORD_COLS} FROM asset a WHERE a.id=?1 AND a.status='present' AND a.hidden_part=0"))?;
                let mut out = Vec::with_capacity(32 * ids.len());
                for id in &ids {
                    let mut rows = stmt.query([id])?;
                    if let Some(r) = rows.next()? {
                        write_record(&mut out, r)?;
                    }
                }
                Ok(out)
            })
        })
        .await?;
        let mut res = Response::new(Body::from(buf));
        let h = res.headers_mut();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
        h.insert(header::ETAG, HeaderValue::from_str(&format!("{}-{}\"", etag.trim_end_matches('"'), q.id.unwrap_or(0))).unwrap());
        return Ok(res);
    }
    let buf = blocking(move || {
        db.read(|c| {
            let base = format!("SELECT {RECORD_COLS} FROM asset a");
            let (sql, args): (String, Vec<rusqlite::types::Value>) = match view.as_str() {
                "favorites" => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.favorite=1 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
                "archive" => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.archived=1 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
                "videos" => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.kind='video' AND a.archived=0 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
                "live" => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.kind='live' AND a.archived=0 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
                "trash" => (format!("{base} WHERE a.status='trashed' AND a.hidden_part=0 ORDER BY a.trashed_at DESC, a.id DESC"), vec![]),
                "private" => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.private=1 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
                "missing" => (format!("{base} WHERE a.status='missing' ORDER BY a.taken_at DESC"), vec![]),
                "folder" => (
                    format!("{base} JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE f.folder=?1 AND a.status='present' AND a.hidden_part=0 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"),
                    vec![q.folder.clone().unwrap_or_default().into()],
                ),
                "range" => (
                    format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.archived=0 AND a.taken_at >= ?1 AND a.taken_at < ?2 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"),
                    vec![q.from.unwrap_or(0).into(), q.to.unwrap_or(0).into()],
                ),
                "bbox" => (
                    format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.archived=0 AND a.lat BETWEEN ?1 AND ?2 AND a.lon BETWEEN ?3 AND ?4 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"),
                    vec![q.s.unwrap_or(0.0).into(), q.n.unwrap_or(0.0).into(), q.w.unwrap_or(0.0).into(), q.e.unwrap_or(0.0).into()],
                ),
                "person" => (
                    format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.id IN (SELECT asset_id FROM face WHERE person_id=?1) ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"),
                    vec![q.person.unwrap_or(0).into()],
                ),
                "album" => (
                    format!("{base} JOIN album_asset aa ON aa.asset_id=a.id WHERE aa.album_id=?1 AND a.status='present' ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"),
                    vec![q.album.unwrap_or(0).into()],
                ),
                _ => (format!("{base} WHERE a.status='present' AND a.hidden_part=0 AND a.archived=0 ORDER BY a.taken_src='mtime', a.taken_at DESC, a.id DESC"), vec![]),
            };
            let mut stmt = c.prepare_cached(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(args))?;
            let mut out: Vec<u8> = Vec::with_capacity(32 * 12000);
            while let Some(r) = rows.next()? {
                write_record(&mut out, r)?;
            }
            Ok(out)
        })
    })
    .await?;
    let mut res = Response::new(Body::from(buf));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    h.insert(header::ETAG, HeaderValue::from_str(&etag).unwrap());
    Ok(res)
}

const RECORD_COLS: &str = "a.id, coalesce(a.thumb_key,0), a.taken_at, a.width, a.height, coalesce(a.duration_ms,0), a.kind, a.favorite, a.archived, a.status, a.thumbs_ok, coalesce(a.avg_color, 8421504), a.taken_src, EXISTS (SELECT 1 FROM asset s WHERE s.stack_id=a.id AND s.status='present'),
    (SELECT f.folder FROM file f WHERE f.asset_id=a.id AND f.role='main' LIMIT 1), a.private";

/// One 32-byte timeline record from a row selected with RECORD_COLS.
fn write_record(out: &mut Vec<u8>, r: &rusqlite::Row) -> rusqlite::Result<()> {
    let id: i64 = r.get(0)?;
    let key: i64 = r.get(1)?;
    let taken: i64 = r.get(2)?;
    let (mut w, mut h): (i64, i64) = (r.get(3)?, r.get(4)?);
    if w <= 0 || h <= 0 {
        (w, h) = (4, 3);
    }
    while w > 65535 || h > 65535 {
        w /= 2;
        h /= 2;
    }
    let dur = (r.get::<_, i64>(5)? / 1000).clamp(0, 65535) as u16;
    let kind: String = r.get(6)?;
    let mut flags = 0u8;
    if kind == "video" { flags |= 1 }
    if kind == "live" { flags |= 2 }
    if r.get::<_, i64>(7)? != 0 { flags |= 4 }
    if r.get::<_, i64>(8)? != 0 { flags |= 8 }
    if r.get::<_, String>(9)? == "trashed" { flags |= 16 }
    if r.get::<_, i64>(10)? == 0 { flags |= 32 }
    if r.get::<_, String>(12)? == "mtime" { flags |= 64 }
    if r.get::<_, i64>(13)? != 0 { flags |= 128 }
    let color = r.get::<_, i64>(11)? as u32;
    out.extend_from_slice(&(id as u32).to_le_bytes());
    out.extend_from_slice(&(key as u64).to_le_bytes());
    out.extend_from_slice(&taken.to_le_bytes());
    out.extend_from_slice(&(w as u16).to_le_bytes());
    out.extend_from_slice(&(h as u16).to_le_bytes());
    out.extend_from_slice(&dur.to_le_bytes());
    out.push(flags);
    // flags2: 1 = a screenshot, graphic or document (never chosen as a day's lead photo)
    let folder: Option<String> = r.get(14)?;
    // flags2: 2 = private (an ID document, a card...: kept off Home, Memories and share links)
    let graphic = folder.is_some_and(|f| f.starts_with("Screenshots") || f.starts_with("Memes") || f.starts_with("Documents"));
    let private = r.get::<_, i64>(15)? != 0;
    out.push(graphic as u8 | (private as u8) << 1);
    out.extend_from_slice(&color.to_le_bytes());
    Ok(())
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<i64>,
}

async fn thumbhashes(_o: Owner, State(st): State<AppState>, Json(b): Json<Ids>) -> R<Json<Value>> {
    if b.ids.len() > 2000 {
        return Err(ApiError::bad(lang::t("photos.api.too_many_ids", "too many ids", &[])));
    }
    let db = st.ctx.db.clone();
    let m = blocking(move || {
        db.read(|c| {
            use base64::Engine;
            let mut q = c.prepare_cached("SELECT thumbhash FROM asset WHERE id=?1")?;
            let mut m = serde_json::Map::new();
            for id in b.ids {
                if let Some(Some(h)) = q.query_row([id], |r| r.get::<_, Option<Vec<u8>>>(0)).optional()? {
                    m.insert(id.to_string(), Value::String(base64::engine::general_purpose::STANDARD.encode(h)));
                }
            }
            Ok(m)
        })
    })
    .await?;
    Ok(Json(Value::Object(m)))
}

/// What the list view shows per row, for a screenful of ids at a time: file name, folder, size (main
/// file, or the trashed copy), place, camera and caption.
async fn briefs(_o: Owner, State(st): State<AppState>, Json(b): Json<Ids>) -> R<Json<Value>> {
    if b.ids.len() > 1000 {
        return Err(ApiError::bad(lang::t("photos.api.too_many_ids", "too many ids", &[])));
    }
    let db = st.ctx.db.clone();
    let m = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare_cached(
                "SELECT coalesce(f.rel_path, t.orig_path), coalesce(f.size, t.size), p.name, a.make, a.model, a.description
                 FROM asset a
                 LEFT JOIN file f ON f.asset_id=a.id AND f.role='main'
                 LEFT JOIN trash_item t ON f.asset_id IS NULL AND t.asset_id=a.id AND t.role='main'
                 LEFT JOIN place p ON p.id=a.place_id
                 WHERE a.id=?1 LIMIT 1",
            )?;
            let mut m = serde_json::Map::new();
            for id in b.ids {
                let row = q
                    .query_row([id], |r| {
                        let path: Option<String> = r.get(0)?;
                        let (folder, name) = match path.as_deref().and_then(|p| p.rsplit_once('/')) {
                            Some((f, n)) => (f.to_string(), n.to_string()),
                            None => (String::new(), path.clone().unwrap_or_default()),
                        };
                        let make: Option<String> = r.get(3)?;
                        let model: Option<String> = r.get(4)?;
                        // "Apple iPhone 15 Pro" style, without repeating the maker inside the model
                        let camera = match (make, model) {
                            (Some(mk), Some(md)) if md.to_lowercase().starts_with(&mk.to_lowercase()) => Some(md),
                            (Some(mk), Some(md)) => Some(format!("{mk} {md}")),
                            (mk, md) => md.or(mk),
                        };
                        Ok(json!({"name": name, "folder": folder, "size": r.get::<_, Option<i64>>(1)?, "place": r.get::<_, Option<String>>(2)?,
                                  "camera": camera, "caption": r.get::<_, Option<String>>(5)?}))
                    })
                    .optional()?;
                if let Some(v) = row {
                    m.insert(id.to_string(), v);
                }
            }
            Ok(m)
        })
    })
    .await?;
    Ok(Json(Value::Object(m)))
}

/// Where each line of text sits on the photo, for selecting and copying it there: `q` the corners in
/// reading order as fractions of the picture, `w` each word's span along the line, `r` right to left.
async fn asset_lines(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let raw: Option<String> = blocking(move || {
        db.read(|c| {
            Ok(c.query_row(
                "SELECT o.lines FROM ocr o JOIN asset a ON a.id=o.asset_id WHERE o.asset_id=?1 AND o.thumb_key=a.thumb_key",
                [id], |r| r.get(0)).optional()?.flatten())
        })
    })
    .await?;
    let lines: Value = raw.and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_else(|| json!([]));
    Ok(Json(json!({ "lines": lines })))
}

async fn asset(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let a = c.query_row(
                "SELECT id, kind, status, taken_at, tz_offset, taken_src, width, height, orientation, duration_ms, mime, make, model, lens,
                        fnumber, exposure, iso, focal, lat, lon, alt, description, video_codec, favorite, archived, thumb_key, live_video_id, trashed_at, thumbs_ok
                 FROM asset WHERE id=?1",
                [id],
                |r| {
                    Ok(json!({
                        "id": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "status": r.get::<_, String>(2)?,
                        "taken_at": r.get::<_, i64>(3)?, "tz_offset": r.get::<_, Option<i64>>(4)?, "taken_src": r.get::<_, String>(5)?,
                        "width": r.get::<_, i64>(6)?, "height": r.get::<_, i64>(7)?, "orientation": r.get::<_, i64>(8)?,
                        "duration_ms": r.get::<_, Option<i64>>(9)?, "mime": r.get::<_, String>(10)?,
                        "make": r.get::<_, Option<String>>(11)?, "model": r.get::<_, Option<String>>(12)?, "lens": r.get::<_, Option<String>>(13)?,
                        "fnumber": r.get::<_, Option<f64>>(14)?, "exposure": r.get::<_, Option<f64>>(15)?, "iso": r.get::<_, Option<i64>>(16)?,
                        "focal": r.get::<_, Option<f64>>(17)?, "lat": r.get::<_, Option<f64>>(18)?, "lon": r.get::<_, Option<f64>>(19)?,
                        "alt": r.get::<_, Option<f64>>(20)?, "description": r.get::<_, Option<String>>(21)?, "video_codec": r.get::<_, Option<String>>(22)?,
                        "favorite": r.get::<_, i64>(23)? != 0, "archived": r.get::<_, i64>(24)? != 0,
                        "key": format!("{:016x}", r.get::<_, Option<i64>>(25)?.unwrap_or(0) as u64),
                        "live_video_id": r.get::<_, Option<i64>>(26)?, "trashed_at": r.get::<_, Option<i64>>(27)?, "thumbs_ok": r.get::<_, i64>(28)? != 0,
                    }))
                },
            ).optional()?;
            let Some(mut a) = a else { return Ok(None) };
            let mut q = c.prepare("SELECT rel_path, size, role, mtime_ns FROM file WHERE asset_id=?1 ORDER BY role")?;
            let files: Vec<Value> = q.query_map([id], |r| Ok(json!({"path": r.get::<_, String>(0)?, "size": r.get::<_, i64>(1)?, "role": r.get::<_, String>(2)?, "mtime": r.get::<_, i64>(3)? / 1_000_000_000})))?
                .collect::<Result<_, _>>()?;
            let mut q = c.prepare("SELECT orig_path, size, role FROM trash_item WHERE asset_id=?1")?;
            let trash: Vec<Value> = q.query_map([id], |r| Ok(json!({"path": r.get::<_, String>(0)?, "size": r.get::<_, i64>(1)?, "role": r.get::<_, String>(2)?})))?
                .collect::<Result<_, _>>()?;
            let mut q = c.prepare("SELECT al.id, al.name FROM album al JOIN album_asset aa ON aa.album_id=al.id WHERE aa.asset_id=?1 ORDER BY al.name")?;
            let albums: Vec<Value> = q.query_map([id], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?})))?.collect::<Result<_, _>>()?;
            let mut q = c.prepare("SELECT f.id, f.person_id, p.name, f.x, f.y, f.w, f.h FROM face f LEFT JOIN person p ON p.id=f.person_id WHERE f.asset_id=?1 ORDER BY f.x")?;
            let faces: Vec<Value> = q.query_map([id], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "person_id": r.get::<_, Option<i64>>(1)?, "name": r.get::<_, Option<String>>(2)?,
                "x": r.get::<_, f64>(3)?, "y": r.get::<_, f64>(4)?, "w": r.get::<_, f64>(5)?, "h": r.get::<_, f64>(6)?})))?.collect::<Result<_, _>>()?;
            let place: Option<Value> = c.query_row(
                "SELECT p.name, p.name_fr, p.name_ar, p.admin1, p.country FROM asset a JOIN place p ON p.id=a.place_id WHERE a.id=?1",
                [id],
                |r| Ok(json!({"name": r.get::<_, String>(0)?, "name_fr": r.get::<_, Option<String>>(1)?, "name_ar": r.get::<_, Option<String>>(2)?,
                    "admin1": r.get::<_, Option<String>>(3)?, "country": r.get::<_, Option<String>>(4)?})),
            ).optional()?;
            let o = a.as_object_mut().unwrap();
            o.insert("place".into(), place.unwrap_or(Value::Null));
            let raw: Option<i64> = c.query_row("SELECT id FROM asset WHERE stack_id=?1 AND status='present' LIMIT 1", [id], |r| r.get(0)).optional()?;
            o.insert("raw_id".into(), json!(raw));
            o.insert("edited".into(), Value::Bool(c.query_row("SELECT 1 FROM edit WHERE asset_id=?1", [id], |_| Ok(())).optional()?.is_some()));
            let (private, private_by, private_reason): (i64, Option<String>, Option<String>) =
                c.query_row("SELECT private, private_by, private_reason FROM asset WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            o.insert("private".into(), json!(private != 0));
            o.insert("private_by".into(), json!(private_by));
            o.insert("private_reason".into(), json!(private_reason)); // localized below, on the request's task
            let text: Option<String> = c.query_row("SELECT text FROM ocr WHERE asset_id=?1", [id], |r| r.get(0)).optional()?;
            o.insert("text".into(), json!(text));
            // the text can be selected on the photo itself (lines read from the current thumbnail)
            let lines: bool = c.query_row(
                "SELECT EXISTS (SELECT 1 FROM ocr o JOIN asset a ON a.id=o.asset_id WHERE o.asset_id=?1 AND o.lines IS NOT NULL AND o.thumb_key=a.thumb_key)",
                [id], |r| r.get(0))?;
            o.insert("lines".into(), json!(lines));
            let caption: Option<String> = c.query_row("SELECT text FROM caption WHERE asset_id=?1", [id], |r| r.get(0)).optional()?;
            o.insert("caption".into(), json!(caption));
            o.insert("faces".into(), Value::Array(faces));
            o.insert("files".into(), Value::Array(files));
            o.insert("trash_files".into(), Value::Array(trash));
            o.insert("albums".into(), Value::Array(albums));
            // backed up from a phone: which one, and when
            o.insert("backup".into(), crate::backup::source_of(c, id)?);
            if let Some(v) = o.get("live_video_id").and_then(|v| v.as_i64()) {
                let codec: Option<String> = c.query_row("SELECT video_codec FROM asset WHERE id=?1", [v], |r| r.get(0)).optional()?.flatten();
                o.insert("live_video_codec".into(), json!(codec));
            }
            Ok(Some(a))
        })
    })
    .await?;
    let v = v.map(|mut a| {
        if let Some(r) = a["private_reason"].as_str().map(crate::reasons::private) {
            a["private_reason"] = json!(r);
        }
        a
    });
    v.map(Json).ok_or_else(ApiError::not_found)
}

// ---------- actions ----------

#[derive(Deserialize)]
struct FlagsBody {
    ids: Vec<i64>,
    favorite: Option<bool>,
    archived: Option<bool>,
    /// the owner marks a photo private or not; Photos never overrides that choice
    private: Option<bool>,
}

async fn set_flags(_o: Owner, State(st): State<AppState>, Json(b): Json<FlagsBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let n = blocking(move || {
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            let mut n = 0;
            for id in &b.ids {
                if let Some(f) = b.favorite {
                    n += tx.execute("UPDATE asset SET favorite=?2, updated_at=?3 WHERE id=?1", params![id, f as i64, db::now()])?;
                }
                if let Some(a) = b.archived {
                    n += tx.execute("UPDATE asset SET archived=?2, updated_at=?3 WHERE id=?1", params![id, a as i64, db::now()])?;
                }
                if let Some(p) = b.private {
                    n += tx.execute(
                        "UPDATE asset SET private=?2, private_by='owner', private_reason=CASE WHEN ?2 THEN 'marked private by you' ELSE NULL END, updated_at=?3 WHERE id=?1",
                        params![id, p as i64, db::now()],
                    )?;
                }
            }
            tx.commit()?;
            Ok(n)
        })
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"changed": n})))
}

fn pre_bulk_backup(ctx: &Ctx, n: usize) {
    if n >= 50 {
        let dir = ctx.appdata.join("db-backups");
        let _ = std::fs::create_dir_all(&dir);
        if let Err(e) = ctx.db.backup_to(&dir.join(format!("catalog-before-bulk-{}.db", db::now()))) {
            tracing::warn!("pre-bulk backup: {e:#}");
        }
    }
}

async fn trash(_o: Owner, State(st): State<AppState>, Json(b): Json<Ids>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let n = blocking(move || {
        pre_bulk_backup(&ctx, b.ids.len());
        fileops::trash(&ctx, &b.ids, &bt)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"trashed": n, "batch": batch})))
}

async fn restore(_o: Owner, State(st): State<AppState>, Json(b): Json<Ids>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let n = blocking(move || fileops::restore(&ctx, &b.ids, &bt)).await?;
    st.ctx.bump();
    Ok(Json(json!({"restored": n, "batch": batch})))
}

async fn empty_trash(_o: Owner, State(st): State<AppState>, headers: HeaderMap) -> R<Json<Value>> {
    if !auth::can(&st, &headers, "purge") {
        return Err(ApiError(StatusCode::FORBIDDEN, lang::t("photos.api.no_purge", "Your OwnWing role doesn't allow deleting photos for good.", &[])));
    }
    let ctx = st.ctx.clone();
    let n = blocking(move || {
        pre_bulk_backup(&ctx, 50);
        fileops::purge(&ctx, 0)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"deleted": n})))
}

#[derive(Deserialize)]
struct MoveBody {
    ids: Vec<i64>,
    folder: String,
}

async fn move_assets(_o: Owner, State(st): State<AppState>, Json(b): Json<MoveBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let n = blocking(move || {
        pre_bulk_backup(&ctx, b.ids.len());
        fileops::move_to(&ctx, &b.ids, &b.folder, &bt)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"moved": n, "batch": batch})))
}

#[derive(Deserialize)]
struct MetaBody {
    ids: Vec<i64>,
    #[serde(flatten)]
    change: MetaChange,
}

async fn meta(_o: Owner, State(st): State<AppState>, Json(b): Json<MetaBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let wake = st.wake_jobs.clone();
    let n = blocking(move || {
        pre_bulk_backup(&ctx, b.ids.len());
        fileops::write_meta(&ctx, &b.ids, &b.change, &bt)
    })
    .await?;
    st.ctx.bump();
    wake();
    Ok(Json(json!({"changed": n, "batch": batch})))
}

#[derive(Deserialize)]
struct RenameBody {
    name: String,
}

async fn rename(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<RenameBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let rel = blocking(move || fileops::rename(&ctx, id, &b.name, &bt)).await?;
    st.ctx.bump();
    Ok(Json(json!({"path": rel, "batch": batch})))
}

// ---------- folders ----------

#[derive(Deserialize)]
struct FolderQ {
    path: Option<String>,
}

async fn folders(_o: Owner, State(st): State<AppState>, Query(q): Query<FolderQ>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let path = q.path.unwrap_or_default().trim_matches('/').to_string();
    let v = blocking(move || {
        db.read(|c| {
            // every folder with its own count and newest photo, then rolled up to the children of `path`
            let mut q = c.prepare(
                "SELECT f.folder, count(*), max(a.taken_at),
                        (SELECT a2.thumb_key FROM file f2 JOIN asset a2 ON a2.id=f2.asset_id WHERE f2.folder=f.folder AND f2.role='main' AND a2.status='present' AND a2.hidden_part=0 AND a2.thumbs_ok=1 ORDER BY a2.taken_at DESC LIMIT 1)
                 FROM file f JOIN asset a ON a.id=f.asset_id WHERE f.role='main' AND a.status='present' AND a.hidden_part=0 GROUP BY f.folder",
            )?;
            let rows: Vec<(String, i64, i64, Option<i64>)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
            let mut children: std::collections::BTreeMap<String, (i64, i64, Option<i64>)> = Default::default();
            let mut own = 0;
            for (folder, n, latest, key) in rows {
                if folder == path {
                    own = n;
                    continue;
                }
                let Some(rest) = folder.strip_prefix(&prefix).filter(|_| folder.starts_with(&prefix) || prefix.is_empty()) else { continue };
                let child = rest.split('/').next().unwrap_or(rest).to_string();
                let e = children.entry(child).or_insert((0, 0, None));
                e.0 += n;
                if latest > e.1 {
                    e.1 = latest;
                    e.2 = key.or(e.2);
                }
            }
            // empty folders on disk too (new ones the owner just made)
            Ok((own, children, prefix))
        })
    })
    .await?;
    let (own, mut children, prefix) = v;
    if let Ok(rd) = std::fs::read_dir(st.ctx.library.join(prefix.trim_end_matches('/'))) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                if let Some(n) = e.file_name().to_str() {
                    if library::in_scope(&format!("{prefix}{n}")) {
                        children.entry(n.to_string()).or_insert((0, 0, None));
                    }
                }
            }
        }
    }
    let list: Vec<Value> = children
        .into_iter()
        .map(|(name, (n, latest, key))| json!({"name": name, "path": format!("{prefix}{name}"), "count": n, "latest": latest, "cover": key.map(|k| format!("{:016x}", k as u64))}))
        .collect();
    Ok(Json(json!({"path": prefix.trim_end_matches('/'), "count": own, "folders": list})))
}

#[derive(Deserialize)]
struct NewFolder {
    path: String,
}

async fn create_folder(_o: Owner, State(st): State<AppState>, Json(b): Json<NewFolder>) -> R<Json<Value>> {
    let f = fileops::valid_folder(&b.path)?;
    if f.is_empty() {
        return Err(ApiError::bad(lang::t("photos.api.bad_folder", "not a valid folder", &[])));
    }
    let abs = st.ctx.library.join(&f);
    blocking(move || {
        std::fs::create_dir_all(&abs)?;
        Ok(())
    })
    .await?;
    Ok(Json(json!({"path": f})))
}

// ---------- albums ----------

async fn albums(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare(
                "SELECT al.id, al.name, al.description, count(a.id), min(a.taken_at), max(a.taken_at),
                        coalesce((SELECT thumb_key FROM asset WHERE id=al.cover_asset_id),
                                 (SELECT a2.thumb_key FROM album_asset x JOIN asset a2 ON a2.id=x.asset_id WHERE x.album_id=al.id AND a2.status='present' ORDER BY a2.taken_at DESC LIMIT 1)),
                        coalesce((SELECT avg_color FROM asset WHERE id=al.cover_asset_id),
                                 (SELECT a2.avg_color FROM album_asset x JOIN asset a2 ON a2.id=x.asset_id WHERE x.album_id=al.id AND a2.status='present' ORDER BY a2.taken_at DESC LIMIT 1))
                 FROM album al LEFT JOIN album_asset aa ON aa.album_id=al.id LEFT JOIN asset a ON a.id=aa.asset_id AND a.status='present'
                 GROUP BY al.id ORDER BY max(a.taken_at) DESC NULLS LAST, al.created_at DESC",
            )?;
            let v: Vec<Value> = q.query_map([], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "description": r.get::<_, Option<String>>(2)?,
                    "count": r.get::<_, i64>(3)?, "from": r.get::<_, Option<i64>>(4)?, "to": r.get::<_, Option<i64>>(5)?,
                    "cover": r.get::<_, Option<i64>>(6)?.map(|k| format!("{:016x}", k as u64)), "color": r.get::<_, Option<i64>>(7)?}))
            })?.collect::<Result<_, _>>()?;
            Ok(v)
        })
    })
    .await?;
    Ok(Json(Value::Array(v)))
}

#[derive(Deserialize)]
struct AlbumBody {
    name: Option<String>,
    description: Option<String>,
    cover_asset_id: Option<i64>,
    ids: Option<Vec<i64>>,
}

async fn create_album(_o: Owner, State(st): State<AppState>, Json(b): Json<AlbumBody>) -> R<Json<Value>> {
    let name = b.name.clone().unwrap_or_default().trim().to_string();
    if name.is_empty() || name.len() > 200 {
        return Err(ApiError::bad(lang::t("photos.api.album_name", "give the album a name", &[])));
    }
    let db = st.ctx.db.clone();
    let id = blocking(move || {
        db.write(|c| {
            let tx = c.transaction()?;
            tx.execute("INSERT INTO album(name, description, created_at, updated_at) VALUES(?1,?2,?3,?3)", params![name, b.description, db::now()])?;
            let id = tx.last_insert_rowid();
            for a in b.ids.unwrap_or_default() {
                tx.execute("INSERT OR IGNORE INTO album_asset(album_id, asset_id, added_at) VALUES(?1,?2,?3)", params![id, a, db::now()])?;
            }
            tx.commit()?;
            Ok(id)
        })
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"id": id})))
}

async fn album(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            Ok(c.query_row("SELECT id, name, description, cover_asset_id FROM album WHERE id=?1", [id], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "description": r.get::<_, Option<String>>(2)?, "cover_asset_id": r.get::<_, Option<i64>>(3)?}))
            }).optional()?)
        })
    })
    .await?;
    v.map(Json).ok_or_else(ApiError::not_found)
}

async fn update_album(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<AlbumBody>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    blocking(move || {
        db.write(|c| {
            if let Some(n) = b.name.as_ref().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
                c.execute("UPDATE album SET name=?2, updated_at=?3 WHERE id=?1", params![id, n, db::now()])?;
            }
            if let Some(d) = &b.description {
                c.execute("UPDATE album SET description=?2, updated_at=?3 WHERE id=?1", params![id, d, db::now()])?;
            }
            if let Some(cv) = b.cover_asset_id {
                c.execute("UPDATE album SET cover_asset_id=?2, updated_at=?3 WHERE id=?1", params![id, cv, db::now()])?;
            }
            Ok(())
        })
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"ok": true})))
}

async fn delete_album(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    blocking(move || db.write(|c| Ok(c.execute("DELETE FROM album WHERE id=?1", [id])?))).await?;
    st.ctx.bump();
    Ok(Json(json!({"ok": true})))
}

async fn album_add(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<Ids>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let n = blocking(move || {
        db.write(|c| {
            let tx = c.transaction()?;
            let mut n = 0;
            for a in b.ids {
                n += tx.execute("INSERT OR IGNORE INTO album_asset(album_id, asset_id, added_at) VALUES(?1,?2,?3)", params![id, a, db::now()])?;
            }
            tx.execute("UPDATE album SET updated_at=?2 WHERE id=?1", params![id, db::now()])?;
            tx.commit()?;
            Ok(n)
        })
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"added": n})))
}

async fn album_remove(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<Ids>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let n = blocking(move || {
        db.write(|c| {
            let mut n = 0;
            for a in b.ids {
                n += c.execute("DELETE FROM album_asset WHERE album_id=?1 AND asset_id=?2", params![id, a])?;
            }
            Ok(n)
        })
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"removed": n})))
}

// ---------- op log ----------

async fn ops(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare(
                "SELECT batch, kind, count(*), max(updated_at), sum(state='done'), sum(state='failed'), sum(state='undone'), min(src), min(dst),
                        (SELECT actor FROM activity WHERE batch=file_op.batch LIMIT 1)
                 FROM file_op WHERE batch IS NOT NULL GROUP BY batch ORDER BY max(id) DESC LIMIT 60",
            )?;
            let v: Vec<Value> = q.query_map([], |r| {
                let mut o = json!({"batch": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "files": r.get::<_, i64>(2)?, "at": r.get::<_, i64>(3)?,
                    "done": r.get::<_, i64>(4)?, "failed": r.get::<_, i64>(5)?, "undone": r.get::<_, i64>(6)?, "src": r.get::<_, Option<String>>(7)?, "dst": r.get::<_, Option<String>>(8)?});
                // done by a coding agent for the person: its name ("Claude Code"); absent otherwise
                if let Some(by) = r.get::<_, Option<String>>(9)? {
                    o["by"] = json!(by);
                }
                Ok(o)
            })?.collect::<Result<_, _>>()?;
            Ok(v)
        })
    })
    .await?;
    Ok(Json(Value::Array(v)))
}

#[derive(Deserialize)]
struct UndoBody {
    batch: String,
}

async fn undo(_o: Owner, State(st): State<AppState>, Json(b): Json<UndoBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let n = blocking(move || fileops::undo(&ctx, &b.batch)).await?;
    st.ctx.bump();
    Ok(Json(json!({"undone": n})))
}

// ---------- media ----------

async fn thumb(_o: Owner, State(st): State<AppState>, Path((key, size)): Path<(String, String)>, req: Request) -> R<Response> {
    if key.len() != 16 || !key.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(size.as_str(), "s" | "m" | "l" | "p") {
        return Err(ApiError::not_found());
    }
    let k = u64::from_str_radix(&key, 16).map_err(|_| ApiError::not_found())? as i64;
    let path = thumbs::path_for(&st.ctx.data, k, &size);
    if !path.exists() {
        // a key the page already knows but whose thumbnails the background worker has not made yet
        // (right after a rotation, an edit or a new upload): make them now instead of a broken image
        let ctx = st.ctx.clone();
        let p2 = path.clone();
        let made = blocking(move || {
            static ON_DEMAND: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _one_at_a_time = ON_DEMAND.lock().unwrap_or_else(|e| e.into_inner());
            if p2.exists() {
                return Ok(true);
            }
            let id: Option<i64> = ctx.db.read(|c| Ok(c.query_row("SELECT id FROM asset WHERE thumb_key=?1 AND status='present' LIMIT 1", [k], |r| r.get(0)).optional()?))?;
            match id {
                Some(id) => {
                    thumbs::generate(&ctx, id)?;
                    Ok(p2.exists())
                }
                None => Ok(false),
            }
        })
        .await
        .unwrap_or(false);
        if !made {
            return Err(ApiError::not_found());
        }
    }
    let mut res = serve_derived(&path, req).await;
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=31536000, immutable"));
    Ok(res)
}

fn main_file(ctx: &Ctx, id: i64) -> anyhow::Result<(String, i64, Option<String>)> {
    ctx.db.read(|c| {
        Ok(c.query_row(
            "SELECT f.rel_path, coalesce(a.thumb_key,0), a.video_codec FROM asset a JOIN file f ON f.asset_id=a.id AND f.role='main' WHERE a.id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    })
}

/// On every media answer (library files, thumbnails, faces, derived JPEGs and videos, the public
/// variants): no type sniffing, and if one is ever opened as a page, a sandbox with nothing allowed.
fn media_headers(res: &mut Response) {
    let h = res.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'"));
}

/// A file Photos made itself under its data folder (thumbnails, faces, full JPEGs, video proxies).
async fn serve_derived(path: &std::path::Path, req: Request) -> Response {
    let mut res = ServeFile::new(path).oneshot(req).await.unwrap_or_else(|e| match e {}).map(Body::new);
    media_headers(&mut res);
    res
}

/// A file of the library (a person can change what is there over SMB): opened without following
/// a symlink and only when it really lies inside the library (`library::open_inside`), then served
/// from that open file (with ranges). The type comes from the extension's allowlist
/// (`media::content_type`); anything else goes as `application/octet-stream`, an attachment.
/// `as_type` overrides an allowlisted type (a QuickTime H.264 sent as video/mp4).
async fn serve_library(st: &AppState, rel: &str, as_type: Option<&'static str>, disposition: Option<&str>, req: Request) -> R<Response> {
    let ext = library::ext_of(rel).unwrap_or_default();
    let allowed = media::content_type(&ext);
    let ct = allowed.map(|t| as_type.unwrap_or(t)).unwrap_or("application/octet-stream");
    let (root, r) = (st.ctx.library.clone(), rel.to_string());
    let opened = tokio::task::spawn_blocking(move || library::open_inside(&root, &r)).await.map_err(|e| ApiError::internal(anyhow!(e)))?;
    let opened = match opened {
        Ok(o) => o,
        Err(e) => {
            tracing::warn!("not serving {rel}: {e:#}");
            return Err(ApiError::not_found());
        }
    };
    let mime: mime::Mime = ct.parse().unwrap_or(mime::APPLICATION_OCTET_STREAM);
    // ServeFile opens the fd path again: the same inode, whatever the name points at by then
    let mut res = ServeFile::new_with_mime(opened.fd_path(), &mime).oneshot(req).await.unwrap_or_else(|e| match e {}).map(Body::new);
    drop(opened);
    let name = urlencode(&library::name_of(rel).replace('"', ""));
    let disposition = if allowed.is_some() { disposition.map(|d| format!("{d}; filename*=UTF-8''{name}")) } else { Some(format!("attachment; filename*=UTF-8''{name}")) };
    if let Some(v) = disposition.and_then(|d| HeaderValue::from_str(&d).ok()) {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    media_headers(&mut res);
    Ok(res)
}

async fn original(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, req: Request) -> R<Response> {
    let ctx = st.ctx.clone();
    let (rel, _, _) = blocking(move || main_file(&ctx, id)).await?;
    let mut res = serve_library(&st, &rel, None, Some("inline"), req).await?;
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    Ok(res)
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Full resolution for zooming: the original when browsers can show it, else a cached JPEG.
async fn full(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, req: Request) -> R<Response> {
    let ctx = st.ctx.clone();
    let (rel, key, _) = blocking(move || main_file(&ctx, id)).await?;
    let ext = library::ext_of(&rel).unwrap_or_default();
    let mut res = if media::browser_image(&ext) {
        serve_library(&st, &rel, None, None, req).await?
    } else {
        let ctx = st.ctx.clone();
        let path = blocking(move || media::full_jpeg(&ctx, &rel, key)).await?;
        serve_derived(&path, req).await
    };
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    Ok(res)
}

#[derive(Deserialize)]
struct VideoQ {
    /// the browser can play HEVC (Safari)
    hevc: Option<u8>,
}

async fn video(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Query(q): Query<VideoQ>, req: Request) -> R<Response> {
    let ctx = st.ctx.clone();
    let (rel, key, codec) = blocking(move || main_file(&ctx, id)).await?;
    let hevc = codec.as_deref().is_some_and(|c| c.starts_with("hvc") || c.starts_with("hev"));
    let direct = media::browser_video(codec.as_deref()) || (hevc && q.hevc == Some(1));
    if direct {
        // H.264 in a .mov plays everywhere when called MP4
        let as_type = (library::ext_of(&rel).as_deref() == Some("mov") && q.hevc != Some(1)).then_some("video/mp4");
        let mut res = serve_library(&st, &rel, as_type, None, req).await?;
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
        return Ok(res);
    }
    proxy_video(&st, id, key, req).await
}

/// The browser-playable copy of a video (`media::make_proxy`: H.264, no metadata), or 202 while it
/// is being made (first in line).
async fn proxy_video(st: &AppState, id: i64, key: i64, req: Request) -> R<Response> {
    let proxy = media::proxy_path(&st.ctx, key);
    if !proxy.exists() {
        // queue it first in line and tell the client to come back
        let db = st.ctx.db.clone();
        blocking(move || {
            db.write(|c| {
                c.execute("INSERT INTO job(kind, asset_id, created_at, run_after) VALUES('proxy', ?1, ?2, -1) ON CONFLICT(kind, asset_id) DO UPDATE SET run_after=-1, state='queued'", params![id, db::now()])?;
                Ok(())
            })
        })
        .await?;
        (st.wake_jobs)();
        let mut res = (StatusCode::ACCEPTED, Json(json!({"preparing": true}))).into_response();
        res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("3"));
        return Ok(res);
    }
    let mut res = ServeFile::new_with_mime(&proxy, &"video/mp4".parse().unwrap_or(mime::APPLICATION_OCTET_STREAM)).oneshot(req).await.unwrap_or_else(|e| match e {}).map(Body::new);
    media_headers(&mut res);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    Ok(res)
}

// ---------- smart search ----------

#[derive(Deserialize)]
struct SearchQ {
    #[serde(default)]
    q: String,
    sort: Option<String>,
    /// the search every OwnWing app answers (packages/contracts/workspace § Search): with it, JSON hits, at
    /// most this many (1..50, default 20); without it, Photos' own binary records
    limit: Option<String>,
}

/// What a search found: the binary records (best first, or newest first), how the question was
/// read (language, translation, chips and what was left of it).
type Found = (Vec<u8>, String, Option<String>, usize, Vec<crate::query::Chip>, String);

/// Search: exact matches in names, folders, captions, places and people first, then what the
/// image model finds for the words (typed in English, French or Arabic). Same binary records as
/// the timeline; headers say how the query was understood. With `limit`, the shared JSON hits
/// instead ([`search_hits`]).
async fn search(_o: Owner, State(st): State<AppState>, Query(q): Query<SearchQ>) -> R<Response> {
    let text = q.q.trim().to_string();
    if let Some(limit) = q.limit.as_deref() {
        return search_hits(&st, text, limit).await;
    }
    if text.is_empty() {
        return Err(ApiError::bad(lang::t("photos.api.search_empty", "type something to search for", &[])));
    }
    let (index, ctx) = (st.index.clone(), st.ctx.clone());
    let by_date = q.sort.as_deref() == Some("date");
    let (buf, lang, translated, n, chips, rest) = blocking(move || run_search(&ctx, &index, &text, by_date)).await?;
    let mut res = Response::new(Body::from(buf));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    h.insert("x-search-count", HeaderValue::from_str(&n.to_string()).unwrap());
    if !lang.is_empty() {
        h.insert("x-search-lang", HeaderValue::from_str(&lang).unwrap());
    }
    if let Some(t) = translated.and_then(|t| HeaderValue::from_str(&urlencode(&t)).ok()) {
        h.insert("x-search-translated", t);
    }
    if !chips.is_empty() {
        if let Ok(v) = HeaderValue::from_str(&urlencode(&serde_json::to_string(&json!({"chips": chips, "rest": rest})).unwrap_or_default())) {
            h.insert("x-search-read", v);
        }
    }
    Ok(res)
}

/// The search every OwnWing app answers (packages/contracts/workspace § Search, fixture
/// `packages/contracts/photos/search-hits.json`): the same search as Photos' own, its best `limit` matches
/// as `{app, items:[{id, title, subtitle?, kind, url, date, thumb}]}`. `url` opens the photo over
/// the same search on Photos' web (`/search?q=…&photo=<id>`), `thumb` is its small thumbnail
/// (`/t/<key>/s`); both are paths on Photos' address. An empty question finds nothing; a private
/// photo is never a hit.
async fn search_hits(st: &AppState, text: String, limit: &str) -> R<Response> {
    let limit = limit.trim().parse::<usize>().map(|n| n.clamp(1, 50)).unwrap_or(20);
    let app = st.ownwing_id.client.clone();
    if text.is_empty() {
        return Ok(Json(json!({ "app": app, "items": [] })).into_response());
    }
    let (index, ctx) = (st.index.clone(), st.ctx.clone());
    // the place's name in the person's language where the catalogue has it (read here: the
    // blocking thread has no request language)
    let name_col = match lang::code() {
        "fr" => "coalesce(p.name_fr, p.name)",
        "ar" => "coalesce(p.name_ar, p.name)",
        _ => "p.name",
    };
    let items = blocking(move || {
        let (buf, ..) = run_search(&ctx, &index, &text, false)?;
        let ids: Vec<i64> = buf.chunks_exact(32).map(|r| u32::from_le_bytes(r[0..4].try_into().unwrap()) as i64).collect();
        let q = urlencode(&text);
        ctx.db.read(|c| {
            let mut stmt = c.prepare_cached(&format!(
                "SELECT a.kind, a.taken_at, a.tz_offset, coalesce(a.thumb_key,0), f.rel_path, (SELECT text FROM caption WHERE asset_id=a.id), {name_col}, p.country
                 FROM asset a LEFT JOIN file f ON f.asset_id=a.id AND f.role='main' LEFT JOIN place p ON p.id=a.place_id WHERE a.id=?1 AND a.private=0 LIMIT 1"
            ))?;
            let mut items = Vec::with_capacity(limit);
            for id in ids {
                if items.len() == limit {
                    break;
                }
                // a private photo (an ID document, a card) never leaves Photos' own search
                let row = stmt
                    .query_row([id], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, i64>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, Option<String>>(4)?,
                            r.get::<_, Option<String>>(5)?,
                            r.get::<_, Option<String>>(6)?,
                            r.get::<_, Option<String>>(7)?,
                        ))
                    })
                    .optional()?;
                let Some((kind, taken, tz, key, rel, caption, place, country)) = row else { continue };
                let name = rel.as_deref().and_then(|r| r.rsplit('/').next()).filter(|n| !n.is_empty()).map(str::to_string);
                let title = name.or(caption).unwrap_or_else(|| id.to_string());
                // taken_at is the wall clock where it was taken: its offset, else this server's
                let utc = taken - tz.map(|m| m * 60).unwrap_or_else(|| crate::dates::local_offset_secs(taken));
                let day = time::OffsetDateTime::from_unix_timestamp(taken).ok().map(|d| format!("{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day()));
                let place = match (place, country) {
                    (Some(p), Some(c)) if !c.is_empty() && c != p => Some(format!("{p}, {c}")),
                    (Some(p), _) => Some(p),
                    (None, c) => c,
                };
                let subtitle = [day, place].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                let mut hit = json!({
                    "id": id.to_string(),
                    "title": title,
                    "kind": if kind == "video" { "video" } else { "photo" },
                    "url": format!("/search?q={q}&photo={id}"),
                    "date": utc * 1000,
                    "thumb": format!("/t/{:016x}/s", key as u64),
                });
                if !subtitle.is_empty() {
                    hit["subtitle"] = json!(subtitle);
                }
                items.push(hit);
            }
            Ok(items)
        })
    })
    .await?;
    let mut res = Json(json!({ "app": app, "items": items })).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    Ok(res)
}

/// The search itself, for both answers (blocking).
fn run_search(ctx: &Ctx, index: &crate::ml::SharedIndex, text: &str, by_date: bool) -> anyhow::Result<Found> {
    let db = &ctx.db;
    // who, where, when and what kind, read from the question; the rest is for the image model
    let now = db::now() + crate::dates::local_offset_secs(db::now());
    let parsed = crate::query::parse(ctx, text, now)?;
    if parsed.has_filters() {
        let (buf, lang, translated, n) = filtered_search(db, index, &parsed, by_date)?;
        return Ok((buf, lang, translated, n, parsed.chips, parsed.rest));
    }
    // 1. words that appear in file names, folders, captions, places or people
    let words: Vec<i64> = if text.chars().count() >= 3 {
        let phrase = format!("\"{}\"", text.replace('"', ""));
        db.read(|c| {
            let mut st = c.prepare("SELECT rowid FROM fts_asset WHERE fts_asset MATCH ?1 ORDER BY rank LIMIT 300")?;
            let v = st.query_map([phrase], |r| r.get(0))?.filter_map(|x| x.ok()).collect::<Vec<i64>>();
            Ok(v)
        }).unwrap_or_default()
    } else {
        vec![]
    };
    // 2. what the image model sees
    let (mut lang, mut translated) = (String::new(), None);
    let mut visual: Vec<(i64, f32)> = vec![];
    if crate::ml::ml_available() {
        match crate::ml::embed_text(&text) {
            Ok(qv) => {
                lang = qv.lang.clone();
                translated = qv.translated.clone();
                let ix = index.read().unwrap();
                let top = crate::ml::search(&ix, &qv.vector, 600);
                if let Some(best) = top.first().map(|t| t.1) {
                    // SigLIP scores are small; keep what is close to the best match
                    let floor = (best - 0.06).max(best * 0.6);
                    visual = top.into_iter().filter(|t| t.1 >= floor).take(400).collect();
                }
            }
            Err(e) => tracing::warn!("search embedding: {e:#}"),
        }
    }
    // a French or Arabic query also matches the English descriptions through its translation
    let described: Vec<i64> = match translated.as_deref().filter(|t| t.chars().count() >= 3) {
        Some(t) => {
            let phrase = format!("caption : \"{}\"", t.replace('"', ""));
            db.read(|c| {
                let mut st = c.prepare("SELECT rowid FROM fts_asset WHERE fts_asset MATCH ?1 ORDER BY rank LIMIT 200")?;
                let v = st.query_map([phrase], |r| r.get(0))?.filter_map(|x| x.ok()).collect::<Vec<i64>>();
                Ok(v)
            }).unwrap_or_default()
        }
        None => vec![],
    };
    let mut seen = std::collections::HashSet::new();
    let mut ids: Vec<i64> = Vec::new();
    for id in words.iter().copied().chain(described).chain(visual.iter().map(|v| v.0)) {
        if seen.insert(id) {
            ids.push(id);
        }
    }
    let buf = db.read(|c| {
        let mut stmt = c.prepare_cached(&format!("SELECT {RECORD_COLS} FROM asset a WHERE a.id=?1 AND a.status='present' AND a.hidden_part=0"))?;
        let mut rows: Vec<(i64, Vec<u8>)> = Vec::with_capacity(ids.len());
        for id in &ids {
            let mut q = stmt.query([id])?;
            if let Some(r) = q.next()? {
                let mut b = Vec::with_capacity(32);
                write_record(&mut b, r)?;
                let taken = i64::from_le_bytes(b[12..20].try_into().unwrap());
                rows.push((taken, b));
            }
        }
        if by_date {
            rows.sort_by(|a, b| b.0.cmp(&a.0));
        }
        Ok(rows.into_iter().flat_map(|r| r.1).collect::<Vec<u8>>())
    })?;
    let n = buf.len() / 32;
    Ok((buf, lang, translated, n, vec![], String::new()))
}

/// A question with filters (people, places, dates, kinds): the matching photos, ranked by what is
/// left of the question when there is any (words first, then the image model), else newest first.
fn filtered_search(db: &db::Db, index: &crate::ml::SharedIndex, p: &crate::query::Parsed, by_date: bool) -> anyhow::Result<(Vec<u8>, String, Option<String>, usize)> {
    let allowed: Vec<i64> = db.read(|c| {
        let mut q = c.prepare(&format!("SELECT a.id FROM asset a WHERE {} ORDER BY a.taken_at DESC", p.sql()))?;
        let v = q.query_map([], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
        Ok(v)
    })?;
    let (mut lang, mut translated) = (String::new(), None);
    let mut ids = allowed.clone();
    if !p.rest.trim().is_empty() && !allowed.is_empty() {
        let set: std::collections::HashSet<i64> = allowed.iter().copied().collect();
        let words: Vec<i64> = if p.rest.chars().count() >= 3 {
            let phrase = format!("\"{}\"", p.rest.replace('"', ""));
            db.read(|c| {
                let mut st = c.prepare("SELECT rowid FROM fts_asset WHERE fts_asset MATCH ?1 ORDER BY rank LIMIT 2000")?;
                let v = st.query_map([phrase], |r| r.get(0))?.filter_map(|x| x.ok()).collect::<Vec<i64>>();
                Ok(v)
            }).unwrap_or_default().into_iter().filter(|id| set.contains(id)).collect()
        } else {
            vec![]
        };
        let mut visual: Vec<(i64, f32)> = vec![];
        if crate::ml::ml_available() {
            if let Ok(qv) = crate::ml::embed_text(&p.rest) {
                lang = qv.lang.clone();
                translated = qv.translated.clone();
                let ix = index.read().unwrap();
                let pos: std::collections::HashMap<i64, usize> = ix.ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
                visual = allowed.iter().filter_map(|id| pos.get(id).map(|&i| {
                    let v = &ix.vecs[i * crate::ml::DIM..(i + 1) * crate::ml::DIM];
                    (*id, v.iter().zip(&qv.vector).map(|(a, b)| a * b).sum::<f32>())
                })).collect();
                visual.sort_by(|a, b| b.1.total_cmp(&a.1));
                if let Some(best) = visual.first().map(|t| t.1) {
                    let floor = (best - 0.06).max(best * 0.6);
                    visual.retain(|t| t.1 >= floor);
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        ids = words.into_iter().chain(visual.into_iter().map(|v| v.0)).filter(|id| seen.insert(*id)).collect();
    }
    let buf = db.read(|c| {
        let mut stmt = c.prepare_cached(&format!("SELECT {RECORD_COLS} FROM asset a WHERE a.id=?1"))?;
        let mut rows: Vec<(i64, Vec<u8>)> = Vec::with_capacity(ids.len());
        for id in &ids {
            let mut q = stmt.query([id])?;
            if let Some(r) = q.next()? {
                let mut b = Vec::with_capacity(32);
                write_record(&mut b, r)?;
                rows.push((i64::from_le_bytes(b[12..20].try_into().unwrap()), b));
            }
        }
        if by_date {
            rows.sort_by(|a, b| b.0.cmp(&a.0));
        }
        Ok(rows.into_iter().flat_map(|r| r.1).collect::<Vec<u8>>())
    })?;
    let n = buf.len() / 32;
    Ok((buf, lang, translated, n))
}

// ---------- people: suggestions ----------

async fn people_suggestions(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    Ok(Json(blocking(move || crate::people::merge_suggestions(&ctx)).await?))
}

#[derive(Deserialize)]
struct PairBody {
    a: i64,
    b: i64,
}

async fn people_not_same(_o: Owner, State(st): State<AppState>, Json(b): Json<PairBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || crate::people::not_same(&ctx, b.a, b.b)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn person_maybe(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    Ok(Json(blocking(move || crate::people::maybe(&ctx, id)).await?))
}

#[derive(Deserialize)]
struct FaceNotBody {
    person_id: i64,
}

async fn face_not(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<FaceNotBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || crate::people::not_this(&ctx, id, b.person_id)).await?;
    Ok(Json(json!({"ok": true})))
}

// ---------- near-duplicates ----------

async fn similar_groups(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let (ctx, index) = (st.ctx.clone(), st.index.clone());
    Ok(Json(blocking(move || crate::dupes::groups(&ctx, &index)).await?))
}

// ---------- people ----------

async fn people(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare(
                "SELECT p.id, p.name, p.hidden, count(DISTINCT f.asset_id) AS n,
                        coalesce(p.cover_face_id, max(f.id))
                 FROM person p JOIN face f ON f.person_id=p.id JOIN asset a ON a.id=f.asset_id AND a.status='present'
                 GROUP BY p.id HAVING n >= 3 OR p.name IS NOT NULL
                 ORDER BY p.name IS NULL, n DESC",
            )?;
            let v: Vec<Value> = q.query_map([], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, Option<String>>(1)?, "hidden": r.get::<_, i64>(2)? != 0,
                    "count": r.get::<_, i64>(3)?, "face": r.get::<_, i64>(4)?}))
            })?.collect::<Result<_, _>>()?;
            Ok(v)
        })
    })
    .await?;
    Ok(Json(Value::Array(v)))
}

async fn person(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            Ok(c.query_row(
                "SELECT p.id, p.name, p.hidden, (SELECT count(DISTINCT asset_id) FROM face WHERE person_id=p.id), coalesce(p.cover_face_id, (SELECT max(id) FROM face WHERE person_id=p.id)) FROM person p WHERE p.id=?1",
                [id],
                |r| Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, Option<String>>(1)?, "hidden": r.get::<_, i64>(2)? != 0, "count": r.get::<_, i64>(3)?, "face": r.get::<_, Option<i64>>(4)?})),
            ).optional()?)
        })
    })
    .await?;
    v.map(Json).ok_or_else(ApiError::not_found)
}

#[derive(Deserialize)]
struct PersonBody {
    name: Option<String>,
    hidden: Option<bool>,
    cover_face_id: Option<i64>,
}

async fn update_person(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<PersonBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || {
        ctx.db.write(|c| {
            if let Some(n) = &b.name {
                let n = n.trim();
                c.execute("UPDATE person SET name=?2 WHERE id=?1", params![id, if n.is_empty() { None } else { Some(n) }])?;
            }
            if let Some(h) = b.hidden {
                c.execute("UPDATE person SET hidden=?2 WHERE id=?1", params![id, h as i64])?;
            }
            if let Some(f) = b.cover_face_id {
                c.execute("UPDATE person SET cover_face_id=?2 WHERE id=?1", params![id, f])?;
            }
            Ok(())
        })?;
        crate::ml::refresh_person_fts(&ctx, id)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct MergeBody {
    ids: Vec<i64>,
    into: i64,
}

async fn merge_people(_o: Owner, State(st): State<AppState>, Json(b): Json<MergeBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    blocking(move || {
        ctx.db.write(|c| {
            let tx = c.transaction()?;
            for id in b.ids.iter().filter(|i| **i != b.into) {
                tx.execute("UPDATE face SET person_id=?2 WHERE person_id=?1", params![id, b.into])?;
                tx.execute("DELETE FROM person WHERE id=?1", [id])?;
            }
            tx.commit()?;
            Ok(())
        })?;
        crate::ml::refresh_person_fts(&ctx, b.into)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct AssignBody {
    person_id: Option<i64>,
    /// create a new person with this name instead
    name: Option<String>,
}

async fn assign_face(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(b): Json<AssignBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let pid = blocking(move || {
        let (old, pid) = ctx.db.write(|c| {
            let old: Option<i64> = c.query_row("SELECT person_id FROM face WHERE id=?1", [id], |r| r.get(0)).optional()?.flatten();
            let pid = match (&b.name, b.person_id) {
                (Some(n), _) if !n.trim().is_empty() => {
                    c.execute("INSERT INTO person(name, created_at) VALUES(?1, ?2)", params![n.trim(), db::now()])?;
                    Some(c.last_insert_rowid())
                }
                (_, p) => p,
            };
            // assigned_by='owner' keeps the clustering from moving it again; NULL person = "not this person"
            c.execute("UPDATE face SET person_id=?2, assigned_by='owner' WHERE id=?1", params![id, pid])?;
            Ok((old, pid))
        })?;
        for p in [old, pid].into_iter().flatten() {
            crate::ml::refresh_person_fts(&ctx, p)?;
        }
        Ok(pid)
    })
    .await?;
    st.ctx.bump();
    Ok(Json(json!({"person_id": pid})))
}

#[derive(Deserialize)]
struct FaceQ {
    /// `jpeg`: a JPEG (for a contact's photo), made on the spot; else the cached WebP
    format: Option<String>,
}

/// A square crop of a face from the preview, cached (served from memory if the cache cannot be written).
/// `?format=jpeg` is the same crop as a JPEG, for places that don't read WebP (a contact's photo).
async fn face_crop(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Query(fq): Query<FaceQ>, req: Request) -> R<Response> {
    let ctx = st.ctx.clone();
    let jpeg = fq.format.as_deref() == Some("jpeg");
    let out = st.ctx.data.join("faces").join(format!("{}", id / 1000)).join(format!("{id}.webp"));
    if !jpeg && out.exists() {
        let mut res = serve_derived(&out, req).await;
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=604800"));
        return Ok(res);
    }
    let bytes = blocking(move || {
        let (key, x, y, w, h): (i64, f64, f64, f64, f64) = ctx.db.read(|c| {
            Ok(c.query_row("SELECT a.thumb_key, f.x, f.y, f.w, f.h FROM face f JOIN asset a ON a.id=f.asset_id WHERE f.id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?)
        })?;
        let src = thumbs::path_for(&ctx.data, key, "p");
        let img = crate::vips::Image::thumbnail(src.to_str().unwrap_or_default(), 100_000, 100_000, crate::vips::SIZE_DOWN)?;
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        // a square around the face with some room for the hair and chin
        let side = ((w * iw).max(h * ih) * 1.6).min(iw).min(ih);
        let cx = (x + w / 2.0) * iw;
        let cy = (y + h / 2.0) * ih;
        let l = (cx - side / 2.0).clamp(0.0, (iw - side).max(0.0));
        let t = (cy - side / 2.0).clamp(0.0, (ih - side).max(0.0));
        let crop = img.crop(l as i32, t as i32, side as i32, side as i32)?.thumbnail_image(256, 256, crate::vips::SIZE_DOWN)?;
        if jpeg {
            return Ok(crop.save(".jpg[Q=88]")?);
        }
        let bytes = crop.save(".webp[Q=82]")?;
        if std::fs::create_dir_all(out.parent().unwrap()).and_then(|_| std::fs::write(&out, &bytes)).is_err() {
            tracing::debug!("face crop cache not writable");
        }
        Ok(bytes)
    })
    .await?;
    let mut res = Response::new(Body::from(bytes));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(if jpeg { "image/jpeg" } else { "image/webp" }));
    media_headers(&mut res);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=604800"));
    Ok(res)
}


// ---------- the desk (sorter) ----------

async fn sorter_status(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let v = blocking(move || {
        let mode = crate::sorter::mode(&ctx);
        let inbox = std::fs::read_dir(ctx.library.join(crate::sorter::INBOX)).map(|_| ()).is_ok();
        let recent: Vec<Value> = ctx.db.read(|c| {
            // each decision with the photo it is about now (a duplicate shows the library copy it repeats)
            let mut q = c.prepare(
                "SELECT l.path, l.category, l.reason, l.dest, l.final_path, l.applied, l.batch, l.at,
                        a.id, a.thumb_key, a.kind, a.duration_ms, f.rel_path
                 FROM sorter_log l
                 LEFT JOIN file f ON f.role='main' AND f.rel_path = CASE WHEN l.category='duplicate' AND l.reason LIKE 'exact copy of %'
                                                                  THEN substr(l.reason, 15) ELSE coalesce(l.final_path, l.path) END
                 LEFT JOIN asset a ON a.id=f.asset_id AND a.status='present'
                 ORDER BY l.at DESC LIMIT 80",
            )?;
            let v = q.query_map([], |r| Ok(json!({"path": r.get::<_, String>(0)?, "category": r.get::<_, String>(1)?, "reason": r.get::<_, String>(2)?,
                "dest": r.get::<_, String>(3)?, "final_path": r.get::<_, Option<String>>(4)?, "applied": r.get::<_, i64>(5)? != 0,
                "batch": r.get::<_, Option<String>>(6)?, "at": r.get::<_, i64>(7)?,
                "asset": r.get::<_, Option<i64>>(8)?, "key": r.get::<_, Option<i64>>(9)?.map(crate::thumbs::key_hex),
                "kind": r.get::<_, Option<String>>(10)?, "duration_ms": r.get::<_, Option<i64>>(11)?,
                "now_path": r.get::<_, Option<String>>(12)?})))?.collect::<Result<Vec<_>, _>>()?;
            Ok(v)
        })?;
        let review: i64 = ctx.db.read(|c| Ok(c.query_row("SELECT count(*) FROM file f JOIN asset a ON a.id=f.asset_id WHERE f.folder='To review' AND f.role='main' AND a.status='present'", [], |r| r.get(0))?))?;
        let agreement = if mode == "shadow" { crate::sorter::shadow_agreement(&ctx).ok() } else { None };
        let (temp, min_conf) = crate::sorter::params_();
        let learned = crate::learn::sorter_metrics(&ctx).ok().flatten();
        // photos in To review the learned sorter is now sure about (the owner still confirms them)
        let confident = if learned.is_some() {
            crate::sorter::review_items(&ctx).map(|(v, _)| v.iter().filter(|x| x["confident"] == json!(true)).count()).unwrap_or(0)
        } else {
            0
        };
        Ok(json!({"mode": mode, "inbox_exists": inbox, "recent": recent, "review_count": review, "agreement": agreement, "learned": learned, "confident": confident,
            "categories": crate::sorter::CATEGORIES.iter().map(|(k, f)| json!({"key": k, "folder": f})).collect::<Vec<_>>(),
            "temperature": temp, "min_conf": min_conf}))
    })
    .await?;
    let mut v = v;
    crate::reasons::localize_json(&mut v["recent"], "reason");
    Ok(Json(v))
}

/// The To review queue for the Desk's one-by-one review, with the model's view of each photo.
async fn sorter_review(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let (mut items, warming) = blocking(move || crate::sorter::review_items(&ctx)).await?;
    items.iter_mut().for_each(|i| crate::reasons::localize_json(i, "why"));
    Ok(Json(json!({"items": items, "warming": warming})))
}

#[derive(Deserialize)]
struct ModeBody {
    mode: String,
}

async fn sorter_mode(_o: Owner, State(st): State<AppState>, Json(b): Json<ModeBody>) -> R<Json<Value>> {
    if !matches!(b.mode.as_str(), "shadow" | "active" | "off") {
        return Err(ApiError::bad(lang::t("photos.api.sorter_mode", "mode must be shadow, active or off", &[])));
    }
    let db = st.ctx.db.clone();
    blocking(move || db.write(|c| db::kv_set(c, "sorter_mode", &b.mode))).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct PlanBody {
    ids: Option<Vec<i64>>,
    folder: Option<String>,
}

/// What the sorter would do with these photos (or every photo in a folder): a dry run.
async fn sorter_plan(_o: Owner, State(st): State<AppState>, Json(b): Json<PlanBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let v = blocking(move || {
        let ids: Vec<i64> = match (b.ids, b.folder) {
            (Some(ids), _) => ids,
            (None, Some(folder)) => ctx.db.read(|c| {
                let mut q = c.prepare("SELECT f.asset_id FROM file f JOIN asset a ON a.id=f.asset_id WHERE f.folder=?1 AND f.role='main' AND a.status='present' AND a.hidden_part=0")?;
                let v = q.query_map([folder], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
                Ok(v)
            })?,
            _ => vec![],
        };
        let plan = crate::sorter::plan_assets(&ctx, &ids)?;
        Ok(plan.into_iter().map(|(id, cat, dest, reason, cur)| json!({"id": id, "category": cat, "dest": dest, "reason": reason, "folder": cur, "moves": dest != cur})).collect::<Vec<_>>())
    })
    .await?;
    let mut v = Value::Array(v);
    crate::reasons::localize_json(&mut v, "reason");
    Ok(Json(v))
}

#[derive(Deserialize)]
struct FileBody {
    ids: Vec<i64>,
    /// a category key; None = follow the sorter's own plan for each photo
    category: Option<String>,
}

/// File photos into a category (the review queue's one tap), or apply the sorter's plan (Tidy).
async fn sorter_file(_o: Owner, State(st): State<AppState>, Json(b): Json<FileBody>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let batch = fileops::new_batch();
    let bt = batch.clone();
    let n = blocking(move || {
        pre_bulk_backup(&ctx, b.ids.len());
        let plan = crate::sorter::plan_assets(&ctx, &b.ids)?;
        let mut groups: std::collections::BTreeMap<String, Vec<i64>> = Default::default();
        for (id, _cat, dest, _, cur) in plan {
            let dest = match &b.category {
                Some(c) => {
                    let taken: (i64, Option<i32>, String) = ctx.db.read(|cn| Ok(cn.query_row("SELECT taken_at, tz_offset, taken_src FROM asset WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?))?;
                    let src: &'static str = if taken.2 == "mtime" { "mtime" } else { "exif" };
                    crate::sorter::dest_folder(c, &crate::dates::Taken { at: taken.0, tz_offset: taken.1, src })
                }
                None => dest,
            };
            if dest != cur {
                groups.entry(dest).or_default().push(id);
            }
        }
        let mut n = 0;
        for (dest, ids) in groups {
            n += fileops::move_to(&ctx, &ids, &dest, &bt)?;
        }
        Ok(n)
    })
    .await?;
    st.ctx.bump();
    // what the owner just filed teaches the sorter (in the background, a moment later)
    crate::learn::retrain_soon(&st.ctx, &st.index);
    Ok(Json(json!({"moved": n, "batch": batch})))
}


// ---------- place names for datelines, memories ----------

/// The main place of each day (most photos), for datelines: {"20123": "Montréal", ...}.
async fn daylabels(_o: Owner, State(st): State<AppState>) -> R<Response> {
    let db = st.ctx.db.clone();
    let m = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare(
                "SELECT d, name FROM (
                   SELECT a.taken_at / 86400 AS d, p.name AS name, count(*) AS n,
                          row_number() OVER (PARTITION BY a.taken_at / 86400 ORDER BY count(*) DESC) AS rk
                   FROM asset a JOIN place p ON p.id=a.place_id WHERE a.status='present' AND a.hidden_part=0
                   GROUP BY d, p.id) WHERE rk=1",
            )?;
            let mut m = serde_json::Map::new();
            for r in q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (d, n) = r?;
                m.insert(d.to_string(), Value::String(n));
            }
            Ok(m)
        })
    })
    .await?;
    let mut res = Json(Value::Object(m)).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=60"));
    Ok(res)
}

/// "On this day": photos from this calendar day (±1) in earlier years, one card per year.
// ---------- settings ----------

static STORAGE: std::sync::Mutex<Option<(i64, u64, u64)>> = std::sync::Mutex::new(None);

fn dir_size(p: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

async fn settings_get(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let started = st.started;
    let v = blocking(move || {
        // folder sizes are walked at most every ten minutes
        let (thumbs, other) = {
            let cached = *STORAGE.lock().unwrap();
            match cached {
                Some((at, t, o)) if db::now() - at < 600 => (t, o),
                _ => {
                    let t = dir_size(&ctx.data.join("thumbs"));
                    let o = dir_size(&ctx.data.join("video"));
                    *STORAGE.lock().unwrap() = Some((db::now(), t, o));
                    (t, o)
                }
            }
        };
        let catalog = std::fs::metadata(ctx.db.path()).map(|m| m.len()).unwrap_or(0);
        ctx.db.read(|c| {
            let count = |sql: &str| -> rusqlite::Result<i64> { c.query_row(sql, [], |r| r.get(0)) };
            Ok(json!({
                "trash_days": db::setting(c, "trash_days", crate::fileops::TRASH_DAYS, 1, 365),
                "nightly_hour": db::setting(c, "nightly_hour", crate::jobs::NIGHTLY_HOUR, 0, 23),
                "library": {
                    "path": library_label(),
                    "photos": count("SELECT count(*) FROM asset WHERE status='present' AND hidden_part=0 AND kind!='video'")?,
                    "videos": count("SELECT count(*) FROM asset WHERE status='present' AND kind='video'")?,
                    "trashed": count("SELECT count(*) FROM asset WHERE status='trashed' AND hidden_part=0")?,
                    "missing": count("SELECT count(*) FROM asset WHERE status='missing'")?,
                    "people": count("SELECT count(*) FROM person WHERE hidden=0")?,
                    "albums": count("SELECT count(*) FROM album")?,
                    "shares": count("SELECT count(*) FROM share")?,
                    "last_scan": db::kv_get(c, "last_full_scan")?.and_then(|v| v.parse::<i64>().ok()),
                },
                "storage": {"catalog": catalog, "thumbnails": thumbs, "videos": other},
                "ml": crate::ml::ml_available(),
                "version": env!("CARGO_PKG_VERSION"),
                "started": started,
            }))
        })
    })
    .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct SettingsBody {
    trash_days: Option<i64>,
    nightly_hour: Option<i64>,
}

/// Settings. Fewer days in the trash means photos are deleted for good sooner (the nightly job
/// purges what is older), so lowering `trash_days` needs the `purge` role, like emptying the trash.
async fn settings_set(_o: Owner, State(st): State<AppState>, headers: HeaderMap, Json(b): Json<SettingsBody>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let can_purge = auth::can(&st, &headers, "purge");
    let refused = blocking(move || {
        db.write(|c| {
            if let Some(d) = b.trash_days {
                let d = d.clamp(1, 365);
                let now = db::setting(c, "trash_days", crate::fileops::TRASH_DAYS, 1, 365);
                if d < now && !can_purge {
                    return Ok(true);
                }
                db::kv_set(c, "trash_days", &d.to_string())?;
            }
            if let Some(h) = b.nightly_hour {
                db::kv_set(c, "nightly_hour", &h.clamp(0, 23).to_string())?;
            }
            Ok(false)
        })
    })
    .await?;
    if refused {
        return Err(ApiError(StatusCode::FORBIDDEN, lang::t("photos.api.no_purge_sooner", "Your OwnWing role doesn't allow deleting photos for good sooner.", &[])));
    }
    Ok(Json(json!({"ok": true})))
}


async fn settings_rescan(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    std::thread::spawn(move || match crate::scan::full_scan(&ctx, false) {
        Ok(rep) => {
            tracing::info!("rescan asked from settings: {rep:?}");
            ctx.bump();
        }
        Err(e) => tracing::warn!("rescan: {e:#}"),
    });
    Ok(Json(json!({"started": true})))
}

/// The home page's pieces (backdrop photos, recent days, categories, places).
async fn home_feed(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    Ok(Json(blocking(move || crate::memories::home(&ctx)).await?))
}

/// The Memories page: categorised shelves (on this day, trips, moments, people, seasons, years).
async fn memories_feed(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let index = st.index.clone();
    Ok(Json(blocking(move || crate::memories::feed(&ctx, &index)).await?))
}

async fn memories(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        let now = db::now() + crate::dates::local_offset_secs(db::now());
        let today = time::OffsetDateTime::from_unix_timestamp(now)?;
        db.read(|c| {
            let mut out = Vec::new();
            for back in 1..=12 {
                let year = today.year() - back;
                let Ok(day) = time::Date::from_calendar_date(year, today.month(), today.day().min(28)) else { continue };
                let mid = day.midnight().assume_utc().unix_timestamp();
                let mut q = c.prepare_cached(
                    "SELECT a.id, a.thumb_key, a.avg_color, (SELECT name FROM place WHERE id=a.place_id) FROM asset a
                     WHERE a.status='present' AND a.hidden_part=0 AND a.archived=0 AND a.kind != 'video' AND a.thumbs_ok=1
                       AND a.taken_at >= ?1 AND a.taken_at < ?2
                       AND NOT EXISTS (SELECT 1 FROM file f WHERE f.asset_id=a.id AND f.role='main' AND (f.folder LIKE 'Screenshots%' OR f.folder LIKE 'Memes%' OR f.folder LIKE 'Documents%'))
                     ORDER BY a.favorite DESC, (SELECT count(*) FROM face WHERE asset_id=a.id) DESC, a.taken_at",
                )?;
                let rows: Vec<(i64, i64, Option<i64>, Option<String>)> = q.query_map(params![mid - 86400, mid + 2 * 86400], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
                if rows.len() >= 3 {
                    let place = rows.iter().find_map(|r| r.3.clone());
                    out.push(json!({"kind": "on_this_day", "year": year, "years_ago": back, "count": rows.len(), "place": place,
                        "cover": format!("{:016x}", rows[0].1 as u64), "color": rows[0].2, "from": mid - 86400, "to": mid + 2 * 86400, "ids": rows.iter().take(60).map(|r| r.0).collect::<Vec<_>>()}));
                }
            }
            Ok(out)
        })
    })
    .await?;
    Ok(Json(Value::Array(v)))
}


// ---------- share links (LAN / tailnet only: the site is never exposed publicly) ----------

#[derive(Deserialize)]
struct ShareBody {
    title: Option<String>,
    album_id: Option<i64>,
    ids: Option<Vec<i64>>,
    password: Option<String>,
    expires_days: Option<i64>,
    allow_download: Option<bool>,
}

async fn create_share(_o: Owner, State(st): State<AppState>, headers: HeaderMap, Json(b): Json<ShareBody>) -> R<Json<Value>> {
    if !auth::can(&st, &headers, "links") {
        return Err(ApiError(StatusCode::FORBIDDEN, lang::t("photos.api.no_links", "Your OwnWing role doesn't allow public links.", &[])));
    }
    if b.album_id.is_none() && b.ids.as_ref().is_none_or(|v| v.is_empty()) {
        return Err(ApiError::bad(lang::t("photos.api.share_nothing", "choose an album or some photos to share", &[])));
    }
    let db = st.ctx.db.clone();
    let behind_gateway = st.gateway.is_some();
    let v = blocking(move || {
        let token = share_token(behind_gateway);
        let pw = b.password.filter(|p| !p.is_empty()).map(|p| crate::shares::hash_password(&p)).transpose()?;
        let expires = b.expires_days.filter(|d| *d > 0).map(|d| db::now() + d * 86400);
        let ids = b.ids.map(|v| serde_json::to_string(&v)).transpose()?;
        db.write(|c| {
            c.execute(
                "INSERT INTO share(token, title, album_id, asset_ids, password_hash, expires_at, allow_download, created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![token, b.title, b.album_id, ids, pw, expires, b.allow_download.unwrap_or(true) as i64, db::now()],
            )?;
            Ok(json!({"id": c.last_insert_rowid(), "token": token}))
        })
    })
    .await?;
    Ok(Json(v))
}

async fn shares(_o: Owner, State(st): State<AppState>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare(
                "SELECT s.id, s.token, coalesce(s.title, al.name, 'Shared photos'), s.album_id, s.asset_ids, s.password_hash IS NOT NULL, s.expires_at, s.allow_download, s.created_at
                 FROM share s LEFT JOIN album al ON al.id=s.album_id ORDER BY s.created_at DESC",
            )?;
            let v: Vec<Value> = q.query_map([], |r| {
                let ids: Option<String> = r.get(4)?;
                let n = ids.and_then(|s| serde_json::from_str::<Vec<i64>>(&s).ok()).map(|v| v.len());
                Ok(json!({"id": r.get::<_, i64>(0)?, "token": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?, "album_id": r.get::<_, Option<i64>>(3)?,
                    "count": n, "password": r.get::<_, bool>(5)?, "expires_at": r.get::<_, Option<i64>>(6)?, "allow_download": r.get::<_, i64>(7)? != 0, "created_at": r.get::<_, i64>(8)?}))
            })?.collect::<Result<_, _>>()?;
            Ok(v)
        })
    })
    .await?;
    Ok(Json(Value::Array(v)))
}

async fn delete_share(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let db = st.ctx.db.clone();
    blocking(move || db.write(|c| Ok(c.execute("DELETE FROM share WHERE id=?1", [id])?))).await?;
    Ok(Json(json!({"ok": true})))
}

struct Share {
    id: i64,
    title: String,
    album_id: Option<i64>,
    ids: Option<Vec<i64>>,
    password_hash: Option<String>,
    allow_download: bool,
}

fn share_cookie_value(ctx: &Ctx, s: &Share) -> anyhow::Result<String> {
    let secret = ctx.db.write(|c| {
        if let Some(v) = db::kv_get(c, "share_secret")? {
            return Ok(v);
        }
        let v = auth::random_token(32);
        db::kv_set(c, "share_secret", &v)?;
        Ok(v)
    })?;
    Ok(blake3::keyed_hash(blake3::hash(secret.as_bytes()).as_bytes(), format!("{}:{}", s.id, s.password_hash.as_deref().unwrap_or("")).as_bytes()).to_hex()[..32].to_string())
}

/// Find a live share and check its password cookie. Err(401 with needs_password) when locked.
async fn open_share(st: &AppState, token: &str, headers: &HeaderMap) -> R<Share> {
    let ctx = st.ctx.clone();
    let token = token.to_string();
    let cookies: Vec<String> = headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).map(str::to_owned).collect();
    let r = blocking(move || {
        let s = ctx.db.read(|c| {
            Ok(c.query_row(
                "SELECT s.id, coalesce(s.title, al.name, 'Shared photos'), s.album_id, s.asset_ids, s.password_hash, s.allow_download, s.expires_at
                 FROM share s LEFT JOIN album al ON al.id=s.album_id WHERE s.token=?1",
                [&token],
                |r| Ok((Share { id: r.get(0)?, title: r.get(1)?, album_id: r.get(2)?, ids: r.get::<_, Option<String>>(3)?.and_then(|s| serde_json::from_str(&s).ok()), password_hash: r.get(4)?, allow_download: r.get::<_, i64>(5)? != 0 }, r.get::<_, Option<i64>>(6)?)),
            ).optional()?)
        })?;
        let Some((s, exp)) = s else { return Ok(Err(StatusCode::NOT_FOUND)) };
        if exp.is_some_and(|e| e < db::now()) {
            return Ok(Err(StatusCode::GONE));
        }
        if s.password_hash.is_some() {
            let want = format!("{}={}", crate::shares::cookie_name(&token), share_cookie_value(&ctx, &s)?);
            if !cookies.iter().flat_map(|c| c.split(';')).any(|kv| kv.trim() == want) {
                return Ok(Err(StatusCode::UNAUTHORIZED));
            }
        }
        Ok(Ok(s))
    })
    .await?;
    match r {
        Ok(s) => Ok(s),
        Err(StatusCode::UNAUTHORIZED) => Err(ApiError(StatusCode::UNAUTHORIZED, "needs_password".into())),
        Err(StatusCode::GONE) => Err(ApiError(StatusCode::GONE, lang::t("photos.api.link_expired", "this link has expired", &[]))),
        Err(_) => Err(ApiError::not_found()),
    }
}

/// The photos a share shows: never a private one, whatever the album or list says.
fn share_where(s: &Share) -> (String, Vec<rusqlite::types::Value>) {
    let (w, args) = share_where_raw(s);
    (format!("({w}) AND a.private=0"), args)
}

fn share_where_raw(s: &Share) -> (String, Vec<rusqlite::types::Value>) {
    match (&s.album_id, &s.ids) {
        (Some(a), _) => ("a.id IN (SELECT asset_id FROM album_asset WHERE album_id=?1)".into(), vec![(*a).into()]),
        (None, Some(ids)) => {
            let list = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
            (format!("a.id IN ({list})"), vec![])
        }
        _ => ("0".into(), vec![]),
    }
}

async fn public_info(State(st): State<AppState>, Path(token): Path<String>, headers: HeaderMap) -> R<Json<Value>> {
    match open_share(&st, &token, &headers).await {
        Ok(s) => Ok(Json(json!({"title": s.title, "allow_download": s.allow_download, "locked": false}))),
        Err(ApiError(StatusCode::UNAUTHORIZED, _)) => Ok(Json(json!({"locked": true}))),
        Err(e) => Err(e),
    }
}

#[derive(Deserialize)]
struct PasswordBody {
    password: String,
}

/// Where a request comes from, for the share-password throttle: the client's address as the
/// gateway passed it (behind the gateway every request arrives on a Unix socket), else the TCP peer.
pub struct ClientAddr(String);

impl axum::extract::FromRequestParts<AppState> for ClientAddr {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut axum::http::request::Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let from_gateway = st.gateway.as_deref().and_then(|s| auth::gateway_client(s, &parts.headers));
        let peer = || parts.extensions.get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().map(|c| c.0.ip().to_string());
        Ok(ClientAddr(from_gateway.or_else(peer).unwrap_or_else(|| "unknown".into())))
    }
}

/// POST /api/public/{token}/unlock {password}: a cookie for this link only. Wrong passwords are
/// throttled per link and per client address (shares.rs).
async fn public_unlock(State(st): State<AppState>, Path(token): Path<String>, ClientAddr(client): ClientAddr, Json(b): Json<PasswordBody>) -> R<Response> {
    if let Err(wait) = st.throttle.check(&token, &client) {
        return Err(ApiError(StatusCode::TOO_MANY_REQUESTS, lang::t("photos.api.too_many_attempts", "too many attempts; try again in {seconds} s", &[("seconds", (wait.as_secs() + 1).into())])));
    }
    let ctx = st.ctx.clone();
    let secure = st.secure_cookies;
    let t = token.clone();
    let r = blocking(move || {
        let s = ctx.db.read(|c| Ok(c.query_row("SELECT id, password_hash, album_id FROM share WHERE token=?1", [&t], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<i64>>(2)?))).optional()?))?;
        let Some((id, Some(hash), album_id)) = s else { return Ok(None) };
        if !crate::shares::verify_password(&b.password, &hash) {
            return Ok(None);
        }
        let sh = Share { id, title: String::new(), album_id, ids: None, password_hash: Some(hash), allow_download: false };
        Ok(Some(crate::shares::unlock_cookie(&t, &share_cookie_value(&ctx, &sh)?, secure)))
    })
    .await?;
    match r {
        Some(cookie) => {
            st.throttle.ok(&token, &client);
            Ok(([(header::SET_COOKIE, cookie)], Json(json!({"ok": true}))).into_response())
        }
        None => {
            st.throttle.fail(&token, &client);
            Err(ApiError(StatusCode::UNAUTHORIZED, lang::t("photos.api.wrong_password", "that password is not right", &[])))
        }
    }
}

async fn public_timeline(State(st): State<AppState>, Path(token): Path<String>, headers: HeaderMap) -> R<Response> {
    let s = open_share(&st, &token, &headers).await?;
    let db = st.ctx.db.clone();
    let buf = blocking(move || {
        db.read(|c| {
            let (w, args) = share_where(&s);
            let mut stmt = c.prepare(&format!("SELECT {RECORD_COLS} FROM asset a WHERE a.status='present' AND a.hidden_part=0 AND {w} ORDER BY a.taken_at DESC, a.id DESC"))?;
            let mut rows = stmt.query(rusqlite::params_from_iter(args))?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                write_record(&mut out, r)?;
            }
            Ok(out)
        })
    })
    .await?;
    let mut res = Response::new(Body::from(buf));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    Ok(res)
}

/// The asset (by id or thumbnail key) must be part of the share.
async fn share_asset(st: &AppState, s: &Share, by: (&str, i64)) -> R<i64> {
    let (w, args) = share_where(s);
    let db = st.ctx.db.clone();
    let col = by.0.to_string();
    let val = by.1;
    let id: Option<i64> = blocking(move || {
        db.read(|c| {
            let mut a = args.clone();
            a.push(val.into());
            let n = a.len();
            Ok(c.query_row(&format!("SELECT a.id FROM asset a WHERE a.status='present' AND {w} AND a.{col}=?{n} LIMIT 1"), rusqlite::params_from_iter(a), |r| r.get(0)).optional()?)
        })
    })
    .await?;
    id.ok_or_else(ApiError::not_found)
}

async fn public_thumb(State(st): State<AppState>, Path((token, key, size)): Path<(String, String, String)>, headers: HeaderMap, req: Request) -> R<Response> {
    let s = open_share(&st, &token, &headers).await?;
    if key.len() != 16 || !matches!(size.as_str(), "s" | "m" | "l" | "p") {
        return Err(ApiError::not_found());
    }
    let k = u64::from_str_radix(&key, 16).map_err(|_| ApiError::not_found())? as i64;
    share_asset(&st, &s, ("thumb_key", k)).await?;
    let path = thumbs::path_for(&st.ctx.data, k, &size);
    let mut res = serve_derived(&path, req).await;
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    Ok(res)
}

/// A shared photo at full size. Downloads off: never the original file, always a copy made again
/// with no metadata (`media::shared_jpeg`), so its place, camera and dates stay home.
async fn public_full(State(st): State<AppState>, Path((token, id)): Path<(String, i64)>, headers: HeaderMap, req: Request) -> R<Response> {
    let s = open_share(&st, &token, &headers).await?;
    share_asset(&st, &s, ("id", id)).await?;
    if s.allow_download {
        return full(Owner, State(st), Path(id), req).await;
    }
    let ctx = st.ctx.clone();
    let path = blocking(move || {
        let (rel, key, _) = main_file(&ctx, id)?;
        media::shared_jpeg(&ctx, &rel, key)
    })
    .await?;
    let mut res = serve_derived(&path, req).await;
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    Ok(res)
}

async fn public_video(State(st): State<AppState>, Path((token, id)): Path<(String, i64)>, headers: HeaderMap, q: Query<VideoQ>, req: Request) -> R<Response> {
    let s = open_share(&st, &token, &headers).await?;
    // a Live Photo's motion part belongs to the shared still
    let ok = share_asset(&st, &s, ("id", id)).await.is_ok() || share_asset(&st, &s, ("live_video_id", id)).await.is_ok();
    if !ok {
        return Err(ApiError::not_found());
    }
    if s.allow_download {
        return video(Owner, State(st), Path(id), q, req).await;
    }
    // downloads off: only the browser-playable copy (no metadata), never the original file
    let ctx = st.ctx.clone();
    let (_, key, _) = blocking(move || main_file(&ctx, id)).await?;
    proxy_video(&st, id, key, req).await
}

async fn public_original(State(st): State<AppState>, Path((token, id)): Path<(String, i64)>, headers: HeaderMap, req: Request) -> R<Response> {
    let s = open_share(&st, &token, &headers).await?;
    if !s.allow_download {
        return Err(ApiError(StatusCode::FORBIDDEN, lang::t("photos.api.downloads_off", "downloads are off for this link", &[])));
    }
    share_asset(&st, &s, ("id", id)).await?;
    original(Owner, State(st), Path(id), req).await
}


// ---------- map ----------

/// Every photo with a location: [[id, lat, lon, "thumbkey", taken], ...] (a few hundred KB at most).
async fn map_points(_o: Owner, State(st): State<AppState>) -> R<Response> {
    let db = st.ctx.db.clone();
    let v = blocking(move || {
        db.read(|c| {
            let mut q = c.prepare("SELECT id, lat, lon, thumb_key, taken_at FROM asset WHERE lat IS NOT NULL AND status='present' AND hidden_part=0 AND archived=0 AND thumbs_ok=1")?;
            let v: Vec<Value> = q.query_map([], |r| Ok(json!([r.get::<_, i64>(0)?, (r.get::<_, f64>(1)? * 1e5).round() / 1e5, (r.get::<_, f64>(2)? * 1e5).round() / 1e5, format!("{:016x}", r.get::<_, i64>(3)? as u64), r.get::<_, i64>(4)?])))?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
    })
    .await?;
    let mut res = Json(Value::Array(v)).into_response();
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=60"));
    Ok(res)
}

/// The self-hosted basemap (pmtiles, fonts, sprites) from models/map, with range requests.
async fn map_file(_o: Owner, Path(path): Path<String>, req: Request) -> R<Response> {
    if path.split('/').any(|p| p == ".." || p.starts_with('.')) {
        return Err(ApiError::not_found());
    }
    let root = std::env::var("PHOTOS_MAP").unwrap_or_else(|_| "/map".into());
    let full = std::path::Path::new(&root).join(&path);
    if !full.is_file() {
        return Err(ApiError::not_found());
    }
    let ct = if path.ends_with(".pbf") { "application/x-protobuf" } else if path.ends_with(".pmtiles") { "application/octet-stream" } else if path.ends_with(".json") { "application/json" } else { "image/png" };
    let mut res = ServeFile::new_with_mime(full, &ct.parse().unwrap()).oneshot(req).await.unwrap_or_else(|e| match e {}).map(Body::new);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=604800"));
    Ok(res)
}


// ---------- editing ----------

async fn get_edit(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let e = blocking(move || crate::edit::current(&ctx, id)).await?;
    Ok(Json(json!({"edit": e})))
}

async fn save_edit(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Json(e): Json<crate::edit::Edit>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let wake = st.wake_jobs.clone();
    let path = blocking(move || crate::edit::apply(&ctx, id, &e)).await?;
    st.ctx.bump();
    wake();
    Ok(Json(json!({"path": path})))
}

async fn revert_edit(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>) -> R<Json<Value>> {
    let ctx = st.ctx.clone();
    let wake = st.wake_jobs.clone();
    blocking(move || crate::edit::revert(&ctx, id)).await?;
    st.ctx.bump();
    wake();
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct PreviewQ {
    small: Option<u8>,
}

async fn preview_edit(_o: Owner, State(st): State<AppState>, Path(id): Path<i64>, Query(q): Query<PreviewQ>, Json(e): Json<crate::edit::Edit>) -> R<Response> {
    let ctx = st.ctx.clone();
    let small = q.small.unwrap_or(0) == 1;
    let bytes = blocking(move || crate::edit::preview(&ctx, id, &e, small)).await?;
    let mut res = Response::new(Body::from(bytes));
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(res)
}

#[cfg(test)]
mod tests;

/// Tests elsewhere (the gateway's): a real library on `library`, its own state in `root`, behind a
/// gateway with `secret`.
#[cfg(test)]
pub(crate) fn test_library(library: &std::path::Path, root: &std::path::Path, secret: &str) -> (Router, Ctx) {
    static VIPS: std::sync::Once = std::sync::Once::new();
    VIPS.call_once(|| {
        let app = libvips::VipsApp::new("photos-test", false).expect("init libvips");
        app.concurrency_set(1);
        app.cache_set_max(0);
        std::mem::forget(app);
    });
    let (lib, app, data) = (library.to_path_buf(), root.join("appdata"), root.join("data"));
    for d in [&lib, &app, &data] {
        std::fs::create_dir_all(d).unwrap();
    }
    let db = crate::db::Db::open(&data.join("catalog.db"), 2).unwrap();
    let exif = crate::exif::ExifPool::new(1).unwrap();
    let ctx = Ctx { db, exif, library: lib, appdata: app, data, expected: Default::default(), generation: Default::default() };
    let st = AppState {
        ctx: ctx.clone(),
        throttle: Arc::new(crate::shares::Throttle::new()),
        ownwing_id: Arc::new(crate::ownwing_id::OwnWingId::new(Err("off in tests".into()), "https://ownwing.ownwing.localhost", "https://ownwing.ownwing.localhost", "http://localhost")),
        secure_cookies: true,
        gateway: Some(Arc::from(secret)),
        started: 0,
        wake_jobs: Arc::new(|| {}),
        index: Default::default(),
    };
    (router(st, root.join("web")), ctx)
}

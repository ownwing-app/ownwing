//! What a coding agent's MCP server (mcp.rs, at the gateway) asks of a library, and the history it
//! leaves. Both are for the gateway only: `/api/internal/agent/*` answers 404 to anyone else.
//!
//! - **What an agent may see.** Photos keeps ID documents and cards behind a lock (`private`, found
//!   by `private.rs` or marked by the person) and sets people aside (`hidden`). An agent reaches
//!   none of them: `photos` below answers only photos that are neither private nor a part of
//!   another (a Live Photo's video, a RAW), so asking for one by its id is "not found", the same as
//!   an id that doesn't exist.
//! - **Who changed what.** The gateway names the agent acting for the person in `x-photos-actor`
//!   (vouched for by its secret); every change made that way is a row of `activity`, and a batch of
//!   the op log (`/api/ops`) says `by` whom.
use crate::api::{ApiError, AppState};
use crate::auth;
use crate::db;
use crate::family::Internal;
use anyhow::Result;
use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

type R<T> = Result<T, ApiError>;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/internal/agent/photos", post(photos))
}

#[derive(Deserialize)]
struct PhotosBody {
    ids: Vec<i64>,
    /// albums, faces and the place's coordinates as well
    #[serde(default)]
    detail: bool,
}

/// What an agent knows of each photo it may see, in the order asked; the others are left out.
async fn photos(_i: Internal, State(st): State<AppState>, Json(b): Json<PhotosBody>) -> R<Json<Value>> {
    if b.ids.len() > 500 {
        return Err(ApiError::bad("too many ids"));
    }
    let db = st.ctx.db.clone();
    let v = tokio::task::spawn_blocking(move || db.read(|c| summaries(c, &b.ids, b.detail))).await.map_err(|e| ApiError::internal(anyhow::anyhow!(e)))??;
    Ok(Json(json!({ "photos": v })))
}

/// `YYYY-MM-DDTHH:MM:SS` of a local wall-clock second count (what Photos stores as `taken_at`).
fn iso(t: i64) -> Option<String> {
    let d = time::OffsetDateTime::from_unix_timestamp(t).ok()?;
    d.format(time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]")).ok()
}

fn summaries(c: &rusqlite::Connection, ids: &[i64], detail: bool) -> Result<Vec<Value>> {
    let mut q = c.prepare_cached(
        "SELECT a.kind, a.status, a.taken_at, a.taken_src, a.width, a.height, a.duration_ms, a.favorite, a.archived, a.thumb_key, a.description,
                p.name, p.admin1, p.country, a.make, a.model, a.lat, a.lon,
                coalesce(f.rel_path, t.orig_path), (SELECT text FROM caption WHERE asset_id=a.id)
         FROM asset a
         LEFT JOIN file f ON f.asset_id=a.id AND f.role='main'
         LEFT JOIN trash_item t ON f.asset_id IS NULL AND t.asset_id=a.id AND t.role='main'
         LEFT JOIN place p ON p.id=a.place_id
         WHERE a.id=?1 AND a.private=0 AND a.hidden_part=0 AND a.status IN ('present','trashed') LIMIT 1",
    )?;
    let mut people = c.prepare_cached("SELECT DISTINCT p.name FROM face f JOIN person p ON p.id=f.person_id WHERE f.asset_id=?1 AND p.name IS NOT NULL AND p.hidden=0 ORDER BY p.name")?;
    let mut out = Vec::new();
    for &id in ids {
        let row = q
            .query_row([id], |r| {
                let path: Option<String> = r.get(18)?;
                let (folder, name) = match path.as_deref().and_then(|p| p.rsplit_once('/')) {
                    Some((f, n)) => (f.to_string(), n.to_string()),
                    None => (String::new(), path.clone().unwrap_or_default()),
                };
                let (make, model): (Option<String>, Option<String>) = (r.get(14)?, r.get(15)?);
                let camera = match (make, model) {
                    (Some(mk), Some(md)) if md.to_lowercase().starts_with(&mk.to_lowercase()) => Some(md),
                    (Some(mk), Some(md)) => Some(format!("{mk} {md}")),
                    (mk, md) => md.or(mk),
                };
                let place: Option<String> = r.get(11)?;
                let (admin1, country): (Option<String>, Option<String>) = (r.get(12)?, r.get(13)?);
                let place = place.map(|n| [Some(n), admin1, country].into_iter().flatten().collect::<Vec<_>>().join(", "));
                let taken: i64 = r.get(2)?;
                let dur: Option<i64> = r.get(6)?;
                let mut o = json!({
                    "id": id, "kind": r.get::<_, String>(0)?, "status": r.get::<_, String>(1)?,
                    "taken": if r.get::<_, String>(3)? == "mtime" { Value::Null } else { json!(iso(taken)) },
                    "width": r.get::<_, i64>(4)?, "height": r.get::<_, i64>(5)?, "duration_s": dur.map(|d| d / 1000),
                    "favourite": r.get::<_, i64>(7)? != 0, "archived": r.get::<_, i64>(8)? != 0,
                    "name": name, "folder": folder, "place": place, "camera": camera,
                    "caption": r.get::<_, Option<String>>(10)?, "auto_caption": r.get::<_, Option<String>>(19)?,
                    "thumbnail_key": format!("{:016x}", r.get::<_, Option<i64>>(9)?.unwrap_or(0) as u64),
                });
                if detail {
                    let (lat, lon): (Option<f64>, Option<f64>) = (r.get(16)?, r.get(17)?);
                    o["location"] = match (lat, lon) {
                        (Some(a), Some(b)) => json!({"lat": a, "lon": b}),
                        _ => Value::Null,
                    };
                }
                Ok(o)
            })
            .optional()?;
        let Some(mut o) = row else { continue };
        let names: Vec<String> = people.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        o["people"] = json!(names);
        if detail {
            let mut al = c.prepare_cached("SELECT al.id, al.name FROM album al JOIN album_asset aa ON aa.album_id=al.id WHERE aa.asset_id=?1 ORDER BY al.name")?;
            let albums: Vec<Value> = al.query_map([id], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?})))?.collect::<Result<_, _>>()?;
            o["albums"] = json!(albums);
        }
        out.push(o);
    }
    Ok(out)
}

/// Records what an agent changes: every POST, PATCH, PUT or DELETE the gateway makes for one (the
/// agent named in `x-photos-actor`) that succeeded. A batch the op log made (`"batch"` in the
/// answer) is found again by it.
pub async fn record(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let actor = st.gateway.as_deref().and_then(|s| auth::gateway_actor(s, req.headers()));
    let writes = matches!(*req.method(), Method::POST | Method::PATCH | Method::PUT | Method::DELETE);
    let Some(actor) = actor.filter(|_| writes) else { return next.run(req).await };
    let sub = st.gateway.as_deref().and_then(|s| auth::gateway_user(s, req.headers())).map(|u| u.0);
    let (method, path) = (req.method().to_string(), req.uri().path().to_string());
    // a body is kept for what a person would read in it (ids, names); never for the gateway's own
    // plumbing between libraries, which names folders on the server
    let keep = !path.starts_with("/api/internal/");
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, 1 << 20).await.unwrap_or_default();
    let note: Option<String> = keep.then(|| String::from_utf8_lossy(&bytes).chars().take(2000).collect());
    let res = next.run(Request::from_parts(parts, axum::body::Body::from(bytes))).await;
    if !res.status().is_success() {
        return res;
    }
    let (parts, body) = res.into_parts();
    let out = axum::body::to_bytes(body, 8 << 20).await.unwrap_or_default();
    let batch = serde_json::from_slice::<Value>(&out).ok().and_then(|v| v.get("batch").and_then(Value::as_str).map(str::to_string));
    let db = st.ctx.db.clone();
    let _ = tokio::task::spawn_blocking(move || {
        db.write(|c| {
            c.execute(
                "INSERT INTO activity(at, sub, actor, method, path, body, batch) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![db::now(), sub, actor, method, path, note, batch],
            )?;
            Ok(())
        })
    })
    .await;
    Response::from_parts(parts, axum::body::Body::from(out))
}

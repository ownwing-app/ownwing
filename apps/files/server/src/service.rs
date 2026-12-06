//! OwnWing ID's service calls about one person (packages/contracts/workspace/README.md § A service call):
//! what their drive takes (`GET /api/usage`), everything in it as a ZIP (`POST /api/export`) and
//! erasing them for good (`POST /api/erase`). Each carries `X-OwnWing-Service: <event token>` whose
//! `evt` is the route's; anyone else gets 401. A person Files never saw has nothing here.
//!
//! Photos' folder in each home is Photos' own: Photos counts it, exports it and erases it, so Files
//! leaves it out of the count and the export (the erase takes the whole home, after every app's export).
//! The Vault is in the export: it is the person's own archive (OWNWING_ID_ARCHIVE), written before the
//! erase takes the Vault with the rest, so nothing of theirs goes without a copy. It stays out of every
//! list, search and the MCP server as before; only this service call, OwnWing ID's, reads it.
use std::os::fd::AsFd;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use rustix::fs::OFlags;
use serde_json::json;

use crate::api::{ApiError, R, St, blocking};
use crate::lang::t;
use crate::session::Person;
use crate::space::{Base, Space};

/// The header OwnWing ID's service calls carry.
pub const HEADER: &str = "x-ownwing-service";

/// The person a service call is about, when OwnWing ID made it for `evt`.
fn caller(app: &crate::api::App, h: &HeaderMap, evt: &str) -> R<String> {
    let refused = || ApiError(StatusCode::UNAUTHORIZED, t("files.err.service_only", "Only OwnWing ID can ask this.", &[]));
    let Some(token) = h.get(HEADER).and_then(|v| v.to_str().ok()).map(str::trim).filter(|t| !t.is_empty()) else { return Err(refused()) };
    app.ownwing_id.check_service(token, evt, crate::session::now()).map_err(|e| {
        tracing::warn!("OwnWing ID service call ({evt}) refused: {e}");
        refused()
    })
}

/// The username `sub`'s space was made for (`<data>/spaces/<sub>/username`); none: Files never saw
/// them. `sub` is a checked subject (the token's), so it is safe in a path.
fn username_of(app: &crate::api::App, sub: &str) -> Option<String> {
    let u = std::fs::read_to_string(app.cfg.data.join("spaces").join(sub).join("username")).ok()?;
    let u = u.trim().to_string();
    crate::names::valid_username(&u).then_some(u)
}

fn person(sub: &str, username: &str) -> Person {
    Person { sub: sub.into(), username: username.into(), name: username.into(), scopes: vec![] }
}

/// Is this top-level name Photos' folder (Photos' own to count, export and erase)?
fn photos_folder(app: &crate::api::App, name: &str) -> bool {
    app.cfg.app_folders.of(name).is_some_and(|a| a.app == "photos")
}

fn dir_bytes(root: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.path().symlink_metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else if m.is_file() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

/// `GET /api/usage` → `{app, bytes, items}`: the files in their drive (Photos' folder left out), its
/// thumbnails and index.
pub async fn usage(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "usage")?;
    let client = app.ownwing_id.client.clone();
    let Some(username) = username_of(&app, &sub) else { return Ok(Json(json!({ "app": client, "bytes": 0, "items": 0 })).into_response()) };
    let a = app.clone();
    blocking(move || {
        let s: std::sync::Arc<Space> = a.space(&person(&sub, &username))?;
        let c = s.db.lock().unwrap();
        let tops: Vec<(i64, String)> = c.prepare("SELECT id, name FROM node WHERE parent=?1 AND folder=1 AND gone=0")?.query_map([crate::space::ROOT], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(Result::ok).collect();
        let skip = tops.iter().find(|(_, n)| photos_folder(&a, n)).map_or(-1, |(id, _)| *id);
        let (bytes, items): (i64, i64) = c.query_row(
            "WITH RECURSIVE sub(id) AS (SELECT id FROM node WHERE id=?1 UNION ALL SELECT x.id FROM node x JOIN sub ON x.parent=sub.id)
             SELECT COALESCE(SUM(size),0), COUNT(*) FROM node WHERE folder=0 AND gone=0 AND id NOT IN (SELECT id FROM sub)",
            [skip],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        drop(c);
        let own = dir_bytes(&a.cfg.data.join("spaces").join(&sub));
        Ok(Json(json!({ "app": client, "bytes": (bytes.max(0) as u64).saturating_add(own), "items": items })).into_response())
    })
    .await
}

/// `POST /api/export` → their drive as a ZIP (what is at the top of their home but Photos' folder
/// and the app's own `.files`; the Vault included, since the erase takes it), or 204 when it is empty.
pub async fn export(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "export")?;
    let Some(username) = username_of(&app, &sub) else { return Ok(StatusCode::NO_CONTENT.into_response()) };
    let a = app.clone();
    blocking(move || {
        let s = a.space(&person(&sub, &username))?;
        // the Vault comes too: the erase takes it, so the archive is its only copy. The files are read
        // straight from the folder (no Space::node), so the Vault's gate doesn't stand in the way
        let dir = s.open_at(Base::Files, "", OFlags::RDONLY | OFlags::DIRECTORY).map_err(|e| crate::space::io_refusal(e, "My Drive"))?;
        let mut kids = vec![];
        let mut d = rustix::fs::Dir::read_from(&dir)?;
        while let Some(e) = d.next() {
            let e = e?;
            if let Ok(k) = e.file_name().to_str()
                && k != "."
                && k != ".."
                && !crate::names::hidden_at_top(k)
                && !photos_folder(&a, k)
            {
                kids.push(k.to_string());
            }
        }
        if kids.is_empty() {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let mut items = vec![];
        for k in kids {
            items.push((rustix::io::dup(dir.as_fd())?, k.clone(), k));
        }
        // OwnWing ID's own call, so the Vault is read (`internal`); a person's ZIP leaves it out
        let set = crate::vault::internal(|| {
            let c = s.db.lock().unwrap();
            crate::serve::ZipSet::new(&s, &c, items)
        })?;
        Ok(crate::serve::zip(set, &format!("{username}.zip"), crate::serve::ZipLimits { items: u64::MAX, bytes: u64::MAX }))
    })
    .await
}

/// `POST /api/erase` → `{app, erased: true}`: their sessions, their home on the share and Files' own
/// folder for them are gone. The owner is never erased.
pub async fn erase(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "erase")?;
    if sub == "owner" {
        return Err(ApiError(StatusCode::FORBIDDEN, t("files.err.owner_never_erased", "The owner's drive is never erased.", &[])));
    }
    let client = app.ownwing_id.client.clone();
    app.sessions.forget(&sub);
    app.close_space(&sub);
    let a = app.clone();
    blocking(move || {
        if let Some(username) = username_of(&a, &sub) {
            let home = a.cfg.users_root.join(&username);
            match home.symlink_metadata() {
                // a link is removed, never followed
                Ok(m) if m.is_symlink() => std::fs::remove_file(&home)?,
                Ok(_) => std::fs::remove_dir_all(&home)?,
                Err(_) => {}
            }
            tracing::info!("erased {username}'s drive ({sub})");
        }
        let own = a.cfg.data.join("spaces").join(&sub);
        if own.exists() {
            std::fs::remove_dir_all(&own)?;
        }
        Ok(Json(json!({ "app": client, "erased": true })).into_response())
    })
    .await
}

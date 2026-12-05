//! OwnWing ID's service calls about one person (packages/contracts/workspace/README.md § A service call):
//! what their notes take (`GET /api/usage`), everything they own as a ZIP (`POST /api/export`) and
//! erasing them for good (`POST /api/erase`). Each carries `X-OwnWing-Service: <event token>` whose
//! `evt` is the route's; anyone else gets 401. A person Notes never saw has nothing here.
use std::io::Write;

use anyhow::Result;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::api::{ApiError, R, St, blocking};
use crate::doc::{self, Block};
use crate::lang::t;
use crate::names::{self, valid_id};
use crate::store::{Library, blocks_of_state};

/// The header OwnWing ID's service calls carry.
pub const HEADER: &str = "x-ownwing-service";

/// The person a service call is about, when OwnWing ID made it for `evt`.
fn caller(app: &crate::api::App, h: &HeaderMap, evt: &str) -> R<String> {
    let refused = || ApiError(StatusCode::UNAUTHORIZED, t("notes.err.service_only", "Only OwnWing ID can ask this.", &[]), false);
    let Some(token) = h.get(HEADER).and_then(|v| v.to_str().ok()).map(str::trim).filter(|t| !t.is_empty()) else { return Err(refused()) };
    app.ownwing_id.check_service(token, evt, crate::session::now()).map_err(|e| {
        tracing::warn!("OwnWing ID service call ({evt}) refused: {e}");
        refused()
    })
}

/// Does Notes hold a library for `sub`? (Looking never makes one.)
fn has_library(app: &crate::api::App, sub: &str) -> bool {
    app.cfg.data.join("people").join(sub).join("notes.db").exists()
}

/// `GET /api/usage` → `{app, bytes, items}`: their notes' documents, versions and attachments.
pub async fn usage(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "usage")?;
    let client = app.ownwing_id.client.clone();
    if !has_library(&app, &sub) {
        return Ok(Json(json!({ "app": client, "bytes": 0, "items": 0 })).into_response());
    }
    blocking(move || {
        let lib = app.library(&sub)?;
        let c = lib.db.lock().unwrap();
        let (n, f, v) = lib.usage(&c)?;
        let items: i64 = c.query_row("SELECT COUNT(*) FROM note", [], |r| r.get(0))?;
        Ok(Json(json!({ "app": client, "bytes": n + f + v, "items": items })).into_response())
    })
    .await
}

/// The folder path of each note (trash in `Trash`), the Markdown, the blocks, the versions and the
/// attachments of everything `lib` holds. Locked notes are in: this is their own archive.
fn archive(app: &crate::api::App, lib: &Library) -> Result<Option<Vec<u8>>> {
    let (folders, notes) = {
        let c = lib.db.lock().unwrap();
        (lib.folders(&c)?, lib.summaries(&c, "1=1 ORDER BY created_at", &[])?)
    };
    if folders.is_empty() && notes.is_empty() {
        return Ok(None);
    }
    let path_of = |fid: Option<&str>| -> String {
        let mut parts = vec![];
        let mut cur = fid.map(str::to_string);
        while let Some(c) = cur {
            let Some(f) = folders.iter().find(|f| f.id == c) else { break };
            if parts.len() > 64 {
                break;
            }
            parts.push(names::file_name(&f.name, "Folder"));
            cur = f.parent.clone();
        }
        parts.reverse();
        parts.join("/")
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut used: Vec<String> = vec![];
        let put = |z: &mut zip::ZipWriter<&mut std::io::Cursor<Vec<u8>>>, used: &mut Vec<String>, path: String, bytes: &[u8]| -> Result<()> {
            if used.contains(&path) {
                return Ok(());
            }
            z.start_file(path.as_str(), opts)?;
            z.write_all(bytes)?;
            used.push(path);
            Ok(())
        };
        // empty folders are kept too
        for f in &folders {
            let p = path_of(Some(&f.id));
            if !p.is_empty() {
                z.add_directory(format!("{p}/"), opts)?;
            }
        }
        let base = app.cfg.public_url.clone();
        for n in &notes {
            let mut dir = path_of(n.folder.as_deref());
            if n.trashed_at.is_some() {
                dir = if dir.is_empty() { "Trash".into() } else { format!("Trash/{dir}") };
            }
            let dir = if dir.is_empty() { String::new() } else { format!("{dir}/") };
            let stem = {
                let mut s = format!("{dir}{}", names::file_name(&n.title, "Note"));
                let mut k = 2;
                while used.contains(&format!("{s}.md")) {
                    s = format!("{dir}{} ({k})", names::file_name(&n.title, "Note"));
                    k += 1;
                }
                s
            };
            let (state, versions, atts) = {
                let c = lib.db.lock().unwrap();
                let state = lib.doc_state(&c, &n.id)?.unwrap_or_default();
                let mut st = c.prepare("SELECT created_at, by_name, doc FROM version WHERE note=?1 ORDER BY created_at")?;
                let versions = st.query_map([&n.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
                let mut st = c.prepare("SELECT id FROM attachment WHERE note=?1")?;
                let atts = st.query_map([&n.id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                (state, versions, atts)
            };
            let blocks = blocks_of_state(&state)?;
            let md = crate::md::to_markdown(&blocks, &mut |a, name| names::pct_encode(&format!("attachments/{a}-{}", names::file_name(name, "file"))).replace("%2F", "/"));
            put(&mut z, &mut used, format!("{stem}.md"), md.as_bytes())?;
            put(&mut z, &mut used, format!("{stem}.json"), &serde_json::to_vec_pretty(&json!({ "id": n.id, "title": n.title, "folder": n.folder, "pinned": n.pinned, "locked": n.locked, "createdAt": n.created_at, "updatedAt": n.updated_at, "trashedAt": n.trashed_at, "blocks": blocks }))?)?;
            for (at, by, doc) in versions {
                let vb: Vec<Block> = blocks_of_state(&doc).unwrap_or_default();
                let text = crate::md::to_markdown(&vb, &mut |a, _| format!("{base}{}{a}", doc::ATTACHMENTS));
                put(&mut z, &mut used, format!("{stem}.versions/{at}-{}.md", names::file_name(&by, "person")), text.as_bytes())?;
            }
            // every attachment of the note, whether or not a block still shows it
            for a in atts {
                if !valid_id('a', &a) {
                    continue;
                }
                let name = lib.attachment(&lib.db.lock().unwrap(), &a)?.map(|r| r.1).unwrap_or_default();
                if let Ok(bytes) = std::fs::read(lib.attachment_path(&a)) {
                    put(&mut z, &mut used, format!("{dir}attachments/{a}-{}", names::file_name(&name, "file")), &bytes)?;
                }
            }
        }
        z.finish()?;
    }
    Ok(Some(buf.into_inner()))
}

/// `POST /api/export` → everything they own as a ZIP, or 204 when they have nothing.
pub async fn export(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "export")?;
    if !has_library(&app, &sub) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    blocking(move || {
        let lib = app.library(&sub)?;
        let Some(bytes) = archive(&app, &lib)? else { return Ok(StatusCode::NO_CONTENT.into_response()) };
        let mut r = axum::body::Body::from(bytes).into_response();
        r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        Ok(r)
    })
    .await
}

/// `POST /api/erase` → `{app, erased: true}`: their library, their sessions, their grants and what
/// they own in the directory are gone. Notes others own that were shared with them are untouched.
pub async fn erase(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = caller(&app, &h, "erase")?;
    if sub == "owner" {
        return Err(ApiError(StatusCode::FORBIDDEN, t("notes.err.owner_never_erased", "The owner's notes are never erased.", &[]), false));
    }
    let client = app.ownwing_id.client.clone();
    blocking(move || {
        app.sessions.forget(&sub);
        // their notes' rooms leave memory with their library
        let ids: Vec<String> = if has_library(&app, &sub) {
            let lib = app.library(&sub)?;
            let c = lib.db.lock().unwrap();
            let mut ids = vec![];
            for q in ["SELECT id FROM note", "SELECT id FROM folder"] {
                ids.extend(c.prepare(q)?.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
            }
            ids
        } else {
            vec![]
        };
        for id in &ids {
            app.rooms.drop_note(id);
        }
        app.dir.erase_person(&sub)?;
        app.close_library(&sub);
        let dir = app.cfg.data.join("people").join(&sub);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        tracing::info!("erased {sub}'s notes");
        Ok(Json(json!({ "app": client, "erased": true })).into_response())
    })
    .await
}

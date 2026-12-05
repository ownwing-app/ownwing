//! OwnWing ID's service calls about one person (packages/contracts/workspace/README.md § A service call):
//! what their calendars and lists take (`GET /api/usage`), everything of theirs as a ZIP of `.ics`
//! files (`POST /api/export`) and erasing them for good (`POST /api/erase`). Each carries
//! `X-OwnWing-Service: <event token>` whose `evt` is the route's and whose `aud` is `calendar` or
//! `reminders`; anyone else gets 401. Calendar answers for the calendars (events), Reminders for the
//! lists, so nothing is counted twice; erasing takes both at once (every export has been made by then).
//! Family collections are never theirs: the export holds copies of what they made there, the erase
//! leaves them alone.
use std::io::Write;

use anyhow::Result;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::api::{ApiError, R, St, Which, blocking};
use crate::ical::{self, Comp};
use crate::lang::t;
use crate::model;
use crate::store::Coll;

/// The header OwnWing ID's service calls carry.
pub const HEADER: &str = "x-ownwing-service";

fn kind_of(w: Which) -> &'static str {
    if w == Which::Reminders { "reminders" } else { "events" }
}

/// `GET /api/usage` → `{app, bytes, items}`: the `.ics` files of their own calendars (or lists).
pub async fn usage(State(app): St, h: HeaderMap) -> R<Response> {
    let (sub, which) = app.service_caller(&h, "usage")?;
    blocking(move || {
        let mut out = json!({ "app": which.id(), "bytes": 0, "items": 0 });
        if let Some((username, _)) = app.store.person_by_sub(&sub) {
            let (mut bytes, mut items) = (0, 0);
            for (slug, m) in app.store.owned(&username, Some(kind_of(which))) {
                let (b, n) = app.store.stats(&username, &slug, &m.kind)?;
                bytes += b;
                items += n;
            }
            out = json!({ "app": which.id(), "bytes": bytes, "items": items });
        }
        Ok(Json(out).into_response())
    })
    .await
}

/// One collection as a single `.ics`: its objects' components, each time zone once.
pub fn collection_ics(a: &crate::api::App, c: &Coll) -> Result<String> {
    collection_ics_where(a, c, |_| true)
}

/// The same, only the objects `keep` accepts (the person's own items in a family collection).
pub fn collection_ics_where(a: &crate::api::App, c: &Coll, keep: impl Fn(&[Comp]) -> bool) -> Result<String> {
    let mut cal = model::wrap(Comp::new("X"));
    cal[0].comps.clear();
    cal[0].props.push(ical::Prop::new("X-WR-CALNAME", &ical::escape(&c.meta.name)));
    let mut tzs: Vec<String> = Vec::new();
    for r in a.store.rows(&c.owner, &c.slug, None)? {
        let Some((data, _)) = a.store.read(&c.owner, &c.slug, &r.name)? else { continue };
        let Ok(parsed) = ical::parse(&String::from_utf8_lossy(&data)) else { continue };
        if !keep(&parsed) {
            continue;
        }
        for k in parsed.iter().flat_map(|x| x.comps.iter()) {
            if k.name == "VTIMEZONE" {
                let id = k.text("TZID").unwrap_or_default();
                if tzs.contains(&id) {
                    continue;
                }
                tzs.push(id);
            }
            cal[0].comps.push(k.clone());
        }
    }
    Ok(ical::write(&cal))
}

fn file_name(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Calendar".into() } else { n }
}

/// Did `sub` make this object in a family collection? (the creator marker, or they organise it)
fn made_by(sub: &str, parsed: &[Comp]) -> bool {
    model::items(parsed).any(|i| i.text("X-OWNWING-CREATED-BY").as_deref() == Some(sub) || i.prop("ORGANIZER").and_then(model::sub_of).as_deref() == Some(sub))
}

/// `POST /api/export` → a ZIP: `Calendars/<name>.ics` (or `Lists/`) for each of their own, and
/// `Family copies/<name>.ics` for what they made in the family's; 204 when there is nothing.
pub async fn export(State(app): St, h: HeaderMap) -> R<Response> {
    let (sub, which) = app.service_caller(&h, "export")?;
    blocking(move || {
        let Some((username, _)) = app.store.person_by_sub(&sub) else { return Ok(StatusCode::NO_CONTENT.into_response()) };
        let who = crate::store::Who { sub: sub.clone(), username: username.clone(), name: String::new(), own: true, write: false };
        let (dir, kind) = if which == Which::Reminders { ("Lists", "reminders") } else { ("Calendars", "events") };
        let mut files: Vec<(String, String)> = vec![];
        let mut used: Vec<String> = vec![];
        let mut unique = |dir: &str, base: String| {
            let mut n = base.clone();
            let mut k = 2;
            while used.contains(&format!("{dir}/{n}")) {
                n = format!("{base} ({k})");
                k += 1;
            }
            used.push(format!("{dir}/{n}"));
            n
        };
        for (slug, m) in app.store.owned(&username, Some(kind)) {
            let c = app.store.coll_as_owner(&username, &slug)?;
            files.push((format!("{dir}/{}.ics", unique(dir, file_name(&m.name))), collection_ics(&app, &c)?));
        }
        for c in app.store.colls(&who)?.into_iter().filter(|c| c.family() && c.meta.kind == kind) {
            let ics = collection_ics_where(&app, &c, |p| made_by(&sub, p))?;
            if ics.contains("BEGIN:VEVENT") || ics.contains("BEGIN:VTODO") {
                files.push((format!("Family copies/{}.ics", unique("Family copies", file_name(&c.meta.name))), ics));
            }
        }
        if files.is_empty() {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for (path, text) in &files {
                z.start_file(path.as_str(), opts)?;
                z.write_all(text.as_bytes())?;
            }
            z.finish()?;
        }
        let mut r = axum::body::Body::from(buf.into_inner()).into_response();
        r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        Ok(r)
    })
    .await
}

/// `POST /api/erase` → `{app, erased: true}`: their own calendars and lists, their index, their
/// sessions, the grants that name them and their settings are gone. The family's collections and
/// what others shared with them are untouched.
pub async fn erase(State(app): St, h: HeaderMap) -> R<Response> {
    let (sub, which) = app.service_caller(&h, "erase")?;
    if sub == "owner" {
        return Err(ApiError::new(StatusCode::FORBIDDEN, t("calendar.err.owner_never_erased", "The owner's calendars are never erased.", &[])));
    }
    blocking(move || {
        app.sessions.revoke(&sub);
        if let Some((username, _)) = app.store.person_by_sub(&sub) {
            app.store.erase_person(&sub, &username)?;
            tracing::info!("erased {username}'s calendars and lists");
        }
        Ok(Json(json!({ "app": which.id(), "erased": true })).into_response())
    })
    .await
}

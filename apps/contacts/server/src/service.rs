//! OwnWing ID's service calls about one person (packages/contracts/workspace/README.md § A service call):
//! what their address books take (`GET /api/usage`), everything of theirs as a ZIP of `.vcf` files
//! (`POST /api/export`) and erasing them for good (`POST /api/erase`). Each carries
//! `X-OwnWing-Service: <event token>` whose `evt` is the route's and whose `aud` is `contacts`;
//! anyone else gets 401. The family's books are never theirs: the export holds copies of the cards
//! they added there (`X-OWNWING-CREATED-BY`), the erase leaves them alone, as it does what others
//! shared with them.
use std::io::Write;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::api::{ApiError, R, St, blocking, vcard_text};
use crate::lang::t;
use crate::model;
use crate::store::{Coll, FAMILY, Who};
use crate::vcard;

/// The header OwnWing ID's service calls carry.
pub const HEADER: &str = "x-ownwing-service";

/// `GET /api/usage` → `{app, bytes, items}`: the `.vcf` files of their own books.
pub async fn usage(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = app.service_caller(&h, "usage")?;
    blocking(move || {
        let mut out = json!({ "app": "contacts", "bytes": 0, "items": 0 });
        if let Some((username, _)) = app.store.person_by_sub(&sub) {
            let (mut bytes, mut items) = (0, 0);
            for (slug, _) in app.store.owned(&username) {
                let (b, n) = app.store.stats(&username, &slug)?;
                bytes += b;
                items += n;
            }
            out = json!({ "app": "contacts", "bytes": bytes, "items": items });
        }
        Ok(Json(out).into_response())
    })
    .await
}

fn file_name(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Contacts".into() } else { n }
}

/// The names of the cards in a book that `keep` accepts.
fn names_where(a: &crate::api::App, c: &Coll, keep: impl Fn(&vcard::Card) -> bool) -> anyhow::Result<Vec<(Coll, String)>> {
    let mut out = vec![];
    for r in a.store.rows(&c.owner, &c.slug)? {
        let Some((data, _)) = a.store.read(&c.owner, &c.slug, &r.name)? else { continue };
        if let Ok(card) = vcard::parse(&String::from_utf8_lossy(&data))
            && keep(&card)
        {
            out.push((c.clone(), r.name));
        }
    }
    Ok(out)
}

/// `POST /api/export` → a ZIP: `Contacts/<book>.vcf` for each of their own books, and
/// `Family copies/<book>.vcf` for what they added to the family's; 204 when there is nothing.
pub async fn export(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = app.service_caller(&h, "export")?;
    blocking(move || {
        let Some((username, _)) = app.store.person_by_sub(&sub) else { return Ok(StatusCode::NO_CONTENT.into_response()) };
        let who = Who { sub: sub.clone(), username: username.clone(), name: String::new(), own: true, write: false };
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
        for (slug, m) in app.store.owned(&username) {
            let c = app.store.coll_as_owner(&username, &slug)?;
            let items = names_where(&app, &c, |_| true)?;
            files.push((format!("Contacts/{}.vcf", unique("Contacts", file_name(&m.name))), vcard_text(&app, &items)?));
        }
        for c in app.store.colls(&who)?.into_iter().filter(|c| c.owner == FAMILY) {
            let items = names_where(&app, &c, |card| model::creator_of(card).as_deref() == Some(sub.as_str()))?;
            if !items.is_empty() {
                files.push((format!("Family copies/{}.vcf", unique("Family copies", file_name(&c.meta.name))), vcard_text(&app, &items)?));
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

/// `POST /api/erase` → `{app, erased: true}`: their own books, their index, their sessions, the
/// grants that name them and their settings are gone. The family's books and what others shared
/// with them are untouched.
pub async fn erase(State(app): St, h: HeaderMap) -> R<Response> {
    let sub = app.service_caller(&h, "erase")?;
    if sub == "owner" {
        return Err(ApiError(StatusCode::FORBIDDEN, t("contacts.err.owner_never_erased", "The owner's address books are never erased.", &[])));
    }
    blocking(move || {
        app.sessions.revoke(&sub);
        if let Some((username, _)) = app.store.person_by_sub(&sub) {
            app.store.erase_person(&sub, &username)?;
            tracing::info!("erased {username}'s address books");
        }
        Ok(Json(json!({ "app": "contacts", "erased": true })).into_response())
    })
    .await
}

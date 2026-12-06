//! Tags on files and folders (P3), like Finder's: words a person puts on items, shown on them, and
//! a filter in search (`/api/search?tag=`). A tag is kept as typed; two that differ only in case are
//! the same tag. They live in the person's index and follow the item.
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use axum::extract::Path;
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{App, Me, R, blocking};
use crate::lang::t;
use crate::names;
use crate::space::{ROOT, Space, refuse};

/// The most tags on one item, and the longest tag.
pub const MAX_TAGS: usize = 20;
pub const MAX_CHARS: usize = 40;

/// A tag as typed, checked: trimmed, no control characters, 1 to 40 characters.
pub fn clean(tag: &str) -> Result<String> {
    let t0: String = tag.trim().chars().filter(|c| !c.is_control()).collect();
    let t0 = t0.trim().to_string();
    if t0.is_empty() || t0.chars().count() > MAX_CHARS {
        return Err(refuse(400, t("files.err.tag_length", "A tag is 1 to 40 characters.", &[])));
    }
    Ok(t0)
}

/// The tags of each of `ids` (in the order they were added).
pub fn of(c: &Connection, ids: &[i64]) -> HashMap<i64, Vec<String>> {
    let mut out: HashMap<i64, Vec<String>> = HashMap::new();
    if ids.is_empty() {
        return out;
    }
    // a few hundred ids at a time keep the statement short
    for part in ids.chunks(500) {
        let marks = part.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let Ok(mut q) = c.prepare(&format!("SELECT node, tag FROM tag WHERE node IN ({marks}) ORDER BY rowid")) else { continue };
        let Ok(rows) = q.query_map(rusqlite::params_from_iter(part.iter()), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) else { continue };
        for (n, tg) in rows.flatten() {
            out.entry(n).or_default().push(tg);
        }
    }
    out
}

/// Sets an item's tags (all of them; an empty list removes them).
pub fn set(space: &Space, c: &Connection, id: i64, tags: &[String]) -> Result<crate::space::Node> {
    space.node(c, id)?;
    if id == ROOT {
        return Err(refuse(400, t("files.err.no_tags_on_my_drive", "My Drive itself can't have tags.", &[])));
    }
    if tags.len() > MAX_TAGS {
        return Err(refuse(400, t("files.err.too_many_tags", "At most 20 tags on one item.", &[])));
    }
    let mut seen = std::collections::HashSet::new();
    let mut keep = vec![];
    for tg in tags {
        let tg = clean(tg)?;
        if seen.insert(names::fold(&tg)) {
            keep.push(tg);
        }
    }
    let tx = c.unchecked_transaction()?;
    c.execute("DELETE FROM tag WHERE node=?1", [id])?;
    for tg in &keep {
        c.execute("INSERT INTO tag(node, tag, fold) VALUES(?1,?2,?3)", params![id, tg, names::fold(tg)])?;
    }
    tx.commit()?;
    space.node(c, id)
}

/// Every tag the person uses, with how many items carry it (in the drive, not the trash or the Vault).
pub fn all(c: &Connection) -> Result<Vec<Value>> {
    let hidden_root = crate::vault::id(c);
    let mut q = c.prepare("SELECT MIN(t.tag), t.fold, t.node FROM tag t JOIN node n ON n.id=t.node WHERE n.gone=0 AND n.missing_since IS NULL GROUP BY t.fold, t.node")?;
    let rows: Vec<(String, String, i64)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.filter_map(Result::ok).collect();
    let hidden = if hidden_root.is_some() { crate::vault::hidden(c, rows.iter().map(|r| r.2)) } else { Default::default() };
    let mut by: Vec<(String, String, i64)> = vec![];
    for (tg, fold, node) in rows {
        if hidden.contains(&node) {
            continue;
        }
        match by.iter_mut().find(|x| x.1 == fold) {
            Some(x) => x.2 += 1,
            None => by.push((tg, fold, 1)),
        }
    }
    by.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(by.into_iter().map(|(tag, _, count)| json!({ "tag": tag, "count": count })).collect())
}

// ---------- the API (packages/contracts/files/README.md § Tags) ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/api/tags", get(list_tags)).route("/api/nodes/{id}/tags", put(set_tags))
}

async fn list_tags(me: Me) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(json!({ "items": all(&c)? })))
    })
    .await
}

#[derive(Deserialize)]
struct Tags {
    tags: Vec<String>,
}

async fn set_tags(me: Me, Path(id): Path<i64>, Json(b): Json<Tags>) -> R<Json<Value>> {
    let s = me.space;
    blocking(move || {
        let c = s.db.lock().unwrap();
        let n = set(&s, &c, id, &b.tags)?;
        s.changed(&[n.parent.unwrap_or(ROOT)]);
        Ok(Json(json!({ "node": n })))
    })
    .await
}

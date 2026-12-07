//! Activity (P2): who did what to an item, kept in the space's own index (`activity`, beside
//! `node`), so it follows the same isolation as the items. Written by the drive's own actions, by
//! the people a folder is shared with and by links; read for one item, or a folder and everything
//! in it. The table is made here (`IF NOT EXISTS`) rather than in `space.rs`'s schema, so the
//! sharing work stays in its own modules.
use anyhow::Result;
use rusqlite::{Connection, params};
use serde::Serialize;

use crate::space::{Space, now_ms};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS activity(
  id INTEGER PRIMARY KEY,
  node INTEGER NOT NULL,
  item TEXT NOT NULL,         -- its name then (it may be renamed or deleted since)
  at INTEGER NOT NULL,
  who TEXT NOT NULL,          -- a person's sub, or link:<id> for a file request
  name TEXT NOT NULL,         -- who, as people saw them then
  what TEXT NOT NULL,         -- upload, folder, rename, move, trash, restore, version, share, unshare, link, unlink
  detail TEXT                 -- the new name, whom it was shared with, …
);
CREATE INDEX IF NOT EXISTS activity_node ON activity(node, at);
";

/// One thing that happened.
#[derive(Serialize, Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub at: i64,
    pub node: i64,
    pub item: String,
    pub who: Who,
    pub what: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
pub struct Who {
    /// a person's sub; absent for a link
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub name: String,
    /// someone through a link (a file request)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub link: bool,
}

fn ready(c: &Connection) -> Result<()> {
    c.execute_batch(SCHEMA)?;
    Ok(())
}

/// Notes `what` on `node` by `who` (a sub or `link:<id>`) named `name`. Never fails the action it
/// records: a write that can't be noted is only logged.
pub fn note(s: &Space, c: &Connection, node: i64, who: &str, name: &str, what: &str, detail: Option<&str>) {
    let r = (|| -> Result<()> {
        ready(c)?;
        let item: String = c.query_row("SELECT name FROM node WHERE id=?1", [node], |r| r.get(0)).unwrap_or_default();
        c.execute(
            "INSERT INTO activity(node, item, at, who, name, what, detail) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![node, if item.is_empty() { "My Drive".to_string() } else { item }, now_ms(), who, name, what, detail],
        )?;
        // a year of history, at most 50,000 rows a space
        c.execute("DELETE FROM activity WHERE at < ?1 OR id <= (SELECT MAX(id) FROM activity) - 50000", [now_ms() - 366 * 86_400_000])?;
        Ok(())
    })();
    if let Err(e) = r {
        tracing::warn!("activity of {}: {e:#}", s.username);
    }
}

/// Notes the same thing on several items.
pub fn note_all(s: &Space, c: &Connection, nodes: &[i64], who: &str, name: &str, what: &str) {
    for n in nodes {
        note(s, c, *n, who, name, what, None);
    }
}

/// What happened to `node` and, for a folder, to everything in it (the newest first, at most 200).
pub fn of(c: &Connection, node: i64) -> Result<Vec<Entry>> {
    ready(c)?;
    let mut q = c.prepare(
        "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION ALL SELECT n.id FROM node n JOIN sub ON n.parent = sub.id)
         SELECT id, at, node, item, who, name, what, detail FROM activity WHERE node IN (SELECT id FROM sub) ORDER BY at DESC, id DESC LIMIT 200",
    )?;
    let rows = q
        .query_map([node], |r| {
            let who: String = r.get(4)?;
            let link = who.starts_with("link:");
            Ok(Entry {
                id: r.get(0)?,
                at: r.get(1)?,
                node: r.get(2)?,
                item: r.get(3)?,
                who: Who { sub: (!link).then_some(who), name: r.get(5)?, link },
                what: r.get(6)?,
                detail: r.get(7)?,
            })
        })?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

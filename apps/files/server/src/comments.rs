//! Comments on a file or folder (P3): who wrote it, when, the text; the author deletes their own.
//! They live in the person's own index beside the item, so they follow it through renames and
//! moves and go when it is deleted for good. With sharing (P2) the people an item is shared with
//! comment too, each as themselves.
use std::sync::Arc;

use anyhow::Result;
use axum::extract::Path;
use axum::routing::{delete, get};
use axum::{Json, Router};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::{App, Me, R, blocking, node_id};
use crate::lang::t;
use crate::space::{Space, now_ms, refuse};

/// The longest comment, in characters.
pub const MAX_CHARS: usize = 4000;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Comment {
    pub id: i64,
    pub body: String,
    /// ms
    pub created: i64,
    pub author: Author,
    /// written by the person asking (they may delete it)
    pub mine: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Author {
    pub sub: String,
    pub name: String,
    pub username: String,
}

pub fn list(c: &Connection, node: i64, me: &str) -> Result<Vec<Comment>> {
    let mut q = c.prepare("SELECT id, body, created_at, author, name, username FROM comment WHERE node=?1 ORDER BY created_at, id")?;
    Ok(q.query_map([node], |r| {
        let sub: String = r.get(3)?;
        Ok(Comment { id: r.get(0)?, body: r.get(1)?, created: r.get(2)?, mine: sub == me, author: Author { sub, name: r.get(4)?, username: r.get(5)? } })
    })?
    .filter_map(Result::ok)
    .collect())
}

pub fn add(space: &Space, c: &Connection, node: i64, who: &crate::session::Person, body: &str) -> Result<Comment> {
    space.node(c, node)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(refuse(400, t("files.err.comment_empty", "Write something first.", &[])));
    }
    if body.chars().count() > MAX_CHARS {
        return Err(refuse(400, t("files.err.comment_too_long", "That comment is too long (4,000 characters at most).", &[])));
    }
    let body: String = body.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    c.execute(
        "INSERT INTO comment(node, author, name, username, body, created_at) VALUES(?1,?2,?3,?4,?5,?6)",
        params![node, who.sub, who.name, who.username, body, now_ms()],
    )?;
    let id = c.last_insert_rowid();
    Ok(list(c, node, &who.sub)?.into_iter().find(|x| x.id == id).ok_or_else(crate::space::not_found)?)
}

pub fn remove(space: &Space, c: &Connection, node: i64, id: i64, me: &str) -> Result<()> {
    space.node(c, node)?;
    let author: String = c
        .query_row("SELECT author FROM comment WHERE node=?1 AND id=?2", params![node, id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| refuse(404, t("files.err.comment_gone", "That comment isn't here any more.", &[])))?;
    if author != me {
        return Err(refuse(403, t("files.err.comment_not_yours", "Only the person who wrote a comment can delete it.", &[])));
    }
    c.execute("DELETE FROM comment WHERE id=?1", [id])?;
    Ok(())
}

// ---------- the API (packages/contracts/files/README.md § Comments) ----------

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/api/nodes/{id}/comments", get(list_comments).post(add_comment)).route("/api/nodes/{id}/comments/{cid}", delete(delete_comment))
}

async fn list_comments(me: Me, Path(id): Path<String>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let s = me.space;
    let sub = me.person.sub.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        s.node(&c, id)?;
        Ok(Json(json!({ "items": list(&c, id, &sub)? })))
    })
    .await
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
}

async fn add_comment(me: Me, Path(id): Path<String>, Json(b): Json<NewComment>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let s = me.space;
    let who = me.person.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        Ok(Json(json!({ "comment": add(&s, &c, id, &who, &b.body)? })))
    })
    .await
}

async fn delete_comment(me: Me, Path((id, cid)): Path<(String, i64)>) -> R<Json<Value>> {
    let id = node_id(&id)?;
    let s = me.space;
    let sub = me.person.sub.clone();
    blocking(move || {
        let c = s.db.lock().unwrap();
        remove(&s, &c, id, cid, &sub)?;
        Ok(Json(json!({ "ok": true })))
    })
    .await
}

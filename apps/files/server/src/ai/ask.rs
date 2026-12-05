//! Ask your files, and summaries: the local language model on `photos-ml`'s GPU, given only the
//! asking person's own passages (never the Vault, never a file the guard flagged, never another
//! person's), answering with the files it used. Without a GPU: 409 `needs: "gpu"`.
use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Result;
use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{index, needs_gpu};
use crate::api::{App, Me, R, SearchQ, St, blocking, search_items};
use crate::lang::t;
use crate::space::{Space, now_ms, refuse};

/// Passages given to the model, and their length.
const SOURCES: usize = 6;
const SOURCE_CHARS: usize = 1200;

const SYSTEM: &str = "You answer questions about the person's own files. Use only the numbered passages you are given. \
Cite each passage you use as [n]. If the passages don't hold the answer, say you couldn't find it in their files. \
Answer in the language of the question, in a few sentences.";

/// Qwen3 may think aloud first; the answer is what follows.
fn tidy(answer: &str) -> String {
    let a = match answer.rfind("</think>") {
        Some(i) => &answer[i + 8..],
        None => answer,
    };
    a.trim().to_string()
}

fn flagged(c: &rusqlite::Connection, id: i64) -> bool {
    c.query_row("SELECT sensitive IS NOT NULL FROM ai_seen WHERE node=?1", [id], |r| r.get::<_, bool>(0)).optional().ok().flatten().unwrap_or(false)
}

/// The answer and its sources, or 409 without a GPU. Blocking.
pub fn ask(app: &App, s: &Space, question: &str) -> Result<Value> {
    let question = question.trim();
    if question.is_empty() || question.chars().count() > 1000 {
        return Err(refuse(400, t("files.err.ai_question", "Ask a question of 1 to 1,000 characters.", &[])));
    }
    let Some(b) = app.ai.backend().filter(|b| b.health().ask) else {
        return Err(refuse(409, t("files.err.ai_needs_gpu", "Ask and summaries need a GPU on the server, with its language model. Everything else works without one.", &[])));
    };
    let qv = b.embed_query(question)?;
    let (sources, prompt) = {
        let c = s.db.lock().unwrap();
        if !super::on(&c) {
            return Err(refuse(409, t("files.err.ai_off", "Search & AI is off. Turn it on in Settings.", &[])));
        }
        // passages by meaning, then files found by their words
        let mut picked: Vec<(i64, String)> = vec![];
        let mut q: Vec<(i64, f32, Option<String>)> = vec![];
        for (node, _, passage, v) in index::vectors(&c, "doc") {
            let sc = super::backend::cosine(&qv.doc, &v);
            if sc >= b.floors().0 {
                q.push((node, sc, passage));
            }
        }
        q.sort_by(|a, b| b.1.total_cmp(&a.1));
        let hidden = crate::vault::hidden(&c, q.iter().map(|x| x.0));
        for (node, _, p) in q {
            if picked.len() >= SOURCES {
                break;
            }
            if hidden.contains(&node) || flagged(&c, node) || s.node(&c, node).is_err() {
                continue;
            }
            if let Some(p) = p {
                picked.push((node, p));
            }
        }
        if picked.len() < SOURCES {
            let words = search_items(s, &c, &SearchQ { q: Some(question.to_string()), ..Default::default() })?;
            for v in words.iter().filter(|v| v["folder"] == false) {
                if picked.len() >= SOURCES {
                    break;
                }
                let id = v["id"].as_i64().unwrap_or_default();
                if picked.iter().any(|p| p.0 == id) || flagged(&c, id) {
                    continue;
                }
                let body: Option<String> = c.query_row("SELECT body FROM doc_text WHERE rowid=?1", [id], |r| r.get(0)).optional()?;
                if let Some(body) = body.filter(|b| !b.trim().is_empty()) {
                    picked.push((id, body.chars().take(SOURCE_CHARS).collect()));
                }
            }
        }
        let mut prompt = String::new();
        let mut sources = vec![];
        let mut seen = HashSet::new();
        for (n, (id, text)) in picked.iter().enumerate() {
            let node = s.node(&c, *id)?;
            prompt.push_str(&format!("[{}] {}\n{}\n\n", n + 1, node.name, text.chars().take(SOURCE_CHARS).collect::<String>()));
            if seen.insert(*id) {
                let folder = node.parent.and_then(|p| s.node(&c, p).ok()).map(|f| if f.id == crate::space::ROOT { "My Drive".to_string() } else { f.name });
                sources.push(json!({ "n": n + 1, "id": id, "name": node.name, "kind": node.kind, "folderName": folder, "passage": text.chars().take(240).collect::<String>() }));
            }
        }
        (sources, prompt)
    };
    if sources.is_empty() {
        return Ok(json!({ "answer": t("files.ai.not_found", "I couldn't find that in your files.", &[]), "sources": [] }));
    }
    let answer = tidy(&b.generate(SYSTEM, &format!("{prompt}Question: {question}"), 400)?);
    Ok(json!({ "answer": answer, "sources": sources }))
}

/// A file's summary, made by the local model and kept for this content. Blocking.
pub fn summary(app: &App, s: &Space, id: i64) -> Result<Value> {
    let Some(b) = app.ai.backend().filter(|b| b.health().ask) else {
        return Err(refuse(409, t("files.err.ai_needs_gpu", "Ask and summaries need a GPU on the server, with its language model. Everything else works without one.", &[])));
    };
    let (node, text) = {
        let c = s.db.lock().unwrap();
        let n = s.node(&c, id)?;
        if crate::vault::inside(&c, id) {
            return Err(crate::space::not_found());
        }
        if flagged(&c, id) {
            return Err(refuse(403, t("files.err.ai_flagged", "This file looks sensitive (an ID, a card or a bank account), so it isn't given to the model.", &[])));
        }
        if let Some(sm) = c.query_row("SELECT text FROM ai_summary WHERE node=?1 AND ver=?2", params![id, n.ver], |r| r.get::<_, String>(0)).optional()? {
            return Ok(json!({ "summary": sm, "cached": true }));
        }
        let body: Option<String> = c.query_row("SELECT body FROM doc_text WHERE rowid=?1", [id], |r| r.get(0)).optional()?;
        let Some(body) = body.filter(|b| !b.trim().is_empty()) else {
            return Err(refuse(422, t("files.err.ai_no_words", "There are no words in this file to summarise.", &[])));
        };
        (n, body.chars().take(8000).collect::<String>())
    };
    let sm = tidy(&b.generate(
        "You summarise one of the person's documents in three to five short sentences: what it is, who it is from or for, the key dates, amounts and obligations. Write in the document's language.",
        &format!("[1] {}\n{text}", node.name),
        300,
    )?);
    let c = s.db.lock().unwrap();
    c.execute("INSERT OR REPLACE INTO ai_summary(node, ver, text, at) VALUES(?1,?2,?3,?4)", params![id, node.ver, sm, now_ms()])?;
    Ok(json!({ "summary": sm, "cached": false }))
}

#[derive(Deserialize)]
pub struct AskB {
    question: String,
}

pub async fn ask_route(me: Me, State(app): St, Json(b): Json<AskB>) -> R<Response> {
    if !app.ai.health().ask {
        return Ok(needs_gpu());
    }
    let s: Arc<Space> = me.space;
    blocking(move || Ok(Json(ask(&app, &s, &b.question)?).into_response())).await
}

pub async fn summary_route(me: Me, State(app): St, Path(id): Path<i64>) -> R<Response> {
    if !app.ai.health().ask {
        return Ok(needs_gpu());
    }
    let s: Arc<Space> = me.space;
    blocking(move || Ok(Json(summary(&app, &s, id)?).into_response())).await
}

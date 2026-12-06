//! Notes' own MCP server (tools/agent/design/mcp.md § 4), mounted at `/mcp` for the gateway only: the
//! gateway trades the agent's token for a short-lived Notes token (`aud` notes, `act`, `access`,
//! 120 s) and calls these tools, resources and prompts. Every tool goes through the same functions
//! as the web API (`api.rs`: `access`, `change_note_of`, `set_shares`, …) and every write is made
//! into the note's live room (`live.rs` `Room::change`), so people editing at the same moment see
//! the agent's change as it lands. Locked notes are absent: never listed, found or counted, and by
//! id they answer "not found" (an agent can't unlock one).
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{Map, Value, json};
use yrs::Doc;

use crate::api::{self, App, Me};
use crate::doc::{self, Block};
use crate::live::Peer;
use crate::session::{self, Person};
use crate::store::{Grant, Grantee, Library, Refusal, Role, Summary, now_ms};
use crate::{md, ownwing_id};

/// The most text one call or resource read answers (tools/agent/design/mcp.md § 6).
const MAX_TEXT: usize = 256 * 1024;
/// A note's Markdown after `get_note` is kept this long for `update`'s three-way merge.
const READS_KEPT: usize = 32;
/// The colour of an agent among the people in a note.
const AGENT_COLOR: &str = "#6E56CF";

// ---------------------------------------------------------------------------------- signing in

/// Who is calling: the person, the agent acting for them, and whether it may write.
#[derive(Clone)]
pub struct Caller {
    me: Me,
    agent: String,
    write: bool,
}

impl Caller {
    #[cfg(test)]
    pub fn of(me: Me, agent: &str, write: bool) -> Caller {
        Caller { me, agent: agent.into(), write }
    }
    /// "Alice, through Claude Code": how versions and presence name the actor.
    fn actor(&self) -> String {
        format!("{}, through {}", self.me.person.name, self.agent)
    }
}

fn unauthorized(why: &str) -> Response {
    let mut r = (StatusCode::UNAUTHORIZED, axum::Json(json!({"error": why}))).into_response();
    r.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer realm=\"notes\""));
    r
}

/// `Authorization: Bearer <app token>`: an OwnWing token for Notes with `act` and `access`; 401
/// otherwise. The agent's token is no session: nothing is stored and a locked note stays shut.
pub async fn guard(State(app): State<Arc<App>>, mut req: Request, next: Next) -> Response {
    let Some(tok) = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim) else {
        return unauthorized("Sign in first.");
    };
    let (c, agent, write) = match app.ownwing_id.check_agent(tok, session::now()) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("mcp token refused: {e}");
            return unauthorized("This token is not an agent's token for Notes.");
        }
    };
    let Some(usr) = c.usr.clone().filter(|u| crate::names::valid_username(u)) else { return unauthorized("The token doesn't say who the person is.") };
    let person = Person { sub: c.sub.clone(), name: c.name.clone().unwrap_or_else(|| usr.clone()), username: usr, scopes: ownwing_id::scopes_of(&c) };
    if !(person.can("notes") || person.can("shared")) {
        return unauthorized("This person has no Notes.");
    }
    req.extensions_mut().insert(Caller { me: Me { person, token: String::new() }, agent, write });
    next.run(req).await
}

pub fn service(app: Arc<App>) -> StreamableHttpService<NotesMcp, LocalSessionManager> {
    let stop = app.stop.clone();
    StreamableHttpService::new(
        move || Ok(NotesMcp::new(app.clone())),
        Arc::new(LocalSessionManager::default()),
        // reached by the gateway on the stack's network under the host `notes`: no DNS-rebinding
        // list (the proxy refuses /mcp on every public host)
        StreamableHttpServerConfig::default().disable_allowed_hosts().with_cancellation_token(stop),
    )
}

// ---------------------------------------------------------------------------------- results

/// What a tool answers: structured content and, when the words differ from its JSON, the text.
pub struct Out {
    value: Value,
    text: Option<String>,
}

impl Out {
    #[cfg(test)]
    pub fn value(self) -> Value {
        self.value
    }
    fn json(value: Value) -> Out {
        Out { value, text: None }
    }
}

/// A refusal an agent reads: a stable code and English words.
#[derive(Debug)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

impl Fail {
    fn new(code: &'static str, message: impl Into<String>) -> Fail {
        Fail { code, message: message.into() }
    }
    fn bad(message: impl Into<String>) -> Fail {
        Fail::new("invalid_arguments", message)
    }
    fn not_found() -> Fail {
        Fail::new("not_found", "No such note or folder, or it isn't shared with you.")
    }
}

impl From<anyhow::Error> for Fail {
    fn from(e: anyhow::Error) -> Fail {
        if let Some(Refusal(code, msg)) = e.downcast_ref::<Refusal>() {
            return match code {
                404 => Fail::not_found(),
                403 => Fail::new("forbidden", if msg.is_empty() { "Not allowed." } else { msg }),
                400 | 413 | 422 => Fail::bad(if msg.is_empty() { "Invalid arguments." } else { msg }),
                _ => Fail::new("app_error", msg.clone()),
            };
        }
        // an agent never opens a locked note: it is simply not there
        if e.downcast_ref::<api::Locked>().is_some() {
            return Fail::not_found();
        }
        tracing::error!("mcp: {e:#}");
        Fail::new("app_error", "Something went wrong in Notes.")
    }
}

type F<T> = Result<T, Fail>;

fn tool_result(r: F<Out>) -> CallToolResult {
    match r {
        Ok(o) => {
            let text = o.text.unwrap_or_else(|| serde_json::to_string_pretty(&o.value).unwrap_or_default());
            let mut r = CallToolResult::success(vec![ContentBlock::text(text)]);
            r.structured_content = Some(o.value);
            r
        }
        Err(f) => {
            let mut r = CallToolResult::error(vec![ContentBlock::text(format!("[{}] {}", f.code, f.message))]);
            r.structured_content = Some(json!({"error": {"code": f.code, "message": f.message}}));
            r
        }
    }
}

// ---------------------------------------------------------------------------------- the catalogue

fn schema(v: Value) -> Arc<JsonObject> {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

fn object(props: Value, required: &[&str]) -> Value {
    let mut v = json!({"type": "object", "properties": props, "additionalProperties": false});
    if !required.is_empty() {
        v["required"] = json!(required);
    }
    v
}

fn id_prop(what: &str) -> Value {
    json!({"type": "string", "description": what})
}

/// A note as lists show it.
fn note_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string", "description": "The note's id (n_…)"},
        "title": {"type": "string"},
        "snippet": {"type": "string", "description": "The start of the text"},
        "folder": {"type": ["string", "null"], "description": "The folder's id; null at the top"},
        "tags": {"type": "array", "items": {"type": "string"}},
        "pinned": {"type": "boolean"},
        "words": {"type": "integer"},
        "createdAt": {"type": "integer", "description": "Milliseconds since 1970"},
        "updatedAt": {"type": "integer", "description": "Milliseconds since 1970"},
        "updated": {"type": "string", "description": "updatedAt, RFC 3339"},
        "trashedAt": {"type": "integer"},
        "role": {"type": "string", "enum": ["owner", "editor", "viewer"], "description": "What this person may do with it"},
        "shared": {"type": "boolean"},
        "owner": {"type": "object", "description": "Whose it is, when it was shared with this person", "properties": {"sub": {"type": "string"}, "name": {"type": "string"}}},
        "url": {"type": "string", "description": "Where a person opens it in Notes"}
    }, "required": ["id", "title", "role"]})
}

fn folder_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string", "description": "The folder's id (f_…)"},
        "name": {"type": "string"},
        "parent": {"type": ["string", "null"]},
        "count": {"type": "integer", "description": "Notes directly inside"},
        "role": {"type": "string", "enum": ["owner", "editor", "viewer"]},
        "shared": {"type": "boolean"}
    }, "required": ["id", "name", "role"]})
}

fn notes_list_schema() -> Value {
    json!({"type": "object", "properties": {
        "notes": {"type": "array", "items": note_schema()},
        "count": {"type": "integer"},
        "nextCursor": {"type": "string", "description": "Pass as `cursor` for the next page; absent at the end"}
    }, "required": ["notes", "count"]})
}

fn done_schema() -> Value {
    json!({"type": "object", "properties": {"note": note_schema()}, "required": ["note"]})
}

struct Spec {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
    output: Value,
    /// read-only; every other tool needs a token with `access` write
    read: bool,
    destructive: bool,
    idempotent: bool,
}

fn specs() -> Vec<Spec> {
    let limit = json!({"type": "integer", "minimum": 1, "maximum": 100, "description": "At most this many (default 20)"});
    let cursor = json!({"type": "string", "description": "The nextCursor of the previous page"});
    let md_prop = |what: &str| json!({"type": "string", "description": what});
    vec![
        Spec {
            name: "search",
            title: "Search notes",
            description: "Find notes by the words in their title and text (prefix matches, all words must match), among the person's own notes and those shared with them. With an empty query it lists notes instead, newest change first; `modified_after`, `tag`, `folder` and `sort` narrow either. Locked and trashed notes never appear. Returns summaries: read a note with get_note.",
            input: object(json!({
                "query": {"type": "string", "description": "Words to look for; empty lists notes"},
                "limit": limit,
                "cursor": cursor,
                "modified_after": {"type": "string", "description": "Only notes changed after this RFC 3339 time"},
                "tag": {"type": "string", "description": "Only notes with this #tag (without the #)"},
                "folder": id_prop("Only notes inside this folder (f_…) or below it"),
                "sort": {"type": "string", "enum": ["relevance", "modified"], "description": "relevance (default with a query) or modified (newest first)"}
            }), &[]),
            output: notes_list_schema(),
            read: true,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "list_folder",
            title: "List a folder",
            description: "The folders and notes directly inside a folder, or at the top level when `folder` is left out (the person's own top level, plus what others shared with them). The way to see how the notes are organised. Counts leave out locked notes.",
            input: object(json!({"folder": id_prop("A folder's id (f_…); omit for the top level"), "cursor": cursor}), &[]),
            output: json!({"type": "object", "properties": {
                "folder": {"type": ["object", "null"], "description": "The folder itself; null at the top level"},
                "folders": {"type": "array", "items": folder_schema()},
                "notes": {"type": "array", "items": note_schema()},
                "sharedNotes": {"type": "array", "description": "At the top level: single notes others shared with this person", "items": note_schema()},
                "count": {"type": "integer"},
                "nextCursor": {"type": "string"}
            }, "required": ["folders", "notes"]}),
            read: true,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "get_note",
            title: "Read a note",
            description: "A note as Markdown (headings, lists, checklists as `- [ ]`, tables, code, quotes, links; images and files show as `attachment:<id>`), with its title, tags, folder and role. The text is cut at 256 KB: use `offset` (bytes) for the rest. The `revision` it returns lets `update` keep edits other people make while you work. Locked notes are not available.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "offset": {"type": "integer", "minimum": 0, "description": "Byte offset into the Markdown (default 0)"}, "limit": {"type": "integer", "minimum": 1, "description": "Most bytes to return (default and most 262144)"}}), &["id"]),
            output: json!({"type": "object", "properties": {
                "note": note_schema(),
                "markdown": {"type": "string"},
                "revision": {"type": "string", "description": "Pass to update as base_revision"},
                "totalBytes": {"type": "integer"},
                "truncated": {"type": "boolean"},
                "nextOffset": {"type": "integer"},
                "attachments": {"type": "array", "items": {"type": "string"}, "description": "Ids of the attachments the note holds"},
                "grants": {"type": "array", "description": "Who it is shared with (owner only)", "items": {"type": "object"}}
            }, "required": ["note", "markdown", "revision"]}),
            read: true,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "create_note",
            title: "Create a note",
            description: "Make a new note from Markdown (the first line becomes its title; `title` adds a top heading). Lands in `folder`, else at the top of the person's notes. Checklists (`- [ ] item`), headings, tables and #tags work. Returns the new note's summary.",
            input: object(json!({"markdown": md_prop("The note's text as Markdown"), "title": {"type": "string", "description": "Put this as the first heading"}, "folder": id_prop("The folder (f_…) to put it in")}), &["markdown"]),
            output: done_schema(),
            read: false,
            destructive: false,
            idempotent: false,
        },
        Spec {
            name: "append",
            title: "Add to a note",
            description: "Add Markdown to the end of a note without touching the rest: safe while people are editing it, who see the text arrive live. Use it for logs, new checklist items and meeting follow-ups. Returns the note's summary.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "markdown": md_prop("What to add, as Markdown")}), &["id", "markdown"]),
            output: done_schema(),
            read: false,
            destructive: false,
            idempotent: false,
        },
        Spec {
            name: "update",
            title: "Rewrite a note",
            description: "Replace a note's text with new Markdown (the note as it was is kept as a version first, so it can be restored). Pass the `revision` get_note gave as `base_revision`: only the parts you changed are written, and what people edited elsewhere in the meantime is kept; without it the whole text is replaced. Images and files are not carried through Markdown: rewriting removes them, so prefer append when you only add. Returns the note's summary.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "markdown": md_prop("The whole new text, as Markdown"), "base_revision": {"type": "string", "description": "The revision of the get_note you edited"}}), &["id", "markdown"]),
            output: json!({"type": "object", "properties": {"note": note_schema(), "merged": {"type": "boolean", "description": "true when base_revision was known and the change was merged into newer edits"}}, "required": ["note"]}),
            read: false,
            destructive: true,
            idempotent: true,
        },
        Spec {
            name: "move",
            title: "Move a note or folder",
            description: "Move a note or a whole folder into another folder, or to the top level when `to_folder` is left out. A folder can't go inside itself.",
            input: object(json!({"id": id_prop("A note (n_…) or folder (f_…)"), "to_folder": id_prop("The destination folder (f_…); omit for the top level")}), &["id"]),
            output: json!({"type": "object", "properties": {"note": note_schema(), "folder": folder_schema()}}),
            read: false,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "pin",
            title: "Pin or unpin a note",
            description: "Pin a note to the top of the person's lists, or unpin it.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "pinned": {"type": "boolean", "description": "true to pin (default), false to unpin"}}), &["id"]),
            output: done_schema(),
            read: false,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "tag",
            title: "Add tags to a note",
            description: "Tag a note: Notes' tags are the #words in the text, so this adds the missing #tags as a last line. Tags are lowercase letters, digits, `_` and `-`. Returns the note with its tags.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "tags": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "Tags to add, with or without the #"}}), &["id", "tags"]),
            output: done_schema(),
            read: false,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "trash",
            title: "Move a note to the trash",
            description: "Move a note to the trash, where its owner can restore it for 30 days (then it is deleted for good). Nothing is deleted now.",
            input: object(json!({"id": id_prop("The note's id (n_…)")}), &["id"]),
            output: json!({"type": "object", "properties": {"ok": {"type": "boolean"}, "id": {"type": "string"}}, "required": ["ok"]}),
            read: false,
            destructive: true,
            idempotent: true,
        },
        Spec {
            name: "restore",
            title: "Restore a note from the trash",
            description: "Take one of the person's own notes out of the trash, back into its folder (or the top level when the folder is gone).",
            input: object(json!({"id": id_prop("The trashed note's id (n_…)")}), &["id"]),
            output: json!({"type": "object", "properties": {"ok": {"type": "boolean"}, "id": {"type": "string"}}, "required": ["ok"]}),
            read: false,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "list_versions",
            title: "List a note's versions",
            description: "The saved versions of a note, newest first, with who made each (\"Alice, through Claude Code\" for an agent's changes), when, its title and word count. Restore one with restore_version.",
            input: object(json!({"id": id_prop("The note's id (n_…)")}), &["id"]),
            output: json!({"type": "object", "properties": {"versions": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "string"}, "createdAt": {"type": "integer"}, "by": {"type": "object", "properties": {"sub": {"type": "string"}, "name": {"type": "string"}}}, "title": {"type": "string"}, "words": {"type": "integer"}
            }, "required": ["id", "createdAt", "by"]}}}, "required": ["versions"]}),
            read: true,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "restore_version",
            title: "Restore a version",
            description: "Put an earlier version's text back into the note, live (the text as it is now is kept as a version first, so nothing is lost). Returns the note's summary.",
            input: object(json!({"id": id_prop("The note's id (n_…)"), "version": id_prop("A version's id (v_…) from list_versions")}), &["id", "version"]),
            output: done_schema(),
            read: false,
            destructive: true,
            idempotent: true,
        },
        Spec {
            name: "share",
            title: "Share a note or folder",
            description: "Change who a note or folder is shared with (a folder's sharing reaches everything inside). Each grant names a person by username or id, or the whole household, and a role: viewer, editor, or none to stop sharing. Only the owner may share, and only when their OwnWing role allows sharing. Without grants it just returns the current ones.",
            input: object(json!({"id": id_prop("A note (n_…) or folder (f_…)"), "grants": {"type": "array", "items": object(json!({
                "person": {"type": "string", "description": "A username or person id"},
                "family": {"type": "boolean", "description": "true for everyone in the household with Notes"},
                "role": {"type": "string", "enum": ["viewer", "editor", "none"]}
            }), &["role"])}}), &["id"]),
            output: json!({"type": "object", "properties": {"grants": {"type": "array", "items": {"type": "object", "properties": {
                "grantee": {"type": "object", "properties": {"kind": {"type": "string"}, "sub": {"type": "string"}, "name": {"type": "string"}}}, "role": {"type": "string"}
            }}}}, "required": ["grants"]}),
            read: false,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "summarize_notes",
            title: "Gather notes to summarize",
            description: "Collect what is needed to summarize several notes at once: for each, its title, folder, tags, headings (the outline), the start of its text, open and done checklist items and when it changed. Pick the notes by `ids`, a `folder` (and what is inside it), a `query`, or leave all out for the most recently changed (optionally within `days`). You write the summary from the structured result.",
            input: object(json!({
                "ids": {"type": "array", "items": {"type": "string"}, "description": "Specific notes (n_…)"},
                "folder": id_prop("Summarize the notes in this folder (f_…) and below"),
                "query": {"type": "string", "description": "Notes matching these words"},
                "days": {"type": "integer", "minimum": 1, "description": "Only notes changed in the last this many days"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 25, "description": "At most this many notes (default 10)"}
            }), &[]),
            output: json!({"type": "object", "properties": {"notes": {"type": "array", "items": {"type": "object", "properties": {
                "id": {"type": "string"}, "title": {"type": "string"}, "folder": {"type": ["string", "null"]}, "updated": {"type": "string"},
                "words": {"type": "integer"}, "tags": {"type": "array", "items": {"type": "string"}},
                "outline": {"type": "array", "items": {"type": "string"}, "description": "The headings, in order"},
                "excerpt": {"type": "string", "description": "The first 600 characters of the text"},
                "checklist": {"type": "object", "properties": {"open": {"type": "integer"}, "done": {"type": "integer"}}}
            }, "required": ["id", "title"]}}, "count": {"type": "integer"}}, "required": ["notes", "count"]}),
            read: true,
            destructive: false,
            idempotent: true,
        },
        Spec {
            name: "extract_tasks",
            title: "Extract tasks from notes",
            description: "Find the tasks in notes: unchecked checklist items (`- [ ]`, with `include_done` the checked ones too) and lines starting with TODO, \"To do:\", \"Action:\" or \"Action item:\". Each comes with its note and the heading it sits under. This only reads: to turn tasks into reminders, create them in the Reminders app with the reminders tools. Pick the notes like summarize_notes does.",
            input: object(json!({
                "ids": {"type": "array", "items": {"type": "string"}, "description": "Specific notes (n_…)"},
                "folder": id_prop("The notes in this folder (f_…) and below"),
                "query": {"type": "string", "description": "Notes matching these words"},
                "days": {"type": "integer", "minimum": 1, "description": "Only notes changed in the last this many days"},
                "include_done": {"type": "boolean", "description": "Also the checked items (default false)"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 25, "description": "Look in at most this many notes (default 10)"}
            }), &[]),
            output: json!({"type": "object", "properties": {"tasks": {"type": "array", "items": {"type": "object", "properties": {
                "noteId": {"type": "string"}, "noteTitle": {"type": "string"}, "text": {"type": "string"}, "checked": {"type": "boolean"},
                "kind": {"type": "string", "enum": ["checklist", "todo_line"]}, "under": {"type": "string", "description": "The nearest heading above it"}
            }, "required": ["noteId", "noteTitle", "text", "checked", "kind"]}}, "count": {"type": "integer"}}, "required": ["tasks", "count"]}),
            read: true,
            destructive: false,
            idempotent: true,
        },
    ]
}

/// The tools, as the server lists them (and as `packages/contracts/mcp/notes.json` snapshots them).
pub fn tools() -> Vec<Tool> {
    specs()
        .into_iter()
        .map(|s| {
            let a = ToolAnnotations::new().read_only(s.read).destructive(!s.read && s.destructive).idempotent(s.idempotent).open_world(false);
            Tool::new(s.name, s.description, schema(s.input)).with_title(s.title).with_raw_output_schema(schema(s.output)).with_annotations(a)
        })
        .collect()
}

pub fn resource_templates() -> Vec<ResourceTemplate> {
    vec![
        ResourceTemplate::new("ownwing://notes/note/{id}", "A note").with_description("A note as Markdown. Add ?offset=<bytes>&limit=<bytes> to read a long one in ranges (256 KB at most per read).").with_mime_type("text/markdown"),
        ResourceTemplate::new("ownwing://notes/folder/{id}", "A folder").with_description("A folder's notes and folders, as a Markdown list.").with_mime_type("text/markdown"),
    ]
}

pub fn prompts() -> Vec<Prompt> {
    vec![
        Prompt::new(
            "summarize_meeting_notes",
            Some("Summarize my meeting notes: what was decided, what is open, who owes what."),
            Some(vec![
                PromptArgument::new("folder").with_description("A folder (f_…) that holds the meeting notes; otherwise the notes tagged #meeting or with \"meeting\" in them").with_required(false),
                PromptArgument::new("days").with_description("How many days back to look (default 7)").with_required(false),
            ]),
        )
        .with_title("Summarize my meeting notes"),
        Prompt::new("tasks_from_note", Some("List the tasks in one note, ready to become reminders."), Some(vec![PromptArgument::new("note").with_description("The note's id (n_…)").with_required(true)])).with_title("Tasks from a note"),
    ]
}

/// The whole catalogue as JSON: what `packages/contracts/mcp/notes.json` holds.
#[cfg(test)]
pub fn catalogue() -> Value {
    json!({
        "app": "notes",
        "tools": tools(),
        "resourceTemplates": resource_templates(),
        "prompts": prompts(),
    })
}

// ---------------------------------------------------------------------------------- the handler

type Reads = Arc<Mutex<Vec<(String, Vec<Block>)>>>;

#[derive(Clone)]
pub struct NotesMcp {
    app: Arc<App>,
    /// the notes this session watches, and whether the watching task runs
    subs: Arc<Mutex<HashSet<String>>>,
    watching: Arc<AtomicBool>,
    /// `get_note`'s answers by revision, for `update`
    reads: Reads,
}

fn caller(ctx: &RequestContext<RoleServer>) -> Result<Caller, McpError> {
    ctx.extensions.get::<axum::http::request::Parts>().and_then(|p| p.extensions.get::<Caller>()).cloned().ok_or_else(|| McpError::internal_error("the request carries no signed-in agent", None))
}

impl NotesMcp {
    pub fn new(app: Arc<App>) -> NotesMcp {
        NotesMcp { app, subs: Default::default(), watching: Default::default(), reads: Default::default() }
    }

    /// Runs a tool: `read`-only ones with any token, the rest with `access` write.
    pub fn call(&self, who: &Caller, name: &str, args: &Map<String, Value>) -> F<Out> {
        let Some(spec) = specs().into_iter().find(|s| s.name == name) else { return Err(Fail::new("not_found", format!("There is no tool {name}."))) };
        if !spec.read && !who.write {
            return Err(Fail::new("forbidden", "This agent may only read notes: it was given read access."));
        }
        let t = Tools { app: &self.app, who, reads: &self.reads };
        match name {
            "search" => t.search(args),
            "list_folder" => t.list_folder(args),
            "get_note" => t.get_note(args),
            "create_note" => t.create_note(args),
            "append" => t.append(args),
            "update" => t.update(args),
            "move" => t.move_item(args),
            "pin" => t.pin(args),
            "tag" => t.tag(args),
            "trash" => t.trash(args),
            "restore" => t.restore(args),
            "list_versions" => t.list_versions(args),
            "restore_version" => t.restore_version(args),
            "share" => t.share(args),
            "summarize_notes" => t.summarize(args),
            "extract_tasks" => t.extract_tasks(args),
            _ => Err(Fail::new("not_found", format!("There is no tool {name}."))),
        }
    }

    /// One note's Markdown for a resource read, in a byte range.
    fn note_resource(&self, who: &Caller, id: &str, offset: usize, limit: usize) -> F<(String, Value)> {
        let t = Tools { app: &self.app, who, reads: &self.reads };
        let (lib, role, s) = t.open(id)?;
        let md_text = t.markdown(&lib, &s)?;
        let (text, meta) = slice(&md_text, offset, limit);
        let mut meta = meta;
        meta["title"] = s.title.clone().into();
        meta["role"] = role.name().into();
        Ok((text, meta))
    }
}

/// `text` from byte `offset`, at most `limit` bytes (and 256 KB), cut on character boundaries.
fn slice(text: &str, offset: usize, limit: usize) -> (String, Value) {
    let total = text.len();
    let mut from = offset.min(total);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let mut to = (from + limit.clamp(1, MAX_TEXT)).min(total);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    let mut meta = json!({"totalBytes": total, "offset": from, "truncated": to < total});
    if to < total {
        meta["nextOffset"] = to.into();
    }
    (text[from..to].to_string(), meta)
}

struct Tools<'a> {
    app: &'a Arc<App>,
    who: &'a Caller,
    reads: &'a Reads,
}

fn str_arg<'v>(a: &'v Map<String, Value>, k: &str) -> F<&'v str> {
    match a.get(k) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s),
        _ => Err(Fail::bad(format!("`{k}` is required (a string)."))),
    }
}

fn opt_str<'v>(a: &'v Map<String, Value>, k: &str) -> F<Option<&'v str>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str()).filter(|s| !s.is_empty())),
        _ => Err(Fail::bad(format!("`{k}` must be a string."))),
    }
}

fn opt_u64(a: &Map<String, Value>, k: &str) -> F<Option<u64>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or_else(|| Fail::bad(format!("`{k}` must be a whole number."))),
    }
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map(|d| d.to_rfc3339()).unwrap_or_default()
}

impl Tools<'_> {
    fn me(&self) -> &Me {
        &self.who.me
    }

    // ---- reaching notes (the same `access` as the web, minus locked ones)

    /// A note the person may read, and not a locked one: `not_found` for a locked or foreign one.
    fn open(&self, id: &str) -> F<(Arc<Library>, Role, Summary)> {
        let (lib, role) = api::access(self.app, self.me(), id)?;
        if !id.starts_with('n') {
            return Err(Fail::not_found());
        }
        let s = {
            let c = lib.db.lock().unwrap();
            lib.summary(&c, id)?
        };
        match s {
            Some(s) if !s.locked => Ok((lib, role, s)),
            _ => Err(Fail::not_found()),
        }
    }

    /// A note the person may change: open, in their reach, not in the trash.
    fn open_for_write(&self, id: &str) -> F<(Arc<Library>, Role, Summary)> {
        let (lib, role, s) = self.open(id)?;
        if !role.can_write() {
            return Err(Fail::new("forbidden", "You can only read this note."));
        }
        if s.trashed_at.is_some() {
            return Err(Fail::not_found());
        }
        Ok((lib, role, s))
    }

    fn note_out(&self, lib: &Library, s: &Summary, role: Role) -> Value {
        let mut v = api::note_json(self.app, self.me(), lib, s, role);
        if let Some(o) = v.as_object_mut() {
            o.remove("locked");
            o.remove("thumb");
        }
        v["updated"] = iso(s.updated_at).into();
        v["url"] = format!("{}/note/{}", self.app.cfg.public_url, s.id).into();
        v
    }

    /// Every note the person can read now: their own, then shared with them. Never locked or trashed.
    fn visible(&self) -> F<Vec<(Arc<Library>, Role, Summary)>> {
        let me = self.me();
        let mut out: Vec<(Arc<Library>, Role, Summary)> = vec![];
        if me.person.can("notes") {
            let lib = me.own(self.app)?;
            let list = {
                let c = lib.db.lock().unwrap();
                lib.summaries(&c, "trashed_at IS NULL AND locked=0", &[])?
            };
            out.extend(list.into_iter().map(|s| (lib.clone(), Role::Owner, s)));
        }
        for (item, kind, _) in self.app.dir.shared_with(me.sub()) {
            let Ok((lib, role)) = api::access(self.app, me, &item) else { continue };
            let list = {
                let c = lib.db.lock().unwrap();
                if kind == "note" {
                    lib.summaries(&c, "id=?1 AND trashed_at IS NULL AND locked=0", &[&item])?
                } else {
                    let mut v = vec![];
                    for f in lib.subtree(&c, &item)? {
                        v.extend(lib.summaries(&c, "folder=?1 AND trashed_at IS NULL AND locked=0", &[&f])?);
                    }
                    v
                }
            };
            for s in list {
                if !out.iter().any(|(_, _, x)| x.id == s.id) {
                    out.push((lib.clone(), role, s));
                }
            }
        }
        Ok(out)
    }

    /// The Markdown of a note as it is now (a room's document when it is open).
    fn markdown(&self, lib: &Library, s: &Summary) -> F<String> {
        let blocks = api::current_blocks(self.app, lib, &s.id)?;
        Ok(md::to_markdown(&blocks, &mut |a, _| format!("attachment:{a}")))
    }

    /// The notes a task tool is about, by ids, a folder, a query or the latest changes.
    fn select(&self, a: &Map<String, Value>) -> F<Vec<(Arc<Library>, Role, Summary)>> {
        let limit = opt_u64(a, "limit")?.unwrap_or(10).clamp(1, 25) as usize;
        let days = opt_u64(a, "days")?;
        let mut out: Vec<(Arc<Library>, Role, Summary)> = vec![];
        if let Some(ids) = a.get("ids").and_then(Value::as_array) {
            for id in ids.iter().filter_map(Value::as_str).take(limit) {
                let (lib, role, s) = self.open(id)?;
                out.push((lib, role, s));
            }
            return Ok(out);
        }
        if let Some(f) = opt_str(a, "folder")? {
            let (lib, _) = api::access(self.app, self.me(), f)?;
            if !f.starts_with('f') {
                return Err(Fail::not_found());
            }
            let inside: Vec<String> = {
                let c = lib.db.lock().unwrap();
                lib.subtree(&c, f)?
            };
            out = self.visible()?.into_iter().filter(|(_, _, s)| s.folder.as_ref().is_some_and(|x| inside.contains(x))).collect();
        } else if let Some(q) = opt_str(a, "query")? {
            for s in api::search_notes(self.app, self.me(), q, 100)? {
                let (lib, role) = api::access(self.app, self.me(), &s.id)?;
                out.push((lib, role, s));
            }
        } else {
            out = self.visible()?;
        }
        if let Some(d) = days {
            let after = now_ms() - d as i64 * 86_400_000;
            out.retain(|(_, _, s)| s.updated_at >= after);
        }
        out.sort_by_key(|(_, _, s)| std::cmp::Reverse(s.updated_at));
        out.truncate(limit);
        Ok(out)
    }

    // ---- reading

    fn search(&self, a: &Map<String, Value>) -> F<Out> {
        let query = opt_str(a, "query")?.unwrap_or("").trim().to_string();
        let limit = opt_u64(a, "limit")?.unwrap_or(20).clamp(1, 100) as usize;
        let offset = opt_str(a, "cursor")?.map(|c| c.parse::<usize>().map_err(|_| Fail::bad("That cursor isn't one this tool gave."))).transpose()?.unwrap_or(0);
        let tag = opt_str(a, "tag")?.map(|t| t.trim_start_matches('#').to_lowercase());
        let sort_modified = opt_str(a, "sort")? == Some("modified") || query.is_empty();
        let after = match opt_str(a, "modified_after")? {
            Some(t) => Some(chrono::DateTime::parse_from_rfc3339(t).map_err(|_| Fail::bad("`modified_after` must be an RFC 3339 time, like 2026-12-01T00:00:00Z."))?.timestamp_millis()),
            None => None,
        };
        let inside: Option<Vec<String>> = match opt_str(a, "folder")? {
            Some(f) => {
                let (lib, _) = api::access(self.app, self.me(), f)?;
                if !f.starts_with('f') {
                    return Err(Fail::not_found());
                }
                let c = lib.db.lock().unwrap();
                Some(lib.subtree(&c, f)?)
            }
            None => None,
        };
        let mut found: Vec<(Arc<Library>, Role, Summary)> = if query.is_empty() {
            self.visible()?
        } else {
            let mut v = vec![];
            for s in api::search_notes(self.app, self.me(), &query, (offset + limit + 1).min(300) as i64)? {
                let (lib, role) = api::access(self.app, self.me(), &s.id)?;
                v.push((lib, role, s));
            }
            v
        };
        found.retain(|(_, _, s)| {
            !s.locked
                && after.is_none_or(|t| s.updated_at > t)
                && tag.as_ref().is_none_or(|t| s.tags.iter().any(|x| x == t))
                && inside.as_ref().is_none_or(|i| s.folder.as_ref().is_some_and(|f| i.contains(f)))
        });
        if sort_modified {
            found.sort_by_key(|(_, _, s)| std::cmp::Reverse(s.updated_at));
        }
        let more = found.len() > offset + limit;
        let page: Vec<Value> = found.iter().skip(offset).take(limit).map(|(lib, role, s)| self.note_out(lib, s, *role)).collect();
        let mut v = json!({"notes": page, "count": page.len()});
        if more {
            v["nextCursor"] = (offset + limit).to_string().into();
        }
        Ok(Out::json(v))
    }

    fn list_folder(&self, a: &Map<String, Value>) -> F<Out> {
        let me = self.me();
        let offset = opt_str(a, "cursor")?.map(|c| c.parse::<usize>().map_err(|_| Fail::bad("That cursor isn't one this tool gave."))).transpose()?.unwrap_or(0);
        let folder = opt_str(a, "folder")?;
        let all = api::folders_of(self.app, me)?;
        let mut v = json!({});
        let mut notes: Vec<(Arc<Library>, Role, Summary)> = vec![];
        let children: Vec<Value> = match folder {
            Some(f) => {
                if !f.starts_with('f') {
                    return Err(Fail::not_found());
                }
                let (lib, role) = api::access(self.app, me, f)?;
                let c = lib.db.lock().unwrap();
                let this = lib.folder(&c, f)?.ok_or_else(Fail::not_found)?;
                v["folder"] = json!({"id": this.id, "name": this.name, "parent": this.parent, "role": role.name()});
                for s in lib.summaries(&c, "folder=?1 AND trashed_at IS NULL AND locked=0", &[&f])? {
                    notes.push((lib.clone(), role, s));
                }
                all.into_iter().filter(|x| x["parent"].as_str() == Some(f)).collect()
            }
            None => {
                v["folder"] = Value::Null;
                if me.person.can("notes") {
                    let lib = me.own(self.app)?;
                    let c = lib.db.lock().unwrap();
                    for s in lib.summaries(&c, "folder IS NULL AND trashed_at IS NULL AND locked=0", &[])? {
                        notes.push((lib.clone(), Role::Owner, s));
                    }
                }
                let shared: Vec<Value> = self
                    .app
                    .dir
                    .shared_with(me.sub())
                    .into_iter()
                    .filter(|(_, k, _)| k == "note")
                    .filter_map(|(id, _, _)| self.open(&id).ok())
                    .map(|(lib, role, s)| self.note_out(&lib, &s, role))
                    .collect();
                v["sharedNotes"] = shared.into();
                all.into_iter().filter(|x| x["parent"].is_null()).collect()
            }
        };
        // a folder's count leaves out its locked notes
        let mut folders = vec![];
        for mut f in children {
            let id = f["id"].as_str().unwrap_or_default().to_string();
            if let Ok((lib, _)) = api::access(self.app, me, &id) {
                let c = lib.db.lock().unwrap();
                f["count"] = lib.summaries(&c, "folder=?1 AND trashed_at IS NULL AND locked=0", &[&id])?.len().into();
            }
            folders.push(f);
        }
        notes.sort_by_key(|(_, _, s)| std::cmp::Reverse(s.updated_at));
        let more = notes.len() > offset + 100;
        let page: Vec<Value> = notes.iter().skip(offset).take(100).map(|(lib, role, s)| self.note_out(lib, s, *role)).collect();
        v["count"] = page.len().into();
        v["folders"] = folders.into();
        v["notes"] = page.into();
        if more {
            v["nextCursor"] = (offset + 100).to_string().into();
        }
        Ok(Out::json(v))
    }

    fn get_note(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let (lib, role, s) = self.open(id)?;
        let blocks = api::current_blocks(self.app, &lib, id)?;
        let text = md::to_markdown(&blocks, &mut |a, _| format!("attachment:{a}"));
        let revision = blake3::hash(text.as_bytes()).to_hex()[..16].to_string();
        {
            // what `update` merges against: the blocks as Markdown makes them again
            let mut r = self.reads.lock().unwrap();
            r.retain(|(k, _)| *k != format!("{id}:{revision}"));
            r.push((format!("{id}:{revision}"), md::from_markdown(&text)));
            let n = r.len();
            if n > READS_KEPT {
                r.drain(..n - READS_KEPT);
            }
        }
        let (part, meta) = slice(&text, opt_u64(a, "offset")?.unwrap_or(0) as usize, opt_u64(a, "limit")?.unwrap_or(MAX_TEXT as u64) as usize);
        let dg = doc::digest(&blocks);
        let mut note = self.note_out(&lib, &s, role);
        note["tags"] = json!(dg.tags);
        note["words"] = dg.words.into();
        let mut v = json!({"note": note, "markdown": part, "revision": revision, "attachments": dg.attachments});
        for k in ["totalBytes", "truncated", "nextOffset"] {
            if !meta[k].is_null() {
                v[k] = meta[k].clone();
            }
        }
        if role == Role::Owner {
            let people = self.app.sessions.people();
            let grants: Vec<Value> = self.app.dir.grants(id).iter().map(|g| grant_json(g, &people)).collect();
            v["grants"] = grants.into();
        }
        // the text first: it is what the agent reads
        let shown = v["markdown"].as_str().unwrap_or("").to_string();
        Ok(Out { value: v, text: Some(shown) })
    }

    fn list_versions(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let (lib, _, _) = self.open(id)?;
        let c = lib.db.lock().unwrap();
        Ok(Out::json(json!({"versions": lib.versions(&c, id)?})))
    }

    fn summarize(&self, a: &Map<String, Value>) -> F<Out> {
        let mut notes = vec![];
        for (lib, _, s) in self.select(a)? {
            let blocks = api::current_blocks(self.app, &lib, &s.id)?;
            let dg = doc::digest(&blocks);
            let outline: Vec<String> = blocks.iter().filter(|b| b.kind == "heading").map(Block::plain).filter(|t| !t.trim().is_empty()).collect();
            let (mut open, mut done) = (0, 0);
            for b in blocks.iter().filter(|b| b.kind == "check") {
                if b.checked == Some(true) { done += 1 } else { open += 1 }
            }
            let excerpt: String = dg.body.chars().take(600).collect();
            notes.push(json!({
                "id": s.id, "title": s.title, "folder": s.folder, "updated": iso(s.updated_at), "words": dg.words, "tags": dg.tags,
                "outline": outline, "excerpt": excerpt, "checklist": {"open": open, "done": done}
            }));
        }
        let n = notes.len();
        Ok(Out::json(json!({"notes": notes, "count": n})))
    }

    fn extract_tasks(&self, a: &Map<String, Value>) -> F<Out> {
        let include_done = a.get("include_done").and_then(Value::as_bool).unwrap_or(false);
        let mut tasks = vec![];
        for (lib, _, s) in self.select(a)? {
            let mut under = String::new();
            for b in api::current_blocks(self.app, &lib, &s.id)? {
                let text = b.plain();
                if b.kind == "heading" {
                    under = text;
                    continue;
                }
                let (kind, checked, task) = if b.kind == "check" {
                    ("checklist", b.checked == Some(true), text.trim().to_string())
                } else if matches!(b.kind.as_str(), "paragraph" | "bullet" | "ordered") {
                    match todo_line(&text) {
                        Some(t) => ("todo_line", false, t),
                        None => continue,
                    }
                } else {
                    continue;
                };
                if task.is_empty() || (checked && !include_done) {
                    continue;
                }
                tasks.push(json!({"noteId": s.id, "noteTitle": s.title, "text": task, "checked": checked, "kind": kind, "under": under}));
            }
        }
        let n = tasks.len();
        Ok(Out::json(json!({"tasks": tasks, "count": n})))
    }

    // ---- writing

    /// Changes a note's document in its live room, shown among the people in it as the actor.
    fn edit(&self, id: &str, f: impl FnOnce(&Doc) -> Result<Vec<u8>>) -> F<Arc<Library>> {
        let (lib, _, _) = self.open_for_write(id)?;
        let room = self.app.rooms.get(&lib, id)?;
        let name = self.who.actor();
        let sub = self.me().sub().to_string();
        let pid = format!("agent-{}", session::random_token(6));
        room.agent_arrives(Peer { id: pid.clone(), sub: sub.clone(), name: name.clone(), color: AGENT_COLOR.into() });
        let r = room.change(&lib, (&sub, &name), "", f);
        // present for a few seconds after the change, so a person looking sees who wrote
        let r2 = room.clone();
        match tokio::runtime::Handle::try_current() {
            Ok(h) => {
                h.spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    r2.agent_leaves(&pid);
                });
            }
            Err(_) => room.agent_leaves(&pid),
        }
        r?;
        Ok(lib)
    }

    fn summary_out(&self, id: &str) -> F<Out> {
        let (lib, role, s) = self.open(id)?;
        Ok(Out::json(json!({"note": self.note_out(&lib, &s, role)})))
    }

    fn create_note(&self, a: &Map<String, Value>) -> F<Out> {
        let text = str_arg(a, "markdown")?;
        let text = match opt_str(a, "title")? {
            Some(t) => format!("# {}\n\n{text}", t.replace('\n', " ")),
            None => text.to_string(),
        };
        let me = self.me();
        let folder = opt_str(a, "folder")?;
        let (lib, role) = match folder {
            Some(f) => {
                if !f.starts_with('f') {
                    return Err(Fail::not_found());
                }
                api::access(self.app, me, f)?
            }
            None => (me.own(self.app)?, Role::Owner),
        };
        if !role.can_write() {
            return Err(Fail::new("forbidden", "You can only read this folder."));
        }
        let blocks = md::from_markdown(&text);
        let id = api::create_note(self.app, &lib, folder, &blocks, me.sub())?;
        self.app.rooms.notify(&id);
        self.summary_out(&id)
    }

    fn append(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let new = md::from_markdown(str_arg(a, "markdown")?);
        if new.is_empty() {
            return Err(Fail::bad("There is nothing to add: `markdown` has no text."));
        }
        self.edit(id, |d| {
            let mut all = doc::blocks(d);
            all.extend(new);
            Ok(doc::apply_blocks(d, None, &all))
        })?;
        self.summary_out(id)
    }

    fn update(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let mine = md::from_markdown(str_arg(a, "markdown")?);
        let base = opt_str(a, "base_revision")?.and_then(|r| self.reads.lock().unwrap().iter().find(|(k, _)| *k == format!("{id}:{r}")).map(|(_, b)| b.clone()));
        let merged = base.is_some();
        let (lib, _, _) = self.open_for_write(id)?;
        {
            // the text as it is now is kept, so the rewrite can be undone
            let room = self.app.rooms.get(&lib, id)?;
            let d = room.doc.lock().unwrap();
            let c = lib.db.lock().unwrap();
            let name = self.who.actor();
            lib.keep_version(&c, id, &doc::state(&d), &doc::digest(&doc::blocks(&d)), (self.me().sub(), &name))?;
        }
        self.edit(id, |d| Ok(doc::apply_blocks(d, base.as_deref(), &mine)))?;
        let mut o = self.summary_out(id)?;
        o.value["merged"] = merged.into();
        Ok(o)
    }

    fn move_item(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let to = opt_str(a, "to_folder")?.map(str::to_string);
        if let Some(t) = &to {
            if !t.starts_with('f') {
                return Err(Fail::not_found());
            }
            let (_, role) = api::access(self.app, self.me(), t)?;
            if !role.can_write() {
                return Err(Fail::new("forbidden", "You can only read the destination folder."));
            }
        }
        if id.starts_with('f') {
            let f = api::change_folder_of(self.app, self.me(), id, None, Some(to))?;
            return Ok(Out::json(json!({"folder": f})));
        }
        self.open_for_write(id)?;
        api::change_note_of(self.app, self.me(), id, Some(to), None, None)?;
        self.summary_out(id)
    }

    fn pin(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        self.open_for_write(id)?;
        api::change_note_of(self.app, self.me(), id, None, Some(a.get("pinned").and_then(Value::as_bool).unwrap_or(true)), None)?;
        self.summary_out(id)
    }

    fn tag(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let mut want: Vec<String> = vec![];
        for t in a.get("tags").and_then(Value::as_array).ok_or_else(|| Fail::bad("`tags` is required (a list of words)."))? {
            let t = t.as_str().unwrap_or("").trim().trim_start_matches('#').to_lowercase();
            if t.is_empty() || t.chars().count() > 64 || !t.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') || t.chars().all(|c| c.is_ascii_digit()) {
                return Err(Fail::bad(format!("{t:?} isn't a tag: use letters, digits, _ and -, not only digits.")));
            }
            if !want.contains(&t) {
                want.push(t);
            }
        }
        if want.is_empty() {
            return Err(Fail::bad("`tags` needs at least one tag."));
        }
        let (lib, _, _) = self.open_for_write(id)?;
        let have = doc::digest(&api::current_blocks(self.app, &lib, id)?).tags;
        let missing: Vec<String> = want.into_iter().filter(|t| !have.contains(t)).map(|t| format!("#{t}")).collect();
        if !missing.is_empty() {
            let line = Block::paragraph(&missing.join(" "));
            self.edit(id, |d| {
                let mut all = doc::blocks(d);
                all.push(line);
                Ok(doc::apply_blocks(d, None, &all))
            })?;
        }
        self.summary_out(id)
    }

    fn trash(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        self.open_for_write(id)?;
        api::trash_note_of(self.app, self.me(), id)?;
        Ok(Out::json(json!({"ok": true, "id": id})))
    }

    fn restore(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        // the trash is its owner's alone; a locked note stays out of reach
        let (lib, _) = api::access(self.app, self.me(), id).or_else(|_| api::own_note(self.app, self.me(), id).map(|l| (l, Role::Owner)))?;
        let locked = {
            let c = lib.db.lock().unwrap();
            lib.summary(&c, id)?.map(|s| s.locked)
        };
        if locked != Some(false) {
            return Err(Fail::not_found());
        }
        api::restore_note_of(self.app, self.me(), id)?;
        Ok(Out::json(json!({"ok": true, "id": id})))
    }

    fn restore_version(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let v = str_arg(a, "version")?;
        let (lib, _, _) = self.open_for_write(id)?;
        {
            let c = lib.db.lock().unwrap();
            if lib.version(&c, id, v)?.is_none() {
                return Err(Fail::new("not_found", "That version isn't here any more."));
            }
        }
        // the actor shows on the version kept first and on the restored text
        let room = self.app.rooms.get(&lib, id)?;
        let name = self.who.actor();
        let sub = self.me().sub().to_string();
        let pid = format!("agent-{}", session::random_token(6));
        room.agent_arrives(Peer { id: pid.clone(), sub, name, color: AGENT_COLOR.into() });
        let r = api::restore_version_of(self.app, &self.actor_me(), id, v);
        room.agent_leaves(&pid);
        r?;
        self.summary_out(id)
    }

    /// The person as the versions and the room name them: "Alice, through Claude Code".
    fn actor_me(&self) -> Me {
        let mut me = self.me().clone();
        me.person.name = self.who.actor();
        me
    }

    fn share(&self, a: &Map<String, Value>) -> F<Out> {
        let id = str_arg(a, "id")?;
        let kind = if id.starts_with('f') { "folder" } else { "note" };
        // a locked note can't be shared by an agent: it is not there
        if kind == "note" {
            self.open(id)?;
        }
        let people = self.app.sessions.people();
        let me = self.me();
        let mut grants = {
            api::share_target(self.app, me, kind, id)?;
            self.app.dir.grants(id)
        };
        let asked = a.get("grants").and_then(Value::as_array).cloned().unwrap_or_default();
        if !asked.is_empty() {
            for g in &asked {
                let role = g.get("role").and_then(Value::as_str).unwrap_or("");
                let grantee = if g.get("family").and_then(Value::as_bool) == Some(true) {
                    Grantee { kind: "family".into(), sub: "family".into() }
                } else {
                    let who = g.get("person").and_then(Value::as_str).ok_or_else(|| Fail::bad("A grant names a `person` (username or id) or `family: true`."))?;
                    let sub = people.iter().find(|(s, u, _)| s == who || u == who).map(|(s, _, _)| s.clone()).ok_or_else(|| Fail::bad(format!("There is no person {who:?} in OwnWing.")))?;
                    Grantee { kind: "person".into(), sub }
                };
                grants.retain(|x| x.grantee != grantee);
                match role {
                    "none" => {}
                    "viewer" | "editor" => grants.push(Grant { grantee, role: role.into() }),
                    _ => return Err(Fail::bad("A grant's role is viewer, editor or none.")),
                }
            }
            grants = api::set_shares(self.app, me, kind, id, &grants)?;
        }
        let out: Vec<Value> = grants.iter().map(|g| grant_json(g, &people)).collect();
        Ok(Out::json(json!({"grants": out})))
    }
}

fn grant_json(g: &Grant, people: &[(String, String, String)]) -> Value {
    let mut v = serde_json::to_value(g).unwrap_or_default();
    if let Some((_, _, name)) = people.iter().find(|(s, _, _)| *s == g.grantee.sub) {
        v["grantee"]["name"] = name.clone().into();
    }
    v
}

/// The task in a line that starts like one: `TODO: call Sam`, `To do - x`, `Action: y`.
fn todo_line(text: &str) -> Option<String> {
    let t = text.trim();
    let lower = t.to_lowercase();
    for p in ["todo", "to do", "action item", "action"] {
        if let Some(rest) = lower.strip_prefix(p) {
            let rest_t = &t[t.len() - rest.len()..];
            if rest_t.starts_with(':') || rest_t.starts_with(" -") || rest_t.starts_with(" –") || (p == "todo" && rest_t.starts_with(' ')) {
                let task = rest_t.trim_start_matches([':', ' ', '-', '–']).trim();
                return Some(task.to_string()).filter(|t| !t.is_empty());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------- the server

fn not_found_uri(uri: &str) -> McpError {
    McpError::resource_not_found("There is no such note or folder, or it isn't shared with you.", Some(json!({"uri": uri})))
}

/// `ownwing://notes/<kind>/<id>[?offset=&limit=]` → (kind, id, offset, limit).
fn parse_uri(uri: &str) -> Option<(&str, &str, usize, usize)> {
    let rest = uri.strip_prefix("ownwing://notes/")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (kind, id) = path.split_once('/')?;
    let (mut offset, mut limit) = (0, MAX_TEXT);
    for kv in query.split('&') {
        match kv.split_once('=') {
            Some(("offset", v)) => offset = v.parse().ok()?,
            Some(("limit", v)) => limit = v.parse().ok()?,
            _ => {}
        }
    }
    Some((kind, id, offset, limit))
}

impl ServerHandler for NotesMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_resources().enable_resources_subscribe().enable_prompts().build())
            .with_server_info(Implementation::new("ownwing-notes", env!("CARGO_PKG_VERSION")))
            .with_instructions("The person's notes: folders and rich-text notes, read and written as Markdown. Search or list_folder to find a note, get_note to read it, append to add to it without disturbing people editing it live. Locked notes are never available.")
    }

    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        caller(&ctx)?;
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(&self, request: CallToolRequestParams, ctx: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let name = request.name.to_string();
        let args = request.arguments.unwrap_or_default();
        let r = tokio::task::spawn_blocking(move || me.call(&who, &name, &args)).await.map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(tool_result(r).into())
    }

    async fn list_resources(&self, request: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourcesResult, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let offset = request.and_then(|r| r.cursor).and_then(|c| c.parse::<usize>().ok()).unwrap_or(0);
        let (items, more) = tokio::task::spawn_blocking(move || -> F<(Vec<Resource>, bool)> {
            let t = Tools { app: &me.app, who: &who, reads: &me.reads };
            let mut notes = t.visible()?;
            notes.sort_by_key(|(_, _, s)| std::cmp::Reverse(s.updated_at));
            let mut items: Vec<Resource> = vec![];
            if offset == 0 {
                items.extend(api::folders_of(&me.app, &who.me)?.into_iter().filter_map(|f| {
                    let (id, name) = (f["id"].as_str()?.to_string(), f["name"].as_str()?.to_string());
                    Some(Resource::new(format!("ownwing://notes/folder/{id}"), name).with_mime_type("text/markdown").with_description("A notes folder"))
                }));
            }
            let more = notes.len() > offset + 100;
            items.extend(notes.into_iter().skip(offset).take(100).map(|(_, _, s)| Resource::new(format!("ownwing://notes/note/{}", s.id), s.title.clone()).with_mime_type("text/markdown").with_description(s.snippet.clone())));
            Ok((items, more))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|f| McpError::internal_error(f.message, None))?;
        let mut r = ListResourcesResult::with_all_items(items);
        r.next_cursor = more.then(|| (offset + 100).to_string());
        Ok(r)
    }

    async fn list_resource_templates(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListResourceTemplatesResult, McpError> {
        caller(&ctx)?;
        Ok(ListResourceTemplatesResult::with_all_items(resource_templates()))
    }

    async fn read_resource(&self, request: ReadResourceRequestParams, ctx: RequestContext<RoleServer>) -> Result<ReadResourceResponse, McpError> {
        let who = caller(&ctx)?;
        let me = self.clone();
        let uri = request.uri.clone();
        let Some((kind, id, offset, limit)) = parse_uri(&uri).map(|(k, i, o, l)| (k.to_string(), i.to_string(), o, l)) else { return Err(not_found_uri(&uri)) };
        let r = tokio::task::spawn_blocking(move || -> F<(String, Value)> {
            match kind.as_str() {
                "note" => me.note_resource(&who, &id, offset, limit),
                "folder" => {
                    let t = Tools { app: &me.app, who: &who, reads: &me.reads };
                    let listing = t.list_folder(&Map::from_iter([("folder".to_string(), Value::String(id))]))?.value;
                    let mut text = String::new();
                    if let Some(n) = listing["folder"]["name"].as_str() {
                        text.push_str(&format!("# {n}\n\n"));
                    }
                    for f in listing["folders"].as_array().into_iter().flatten() {
                        text.push_str(&format!("- Folder {} (ownwing://notes/folder/{}), {} notes\n", f["name"].as_str().unwrap_or(""), f["id"].as_str().unwrap_or(""), f["count"]));
                    }
                    for n in listing["notes"].as_array().into_iter().flatten() {
                        text.push_str(&format!("- {} (ownwing://notes/note/{})\n", n["title"].as_str().unwrap_or(""), n["id"].as_str().unwrap_or("")));
                    }
                    let (text, meta) = slice(&text, offset, limit);
                    Ok((text, meta))
                }
                _ => Err(Fail::not_found()),
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        match r {
            Ok((text, meta)) => {
                let mut c = ResourceContents::text(text, uri).with_mime_type("text/markdown");
                if let Some(m) = meta.as_object() {
                    c = c.with_meta(MetaObject(m.clone()));
                }
                Ok(ReadResourceResult::new(vec![c]).into())
            }
            Err(f) if f.code == "not_found" => Err(not_found_uri(&request.uri)),
            Err(f) => Err(McpError::internal_error(f.message, None)),
        }
    }

    async fn list_prompts(&self, _r: Option<PaginatedRequestParams>, ctx: RequestContext<RoleServer>) -> Result<ListPromptsResult, McpError> {
        caller(&ctx)?;
        Ok(ListPromptsResult::with_all_items(prompts()))
    }

    async fn get_prompt(&self, request: GetPromptRequestParams, ctx: RequestContext<RoleServer>) -> Result<GetPromptResponse, McpError> {
        caller(&ctx)?;
        let arg = |k: &str| request.arguments.as_ref().and_then(|a| a.get(k)).and_then(Value::as_str).map(str::to_string);
        let text = match request.name.as_str() {
            "summarize_meeting_notes" => {
                let days = arg("days").and_then(|d| d.parse::<u32>().ok()).unwrap_or(7);
                let from = match arg("folder") {
                    Some(f) => format!("the notes in folder {f} (summarize_notes with folder)"),
                    None => "my meeting notes: search for the tag \"meeting\" and for the word \"meeting\", then use summarize_notes on what matches".to_string(),
                };
                format!(
                    "Summarize {from}, changed in the last {days} days. For each meeting give its title, the decisions made, the open questions and who owes what by when. Then list every open task together (extract_tasks). Say which notes you used with their ids. Don't change any note unless I ask."
                )
            }
            "tasks_from_note" => {
                let note = arg("note").ok_or_else(|| McpError::invalid_params("A note id is required.", None))?;
                format!("Run extract_tasks on note {note} and list its tasks as a short checklist with who owns each and any date mentioned, ready to become reminders. Don't create anything until I confirm.")
            }
            other => return Err(McpError::invalid_params(format!("There is no prompt {other}."), None)),
        };
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(rmcp::model::Role::User, text)]).into())
    }

    #[allow(deprecated)]
    async fn subscribe(&self, request: SubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        let who = caller(&ctx)?;
        let Some(("note", id, _, _)) = parse_uri(&request.uri) else { return Err(not_found_uri(&request.uri)) };
        let id = id.to_string();
        {
            let me = self.clone();
            let (w, i) = (who.clone(), id.clone());
            let ok = tokio::task::spawn_blocking(move || Tools { app: &me.app, who: &w, reads: &me.reads }.open(&i).is_ok()).await.unwrap_or(false);
            if !ok {
                return Err(not_found_uri(&request.uri));
            }
        }
        self.subs.lock().unwrap().insert(id);
        if !self.watching.swap(true, Ordering::SeqCst) {
            // one task per session: every change of a watched note that is still readable is told
            let me = self.clone();
            let peer = ctx.peer.clone();
            let mut rx = self.app.rooms.watch();
            tokio::spawn(async move {
                loop {
                    let id = match rx.recv().await {
                        Ok(id) => id,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    };
                    if !me.subs.lock().unwrap().contains(&id) {
                        continue;
                    }
                    // still there for this person (not locked meanwhile, not unshared)
                    let (m, w, i) = (me.clone(), who.clone(), id.clone());
                    let visible = tokio::task::spawn_blocking(move || Tools { app: &m.app, who: &w, reads: &m.reads }.open(&i).is_ok()).await.unwrap_or(false);
                    if visible && peer.notify_resource_updated(ResourceUpdatedNotificationParam::new(format!("ownwing://notes/note/{id}"))).await.is_err() {
                        break;
                    }
                }
            });
        }
        Ok(())
    }

    #[allow(deprecated)]
    async fn unsubscribe(&self, request: UnsubscribeRequestParams, ctx: RequestContext<RoleServer>) -> Result<(), McpError> {
        caller(&ctx)?;
        if let Some(("note", id, _, _)) = parse_uri(&request.uri) {
            self.subs.lock().unwrap().remove(id);
        }
        Ok(())
    }
}

// keep helpers used only by tests honest about the cap
#[cfg(test)]
pub(crate) fn test_slice(text: &str, offset: usize, limit: usize) -> (String, Value) {
    slice(text, offset, limit)
}

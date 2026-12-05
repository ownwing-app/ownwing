//! Photos' tools for coding agents: one per real action of the web API (the gateway's own routing,
//! `gateway::serve_person`, so the family library, shared albums and every rule are the web's),
//! plus two tasks. Plain names (`search`); the MCP gateway adds the `photos_` prefix. A tool's
//! name, words and schemas are the contract `packages/contracts/mcp/photos.json` (a test fails when they
//! differ). Nothing here takes or returns a server path.
use super::{Api, Fail};
use crate::spaces::FAMILY_BIT;
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;

/// The most photos a search or an album task works on, and what a list call returns by default.
pub const MAX_RESULTS: usize = 100;
const MAX_ALBUM: usize = 500;
const MAX_IDS: usize = 200;

// ---------------------------------------------------------------------------- schemas

fn s(d: &str) -> Value {
    json!({"type": "string", "description": d})
}
fn i(d: &str) -> Value {
    json!({"type": "integer", "description": d})
}
fn b(d: &str) -> Value {
    json!({"type": "boolean", "description": d})
}
fn arr(item: Value, d: &str) -> Value {
    json!({"type": "array", "items": item, "description": d})
}
fn obj(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required})
}
fn en(values: &[&str], d: &str) -> Value {
    json!({"type": "string", "enum": values, "description": d})
}
fn ids(d: &str) -> Value {
    json!({"type": "array", "items": {"type": "integer"}, "minItems": 1, "maxItems": MAX_IDS, "description": d})
}

fn photo() -> Value {
    obj(
        json!({
            "id": i("The photo's id (a family-library photo's id is above 2147483647)"),
            "kind": en(&["photo", "video", "live"], "A still, a video, or a Live Photo"),
            "status": en(&["present", "trashed"], "trashed: in Photos' trash, restorable"),
            "taken": {"type": ["string", "null"], "description": "When it was taken, local time, YYYY-MM-DDTHH:MM:SS; null when unknown"},
            "width": i("Pixels"), "height": i("Pixels"),
            "duration_s": {"type": ["integer", "null"], "description": "Videos: seconds"},
            "favourite": b("Marked as a favourite"), "archived": b("Hidden from the main library view"),
            "name": s("File name"), "folder": s("Folder in the library"),
            "place": {"type": ["string", "null"], "description": "Where it was taken, as 'Town, Region, Country'"},
            "camera": {"type": ["string", "null"]},
            "caption": {"type": ["string", "null"], "description": "The caption the person wrote (set_caption)"},
            "auto_caption": {"type": ["string", "null"], "description": "What Photos' image model says it shows"},
            "people": arr(json!({"type": "string"}), "Named people in it"),
            "family": b("In the family library, not the person's own"),
            "thumbnail_key": s("Read the thumbnail as the resource ownwing://photos/photo/<id>"),
            "location": {"type": ["object", "null"], "description": "Detail only: {lat, lon}"},
            "albums": {"type": "array", "description": "Detail only: [{id, name}] of the albums it is in"},
        }),
        &["id", "kind", "status", "name", "folder", "favourite", "people"],
    )
}

fn album() -> Value {
    obj(
        json!({"id": i("Album id (use it as album_id)"), "name": s("Name"), "description": {"type": ["string", "null"]}, "count": i("Photos in it"),
               "from": {"type": ["string", "null"]}, "to": {"type": ["string", "null"], "description": "First and last photo date, YYYY-MM-DD"}}),
        &["id", "name", "count"],
    )
}

fn shared_album() -> Value {
    obj(
        json!({"id": i("Shared album id (use it as shared_album_id)"), "name": s("Name"), "owner": s("Who owns it"),
               "role": en(&["owner", "editor", "viewer"], "What the person may do in it"), "count": i("Photos in it"),
               "grants": arr(json!({"type": "object"}), "Who it is shared with: {grantee: {kind: person|family, sub, name}, role}; owner only")}),
        &["id", "name", "role"],
    )
}


// ---------------------------------------------------------------------------- the catalogue

pub struct Def {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// needs the agent's `write` access
    pub write: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub input: Value,
    pub output: Value,
}

fn def(name: &'static str, title: &'static str, description: &'static str, input: Value, output: Value) -> Def {
    Def { name, title, description, write: false, destructive: false, idempotent: true, input, output }
}

pub fn defs() -> Vec<Def> {
    let album_ref = || {
        json!({"album_id": i("One of the person's own albums (list_albums)"),
               "shared_album_id": i("Or a shared album (list_albums): photos added there are copied into it, and removal is of what you added")})
    };
    let mut v = vec![
        def(
            "search",
            "Search photos",
            "Find photos in the person's own library by what they show, who is in them, where and when, all in plain words: 'beach Rabat last summer', 'Sara and Tom 2023', 'screenshots', 'videos in March'. Photos matches names, captions, places and people exactly, then what the image model sees (English, French or Arabic). Results are the best match first, up to `limit` (default 30, at most 100); `total` is how many matched. With empty `query`, `taken_from`/`taken_to` (YYYY-MM-DD) list the photos of that range. Private photos (ID documents, cards) never appear.",
            obj(json!({"query": s("Words to search for; may be empty when taken_from/taken_to are given"), "limit": i("How many results to return (default 30, max 100)"),
                       "offset": i("Skip this many results (paging)"), "sort": en(&["relevance", "date"], "relevance (default) or newest first"),
                       "taken_from": s("YYYY-MM-DD, first day, with or without a query"), "taken_to": s("YYYY-MM-DD, last day"),
                       "space": en(&["own", "family", "both"], "own (default): the person's library; family or both: the family library too, by dates only (no words yet)")}), &[]),
            obj(json!({"query": s("What was searched"), "total": i("Matches in all"), "offset": i("Where this page starts"), "results": arr(photo(), "This page of matches"),
                       "understood": arr(json!({"type": "object"}), "How Photos read the question: [{kind: person|place|when|kind, label}]")}), &["total", "results"]),
        ),
        def(
            "get_photo",
            "Get one photo",
            "Everything Photos knows about one photo: when and where it was taken, camera, who is in it, its caption and the albums it is in. Use the ids that search, list_albums resources or find_duplicates return. A private photo, or one that is not the person's, is 'not found'.",
            obj(json!({"photo_id": i("The photo's id")}), &["photo_id"]),
            photo(),
        ),
        def(
            "list_albums",
            "List albums",
            "The person's own albums, the shared albums they take part in (with their role), and the people they could share an album with. An album's photos are the resource ownwing://photos/album/<id> (own) or ownwing://photos/shared_album/<id>.",
            obj(json!({}), &[]),
            obj(json!({"albums": arr(album(), "Own albums, newest first"), "shared_albums": arr(shared_album(), "Shared albums the person is in"),
                       "people_to_share_with": arr(obj(json!({"sub": s("Use as person in share_album"), "name": s("Display name"), "username": s("Username")}), &["sub"]), "People an album can be shared with")}),
                &["albums", "shared_albums", "people_to_share_with"]),
        ),
        def(
            "make_album_from_search",
            "Make an album from a search",
            "Task: search the person's library (same words and dates as search) and put every match, up to `limit` (default 200, at most 500), in a new album with the given name. Creates nothing when nothing matches. To choose the photos yourself, use search then create_album.",
            obj(json!({"name": s("The new album's name"), "query": s("What to search for"), "taken_from": s("YYYY-MM-DD"), "taken_to": s("YYYY-MM-DD"),
                       "description": s("Optional album description"), "limit": i("At most this many photos (default 200, max 500)")}), &["name"]),
            obj(json!({"created": b("false when nothing matched and no album was made"), "album_id": {"type": ["integer", "null"]}, "name": s("Album name"),
                       "added": i("Photos put in it"), "matches": i("Photos that matched (more than `added` when it was capped)")}), &["created", "added", "matches"]),
        ),
        def(
            "find_duplicates",
            "Find duplicate photos",
            "Task: groups of near-identical photos in the person's library (bursts, retakes), each with the photo Photos would keep (favourites, then the sharpest). Read-only: to clean up, trash the others with trash, which can be undone with restore.",
            obj(json!({"limit": i("At most this many groups (default 20, max 100)")}), &[]),
            obj(json!({"groups": arr(obj(json!({"photo_ids": arr(json!({"type": "integer"}), "The look-alikes, best first"), "suggested_keep": i("The one to keep"),
                                                 "taken": {"type": ["string", "null"]}}), &["photo_ids", "suggested_keep"]), "Groups of two or more"),
                       "total_groups": i("Groups in all")}), &["groups", "total_groups"]),
        ),
        def(
            "list_people",
            "List people",
            "The people Photos recognised in the library, named ones first, with how many photos each is in. Photos the person hid are left out. Name an unnamed person with name_person; search finds photos by a person's name.",
            obj(json!({"limit": i("At most this many (default 50, max 200)"), "named_only": b("Only people that have a name")}), &[]),
            obj(json!({"people": arr(obj(json!({"id": i("Person id (name_person)"), "name": {"type": ["string", "null"]}, "photo_count": i("Photos they are in")}), &["id", "photo_count"]), "People"),
                       "total": i("People in all")}), &["people", "total"]),
        ),
        def(
            "list_places",
            "List places",
            "The places the library's photos were taken in (towns, with the country), most photos first. To see a place's photos, search for its name.",
            obj(json!({"limit": i("At most this many (default 50, max 200)")}), &[]),
            obj(json!({"places": arr(obj(json!({"name": s("Town"), "country": {"type": ["string", "null"]}, "photo_count": i("Photos taken there")}), &["name", "photo_count"]), "Places")}), &["places"]),
        ),
        def(
            "list_memories",
            "List memories",
            "Photos' memories: on this day, trips, seasons, moments and people shelves. Each has a title, a date range and a few cover photos; search with taken_from/taken_to to get its photos.",
            obj(json!({"limit": i("At most this many (default 20, max 100)")}), &[]),
            obj(json!({"memories": arr(obj(json!({"id": s("Memory id"), "kind": s("on_this_day, trip, season, moment, person, year…"), "title": s("Its title"),
                                                   "from": {"type": ["string", "null"], "description": "YYYY-MM-DD"}, "to": {"type": ["string", "null"], "description": "YYYY-MM-DD"},
                                                   "count": i("Photos in it"), "place": {"type": ["string", "null"]}, "cover_photo_ids": arr(json!({"type": "integer"}), "A few photos of it")}), &["id", "title", "count"]), "Memories")}),
                &["memories"]),
        ),
    ];
    // the task that makes an album changes things, and twice gives two albums
    for d in v.iter_mut().filter(|d| d.name == "make_album_from_search") {
        (d.write, d.idempotent) = (true, false);
    }
    let mut w = |d: Def| {
        v.push(Def { write: true, ..d });
    };
    w(Def { idempotent: false, ..def(
        "create_album",
        "Create an album",
        "Make a new album in the person's own library, optionally with photos in it. Photos of the family library can't be in a personal album. For a shared album, use share_album.",
        obj(json!({"name": s("The album's name"), "description": s("Optional description"), "photo_ids": ids("Photos to start it with")}), &["name"]),
        obj(json!({"album_id": i("The new album's id"), "name": s("Its name"), "added": i("Photos put in it")}), &["album_id", "name", "added"]),
    ) });
    w(def(
        "add_to_album",
        "Add photos to an album",
        "Put photos in one of the person's albums (they stay where they are; an album is a list), or in a shared album, where they are copied in and recorded as added by the person through this agent. Adding what is already there does nothing.",
        obj({
            let mut p = album_ref();
            p["photo_ids"] = ids("Photos to add");
            p
        }, &["photo_ids"]),
        obj(json!({"added": i("Photos that were not in it yet")}), &["added"]),
    ));
    w(Def {
        destructive: true,
        ..def(
            "remove_from_album",
            "Remove photos from an album",
            "Take photos out of an album. The photos themselves stay in the library. In a shared album the person can remove only what they added (the owner anything), and the copy of it in the album is deleted.",
            obj({
                let mut p = album_ref();
                p["photo_ids"] = ids("Photos to take out");
                p
            }, &["photo_ids"]),
            obj(json!({"removed": i("Photos taken out")}), &["removed"]),
        )
    });
    w(Def {
        idempotent: true,
        ..def(
            "share_album",
            "Share an album",
            "Share photos with people in the home through a shared album: pass `shared_album_id` to change who an existing one is shared with, or `name` to make a new one. Give the person (`person`, a `sub` from list_albums' people_to_share_with) or `family: true`, and a role: viewer (sees), editor (also adds their own photos) or none (stops sharing with them). Only the owner of a shared album changes who is in it. Never makes a public link.",
            obj(json!({"shared_album_id": i("An existing shared album you own"), "name": s("Or a name for a new shared album"),
                       "person": s("The person's sub"), "family": b("Share with the whole family"), "role": en(&["viewer", "editor", "none"], "What they may do; none removes them")}), &["role"]),
            shared_album(),
        )
    });
    w(def(
        "set_caption",
        "Write a caption",
        "Set the caption (description) of a photo. Photos writes it into the photo's own metadata, so it follows the file everywhere. An empty caption clears it.",
        obj(json!({"photo_id": i("The photo"), "caption": s("The caption, at most 2000 characters")}), &["photo_id", "caption"]),
        obj(json!({"changed": i("Photos changed (0 when the photo can't be edited, e.g. it is in the trash)")}), &["changed"]),
    ));
    w(def(
        "set_favourite",
        "Favourite or unfavourite photos",
        "Mark photos as favourites, or take the mark off.",
        obj(json!({"photo_ids": ids("The photos"), "favourite": b("true to mark, false to unmark")}), &["photo_ids", "favourite"]),
        obj(json!({"changed": i("Photos changed")}), &["changed"]),
    ));
    w(Def {
        destructive: true,
        ..def(
            "trash",
            "Move photos to the trash",
            "Move photos to Photos' trash. They can be put back with restore until the trash is emptied by the person (an agent can never empty it or delete for good).",
            obj(json!({"photo_ids": ids("The photos")}), &["photo_ids"]),
            obj(json!({"trashed": i("Photos moved")}), &["trashed"]),
        )
    });
    w(def(
        "restore",
        "Restore photos from the trash",
        "Put photos back from Photos' trash, where they were.",
        obj(json!({"photo_ids": ids("The photos (get_photo shows status trashed)")}), &["photo_ids"]),
        obj(json!({"restored": i("Photos put back")}), &["restored"]),
    ));
    w(def(
        "name_person",
        "Name a person",
        "Give a recognised person a name (or rename them); an empty name clears it. Photos then finds their photos by that name. People the person hid can't be named.",
        obj(json!({"person_id": i("From list_people"), "name": s("The name, at most 100 characters")}), &["person_id", "name"]),
        obj(json!({"id": i("The person"), "name": {"type": ["string", "null"]}}), &["id"]),
    ));
    w(Def { idempotent: false, ..def(
        "move_to_family",
        "Move photos to or from the family library",
        "Move photos between the person's own library and the family library, which everyone in the family sees and changes. The files move for real. `to` is 'family' (from their own) or 'personal' (back). Only for people who take part in the family library.",
        obj(json!({"photo_ids": ids("The photos: their own for 'family', the family's for 'personal'"), "to": en(&["family", "personal"], "Where they go")}), &["photo_ids", "to"]),
        obj(json!({"moved": i("Photos moved")}), &["moved"]),
    ) });
    v
}

pub fn tools() -> Vec<Tool> {
    defs()
        .into_iter()
        .map(|d| {
            let schema = |v: Value| Arc::new(v.as_object().cloned().unwrap_or_default());
            let mut a = ToolAnnotations::with_title(d.title).read_only(!d.write).idempotent(d.idempotent).open_world(false);
            if d.write {
                a = a.destructive(d.destructive);
            }
            Tool::new(d.name, d.description, schema(d.input)).with_title(d.title).with_raw_output_schema(schema(d.output)).with_annotations(a)
        })
        .collect()
}

// ---------------------------------------------------------------------------- running them

fn arg<T: for<'de> Deserialize<'de>>(a: &JsonObject) -> Result<T, Fail> {
    serde_json::from_value(Value::Object(a.clone())).map_err(|e| Fail::new("invalid_arguments", format!("The arguments are not right: {e}")))
}

fn check_ids(v: &[u64]) -> Result<(), Fail> {
    if v.is_empty() || v.len() > MAX_IDS {
        return Err(Fail::new("invalid_arguments", format!("Give between 1 and {MAX_IDS} photo ids.")));
    }
    Ok(())
}

fn limit(l: Option<usize>, default: usize, max: usize) -> usize {
    l.unwrap_or(default).clamp(1, max)
}

/// `YYYY-MM-DD` as the local wall-clock second Photos stores (UTC at midnight, plus `days`).
fn day_secs(d: &str, plus_days: i64) -> Result<i64, Fail> {
    let date = time::Date::parse(d.trim(), time::macros::format_description!("[year]-[month]-[day]")).map_err(|_| Fail::new("invalid_arguments", format!("'{d}' is not a date: use YYYY-MM-DD.")))?;
    Ok(date.midnight().assume_utc().unix_timestamp() + plus_days * 86_400)
}

fn day_of(t: i64) -> Value {
    match time::OffsetDateTime::from_unix_timestamp(t).ok().and_then(|d| d.format(time::macros::format_description!("[year]-[month]-[day]")).ok()) {
        Some(s) => json!(s),
        None => Value::Null,
    }
}

fn pct(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut k) = (Vec::new(), 0);
    while k < b.len() {
        if b[k] == b'%' && k + 2 < b.len() && let Some(x) = std::str::from_utf8(&b[k + 1..k + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(x);
            k += 3;
        } else {
            out.push(b[k]);
            k += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Deserialize, Default)]
struct SearchArgs {
    #[serde(default)]
    query: String,
    limit: Option<usize>,
    #[serde(default)]
    offset: usize,
    sort: Option<String>,
    taken_from: Option<String>,
    taken_to: Option<String>,
    space: Option<String>,
}

/// One 32-byte timeline record (packages/contracts/photos/README.md): what an agent needs of it.
struct Rec {
    id: u64,
    taken: i64,
    flags: u8,
    flags2: u8,
}

fn records(buf: &[u8]) -> Vec<Rec> {
    buf.chunks_exact(32).map(|r| Rec { id: u32::from_le_bytes(r[0..4].try_into().unwrap()) as u64, taken: i64::from_le_bytes(r[12..20].try_into().unwrap()), flags: r[26], flags2: r[27] }).collect()
}

/// Whether an agent may see a record at all: not private (flags2 bit 2).
fn open_record(r: &Rec) -> bool {
    r.flags2 & 2 == 0
}

impl Api {
    /// The ids a search (or a date range) finds in the person's library, best first, private ones
    /// left out, with how Photos read the question.
    async fn found(&self, a: &SearchArgs) -> Result<(Vec<u64>, Vec<Value>), Fail> {
        let by_date = a.sort.as_deref() == Some("date");
        let q = a.query.trim();
        if let Some(space @ ("family" | "both")) = a.space.as_deref() {
            if q.is_empty() {
                if !crate::spaces::in_family(&self.agent.who) {
                    return Err(Fail::new("forbidden", "This person doesn't take part in the family library."));
                }
                let from = a.taken_from.as_deref().map(|d| day_secs(d, 0)).transpose()?.unwrap_or(i64::MIN);
                let to = a.taken_to.as_deref().or(a.taken_from.as_deref()).map(|d| day_secs(d, 1)).transpose()?.unwrap_or(i64::MAX);
                let (_, _, buf) = self.bytes(axum::http::Method::GET, &format!("/api/timeline?view=library&space={space}"), None).await?;
                let found = records(&buf).into_iter().filter(open_record).filter(|r| r.flags & 16 == 0 && r.taken >= from && r.taken < to).map(|r| r.id).collect();
                return Ok((found, vec![]));
            }
            return Err(Fail::new("invalid_arguments", "Words can't search the family library yet: leave the query empty and use taken_from/taken_to, or search the person's own library."));
        }
        if !matches!(a.space.as_deref(), None | Some("own")) {
            return Err(Fail::new("invalid_arguments", "space is own, family or both."));
        }
        let (buf, read) = if q.is_empty() {
            let (Some(from), to) = (a.taken_from.as_deref(), a.taken_to.as_deref()) else {
                return Err(Fail::new("invalid_arguments", "Give a query, or taken_from (and taken_to) dates."));
            };
            let (f, t) = (day_secs(from, 0)?, day_secs(to.unwrap_or(from), 1)?);
            let (_, _, buf) = self.bytes(axum::http::Method::GET, &format!("/api/timeline?view=range&from={f}&to={t}"), None).await?;
            (buf, vec![])
        } else {
            let sort = if by_date { "&sort=date" } else { "" };
            let (st, h, buf) = self.bytes(axum::http::Method::GET, &format!("/api/search?q={}{sort}", pct(q)), None).await?;
            let _ = st;
            let read = h
                .get("x-search-read")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| serde_json::from_str::<Value>(&unpct(v)).ok())
                .and_then(|v| v["chips"].as_array().cloned())
                .unwrap_or_default()
                .into_iter()
                .map(|c| json!({"kind": c["kind"], "label": c["label"]}))
                .collect();
            (buf, read)
        };
        let mut found: Vec<u64> = records(&buf).into_iter().filter(open_record).filter(|r| r.flags & 16 == 0).map(|r| r.id).collect();
        // a date range comes newest first; apply the optional date bounds to a worded search too
        if !q.is_empty() && (a.taken_from.is_some() || a.taken_to.is_some()) {
            let keep: HashSet<u64> = self.range_ids(a).await?.into_iter().collect();
            found.retain(|i| keep.contains(i));
        }
        Ok((found, read))
    }

    async fn range_ids(&self, a: &SearchArgs) -> Result<Vec<u64>, Fail> {
        let from = a.taken_from.as_deref().map(|d| day_secs(d, 0)).transpose()?.unwrap_or(0);
        let to = a.taken_to.as_deref().or(a.taken_from.as_deref()).map(|d| day_secs(d, 1)).transpose()?.unwrap_or(i64::MAX / 2);
        let (_, _, buf) = self.bytes(axum::http::Method::GET, &format!("/api/timeline?view=range&from={from}&to={to}"), None).await?;
        Ok(records(&buf).into_iter().filter(open_record).map(|r| r.id).collect())
    }

    /// The photo ids of a timeline view, private ones left out.
    pub(super) async fn timeline_ids(&self, query: &str, max: usize) -> Result<Vec<u64>, Fail> {
        let (_, _, buf) = self.bytes(axum::http::Method::GET, &format!("/api/timeline?{query}"), None).await?;
        Ok(records(&buf).into_iter().filter(open_record).take(max).map(|r| r.id).collect())
    }

    /// Every id must be a photo the agent may see; else "not found" naming the ones that are not.
    async fn all_visible(&self, ids: &[u64]) -> Result<Vec<Value>, Fail> {
        let have = self.visible(ids, false).await?;
        let got: HashSet<u64> = have.iter().filter_map(|p| p["id"].as_u64()).collect();
        let missing: Vec<String> = ids.iter().filter(|i| !got.contains(i)).map(u64::to_string).collect();
        if !missing.is_empty() {
            return Err(Fail::new("not_found", format!("No photo with id {}.", missing.join(", "))));
        }
        Ok(have)
    }

    fn own_only(ids: &[u64]) -> Result<(), Fail> {
        if ids.iter().any(|i| i & FAMILY_BIT != 0) {
            return Err(Fail::new("invalid_arguments", "These ids include family-library photos, which a personal album can't hold: use move_to_family with to 'personal' first."));
        }
        Ok(())
    }

    async fn album_refs(&self, a: &Value) -> Result<(Option<i64>, Option<i64>), Fail> {
        let (own, shared) = (a["album_id"].as_i64(), a["shared_album_id"].as_i64());
        match (own, shared) {
            (Some(_), Some(_)) | (None, None) => Err(Fail::new("invalid_arguments", "Give either album_id (an own album) or shared_album_id (a shared album), not both.")),
            _ => Ok((own, shared)),
        }
    }

    pub async fn run(&self, name: &str, a: &JsonObject) -> Result<Value, Fail> {
        use axum::http::Method as M;
        let who = &self.agent.who;
        match name {
            "search" => {
                let args: SearchArgs = arg(a)?;
                let n = limit(args.limit, 30, MAX_RESULTS);
                let (found, understood) = self.found(&args).await?;
                let page: Vec<u64> = found.iter().skip(args.offset).take(n).copied().collect();
                let results = self.visible(&page, false).await?;
                Ok(json!({"query": args.query, "total": found.len(), "offset": args.offset, "results": results, "understood": understood}))
            }
            "get_photo" => {
                let id = a.get("photo_id").and_then(Value::as_u64).ok_or_else(|| Fail::new("invalid_arguments", "photo_id is a number."))?;
                self.visible(&[id], true).await?.into_iter().next().ok_or_else(|| Fail::new("not_found", format!("No photo with id {id}.")))
            }
            "list_albums" => {
                let own = self.json(M::GET, "/api/albums", None).await?;
                let albums: Vec<Value> = own.as_array().cloned().unwrap_or_default().iter().map(|al| json!({"id": al["id"], "name": al["name"], "description": al["description"], "count": al["count"], "from": al["from"].as_i64().map(day_of), "to": al["to"].as_i64().map(day_of)})).collect();
                let (mut shared, mut people) = (vec![], vec![]);
                if who.can("shared") {
                    let l = self.json(M::GET, "/api/shared-albums", None).await?;
                    shared = l["albums"].as_array().cloned().unwrap_or_default().iter().map(|s| json!({"id": s["id"], "name": s["name"], "owner": s["owner"]["name"], "role": s["role"], "count": s["count"]})).collect();
                    people = self.json(M::GET, "/api/sharing/people", None).await?["people"].as_array().cloned().unwrap_or_default();
                }
                Ok(json!({"albums": albums, "shared_albums": shared, "people_to_share_with": people}))
            }
            "create_album" => {
                #[derive(Deserialize)]
                struct A {
                    name: String,
                    description: Option<String>,
                    #[serde(default)]
                    photo_ids: Vec<u64>,
                }
                let x: A = arg(a)?;
                if x.name.trim().is_empty() || x.name.len() > 200 {
                    return Err(Fail::new("invalid_arguments", "Give the album a name of up to 200 characters."));
                }
                if x.photo_ids.len() > MAX_ALBUM {
                    return Err(Fail::new("invalid_arguments", format!("At most {MAX_ALBUM} photos at creation: add the rest with add_to_album.")));
                }
                Self::own_only(&x.photo_ids)?;
                if !x.photo_ids.is_empty() {
                    self.all_visible(&x.photo_ids).await?;
                }
                let r = self.json(M::POST, "/api/albums", Some(json!({"name": x.name.trim(), "description": x.description, "ids": x.photo_ids}))).await?;
                Ok(json!({"album_id": r["id"], "name": x.name.trim(), "added": x.photo_ids.len()}))
            }
            "add_to_album" | "remove_from_album" => {
                let ids: Vec<u64> = serde_json::from_value(a.get("photo_ids").cloned().unwrap_or_default()).map_err(|_| Fail::new("invalid_arguments", "photo_ids is a list of numbers."))?;
                check_ids(&ids)?;
                let (own, shared) = self.album_refs(&Value::Object(a.clone())).await?;
                let add = name == "add_to_album";
                if add {
                    self.all_visible(&ids).await?;
                }
                if let Some(al) = own {
                    Self::own_only(&ids)?;
                    self.json(M::GET, &format!("/api/albums/{al}"), None).await?;
                    let (m, key) = if add { (M::POST, "added") } else { (M::DELETE, "removed") };
                    let r = self.json(m, &format!("/api/albums/{al}/assets"), Some(json!({"ids": ids}))).await?;
                    Ok(json!({key: r[key]}))
                } else {
                    let al = shared.expect("one of the two");
                    let (m, key, tail) = if add { (M::POST, "added", "items") } else { (M::DELETE, "removed", "items") };
                    let r = self.json(m, &format!("/api/shared-albums/{al}/{tail}"), Some(json!({"ids": ids}))).await?;
                    Ok(json!({key: r[key]}))
                }
            }
            "share_album" => {
                #[derive(Deserialize)]
                struct A {
                    shared_album_id: Option<i64>,
                    name: Option<String>,
                    person: Option<String>,
                    #[serde(default)]
                    family: bool,
                    role: String,
                }
                let x: A = arg(a)?;
                if !who.can("shared") {
                    return Err(Fail::new("forbidden", "This person's OwnWing role doesn't take part in sharing."));
                }
                if !matches!(x.role.as_str(), "viewer" | "editor" | "none") {
                    return Err(Fail::new("invalid_arguments", "role is viewer, editor or none."));
                }
                let grantee = match (&x.person, x.family) {
                    (Some(p), false) => json!({"kind": "person", "sub": p}),
                    (None, true) => json!({"kind": "family", "sub": "_family"}),
                    _ => return Err(Fail::new("invalid_arguments", "Give either person (a sub) or family: true.")),
                };
                let id = match (x.shared_album_id, x.name) {
                    (Some(id), _) => id,
                    (None, Some(name)) => {
                        let r = self.json(M::POST, "/api/shared-albums", Some(json!({"name": name}))).await?;
                        r["id"].as_i64().ok_or_else(|| Fail::new("app_error", "Photos made no album."))?
                    }
                    (None, None) => return Err(Fail::new("invalid_arguments", "Give shared_album_id, or a name for a new shared album.")),
                };
                let m = if x.role == "none" { M::DELETE } else { M::POST };
                let r = self.json(m, &format!("/api/shared-albums/{id}/grants"), Some(json!({"grantee": grantee, "role": if x.role == "none" { "viewer" } else { x.role.as_str() }}))).await?;
                Ok(shared_out(&r, true))
            }
            "set_caption" => {
                let id = a.get("photo_id").and_then(Value::as_u64).ok_or_else(|| Fail::new("invalid_arguments", "photo_id is a number."))?;
                let caption = a.get("caption").and_then(Value::as_str).ok_or_else(|| Fail::new("invalid_arguments", "caption is text."))?;
                if caption.chars().count() > 2000 {
                    return Err(Fail::new("invalid_arguments", "A caption is at most 2000 characters."));
                }
                self.all_visible(&[id]).await?;
                let r = self.json(M::POST, "/api/assets/meta", Some(json!({"ids": [id], "description": caption}))).await?;
                Ok(json!({"changed": r["changed"]}))
            }
            "set_favourite" => {
                let ids: Vec<u64> = serde_json::from_value(a.get("photo_ids").cloned().unwrap_or_default()).map_err(|_| Fail::new("invalid_arguments", "photo_ids is a list of numbers."))?;
                check_ids(&ids)?;
                let fav = a.get("favourite").and_then(Value::as_bool).ok_or_else(|| Fail::new("invalid_arguments", "favourite is true or false."))?;
                self.all_visible(&ids).await?;
                let r = self.json(M::POST, "/api/assets/flags", Some(json!({"ids": ids, "favorite": fav}))).await?;
                Ok(json!({"changed": r["changed"]}))
            }
            "trash" | "restore" => {
                let ids: Vec<u64> = serde_json::from_value(a.get("photo_ids").cloned().unwrap_or_default()).map_err(|_| Fail::new("invalid_arguments", "photo_ids is a list of numbers."))?;
                check_ids(&ids)?;
                self.all_visible(&ids).await?;
                let (path, key) = if name == "trash" { ("/api/assets/trash", "trashed") } else { ("/api/assets/restore", "restored") };
                let r = self.json(M::POST, path, Some(json!({"ids": ids}))).await?;
                Ok(json!({key: r[key]}))
            }
            "list_people" => {
                let n = limit(a.get("limit").and_then(Value::as_u64).map(|v| v as usize), 50, 200);
                let named = a.get("named_only").and_then(Value::as_bool).unwrap_or(false);
                let all = self.json(M::GET, "/api/people", None).await?;
                let people: Vec<Value> = all.as_array().cloned().unwrap_or_default().into_iter().filter(|p| p["hidden"] != true).filter(|p| !named || !p["name"].is_null()).collect();
                let out: Vec<Value> = people.iter().take(n).map(|p| json!({"id": p["id"], "name": p["name"], "photo_count": p["count"]})).collect();
                Ok(json!({"people": out, "total": people.len()}))
            }
            "name_person" => {
                let id = a.get("person_id").and_then(Value::as_i64).ok_or_else(|| Fail::new("invalid_arguments", "person_id is a number."))?;
                let name = a.get("name").and_then(Value::as_str).ok_or_else(|| Fail::new("invalid_arguments", "name is text."))?.trim().to_string();
                if name.chars().count() > 100 {
                    return Err(Fail::new("invalid_arguments", "A name is at most 100 characters."));
                }
                let p = self.person(id).await?;
                let _ = p;
                self.json(M::PATCH, &format!("/api/people/{id}"), Some(json!({"name": name}))).await?;
                Ok(json!({"id": id, "name": if name.is_empty() { Value::Null } else { json!(name) }}))
            }
            "list_places" => {
                let n = limit(a.get("limit").and_then(Value::as_u64).map(|v| v as usize), 50, 200);
                let home = self.json(M::GET, "/api/home", None).await?;
                let places: Vec<Value> = home["places"].as_array().cloned().unwrap_or_default().iter().take(n).map(|p| json!({"name": p["name"], "country": p["country"], "photo_count": p["count"]})).collect();
                Ok(json!({"places": places}))
            }
            "list_memories" => {
                let n = limit(a.get("limit").and_then(Value::as_u64).map(|v| v as usize), 20, 100);
                let feed = self.json(M::GET, "/api/memories/feed", None).await?;
                let mut all: Vec<Value> = feed["featured"].as_object().map(|_| vec![feed["featured"].clone()]).unwrap_or_default();
                for shelf in feed["shelves"].as_array().cloned().unwrap_or_default() {
                    all.extend(shelf["memories"].as_array().cloned().unwrap_or_default());
                }
                let mut seen = HashSet::new();
                let memories: Vec<Value> = all
                    .iter()
                    .filter(|m| seen.insert(m["id"].to_string()))
                    .take(n)
                    .map(|m| {
                        json!({"id": m["id"], "kind": m["kind"], "title": m["title"], "from": m["from"].as_i64().map(day_of), "to": m["to"].as_i64().map(|t| day_of(t - 1)),
                               "count": m["count"], "place": m["place"],
                               "cover_photo_ids": m["covers"].as_array().map(|c| c.iter().filter_map(|c| c["id"].as_u64()).collect::<Vec<_>>()).unwrap_or_default()})
                    })
                    .collect();
                Ok(json!({"memories": memories}))
            }
            "move_to_family" => {
                let ids: Vec<u64> = serde_json::from_value(a.get("photo_ids").cloned().unwrap_or_default()).map_err(|_| Fail::new("invalid_arguments", "photo_ids is a list of numbers."))?;
                check_ids(&ids)?;
                let to = a.get("to").and_then(Value::as_str).unwrap_or("");
                if !matches!(to, "family" | "personal") {
                    return Err(Fail::new("invalid_arguments", "to is 'family' or 'personal'."));
                }
                if !crate::spaces::in_family(who) {
                    return Err(Fail::new("forbidden", "This person doesn't take part in the family library."));
                }
                self.all_visible(&ids).await?;
                let r = self.json(M::POST, "/api/family/move", Some(json!({"ids": ids, "to": to}))).await?;
                Ok(json!({"moved": r["moved"]}))
            }
            "make_album_from_search" => {
                #[derive(Deserialize)]
                struct A {
                    name: String,
                    query: Option<String>,
                    taken_from: Option<String>,
                    taken_to: Option<String>,
                    description: Option<String>,
                    limit: Option<usize>,
                }
                let x: A = arg(a)?;
                if x.name.trim().is_empty() || x.name.len() > 200 {
                    return Err(Fail::new("invalid_arguments", "Give the album a name of up to 200 characters."));
                }
                let s = SearchArgs { query: x.query.unwrap_or_default(), taken_from: x.taken_from, taken_to: x.taken_to, sort: Some("date".into()), ..Default::default() };
                let (found, _) = self.found(&s).await?;
                let n = limit(x.limit, 200, MAX_ALBUM);
                let take: Vec<u64> = found.iter().copied().take(n).collect();
                if take.is_empty() {
                    return Ok(json!({"created": false, "album_id": null, "name": x.name.trim(), "added": 0, "matches": 0}));
                }
                let r = self.json(M::POST, "/api/albums", Some(json!({"name": x.name.trim(), "description": x.description, "ids": take}))).await?;
                Ok(json!({"created": true, "album_id": r["id"], "name": x.name.trim(), "added": take.len(), "matches": found.len()}))
            }
            "find_duplicates" => {
                let n = limit(a.get("limit").and_then(Value::as_u64).map(|v| v as usize), 20, 100);
                let sim = self.json(M::GET, "/api/similar", None).await?;
                let groups = sim["groups"].as_array().cloned().unwrap_or_default();
                let all: Vec<u64> = groups.iter().flat_map(|g| g["photos"].as_array().cloned().unwrap_or_default()).filter_map(|p| p["id"].as_u64()).collect();
                let seen: HashSet<u64> = self.visible(&all, false).await?.iter().filter_map(|p| p["id"].as_u64()).collect();
                let out: Vec<Value> = groups
                    .iter()
                    .filter_map(|g| {
                        let ps: Vec<u64> = g["photos"].as_array()?.iter().filter_map(|p| p["id"].as_u64()).filter(|i| seen.contains(i)).collect();
                        (ps.len() >= 2).then(|| json!({"photo_ids": ps, "suggested_keep": ps[0], "taken": g["taken"].as_i64().and_then(|t| day_of(t).as_str().map(str::to_string))}))
                    })
                    .collect();
                Ok(json!({"total_groups": out.len(), "groups": out.into_iter().take(n).collect::<Vec<_>>()}))
            }
            other => Err(Fail::new("invalid_arguments", format!("There is no tool {other}."))),
        }
    }

    /// A person Photos shows (not hidden), or "not found".
    pub(super) async fn person(&self, id: i64) -> Result<Value, Fail> {
        let p = self.json(axum::http::Method::GET, &format!("/api/people/{id}"), None).await?;
        if p["hidden"] == true {
            return Err(Fail::new("not_found", format!("No person with id {id}.")));
        }
        Ok(p)
    }
}

/// A shared album as an agent sees it: its details, names for the people.
pub(super) fn shared_out(r: &Value, owner_view: bool) -> Value {
    let names = &r["names"];
    let name_of = |sub: &str| names[sub].as_str().map(str::to_string);
    let grants: Vec<Value> = r["grants"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|g| {
            let sub = g["grantee"]["sub"].as_str().unwrap_or("");
            json!({"grantee": {"kind": g["grantee"]["kind"], "sub": sub, "name": name_of(sub)}, "role": g["role"]})
        })
        .collect();
    json!({"id": r["id"], "name": r["name"], "owner": name_of(r["owner"].as_str().unwrap_or("")), "role": r["role"],
           "count": r["items"].as_array().map(Vec::len), "grants": if owner_view { json!(grants) } else { json!([]) }})
}

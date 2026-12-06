//! The tool list: names, descriptions written for an agent, JSON Schemas for what goes in and what
//! comes out, and annotations. `packages/contracts/mcp/files.json` snapshots exactly this (a test fails
//! when they differ), so a change here is a reviewed change to the contract.
use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};

/// How a tool touches the drive: what its annotations say, and whether a `read` agent may call it.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// reads only
    Read,
    /// changes something, undoably or additively (not a delete); repeating it changes nothing more
    Idempotent,
    /// changes something; calling it again changes it again
    Write,
    /// moves things to the trash (undoable with `restore`) or replaces content (kept as a version)
    Destructive,
}

impl Kind {
    pub fn writes(self) -> bool {
        self != Kind::Read
    }
}

fn s(d: &str) -> Value {
    json!({ "type": "string", "description": d })
}
fn i(d: &str) -> Value {
    json!({ "type": "integer", "description": d })
}
fn b(d: &str) -> Value {
    json!({ "type": "boolean", "description": d })
}
fn ids(d: &str) -> Value {
    json!({ "type": "array", "items": { "type": "integer" }, "minItems": 1, "maxItems": 500, "description": d })
}
fn en(d: &str, v: &[&str]) -> Value {
    json!({ "type": "string", "enum": v, "description": d })
}
fn obj(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}
fn arr(item: Value) -> Value {
    json!({ "type": "array", "items": item })
}

/// An item as every tool shows it.
fn item() -> Value {
    obj(
        json!({
            "id": i("The item's id: what every other tool takes"),
            "name": s("Its name"),
            "kind": s("folder, image, video, audio, pdf, doc, sheet, slides, text, code, archive or other"),
            "folder": b("True for a folder"),
            "parent": i("The folder it is in (absent for My Drive itself)"),
            "folder_name": s("That folder's name"),
            "size": i("Bytes (0 for a folder)"),
            "modified": s("When its content last changed, RFC 3339"),
            "starred": b("Starred"),
            "tags": arr(s("A tag")),
            "mime": s("Media type, for a file"),
            "version": s("Changes whenever the content does; give it to write_text as if_version"),
            "trashed": b("In the trash (restore it to bring it back)"),
            "readonly": b("Kept by another OwnWing app: it can be read but not changed here"),
            "snippet": s("Search only: the passage where the words were found, matches between « and » (or, found by meaning, the passage that matched)"),
            "match": en("Search only: found by its words, by its meaning, or both", &["words", "meaning", "both"]),
            "document_type": s("What the document is, when recognised: invoice, receipt, contract, id, payslip, tax, statement, letter, manual, screenshot or photo"),
            "sensitive": arr(en("Why the file looks sensitive", &["id", "iban", "card"])),
            "similarity": json!({ "type": "number", "description": "find_similar only: how alike, 0 to 1 (1 for an exact copy)" }),
            "copy": b("find_similar only: an exact copy (the same content)"),
        }),
        &["id", "name", "kind", "folder"],
    )
}

fn folder_arg() -> Value {
    i("The folder's id. Omit for My Drive (the top).")
}
fn shared_arg() -> Value {
    s("A key from list_shared (or \"family\"): read inside what another person shared with this person. Then ids are those of that shared folder.")
}

struct Def {
    name: &'static str,
    kind: Kind,
    title: &'static str,
    description: &'static str,
    input: Value,
    output: Value,
}

fn defs() -> Vec<Def> {
    let items_out = |extra: Value, req: &[&str]| {
        let mut p = json!({ "items": arr(item()) });
        if let (Some(a), Some(b)) = (p.as_object_mut(), extra.as_object()) {
            for (k, v) in b {
                a.insert(k.clone(), v.clone());
            }
        }
        let mut r = vec!["items"];
        r.extend_from_slice(req);
        obj(p, &r)
    };
    vec![
        Def {
            name: "search",
            kind: Kind::Read,
            title: "Search the drive",
            description: "Find files and folders in this person's drive by name, by words inside documents (text, Markdown, PDF, Word, Excel, PowerPoint, OpenDocument, and the text read in pictures and scans) or by tag, and by meaning (\"the lease for the flat\", \"photo of the boiler label\") when the server's models are there; each result says how it matched. Combine with filters. An empty query lists by the filters alone (newest first). Never returns the Vault or other people's items. Use `trashed` to find what restore can bring back.",
            input: obj(
                json!({
                    "query": s("Words to look for in names and inside documents. Empty for no text filter."),
                    "limit": i("At most this many results (default 20, up to 100)"),
                    "kind": s("Only this kind: folder, image, video, audio, pdf, doc, sheet, slides, text, code, archive or other"),
                    "tag": s("Only items carrying this tag"),
                    "folder": i("Only inside this folder (and its subfolders)"),
                    "modified_after": s("Only changed at or after this moment: RFC 3339 (2026-12-01 or 2026-12-01T09:00:00Z)"),
                    "modified_before": s("Only changed before this moment, RFC 3339"),
                    "min_size": i("Only at least this many bytes"),
                    "starred": b("Only starred items"),
                    "trashed": b("Search the trash instead of the drive"),
                    "sort": en("Order: modified (default, newest first), name or size (largest first)", &["modified", "name", "size"]),
                    "meaning": b("Also search by meaning (default true when the server's models are there); false for words only"),
                    "document_type": en("Only this kind of document", &["invoice", "receipt", "contract", "id", "payslip", "tax", "statement", "letter", "manual", "screenshot", "photo"]),
                    "sensitive": b("Only files that look sensitive (an identity document, a card or bank account number)"),
                }),
                &[],
            ),
            output: items_out(json!({ "total": i("How many matched (before the limit)"), "truncated": b("There are more than `limit`") }), &["total"]),
        },
        Def {
            name: "list_folder",
            kind: Kind::Read,
            title: "List a folder",
            description: "List what is in a folder: folders first, then files, one page at a time. Without an id it lists My Drive. Give `shared` to look inside something another person shared with this person. The Vault is never listed.",
            input: obj(
                json!({
                    "id": folder_arg(),
                    "shared": shared_arg(),
                    "sort": en("name (default), modified or size", &["name", "modified", "size"]),
                    "descending": b("Reverse the order"),
                    "limit": i("Page size (default 100, up to 500)"),
                    "cursor": s("The next_cursor of the previous page"),
                }),
                &[],
            ),
            output: items_out(
                json!({
                    "folder": item(),
                    "path": s("Where the folder is, like /Documents/Taxes"),
                    "total": i("Items in the folder"),
                    "next_cursor": s("Pass it back as cursor for the next page; absent on the last"),
                    "role": s("For a shared folder: viewer or editor"),
                }),
                &["folder", "path", "total"],
            ),
        },
        Def {
            name: "get_info",
            kind: Kind::Read,
            title: "Describe an item",
            description: "Everything about one file or folder: where it is, size, tags, what is inside (for a folder), earlier versions, comments, who it is shared with, the latest activity (with the agent that did it) and, for a file, a short-lived download link (about 5 minutes, only works on the home network) for binaries read_text cannot show.",
            input: obj(json!({ "id": i("The item's id"), "shared": shared_arg() }), &["id"]),
            output: obj(
                json!({
                    "item": item(),
                    "path": s("Its folder, like /Documents/Taxes"),
                    "contents": obj(json!({ "files": i("Files inside, all levels"), "folders": i("Folders inside"), "bytes": i("Their total size") }), &[]),
                    "versions": i("Earlier versions kept"),
                    "comments": arr(obj(json!({ "id": i("Id"), "author": s("Who, with the agent when one wrote it"), "body": s("Text"), "created": s("RFC 3339") }), &["id", "body"])),
                    "shared_with": arr(obj(json!({ "who": s("A person or Family"), "role": s("viewer or editor") }), &["who", "role"])),
                    "activity": arr(obj(json!({ "at": s("RFC 3339"), "who": s("Alice, through Claude Code"), "what": s("upload, folder, rename, move, trash, restore, version, share, unshare, link"), "detail": s("The new name, whom it was shared with…") }), &["at", "who", "what"])),
                    "download_url": s("A link that downloads the file, valid for about 5 minutes (files only)"),
                    "role": s("For a shared item: viewer or editor"),
                }),
                &["item", "path"],
            ),
        },
        Def {
            name: "read_text",
            kind: Kind::Read,
            title: "Read a file's text",
            description: "Read the text of a text, Markdown or code file, or the words of a Word, Excel, PowerPoint or OpenDocument file. Returns up to 256 KB per call: for a longer file pass `offset` (bytes) from the previous next_offset. Other files (images, video, archives, PDFs) have no text here: use get_info's download_url.",
            input: obj(
                json!({
                    "id": i("The file's id"),
                    "shared": shared_arg(),
                    "offset": i("Byte to start at (default 0)"),
                    "length": i("Bytes to read (default and most: 262144)"),
                }),
                &["id"],
            ),
            output: obj(
                json!({
                    "text": s("The text"),
                    "offset": i("Where this text starts, in bytes"),
                    "bytes": i("How many bytes this call returned"),
                    "size": i("The file's size in bytes"),
                    "next_offset": i("Pass it as offset to continue; absent at the end"),
                    "source": en("file for text files, document for an Office file's words", &["file", "document"]),
                    "version": s("The file's version, for write_text's if_version"),
                }),
                &["text", "offset", "bytes", "size", "version"],
            ),
        },
        Def {
            name: "write_text",
            kind: Kind::Destructive,
            title: "Write a text file",
            description: "Replace the text of an existing text, Markdown or code file (give its id; at most 5 MB, UTF-8), or create a text file (give parent and name). What the file had is kept as a version, so it can be undone with restore_version. Pass if_version (from read_text or get_info) to refuse when someone changed the file since you read it.",
            input: obj(
                json!({
                    "id": i("An existing file to replace"),
                    "parent": i("Or the folder to create the file in (omit for My Drive)"),
                    "name": s("The new file's name, with its extension (used with parent)"),
                    "text": s("The whole new text"),
                    "if_version": s("Refuse with a conflict unless the file still has this version"),
                }),
                &["text"],
            ),
            output: obj(json!({ "item": item(), "created": b("A new file was made"), "replaced_version": i("The kept version's id, when an old text was replaced") }), &["item", "created"]),
        },
        Def {
            name: "upload",
            kind: Kind::Write,
            title: "Upload a file",
            description: "Put a new file in a folder from text or base64 (up to 25 MB). If the name is taken it becomes \"name (2)\", or with conflict=replace the old file is replaced and kept as a version. For a plain text file write_text is simpler.",
            input: obj(
                json!({
                    "parent": folder_arg(),
                    "name": s("The file's name, with its extension"),
                    "text": s("The content as text (UTF-8). Use this or base64."),
                    "base64": s("The content, base64 encoded. Use this or text."),
                    "conflict": en("keep (default: take another name) or replace", &["keep", "replace"]),
                }),
                &["name"],
            ),
            output: obj(json!({ "item": item() }), &["item"]),
        },
        Def {
            name: "create_folder",
            kind: Kind::Write,
            title: "Create a folder",
            description: "Make a folder inside another (or at the top of My Drive). With keep=true a taken name becomes \"name (2)\" instead of an error.",
            input: obj(json!({ "parent": folder_arg(), "name": s("The folder's name"), "keep": b("Take another name if this one is used") }), &["name"]),
            output: obj(json!({ "item": item() }), &["item"]),
        },
        Def {
            name: "rename",
            kind: Kind::Idempotent,
            title: "Rename an item",
            description: "Rename a file or folder (its id, place and content stay). Fails when the name is taken in that folder.",
            input: obj(json!({ "id": i("The item's id"), "name": s("The new name") }), &["id", "name"]),
            output: obj(json!({ "item": item() }), &["item"]),
        },
        Def {
            name: "move",
            kind: Kind::Idempotent,
            title: "Move items",
            description: "Move files and folders into another folder (up to 500). A name already used there becomes \"name (2)\". Folders keep their contents.",
            input: obj(json!({ "ids": ids("The items to move"), "to": i("The destination folder's id") }), &["ids", "to"]),
            output: items_out(json!({}), &[]),
        },
        Def {
            name: "copy",
            kind: Kind::Write,
            title: "Copy items",
            description: "Copy files and folders into another folder (up to 500); the copies get their own ids. Cheap on disk until they differ.",
            input: obj(json!({ "ids": ids("The items to copy"), "to": i("The destination folder's id") }), &["ids", "to"]),
            output: items_out(json!({}), &[]),
        },
        Def {
            name: "trash",
            kind: Kind::Destructive,
            title: "Move to the trash",
            description: "Move files and folders to the trash (up to 500). Nothing is deleted for good: restore brings them back, and the trash empties itself after its retention period. Folders go with everything in them.",
            input: obj(json!({ "ids": ids("The items to trash") }), &["ids"]),
            output: obj(json!({ "trashed": arr(i("An id")) }), &["trashed"]),
        },
        Def {
            name: "restore",
            kind: Kind::Idempotent,
            title: "Restore from the trash",
            description: "Put trashed items back where they were (or in My Drive when that folder is gone). Find them with search trashed=true.",
            input: obj(json!({ "ids": ids("The trashed items' ids") }), &["ids"]),
            output: items_out(json!({}), &[]),
        },
        Def {
            name: "star",
            kind: Kind::Idempotent,
            title: "Star or unstar",
            description: "Star or unstar files and folders (up to 500).",
            input: obj(json!({ "ids": ids("The items"), "starred": b("true to star (default), false to unstar") }), &["ids"]),
            output: items_out(json!({}), &[]),
        },
        Def {
            name: "tag",
            kind: Kind::Idempotent,
            title: "Tag an item",
            description: "Change an item's tags (words like \"taxes\"; at most 20 per item, 40 characters each, case-insensitive). mode set (default) replaces them all, add keeps the others, remove takes these away.",
            input: obj(json!({ "id": i("The item's id"), "tags": arr(s("A tag")), "mode": en("set, add or remove", &["set", "add", "remove"]) }), &["id", "tags"]),
            output: obj(json!({ "item": item() }), &["item"]),
        },
        Def {
            name: "list_versions",
            kind: Kind::Read,
            title: "List earlier versions",
            description: "The earlier versions of a file (newest first), kept when its content was replaced or edited: when, how big, who replaced it, and through which agent. Kept 30 days unless marked forever.",
            input: obj(json!({ "id": i("The file's id") }), &["id"]),
            output: obj(
                json!({ "versions": arr(obj(json!({ "id": i("Pass to restore_version"), "size": i("Bytes"), "modified": s("When that content last changed, RFC 3339"), "replaced": s("When it was replaced, RFC 3339"), "by": s("The person who replaced it"), "via": s("The coding agent they used"), "keep": b("Kept forever") }), &["id", "size", "replaced"])) }),
                &["versions"],
            ),
        },
        Def {
            name: "restore_version",
            kind: Kind::Destructive,
            title: "Restore a version",
            description: "Put an earlier version back as the file's content. What the file has now is kept as a version first, so nothing is lost.",
            input: obj(json!({ "id": i("The file's id"), "version": i("The version's id, from list_versions") }), &["id", "version"]),
            output: obj(json!({ "item": item() }), &["item"]),
        },
        Def {
            name: "comment",
            kind: Kind::Write,
            title: "Comment on an item",
            description: "Add a comment (up to 4,000 characters) to a file or folder. It shows as written by the person, through this agent.",
            input: obj(json!({ "id": i("The item's id"), "text": s("The comment") }), &["id", "text"]),
            output: obj(json!({ "comment": obj(json!({ "id": i("Id"), "author": s("Who"), "body": s("Text"), "created": s("RFC 3339") }), &["id", "body"]) }), &["comment"]),
        },
        Def {
            name: "share",
            kind: Kind::Idempotent,
            title: "Share with a person",
            description: "Share a file or folder with a person (their username or id) or with the family, as viewer or editor; role none takes the share away. Needs the person's role to include sharing. The Vault and My Drive itself can't be shared. See what exists with get_info (shared_with).",
            input: obj(
                json!({ "id": i("The item's id"), "with": s("A person's username or id, or \"family\""), "role": en("viewer, editor, or none to stop sharing", &["viewer", "editor", "none"]) }),
                &["id", "with", "role"],
            ),
            output: obj(json!({ "shared_with": arr(obj(json!({ "who": s("A person or Family"), "role": s("viewer or editor") }), &["who", "role"])) }), &["shared_with"]),
        },
        Def {
            name: "create_link",
            kind: Kind::Write,
            title: "Create a link",
            description: "Make a link anyone on the home network or tailnet can open to view a file or folder (or, with kind=request, to drop files into a folder). The address is shown once, here. Optional expiry, password and downloads off. Needs the person's role to include links.",
            input: obj(
                json!({
                    "id": i("The item's id"),
                    "kind": en("view (default) or request (a folder others upload into)", &["view", "request"]),
                    "expires": s("When it stops working, RFC 3339"),
                    "password": s("A password for it (4 or more characters)"),
                    "downloads": b("false: previews only, no downloads"),
                }),
                &["id"],
            ),
            output: obj(json!({ "url": s("The link's address, shown only now"), "id": s("The link's id"), "kind": s("view or request"), "expires": s("RFC 3339, when set"), "password": b("A password is set") }), &["url", "id", "kind"]),
        },
        Def {
            name: "list_shared",
            kind: Kind::Read,
            title: "What others shared",
            description: "What other people shared with this person (each with its role, viewer or editor, and the owner), plus the family space when they are in the family. Use a key as `shared` in list_folder, get_info and read_text to look inside. Other people's own files are never listed.",
            input: obj(json!({}), &[]),
            output: obj(
                json!({
                    "shares": arr(obj(json!({ "key": s("Pass as `shared`"), "role": s("viewer or editor"), "owner": s("Whose it is"), "via_family": b("Shared with the family"), "item": item() }), &["key", "role", "item"])),
                    "family": b("The family space is available (key \"family\")"),
                }),
                &["shares", "family"],
            ),
        },
        Def {
            name: "organize_folder",
            kind: Kind::Write,
            title: "Tidy a folder",
            description: "Sort the loose files of a folder into subfolders by kind (Images, Videos, Audio, Documents, Code, Archives, Other); folders already there are reused and nothing is deleted. Two steps: call it first to get the plan (nothing changes), show the plan to the person, then call again with apply=true and confirm=true to do it. `exclude` leaves some files where they are.",
            input: obj(
                json!({
                    "id": folder_arg(),
                    "apply": b("Do the plan (default false: only suggest)"),
                    "confirm": b("Must be true with apply: the person agreed to the plan"),
                    "exclude": ids("Files to leave where they are"),
                }),
                &[],
            ),
            output: obj(
                json!({
                    "folder": item(),
                    "applied": b("The files were moved"),
                    "plan": arr(obj(json!({ "to": s("The subfolder"), "will_create": b("It doesn't exist yet"), "files": arr(obj(json!({ "id": i("Id"), "name": s("Name") }), &["id", "name"])) }), &["to", "files"])),
                    "moved": i("How many files were moved (when applied)"),
                }),
                &["folder", "applied", "plan"],
            ),
        },
        Def {
            name: "summarize_folder",
            kind: Kind::Read,
            title: "Facts about a folder",
            description: "Structured facts about a folder and everything in it, for you to summarize: counts and size by kind, the biggest and the most recently changed files, the top-level contents, tags in use and how much changed lately. Without an id it covers My Drive (the Vault left out).",
            input: obj(json!({ "id": folder_arg() }), &[]),
            output: obj(
                json!({
                    "folder": item(),
                    "path": s("Where it is"),
                    "totals": obj(json!({ "files": i("Files"), "folders": i("Folders"), "bytes": i("Total size") }), &["files", "folders", "bytes"]),
                    "by_kind": arr(obj(json!({ "kind": s("Kind"), "files": i("How many"), "bytes": i("Their size") }), &["kind", "files", "bytes"])),
                    "largest": arr(item()),
                    "recently_changed": arr(item()),
                    "top_level": arr(item()),
                    "tags": arr(obj(json!({ "tag": s("Tag"), "count": i("Items") }), &["tag", "count"])),
                    "changed_last_7_days": i("Files changed in the last 7 days"),
                    "oldest_change": s("The oldest file change in it, RFC 3339"),
                }),
                &["folder", "totals", "by_kind"],
            ),
        },
        Def {
            name: "find_large_files",
            kind: Kind::Read,
            title: "Find the biggest files",
            description: "The largest files in a folder and below (My Drive by default, the Vault left out), biggest first, with the space they take: where to look when the drive is full.",
            input: obj(json!({ "id": folder_arg(), "min_size": i("Only files of at least this many bytes (default 10 MB)"), "limit": i("How many (default 20, up to 100)") }), &[]),
            output: items_out(json!({ "total_bytes": i("The size of the files listed") }), &["total_bytes"]),
        },
        Def {
            name: "find_similar",
            kind: Kind::Read,
            title: "Find similar files",
            description: "Files like this one: exact copies first (the same content anywhere in the drive), then pictures and documents nearest in meaning. Needs the server's models for anything but exact copies. The Vault is never searched.",
            input: obj(json!({ "id": i("The file's id"), "limit": i("How many (default 10, up to 50)") }), &["id"]),
            output: items_out(json!({}), &[]),
        },
        Def {
            name: "document_types",
            kind: Kind::Read,
            title: "Documents by type",
            description: "What kinds of documents this person has (invoice, receipt, contract, id, payslip, tax, statement, letter, manual, screenshot, photo) and how many of each; with `type`, the files of that type, newest first. Types come from rules on the name and the words inside, on the server.",
            input: obj(
                json!({
                    "type": en("List the files of this type instead of the counts", &["invoice", "receipt", "contract", "id", "payslip", "tax", "statement", "letter", "manual", "screenshot", "photo"]),
                    "limit": i("At most this many files (default 50, up to 200)"),
                }),
                &[],
            ),
            output: items_out(json!({ "types": arr(obj(json!({ "type": s("The type"), "count": i("Files of it") }), &["type", "count"])) }), &["types"]),
        },
        Def {
            name: "ask",
            kind: Kind::Read,
            title: "Ask the files",
            description: "Answer a question from this person's own files with the server's local language model (\"when does my lease end?\"), citing the files used as [n]. Only when the server has a GPU with its model: otherwise it is refused with \"needs a GPU\" (use search and read_text instead). Never reads the Vault or a file that looks sensitive, and nothing leaves the server.",
            input: obj(json!({ "question": s("The question, 1 to 1,000 characters") }), &["question"]),
            output: obj(
                json!({
                    "answer": s("The answer, citing sources as [n]"),
                    "sources": arr(obj(json!({ "n": i("Its number in the answer"), "id": i("The file's id"), "name": s("Its name"), "folder_name": s("Its folder"), "passage": s("The start of the passage used") }), &["n", "id", "name"])),
                }),
                &["answer", "sources"],
            ),
        },
    ]
}

pub fn kind_of(name: &str) -> Option<Kind> {
    defs().into_iter().find(|d| d.name == name).map(|d| d.kind)
}

fn schema(v: Value) -> Arc<JsonObject> {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

pub fn tools() -> Vec<Tool> {
    defs()
        .into_iter()
        .map(|d| {
            let (ro, destructive, idem) = match d.kind {
                Kind::Read => (true, false, true),
                Kind::Idempotent => (false, false, true),
                Kind::Write => (false, false, false),
                Kind::Destructive => (false, true, true),
            };
            let mut t = Tool::new(d.name, d.description, schema(d.input));
            t.title = Some(d.title.to_string());
            t.output_schema = Some(schema(d.output));
            let mut a = ToolAnnotations::new().read_only(ro).idempotent(idem).open_world(false);
            if !ro {
                a = a.destructive(destructive);
            }
            t.annotations = Some(a);
            t
        })
        .collect()
}

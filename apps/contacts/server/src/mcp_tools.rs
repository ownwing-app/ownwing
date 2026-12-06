//! The tools, resources and prompts of Contacts' MCP server (tools/agent/design/mcp.md § 4): the catalogue
//! (`packages/contracts/mcp/contacts.json` snapshots it) and what each one does, always through the JSON API's
//! own operations (`api.rs` `*_op`).
use std::sync::Arc;

use rmcp::model::*;
use serde_json::{Map, Value, json};

use crate::api::{self, App};
use crate::mcp::{Caller, F, Fail, MAX_TEXT};
use crate::model;
use crate::store::Who;
use crate::vcard;

// ---------------------------------------------------------------------------------- schemas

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

fn text(what: &str) -> Value {
    json!({"type": "string", "description": what})
}

fn limit() -> Value {
    json!({"type": "integer", "minimum": 1, "maximum": 100, "description": "At most this many (default 20)"})
}

fn labelled() -> Value {
    json!({"type": "array", "items": {"type": "object", "properties": {"label": {"type": "string", "description": "mobile, home, work, other, or any text"}, "value": {"type": "string"}}, "required": ["value"]}})
}

fn contact_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string", "description": "The contact's id: <owner>/<book>/<name>"},
        "uid": {"type": "string"},
        "book": {"type": "string", "description": "The address book's id: <owner>/<book>"},
        "displayName": {"type": "string"},
        "kind": {"type": "string", "enum": ["person", "company"]},
        "name": {"type": "object", "properties": {"prefix": {"type": "string"}, "given": {"type": "string"}, "middle": {"type": "string"}, "family": {"type": "string"}, "suffix": {"type": "string"}, "nickname": {"type": "string"}}},
        "company": {"type": "string"}, "department": {"type": "string"}, "title": {"type": "string"},
        "phones": labelled(), "emails": labelled(), "urls": labelled(), "social": labelled(),
        "addresses": {"type": "array", "items": {"type": "object", "properties": {"label": {"type": "string"}, "street": {"type": "string"}, "city": {"type": "string"}, "region": {"type": "string"}, "postalCode": {"type": "string"}, "country": {"type": "string"}}}},
        "birthday": {"type": ["string", "null"], "description": "YYYY-MM-DD, or --MM-DD without a year"},
        "dates": {"type": "array", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}}},
        "relations": {"type": "array", "items": {"type": "object", "properties": {"label": {"type": "string"}, "name": {"type": "string"}}}},
        "notes": {"type": "string"},
        "groups": {"type": "array", "items": {"type": "string"}},
        "favorite": {"type": "boolean"},
        "hasPhoto": {"type": "boolean"},
        "role": {"type": "string", "enum": ["owner", "editor", "viewer"], "description": "What this person may do with the book"},
        "readonly": {"type": "boolean"},
        "etag": {"type": "string", "description": "Pass as `etag` to update_contact to refuse a change made meanwhile"},
        "updated": {"type": ["integer", "null"], "description": "Milliseconds since 1970"},
        "updatedBy": {"type": "string", "description": "When the last change was an agent's: \"Alice, through Claude Code\""},
        "uri": {"type": "string", "description": "The contact as a resource"}
    }, "required": ["id", "displayName", "book"]})
}

fn summary_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string"}, "displayName": {"type": "string"}, "company": {"type": "string"},
        "email": {"type": "string"}, "phone": {"type": "string"}, "uri": {"type": "string"}
    }, "required": ["id", "displayName"]})
}

fn search_schema() -> Value {
    json!({"type": "object", "properties": {"app": {"type": "string"}, "items": {"type": "array", "items": {"type": "object", "properties": {
        "id": {"type": "string"}, "title": {"type": "string"}, "subtitle": {"type": "string"}, "kind": {"type": "string"}, "url": {"type": "string"}
    }, "required": ["id", "title", "kind"]}}}, "required": ["items"]})
}

fn contact_fields() -> Value {
    json!({
        "name": {"type": "object", "description": "Only the parts you give change", "properties": {"prefix": {"type": "string"}, "given": {"type": "string"}, "middle": {"type": "string"}, "family": {"type": "string"}, "suffix": {"type": "string"}, "nickname": {"type": "string"}}},
        "kind": {"type": "string", "enum": ["person", "company"]},
        "company": text("Company"),
        "department": text("Department"),
        "title": text("Job title"),
        "phones": {"type": "array", "description": "Replaces the phone numbers", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}, "required": ["value"]}},
        "emails": {"type": "array", "description": "Replaces the e-mail addresses", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}, "required": ["value"]}},
        "addresses": {"type": "array", "description": "Replaces the addresses", "items": {"type": "object", "properties": {"label": {"type": "string"}, "street": {"type": "string"}, "city": {"type": "string"}, "region": {"type": "string"}, "postalCode": {"type": "string"}, "country": {"type": "string"}}}},
        "urls": {"type": "array", "description": "Replaces the links", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}, "required": ["value"]}},
        "social": {"type": "array", "description": "Replaces the social and messaging profiles", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}, "required": ["value"]}},
        "birthday": {"type": ["string", "null"], "description": "YYYY-MM-DD, or --MM-DD without a year; null clears it"},
        "dates": {"type": "array", "description": "Other dates (anniversary…): replaces them", "items": {"type": "object", "properties": {"label": {"type": "string"}, "value": {"type": "string"}}, "required": ["value"]}},
        "relations": {"type": "array", "description": "Related people: replaces them", "items": {"type": "object", "properties": {"label": {"type": "string"}, "name": {"type": "string"}}, "required": ["name"]}},
        "notes": text("Notes"),
        "groups": {"type": "array", "items": {"type": "string"}, "description": "The groups it belongs to: replaces them"},
        "favorite": {"type": "boolean"}
    })
}

fn with(mut base: Value, more: Value) -> Value {
    if let (Some(b), Some(m)) = (base.as_object_mut(), more.as_object()) {
        for (k, v) in m {
            b.insert(k.clone(), v.clone());
        }
    }
    base
}

// ---------------------------------------------------------------------------------- the catalogue

pub struct Spec {
    pub name: &'static str,
    title: &'static str,
    description: &'static str,
    input: Value,
    output: Value,
    /// read-only; every other tool needs a token with `access` write
    pub read: bool,
    destructive: bool,
    idempotent: bool,
}

fn spec(name: &'static str, title: &'static str, description: &'static str, input: Value, output: Value, read: bool, destructive: bool, idempotent: bool) -> Spec {
    Spec { name, title, description, input, output, read, destructive, idempotent }
}

pub fn specs() -> Vec<Spec> {
    let c = contact_schema();
    let one = json!({"type": "object", "properties": {"contact": c.clone()}, "required": ["contact"]});
    let ids = |what: &str| json!({"type": "array", "items": {"type": "string"}, "description": what});
    vec![
        spec(
            "search",
            "Search contacts",
            "Find contacts by the words in their name, company, e-mail, address or notes, or by the digits of a phone number (two letters at least), across every address book the person sees. Returns summaries: read one with get_contact.",
            object(json!({"query": text("Words or digits to look for"), "limit": limit()}), &["query"]),
            search_schema(),
            true, false, true,
        ),
        spec(
            "get_contact",
            "Read a contact",
            "One contact with everything it holds: names, company, phones, e-mails, addresses, links, birthday and other dates, relations, notes, groups, whether it has a photo, the person's role in its book and who changed it last. Photos are not returned.",
            object(json!({"id": text("The contact's id (<owner>/<book>/<name>), from search")}), &["id"]),
            one.clone(),
            true, false, true,
        ),
        spec(
            "create_contact",
            "Create a contact",
            "Add a contact to an address book (default: the person's own first book; `book` is an id <owner>/<book>, the family's too). Give at least a `name` or a `company`. Returns the new contact; it is not checked against existing ones, so search first when it might be there already.",
            object(with(contact_fields(), json!({"book": text("The address book's id (<owner>/<book>); default the person's own Contacts book")})), &[]),
            one.clone(),
            false, false, false,
        ),
        spec(
            "update_contact",
            "Change a contact",
            "Change fields of a contact; what you leave out stays, lists you give (phones, emails, groups…) replace the old ones, and `name` changes only the parts given. `book` moves it to another book the person may edit. Pass the `etag` you read to refuse the change if someone edited it meanwhile (conflict). Returns the contact.",
            object(with(contact_fields(), json!({"id": text("The contact's id (<owner>/<book>/<name>)"), "book": text("Move it to this book (<owner>/<book>)"), "etag": text("The etag you read")})), &["id"]),
            one.clone(),
            false, false, true,
        ),
        spec(
            "delete_contact",
            "Delete a contact",
            "Delete a contact for good (its .vcf file: there is no trash). Only in books the person may edit.",
            object(json!({"id": text("The contact's id (<owner>/<book>/<name>)")}), &["id"]),
            json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"]}),
            false, true, true,
        ),
        spec(
            "list_groups",
            "List groups",
            "The groups (labels such as Family or Work) the person's contacts carry, each with how many contacts are in it. A group is only a label on contacts: it exists while one has it.",
            object(json!({}), &[]),
            json!({"type": "object", "properties": {"groups": {"type": "array", "items": {"type": "object", "properties": {"name": {"type": "string"}, "count": {"type": "integer"}, "uri": {"type": "string"}}, "required": ["name", "count"]}}}, "required": ["groups"]}),
            true, false, true,
        ),
        spec(
            "add_to_group",
            "Put contacts in a group",
            "Add contacts to a group (made by naming it), or with `remove` true take them out of it. Only contacts in books the person may edit change; the answer says how many did.",
            object(json!({"group": text("The group's name"), "ids": ids("The contacts' ids (<owner>/<book>/<name>)"), "remove": {"type": "boolean", "description": "true: take them out of the group instead"}}), &["group", "ids"]),
            json!({"type": "object", "properties": {"group": {"type": "string"}, "changed": {"type": "integer"}}, "required": ["group", "changed"]}),
            false, false, true,
        ),
        spec(
            "find_duplicates",
            "Find duplicate contacts",
            "Groups of contacts that look like one person: the same first and last name, an e-mail address or a phone number. It only reads: merge a group with merge_duplicates once the person agrees.",
            object(json!({}), &[]),
            json!({"type": "object", "properties": {"groups": {"type": "array", "items": {"type": "object", "properties": {"reason": {"type": "string", "enum": ["name", "email", "phone"]}, "contacts": {"type": "array", "items": summary_schema()}}, "required": ["reason", "contacts"]}}, "count": {"type": "integer"}}, "required": ["groups", "count"]}),
            true, false, true,
        ),
        spec(
            "merge_duplicates",
            "Merge contacts",
            "Merge two or more contacts into one: the kept one (`keep`, default the first) fills its empty fields from the others, joins their lists without repeats and keeps their notes and groups; the others are deleted for good. Needs write access to every one of them. Returns the merged contact.",
            object(json!({"ids": ids("The contacts to merge (<owner>/<book>/<name>), at least two"), "keep": text("Which of them stays (one of `ids`); default the first")}), &["ids"]),
            one.clone(),
            false, true, true,
        ),
        spec(
            "import_vcard",
            "Import vCards",
            "Read vCard text (one or several cards, versions 2.1, 3.0 or 4.0) into an address book (default: the person's own first book). A card whose UID is in the book already replaces it. Returns how many were new, replaced or skipped.",
            object(json!({"vcard": text("The vCard text"), "book": text("The address book's id (<owner>/<book>); default the person's own Contacts book")}), &["vcard"]),
            json!({"type": "object", "properties": {"imported": {"type": "integer"}, "merged": {"type": "integer"}, "skipped": {"type": "integer"}}, "required": ["imported", "merged", "skipped"]}),
            false, false, true,
        ),
        spec(
            "export_vcard",
            "Export vCards",
            "The contacts as vCard 3.0 text, photos left out: the ones in `ids`, or all of one `book`, or with neither every contact the person sees. Answers `too_large` past 256 KB: ask for fewer.",
            object(json!({"ids": ids("Only these contacts (<owner>/<book>/<name>)"), "book": text("Only this book (<owner>/<book>)")}), &[]),
            json!({"type": "object", "properties": {"count": {"type": "integer"}, "vcard": {"type": "string"}}, "required": ["count", "vcard"]}),
            true, false, true,
        ),
        spec(
            "birthdays_coming",
            "Birthdays coming up",
            "The birthdays of the person's contacts in the next `days` days (default 30), soonest first, with how many days away and the age they turn when the year is known. With `month` (1 to 12) instead: every birthday in that month, by day, whatever today is.",
            object(json!({"days": {"type": "integer", "minimum": 1, "maximum": 366, "description": "Look this many days ahead (default 30)"}, "month": {"type": "integer", "minimum": 1, "maximum": 12, "description": "Every birthday in this month instead"}, "limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "At most this many (default 50)"}}), &[]),
            json!({"type": "object", "properties": {"today": {"type": "string"}, "birthdays": {"type": "array", "items": {"type": "object", "properties": {
                "contact": summary_schema(), "date": {"type": "string", "description": "YYYY-MM-DD, or --MM-DD without a year"}, "next": {"type": "string", "description": "The next time it falls, YYYY-MM-DD"}, "daysUntil": {"type": "integer"}, "turns": {"type": ["integer", "null"]}
            }, "required": ["contact", "date", "next", "daysUntil"]}}, "count": {"type": "integer"}}, "required": ["birthdays", "count"]}),
            true, false, true,
        ),
    ]
}

/// The tools, as the server lists them (and as `packages/contracts/mcp/contacts.json` snapshots them).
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
        ResourceTemplate::new("ownwing://contacts/contact/{id}", "A contact").with_description("One contact as JSON (id <owner>/<book>/<name>, percent-encoded).").with_mime_type("application/json"),
        ResourceTemplate::new("ownwing://contacts/group/{name}", "A group").with_description("A group and the contacts in it, as JSON (the group's name, percent-encoded).").with_mime_type("application/json"),
    ]
}

pub fn prompts() -> Vec<Prompt> {
    vec![Prompt::new("birthdays_this_month", Some("Who has a birthday this month: list them by day and suggest what to do."), Some(vec![PromptArgument::new("month").with_description("The month (1 to 12); default this month").with_required(false)])).with_title("Who has a birthday this month")]
}

pub fn prompt(name: &str, arg: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    Some(match name {
        "birthdays_this_month" => format!(
            "Who has a birthday {}? Use birthdays_coming{}: list them by day with the age they turn, and say who is closest. Offer to add a reminder or an event for the ones I want; don't change anything until I agree.",
            arg("month").map(|m| format!("in month {m}")).unwrap_or_else(|| "this month".into()),
            arg("month").and_then(|m| m.parse::<u32>().ok()).map(|m| format!(" with month {m}")).unwrap_or_else(|| " with the month of today's date (its `today`, or days 31 and keep those that fall this month)".into()),
        ),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------- arguments

fn arg_str<'v>(a: &'v Map<String, Value>, k: &str) -> F<&'v str> {
    match a.get(k) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s),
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

fn opt_bool(a: &Map<String, Value>, k: &str) -> F<Option<bool>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => Err(Fail::bad(format!("`{k}` must be true or false."))),
    }
}

fn opt_strings(a: &Map<String, Value>, k: &str) -> F<Vec<String>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(v)) => v.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| Fail::bad(format!("`{k}` must be a list of strings.")))).collect(),
        _ => Err(Fail::bad(format!("`{k}` must be a list of strings."))),
    }
}

/// `<owner>/<book>/<name>`.
fn split3(id: &str) -> F<(String, String, String)> {
    let mut p = id.split('/');
    match (p.next(), p.next(), p.next(), p.next()) {
        (Some(o), Some(s), Some(n), None) if !o.is_empty() && !s.is_empty() && !n.is_empty() => Ok((o.into(), s.into(), n.into())),
        _ => Err(Fail::bad(format!("`{id}` is not a contact id: they look like owner/book/name (from search)."))),
    }
}

/// `<owner>/<book>`.
fn split2(id: &str) -> F<(String, String)> {
    id.split_once('/').filter(|(o, s)| !o.is_empty() && !s.is_empty() && !s.contains('/')).map(|(o, s)| (o.to_string(), s.to_string())).ok_or_else(|| Fail::bad(format!("`{id}` is not an address book id: they look like owner/book.")))
}

/// The arguments as the JSON API's body: everything but `drop`.
fn body_of(a: &Map<String, Value>, drop: &[&str]) -> Value {
    Value::Object(a.iter().filter(|(k, _)| !drop.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

pub fn groups_of_json(json: &str) -> Vec<String> {
    serde_json::from_str::<Value>(json).map(|v| api::groups_of(&v)).unwrap_or_default()
}

// ---------------------------------------------------------------------------------- the tools

pub struct Tools<'a> {
    pub app: &'a Arc<App>,
    pub who: &'a Caller,
}

impl Tools<'_> {
    pub fn run(&self, name: &str, a: &Map<String, Value>) -> F<Value> {
        match name {
            "search" => self.search(a),
            "get_contact" => self.get_contact(a),
            "create_contact" => self.create_contact(a),
            "update_contact" => self.update_contact(a),
            "delete_contact" => self.delete_contact(a),
            "list_groups" => self.list_groups(),
            "add_to_group" => self.add_to_group(a),
            "find_duplicates" => self.find_duplicates(),
            "merge_duplicates" => self.merge(a),
            "import_vcard" => self.import(a),
            "export_vcard" => self.export(a),
            "birthdays_coming" => self.birthdays(a),
            _ => Err(Fail::new("not_found", format!("There is no tool {name}."))),
        }
    }

    fn w(&self) -> &Who {
        &self.who.who
    }

    /// The `updatedBy` of a contact's file, and the resource address, added to its JSON.
    fn decorate(&self, mut v: Value) -> Value {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        if let Ok((o, s, n)) = split3(&id) {
            if let Ok(Some((data, _))) = self.app.store.read(&o, &s, &n)
                && let Ok(card) = vcard::parse(&String::from_utf8_lossy(&data))
                && let Some(by) = model::actor_of(&card)
            {
                v["updatedBy"] = json!(by);
            }
            v["uri"] = json!(ownwing::agent::resource_uri("contacts", "contact", &id));
        }
        v
    }

    /// A contact in a list: who it is and one way to reach them.
    fn summary(&self, v: &Value) -> Value {
        let id = v["id"].as_str().unwrap_or_default();
        json!({
            "id": id, "displayName": v["displayName"], "company": v["company"].as_str().unwrap_or(""),
            "email": v["emails"][0]["value"].as_str().unwrap_or(""), "phone": v["phones"][0]["value"].as_str().unwrap_or(""),
            "uri": ownwing::agent::resource_uri("contacts", "contact", id),
        })
    }

    /// The person's own first book unless `book` says another.
    fn book(&self, a: &Map<String, Value>) -> F<String> {
        Ok(match opt_str(a, "book")? {
            Some(b) => b.to_string(),
            None => format!("{}/contacts", self.w().username),
        })
    }

    fn search(&self, a: &Map<String, Value>) -> F<Value> {
        let q = arg_str(a, "query")?;
        let n = opt_u64(a, "limit")?.unwrap_or(20) as usize;
        Ok(api::search_op(self.app, self.w(), q, n)?)
    }

    fn get_contact(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let l = api::load(self.app, self.w(), &o, &s, &n)?;
        Ok(json!({ "contact": self.decorate(api::shape_loaded(self.app, self.w(), &l, &n)) }))
    }

    fn create_contact(&self, a: &Map<String, Value>) -> F<Value> {
        let has = |k: &str| a.get(k).is_some_and(|v| !v.is_null() && v.as_str().is_none_or(|s| !s.trim().is_empty()));
        if !has("name") && !has("company") {
            return Err(Fail::bad("Give at least a `name` or a `company`."));
        }
        let mut b = body_of(a, &[]);
        b["book"] = json!(self.book(a)?);
        let c = api::new_contact_op(self.app, self.w(), &b, Some(&self.who.actor()))?;
        Ok(json!({ "contact": self.decorate(c) }))
    }

    fn update_contact(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let b = body_of(a, &["id"]);
        let c = api::change_contact_op(self.app, self.w(), &o, &s, &n, &b, Some(&self.who.actor()))?;
        Ok(json!({ "contact": self.decorate(c) }))
    }

    fn delete_contact(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        api::delete_contact_op(self.app, self.w(), &o, &s, &n)?;
        Ok(json!({ "ok": true }))
    }

    fn list_groups(&self) -> F<Value> {
        let mut v = api::groups_op(self.app, self.w())?;
        if let Some(gs) = v["groups"].as_array_mut() {
            for g in gs {
                g["uri"] = json!(ownwing::agent::resource_uri("contacts", "group", g["name"].as_str().unwrap_or("")));
            }
        }
        Ok(v)
    }

    fn add_to_group(&self, a: &Map<String, Value>) -> F<Value> {
        let name = arg_str(a, "group")?.trim().to_string();
        let ids = opt_strings(a, "ids")?;
        if ids.is_empty() {
            return Err(Fail::bad("`ids` is required: the contacts to put in the group."));
        }
        for i in &ids {
            split3(i)?;
        }
        let remove = opt_bool(a, "remove")?.unwrap_or(false);
        let actor = self.who.actor();
        let n = api::regroup(self.app, self.w(), Some(&actor), |c, row, v| {
            let id = format!("{}/{row}", c.id());
            if !ids.contains(&id) {
                return None;
            }
            let g = api::groups_of(v);
            match (remove, g.contains(&name)) {
                (false, false) => Some(g.into_iter().chain([name.clone()]).collect()),
                (true, true) => Some(g.into_iter().filter(|x| *x != name).collect()),
                _ => None,
            }
        })?;
        Ok(json!({ "group": name, "changed": n }))
    }

    fn find_duplicates(&self) -> F<Value> {
        let v = api::duplicates_op(self.app, self.w())?;
        let groups: Vec<Value> = v["groups"].as_array().into_iter().flatten().map(|g| json!({ "reason": g["reason"], "contacts": g["contacts"].as_array().into_iter().flatten().map(|c| self.summary(c)).collect::<Vec<_>>() })).collect();
        Ok(json!({ "count": groups.len(), "groups": groups }))
    }

    fn merge(&self, a: &Map<String, Value>) -> F<Value> {
        let ids = opt_strings(a, "ids")?;
        if ids.len() < 2 {
            return Err(Fail::bad("`ids` needs at least two contacts."));
        }
        for i in &ids {
            split3(i)?;
        }
        let c = api::merge_op(self.app, self.w(), &json!({ "ids": ids, "keep": opt_str(a, "keep")? }), Some(&self.who.actor()))?;
        Ok(json!({ "contact": self.decorate(c) }))
    }

    fn import(&self, a: &Map<String, Value>) -> F<Value> {
        let text = arg_str(a, "vcard")?;
        if !text.to_ascii_uppercase().contains("BEGIN:VCARD") {
            return Err(Fail::bad("`vcard` is not vCard text (no BEGIN:VCARD)."));
        }
        let book = self.book(a)?;
        let (o, s) = split2(&book)?;
        Ok(api::import_op(self.app, self.w(), &o, &s, "vcard", text, Some(&self.who.actor()))?)
    }

    fn export(&self, a: &Map<String, Value>) -> F<Value> {
        let ids = opt_strings(a, "ids")?;
        let mut items = Vec::new();
        if !ids.is_empty() {
            for id in &ids {
                let (o, s, n) = split3(id)?;
                let c = self.app.store.coll(self.w(), &o, &s)?;
                if self.app.store.row(&o, &s, &n)?.is_none() {
                    return Err(Fail::not_found());
                }
                items.push((c, n));
            }
        } else {
            let only = opt_str(a, "book")?;
            if let Some(b) = only {
                let (o, s) = split2(b)?;
                self.app.store.coll(self.w(), &o, &s)?;
            }
            let hidden = self.app.store.hidden(self.w())?;
            for c in self.app.store.colls(self.w())? {
                if only.is_some_and(|b| b != c.id()) || (only.is_none() && c.owner != self.w().username && hidden.contains(&c.id())) {
                    continue;
                }
                for r in self.app.store.rows(&c.owner, &c.slug)? {
                    items.push((c.clone(), r.name));
                }
            }
        }
        let mut out = String::new();
        for (c, n) in &items {
            if let Some((d, _)) = self.app.store.read(&c.owner, &c.slug, n)? {
                let mut card = vcard::parse(&String::from_utf8_lossy(&d)).unwrap_or_default();
                card.remove(&["PHOTO"]);
                out.push_str(&vcard::write(&card));
            }
        }
        Ok(json!({ "count": items.len(), "vcard": out }))
    }

    fn birthdays(&self, a: &Map<String, Value>) -> F<Value> {
        let month = opt_u64(a, "month")?;
        if month.is_some_and(|m| !(1..=12).contains(&m)) {
            return Err(Fail::bad("`month` must be 1 to 12."));
        }
        let days = opt_u64(a, "days")?.unwrap_or(30).clamp(1, 366) as i64;
        let n = opt_u64(a, "limit")?.unwrap_or(50).clamp(1, 200) as usize;
        let today = model::today();
        let mut found: Vec<(i64, Value)> = Vec::new();
        for v in api::visible(self.app, self.w(), None, None, false, None)? {
            let Some(d) = v["birthday"].as_str() else { continue };
            let Some((m, _, _)) = model::date_parts(d) else { continue };
            let Some((until, turns)) = model::next_birthday(d, today) else { continue };
            if month.is_some_and(|x| x != u64::from(m)) || (month.is_none() && until >= days) {
                continue;
            }
            let next = civil(model::days_from_civil(today.0, today.1, today.2) + until);
            found.push((if month.is_some() { i64::from(next.1) * 100 + i64::from(next.2) } else { until }, json!({ "contact": self.summary(&v), "date": d, "next": format!("{:04}-{:02}-{:02}", next.0, next.1, next.2), "daysUntil": until, "turns": turns })));
        }
        found.sort_by_key(|(k, _)| *k);
        let list: Vec<Value> = found.into_iter().take(n).map(|(_, v)| v).collect();
        Ok(json!({ "today": format!("{:04}-{:02}-{:02}", today.0, today.1, today.2), "count": list.len(), "birthdays": list }))
    }
}

/// Days since 1970-01-01 → (year, month, day).
pub(crate) fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m, d)
}

// ---------------------------------------------------------------------------------- resources

/// Percent-decoded `ownwing://contacts/<kind>/<id>` → (kind, id).
fn parse_uri(uri: &str) -> F<(String, String)> {
    ownwing::agent::parse_resource_uri(uri, "contacts").ok_or_else(Fail::not_found)
}

pub fn list_resources(app: &Arc<App>, who: &Caller) -> F<Vec<Resource>> {
    app.store.seen(&who.who)?;
    app.store.ensure_defaults(&who.who)?;
    let t = Tools { app, who };
    let mut out = vec![];
    for g in t.list_groups()?["groups"].as_array().into_iter().flatten() {
        let (Some(name), Some(uri)) = (g["name"].as_str(), g["uri"].as_str()) else { continue };
        out.push(Resource::new(uri.to_string(), name.to_string()).with_mime_type("application/json").with_description("A group and the contacts in it"));
    }
    Ok(out)
}

/// What a resource holds, as JSON text (cut at 256 KB).
pub fn read_resource(app: &Arc<App>, who: &Caller, uri: &str) -> F<String> {
    let (kind, id) = parse_uri(uri)?;
    let t = Tools { app, who };
    let v = match kind.as_str() {
        "contact" => t.get_contact(&Map::from_iter([("id".to_string(), json!(id))]))?["contact"].clone(),
        "group" => {
            let members: Vec<Value> = api::visible(app, &who.who, None, Some(&id), false, None)?.iter().map(|c| t.summary(c)).collect();
            if members.is_empty() {
                return Err(Fail::not_found());
            }
            json!({ "name": id, "count": members.len(), "contacts": members })
        }
        _ => return Err(Fail::not_found()),
    };
    let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
    if s.len() > MAX_TEXT {
        let mut cut = MAX_TEXT;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
    }
    Ok(s)
}

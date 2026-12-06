//! The tools, resources and prompts of Calendar's and Reminders' MCP server (tools/agent/design/mcp.md § 4):
//! the catalogue (`packages/contracts/mcp/calendar.json`, `reminders.json` snapshot it) and what each one does,
//! always through the JSON API's own operations (`api.rs` `*_op`).
use std::sync::Arc;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use rmcp::model::*;
use serde_json::{Map, Value, json};

use crate::api::{self, App, DeleteQ, FreeBusyQ, RangeQ, RemindersQ, SearchQ, Which};
use crate::ical;
use crate::mcp::{Caller, F, Fail, MAX_TEXT};
use crate::model;
use crate::store::Role;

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

fn event_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string", "description": "The event's id: <owner>/<calendar>/<name>"},
        "uid": {"type": "string"},
        "calendar": {"type": "string", "description": "The calendar's id: <owner>/<calendar>"},
        "title": {"type": "string"},
        "start": {"type": "string", "description": "RFC 3339 UTC, or YYYY-MM-DD for an all-day event"},
        "end": {"type": "string", "description": "RFC 3339 UTC (exclusive date for all-day)"},
        "allDay": {"type": "boolean"},
        "timeZone": {"type": ["string", "null"], "description": "IANA zone the event is kept in"},
        "location": {"type": "string"},
        "notes": {"type": "string"},
        "url": {"type": "string"},
        "rrule": {"type": ["string", "null"], "description": "The repeat rule (RFC 5545 RRULE value)"},
        "occurrence": {"type": ["string", "null"], "description": "For one occurrence of a repeating event: when it starts"},
        "alerts": {"type": "array", "items": {"type": "object", "properties": {"before": {"type": "integer", "description": "Seconds before the start"}}}},
        "organizer": {"type": ["object", "null"]},
        "attendees": {"type": "array", "items": {"type": "object", "properties": {"sub": {"type": "string"}, "name": {"type": "string"}, "status": {"type": "string"}}}},
        "myStatus": {"type": ["string", "null"], "description": "This person's answer when invited: needs-action, accepted, tentative, declined"},
        "busy": {"type": "boolean"},
        "readonly": {"type": "boolean"},
        "etag": {"type": "string", "description": "Pass as `etag` to update_event to refuse a change made meanwhile"},
        "updated": {"type": ["string", "integer", "null"]},
        "updatedBy": {"type": "string", "description": "When the last change was an agent's: \"Alice, through Claude Code\""},
        "uri": {"type": "string", "description": "The event as a resource"}
    }, "required": ["id", "title", "start", "end"]})
}

fn reminder_schema() -> Value {
    json!({"type": "object", "properties": {
        "id": {"type": "string", "description": "The reminder's id: <owner>/<list>/<name>"},
        "uid": {"type": "string"},
        "list": {"type": "string", "description": "The list's id: <owner>/<list>"},
        "title": {"type": "string"},
        "notes": {"type": "string"},
        "due": {"type": ["string", "null"], "description": "RFC 3339 UTC, or YYYY-MM-DD when it has no time"},
        "allDay": {"type": "boolean"},
        "priority": {"type": "integer", "description": "0 none, 1 high, 5 medium, 9 low"},
        "flagged": {"type": "boolean"},
        "completed": {"type": "boolean"},
        "parent": {"type": ["string", "null"], "description": "The UID of the reminder this is a subtask of"},
        "assignee": {"type": ["object", "null"], "properties": {"sub": {"type": "string"}, "name": {"type": "string"}}},
        "rrule": {"type": ["string", "null"]},
        "url": {"type": "string"},
        "etag": {"type": "string"},
        "updatedBy": {"type": "string", "description": "When the last change was an agent's: \"Alice, through Claude Code\""},
        "uri": {"type": "string", "description": "The reminder as a resource"}
    }, "required": ["id", "title", "list", "completed"]})
}

fn grants_schema() -> Value {
    json!({"type": "object", "properties": {"grants": {"type": "array", "items": {"type": "object", "properties": {
        "grantee": {"type": "object", "properties": {"kind": {"type": "string", "enum": ["person", "family"]}, "sub": {"type": "string"}, "name": {"type": "string"}}},
        "role": {"type": "string", "enum": ["viewer", "editor"]}
    }}}}, "required": ["grants"]})
}

fn people_schema() -> Value {
    json!({"type": "object", "properties": {"people": {"type": "array", "items": {"type": "object", "properties": {
        "sub": {"type": "string"}, "username": {"type": "string"}, "name": {"type": "string"}
    }, "required": ["sub", "username", "name"]}}}, "required": ["people"]})
}

fn search_schema() -> Value {
    json!({"type": "object", "properties": {"app": {"type": "string"}, "items": {"type": "array", "items": {"type": "object", "properties": {
        "id": {"type": "string"}, "title": {"type": "string"}, "subtitle": {"type": "string"}, "kind": {"type": "string"}, "url": {"type": "string"}, "date": {"type": ["integer", "null"], "description": "ms since 1970"}
    }, "required": ["id", "title", "kind"]}}}, "required": ["items"]})
}

fn event_fields() -> Value {
    json!({
        "title": text("What it is called"),
        "start": text("RFC 3339 UTC (2026-12-04T15:00:00Z), or YYYY-MM-DD with allDay"),
        "end": text("RFC 3339 UTC; for an all-day event the day after the last day"),
        "allDay": {"type": "boolean", "description": "A whole day or days: start and end are dates"},
        "timeZone": text("IANA zone to keep it in and repeat it by (America/Toronto); null for floating UTC"),
        "location": text("Where"),
        "notes": text("Details"),
        "url": text("A link"),
        "rrule": {"type": ["string", "null"], "description": "Repeat rule, e.g. FREQ=WEEKLY;BYDAY=MO,WE; null stops repeating"},
        "alerts": {"type": "array", "items": object(json!({"before": {"type": "integer", "description": "Seconds before the start"}}), &["before"]), "description": "Replaces the alerts"},
        "busy": {"type": "boolean", "description": "Shows the person as busy (default true)"},
        "attendees": {"type": "array", "items": {"type": "string"}, "description": "People of the household to invite, by id (list_people); replaces the invitations"}
    })
}

fn reminder_fields() -> Value {
    json!({
        "title": text("What to do"),
        "notes": text("Details"),
        "due": {"type": ["string", "null"], "description": "RFC 3339 UTC, or YYYY-MM-DD with allDay; null clears it"},
        "allDay": {"type": "boolean", "description": "Due on a day, no time"},
        "priority": {"type": "integer", "enum": [0, 1, 5, 9], "description": "0 none, 1 high, 5 medium, 9 low"},
        "flagged": {"type": "boolean"},
        "url": text("A link"),
        "rrule": {"type": ["string", "null"], "description": "Repeat rule, e.g. FREQ=WEEKLY; null stops repeating"},
        "parent": {"type": ["string", "null"], "description": "The uid of the reminder this is a subtask of; null makes it a top one"},
        "assignee": {"type": ["string", "null"], "description": "A person of the household (id from list_people); null unassigns"}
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

fn grant_input() -> Value {
    json!({"type": "array", "items": object(json!({
        "person": text("A username or person id (list_people)"),
        "family": {"type": "boolean", "description": "true for everyone in the household"},
        "role": {"type": "string", "enum": ["viewer", "editor", "none"], "description": "none stops sharing with them"}
    }), &["role"])})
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

pub fn specs(which: Which) -> Vec<Spec> {
    let ev = event_schema();
    let rem = reminder_schema();
    let people_arg = |what: &str| json!({"type": "array", "items": {"type": "string"}, "description": what});
    if which == Which::Calendar {
        vec![
            spec(
                "list_calendars",
                "List calendars",
                "The calendars this person can see: their own, the family's, those shared with them and subscriptions, each with its id (<owner>/<calendar>), colour, the person's role (owner, editor, viewer) and whether it is read-only. Holidays and Birthdays show as read-only calendars.",
                object(json!({}), &[]),
                json!({"type": "object", "properties": {"calendars": {"type": "array", "items": {"type": "object", "properties": {
                    "id": {"type": "string"}, "name": {"type": "string"}, "color": {"type": "string"}, "role": {"type": "string", "enum": ["owner", "editor", "viewer"]},
                    "readonly": {"type": "boolean"}, "family": {"type": "boolean"}, "source": {"type": "string"}, "hidden": {"type": "boolean"}, "count": {"type": "integer"}
                }, "required": ["id", "name", "role"]}}}, "required": ["calendars"]}),
                true, false, true,
            ),
            spec(
                "list_events",
                "List events in a range",
                "The events between two times, repeats expanded into their occurrences, sorted by start. Covers the person's calendars (not the ones they hid), the family's, shared ones, invitations they haven't declined, holidays and birthdays. Without `from` it starts now; without `to` it ends a week later. Ranges are RFC 3339 times or dates, at most three years.",
                object(json!({
                    "from": text("Start of the range (RFC 3339 or YYYY-MM-DD); default now"),
                    "to": text("End of the range; default a week after `from`"),
                    "calendars": people_arg("Only these calendars (ids from list_calendars)")
                }), &[]),
                json!({"type": "object", "properties": {"from": {"type": "string"}, "to": {"type": "string"}, "events": {"type": "array", "items": ev.clone()}, "count": {"type": "integer"}}, "required": ["events"]}),
                true, false, true,
            ),
            spec("get_event", "Read an event", "One event with everything it holds: time zone, repeat rule, alerts, organizer, attendees and their answers, who changed it last. For a repeating event this is the series.", object(json!({"id": text("The event's id (<owner>/<calendar>/<name>)")}), &["id"]), json!({"type": "object", "properties": {"event": ev.clone()}, "required": ["event"]}), true, false, true),
            spec(
                "create_event",
                "Create an event",
                "Make an event in a calendar (default: the person's own). Needs `title`, `start` and `end` (an all-day event: dates, with allDay true, `end` the day after the last day). Inviting people (`attendees`, ids from list_people) writes the invitation for them to answer. Returns the new event.",
                object(with(event_fields(), json!({"calendar": text("The calendar's id (<owner>/<calendar>); default the person's own calendar")})), &["title", "start", "end"]),
                json!({"type": "object", "properties": {"event": ev.clone()}, "required": ["event"]}),
                false, false, false,
            ),
            spec(
                "update_event",
                "Change an event",
                "Change fields of an event; what you leave out stays. For one occurrence of a repeating event pass `scope` \"this\" and `occurrence` (the occurrence's start from list_events); otherwise the whole series changes. `calendar` moves it to another calendar. Pass the `etag` you read to refuse the change if someone edited it meanwhile (conflict). Returns the event.",
                object(with(event_fields(), json!({"id": text("The event's id (<owner>/<calendar>/<name>)"), "calendar": text("Move it to this calendar (<owner>/<calendar>)"), "scope": {"type": "string", "enum": ["this", "all"], "description": "this: one occurrence (needs occurrence); all (default)"}, "occurrence": text("The occurrence's start, for scope this"), "etag": text("The etag you read")})), &["id"]),
                json!({"type": "object", "properties": {"event": ev.clone()}, "required": ["event"]}),
                false, false, true,
            ),
            spec(
                "delete_event",
                "Delete an event",
                "Delete an event for good (a calendar's event file: there is no trash), or with scope \"this\" and `occurrence` only that occurrence of a repeating event. Only in calendars the person may edit.",
                object(json!({"id": text("The event's id (<owner>/<calendar>/<name>)"), "scope": {"type": "string", "enum": ["this", "all"]}, "occurrence": text("The occurrence's start, for scope this")}), &["id"]),
                json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"]}),
                false, true, true,
            ),
            spec(
                "list_invitations",
                "List invitations",
                "Events others in the household invited this person to and they haven't answered yet (needs-action), still ahead. Answer one with respond_invitation.",
                object(json!({}), &[]),
                json!({"type": "object", "properties": {"invitations": {"type": "array", "items": ev.clone()}}, "required": ["invitations"]}),
                true, false, true,
            ),
            spec(
                "respond_invitation",
                "Answer an invitation",
                "Accept, decline or answer maybe (tentative) to an event this person was invited to; the answer is written into the organizer's event. Returns the event.",
                object(json!({"id": text("The event's id, from list_invitations"), "status": {"type": "string", "enum": ["accepted", "declined", "tentative"]}}), &["id", "status"]),
                json!({"type": "object", "properties": {"event": ev.clone()}, "required": ["event"]}),
                false, false, true,
            ),
            spec(
                "free_busy",
                "When people are busy",
                "When people of the household are busy in a range: their timed busy events and the family's they attend, without titles. All-day and \"free\" events don't count. People are ids or usernames from list_people; the person asking is always included.",
                object(json!({"people": people_arg("Usernames or ids (list_people)"), "from": text("Start (RFC 3339); default now"), "to": text("End; default a week later")}), &[]),
                json!({"type": "object", "properties": {"people": {"type": "array", "items": {"type": "object", "properties": {"sub": {"type": "string"}, "name": {"type": "string"}, "busy": {"type": "array", "items": {"type": "object", "properties": {"start": {"type": "string"}, "end": {"type": "string"}}}}}}}}, "required": ["people"]}),
                true, false, true,
            ),
            spec("list_people", "List the household", "The people of the household who use calendars, with the ids that invitations, sharing and free_busy take.", object(json!({}), &[]), people_schema(), true, false, true),
            spec(
                "share_calendar",
                "Share a calendar",
                "Change who a calendar is shared with. Each grant names a person (username or id) or the whole household and a role: viewer, editor, or none to stop sharing; the others stay as they were. Only the owner may share, and not the family's calendar. Without grants it just returns the current ones.",
                object(json!({"calendar": text("The calendar's id (<owner>/<calendar>)"), "grants": grant_input()}), &["calendar"]),
                grants_schema(),
                false, false, true,
            ),
            spec(
                "subscribe_ics",
                "Subscribe to an .ics address",
                "Add a calendar that follows an .ics address (https:// or webcal://): the server fetches it now and refreshes it every hour. It is read-only. Returns the new calendar.",
                object(json!({"url": text("The address (https://… or webcal://…)"), "name": text("A name; default the calendar's own"), "color": text("#RRGGBB")}), &["url"]),
                json!({"type": "object", "properties": {"calendar": {"type": "object"}}, "required": ["calendar"]}),
                false, false, false,
            ),
            spec(
                "import_ics",
                "Import .ics text",
                "Add the events in iCalendar text (up to 5 MB) to one of the person's calendars; an event whose UID is there already is replaced. Returns how many were imported and skipped.",
                object(json!({"calendar": text("The calendar's id (<owner>/<calendar>), one the person may edit"), "ics": text("The .ics file's text (BEGIN:VCALENDAR …)")}), &["calendar", "ics"]),
                json!({"type": "object", "properties": {"imported": {"type": "integer"}, "skipped": {"type": "integer"}}, "required": ["imported", "skipped"]}),
                false, true, true,
            ),
            spec(
                "search",
                "Search events",
                "Find events by the words in their title, place or notes (two letters at least), across every calendar the person sees. Newest first. Returns summaries: read one with get_event.",
                object(json!({"query": text("Words to look for"), "limit": limit()}), &["query"]),
                search_schema(),
                true, false, true,
            ),
            spec(
                "find_free_time",
                "Find a time everyone is free",
                "Find slots of a given length when everyone is free: you and the `people` (or the whole household with `family`), from their timed busy events, inside daily hours (default 8:00 to 21:00 local). Returns up to `limit` slots, earliest first. It only looks: create the event with create_event once the person chose.",
                object(json!({
                    "people": people_arg("Usernames or ids (list_people); you are always included"),
                    "family": {"type": "boolean", "description": "Include everyone in the household"},
                    "minutes": {"type": "integer", "minimum": 5, "maximum": 1440, "description": "How long it must last"},
                    "from": text("Start of the search (RFC 3339 or date); default now"),
                    "to": text("End of the search; default two weeks after `from`"),
                    "earliest_hour": {"type": "integer", "minimum": 0, "maximum": 23, "description": "No slot starts before this local hour (default 8)"},
                    "latest_hour": {"type": "integer", "minimum": 1, "maximum": 24, "description": "No slot ends after this local hour (default 21)"},
                    "weekdays_only": {"type": "boolean", "description": "Skip Saturdays and Sundays"},
                    "timezone": text("IANA zone for the daily hours; default the server's"),
                    "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "At most this many slots (default 10)"}
                }), &["minutes"]),
                json!({"type": "object", "properties": {"slots": {"type": "array", "items": {"type": "object", "properties": {"start": {"type": "string"}, "end": {"type": "string"}, "minutes": {"type": "integer"}}, "required": ["start", "end", "minutes"]}}, "people": {"type": "array", "items": {"type": "string"}}, "count": {"type": "integer"}}, "required": ["slots", "count"]}),
                true, false, true,
            ),
            spec(
                "plan_week",
                "Gather a week to plan",
                "Collect what planning a week needs: for each of seven days the events, the reminders due (overdue ones on the first day), the free blocks of 30 minutes or more inside the day's hours, and the conflicts (timed events that overlap). Starts on `from` (default today). You write the plan from it.",
                object(json!({"from": text("The first day (YYYY-MM-DD); default today"), "timezone": text("IANA zone; default the server's"), "earliest_hour": {"type": "integer", "minimum": 0, "maximum": 23}, "latest_hour": {"type": "integer", "minimum": 1, "maximum": 24}}), &[]),
                json!({"type": "object", "properties": {"from": {"type": "string"}, "to": {"type": "string"}, "days": {"type": "array", "items": {"type": "object", "properties": {
                    "date": {"type": "string"}, "events": {"type": "array", "items": ev.clone()}, "reminders": {"type": "array", "items": rem.clone()},
                    "free": {"type": "array", "items": {"type": "object", "properties": {"start": {"type": "string"}, "end": {"type": "string"}, "minutes": {"type": "integer"}}}}, "busyMinutes": {"type": "integer"}
                }, "required": ["date", "events", "reminders", "free"]}}, "conflicts": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}}, "required": ["days"]}),
                true, false, true,
            ),
        ]
    } else {
        vec![
            spec(
                "list_lists",
                "List reminder lists",
                "The reminder lists this person can see: their own, the family's and those shared with them, each with its id (<owner>/<list>), colour, role and the number of open reminders.",
                object(json!({}), &[]),
                json!({"type": "object", "properties": {"lists": {"type": "array", "items": {"type": "object", "properties": {
                    "id": {"type": "string"}, "name": {"type": "string"}, "color": {"type": "string"}, "role": {"type": "string", "enum": ["owner", "editor", "viewer"]},
                    "readonly": {"type": "boolean"}, "family": {"type": "boolean"}, "count": {"type": "integer", "description": "Open reminders"}
                }, "required": ["id", "name", "role"]}}}, "required": ["lists"]}),
                true, false, true,
            ),
            spec(
                "list_reminders",
                "List reminders",
                "Reminders across the person's lists (or one `list`), overdue and due first, then undated. By default only open ones (`completed` true lists done ones). `smart` applies the app's own lists (today includes overdue; scheduled; flagged); `due_before` / `due_after` narrow by time. Paginated: pass `cursor`.",
                object(json!({
                    "list": text("Only this list (<owner>/<list>)"),
                    "smart": {"type": "string", "enum": ["today", "scheduled", "flagged", "completed", "all"], "description": "One of the app's smart lists"},
                    "completed": {"type": "boolean", "description": "true: done reminders only; false (default): open ones only"},
                    "due_before": text("Only reminders due before this (RFC 3339 or date); overdue ones included"),
                    "due_after": text("Only reminders due after this"),
                    "flagged": {"type": "boolean"},
                    "assignee": text("Only reminders assigned to this person (username or id)"),
                    "query": text("Only reminders whose title or notes contain this"),
                    "timezone": text("IANA zone for `smart` today; default the server's"),
                    "limit": limit(),
                    "cursor": text("The nextCursor of the previous page")
                }), &[]),
                json!({"type": "object", "properties": {"reminders": {"type": "array", "items": rem.clone()}, "count": {"type": "integer"}, "nextCursor": {"type": "string"}}, "required": ["reminders", "count"]}),
                true, false, true,
            ),
            spec("get_reminder", "Read a reminder", "One reminder with everything it holds, and who changed it last.", object(json!({"id": text("The reminder's id (<owner>/<list>/<name>)")}), &["id"]), json!({"type": "object", "properties": {"reminder": rem.clone()}, "required": ["reminder"]}), true, false, true),
            spec(
                "create_reminder",
                "Create a reminder",
                "Add a reminder to a list (default: the person's own Reminders list). Needs `title`; `due` is a time, or a date with allDay. `assignee` (id from list_people) hands it to someone in the household. Returns the new reminder.",
                object(with(reminder_fields(), json!({"list": text("The list's id (<owner>/<list>); default the person's own Reminders list")})), &["title"]),
                json!({"type": "object", "properties": {"reminder": rem.clone()}, "required": ["reminder"]}),
                false, false, false,
            ),
            spec(
                "update_reminder",
                "Change a reminder",
                "Change fields of a reminder; what you leave out stays. Giving `due` null clears the date; `list` moves it to another list. Pass the `etag` you read to refuse the change if it changed meanwhile. Returns the reminder.",
                object(with(reminder_fields(), json!({"id": text("The reminder's id (<owner>/<list>/<name>)"), "list": text("Move it to this list (<owner>/<list>)"), "completed": {"type": "boolean"}, "etag": text("The etag you read")})), &["id"]),
                json!({"type": "object", "properties": {"reminder": rem.clone()}, "required": ["reminder"]}),
                false, false, true,
            ),
            spec(
                "complete",
                "Complete a reminder",
                "Mark a reminder done (or open again with `completed` false). Completing a repeating one moves its due date on to the next time. Returns the reminder.",
                object(json!({"id": text("The reminder's id (<owner>/<list>/<name>)"), "completed": {"type": "boolean", "description": "default true"}}), &["id"]),
                json!({"type": "object", "properties": {"reminder": rem.clone()}, "required": ["reminder"]}),
                false, false, true,
            ),
            spec(
                "delete",
                "Delete a reminder",
                "Delete a reminder for good, and its subtasks. Only in lists the person may edit. To keep it, complete it instead.",
                object(json!({"id": text("The reminder's id (<owner>/<list>/<name>)")}), &["id"]),
                json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"]}),
                false, true, true,
            ),
            spec(
                "assign",
                "Assign a reminder",
                "Hand a reminder to a person of the household (ids from list_people), or give no `assignee` to take the assignment away. Returns the reminder.",
                object(json!({"id": text("The reminder's id (<owner>/<list>/<name>)"), "assignee": text("A username or person id; omit to unassign")}), &["id"]),
                json!({"type": "object", "properties": {"reminder": rem.clone()}, "required": ["reminder"]}),
                false, false, true,
            ),
            spec("list_people", "List the household", "The people of the household who use reminders, with the ids that assigning and sharing take.", object(json!({}), &[]), people_schema(), true, false, true),
            spec(
                "share_list",
                "Share a list",
                "Change who a list is shared with. Each grant names a person (username or id) or the whole household and a role: viewer, editor, or none to stop sharing; the others stay as they were. Only the owner may share, and not the family's list. Without grants it just returns the current ones.",
                object(json!({"list": text("The list's id (<owner>/<list>)"), "grants": grant_input()}), &["list"]),
                grants_schema(),
                false, false, true,
            ),
            spec(
                "search",
                "Search reminders",
                "Find reminders by the words in their title or notes (two letters at least), across every list the person sees. Returns summaries: read one with get_reminder.",
                object(json!({"query": text("Words to look for"), "limit": limit()}), &["query"]),
                search_schema(),
                true, false, true,
            ),
            spec(
                "triage",
                "Triage overdue reminders",
                "Gather the overdue open reminders (and, with `include_undated`, those with no date) and suggest a new date for each: high priority first, at most `per_day` a day, from today, skipping weekends. It only suggests: apply a suggestion with update_reminder once the person agrees.",
                object(json!({"per_day": {"type": "integer", "minimum": 1, "maximum": 20, "description": "At most this many suggestions per day (default 3)"}, "include_undated": {"type": "boolean", "description": "Also suggest dates for reminders without one"}, "timezone": text("IANA zone for \"today\"; default the server's")}), &[]),
                json!({"type": "object", "properties": {"today": {"type": "string"}, "overdue": {"type": "array", "items": {"type": "object", "properties": {"reminder": rem.clone(), "daysOverdue": {"type": "integer"}, "suggestedDue": {"type": "string", "description": "YYYY-MM-DD, an all-day date"}}, "required": ["reminder", "suggestedDue"]}}, "undated": {"type": "array", "items": {"type": "object"}}, "count": {"type": "integer"}}, "required": ["overdue", "count"]}),
                true, false, true,
            ),
        ]
    }
}

/// The tools, as the server lists them (and as `packages/contracts/mcp/<app>.json` snapshots them).
pub fn tools(which: Which) -> Vec<Tool> {
    specs(which)
        .into_iter()
        .map(|s| {
            let a = ToolAnnotations::new().read_only(s.read).destructive(!s.read && s.destructive).idempotent(s.idempotent).open_world(false);
            Tool::new(s.name, s.description, schema(s.input)).with_title(s.title).with_raw_output_schema(schema(s.output)).with_annotations(a)
        })
        .collect()
}

pub fn resource_templates(which: Which) -> Vec<ResourceTemplate> {
    if which == Which::Calendar {
        vec![
            ResourceTemplate::new("ownwing://calendar/event/{id}", "An event").with_description("One event as JSON (id <owner>/<calendar>/<name>, percent-encoded).").with_mime_type("application/json"),
            ResourceTemplate::new("ownwing://calendar/calendar/{id}", "A calendar").with_description("A calendar and its events in the next 30 days, as JSON (id <owner>/<calendar>, percent-encoded).").with_mime_type("application/json"),
        ]
    } else {
        vec![
            ResourceTemplate::new("ownwing://reminders/reminder/{id}", "A reminder").with_description("One reminder as JSON (id <owner>/<list>/<name>, percent-encoded).").with_mime_type("application/json"),
            ResourceTemplate::new("ownwing://reminders/list/{id}", "A list").with_description("A reminder list and its open reminders, as JSON (id <owner>/<list>, percent-encoded).").with_mime_type("application/json"),
        ]
    }
}

pub fn prompts(which: Which) -> Vec<Prompt> {
    if which == Which::Calendar {
        vec![
            Prompt::new("plan_my_week", Some("Plan my week: what is on, what is free, what clashes, what to move."), Some(vec![PromptArgument::new("from").with_description("The first day (YYYY-MM-DD); default today").with_required(false)])).with_title("Plan my week"),
            Prompt::new(
                "find_time_for_dinner",
                Some("Find a time for dinner with the family (or some people) and offer to put it in the calendar."),
                Some(vec![
                    PromptArgument::new("people").with_description("Who comes, by name; default the whole family").with_required(false),
                    PromptArgument::new("minutes").with_description("How long, in minutes (default 120)").with_required(false),
                    PromptArgument::new("days").with_description("How many days ahead to look (default 14)").with_required(false),
                ]),
            )
            .with_title("Find time for dinner with the family"),
        ]
    } else {
        vec![
            Prompt::new("whats_overdue", Some("What is overdue: list it and suggest new dates."), None).with_title("What's overdue"),
            Prompt::new("reminders_from_text", Some("Turn a note or some text into reminders."), Some(vec![PromptArgument::new("text").with_description("The notes or text to take tasks from").with_required(true)])).with_title("Turn this into reminders"),
        ]
    }
}

pub fn prompt(which: Which, name: &str, arg: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    Some(match (which, name) {
        (Which::Calendar, "plan_my_week") => format!(
            "Plan my week{}. Use plan_week to get the days: for each day say what is on, what is due, when I am free, and any conflicts. Then suggest what to move or protect time for, and when to do the reminders that are due. Don't change anything until I agree.",
            arg("from").map(|f| format!(", starting {f}")).unwrap_or_default()
        ),
        (Which::Calendar, "find_time_for_dinner") => format!(
            "Find a time for dinner with {} that lasts {} minutes, in the next {} days. Use list_people to find who is who and find_free_time for the slots (evenings, from 17:00 to 22:00). Offer me the three best, then create the event with create_event and invite them once I choose.",
            arg("people").unwrap_or_else(|| "the whole family (family: true)".into()),
            arg("minutes").and_then(|m| m.parse::<u32>().ok()).unwrap_or(120),
            arg("days").and_then(|m| m.parse::<u32>().ok()).unwrap_or(14),
        ),
        (Which::Reminders, "whats_overdue") => "What is overdue? Use triage: list each overdue reminder with its list and how late it is, then propose new dates for them. Apply the dates with update_reminder only after I agree.".to_string(),
        (Which::Reminders, "reminders_from_text") => format!("Take the tasks out of the text below and turn them into reminders: list them first with a due date where the text gives one and who they belong to; create them with create_reminder once I confirm.\n\n{}", arg("text").unwrap_or_default()),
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

/// `<owner>/<calendar>/<name>`.
fn split3(id: &str) -> F<(String, String, String)> {
    let mut p = id.split('/');
    match (p.next(), p.next(), p.next(), p.next()) {
        (Some(o), Some(s), Some(n), None) if !o.is_empty() && !s.is_empty() && !n.is_empty() => Ok((o.into(), s.into(), n.into())),
        _ => Err(Fail::bad(format!("`{id}` is not an id: they look like owner/calendar/name (from list_events or list_reminders)."))),
    }
}

/// `<owner>/<calendar>`.
fn split2(id: &str) -> F<(String, String)> {
    id.split_once('/').filter(|(o, s)| !o.is_empty() && !s.is_empty() && !s.contains('/')).map(|(o, s)| (o.to_string(), s.to_string())).ok_or_else(|| Fail::bad(format!("`{id}` is not a calendar or list id: they look like owner/calendar (from list_calendars or list_lists).")))
}

/// Parses a time or a date the agent gave.
fn instant(s: &str, field: &str) -> F<DateTime<Utc>> {
    model::api_instant(s).ok_or_else(|| Fail::bad(format!("`{field}` must be an RFC 3339 time (2026-12-04T15:00:00Z) or a date (2026-12-04).")))
}

fn rfc(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn zone(a: &Map<String, Value>, k: &str, default: chrono_tz::Tz) -> F<chrono_tz::Tz> {
    match opt_str(a, k)? {
        Some(z) => z.parse().map_err(|_| Fail::bad(format!("`{k}` must be an IANA time zone such as America/Toronto."))),
        None => Ok(default),
    }
}

/// The arguments as the JSON API's body: everything but `drop`.
fn body_of(a: &Map<String, Value>, drop: &[&str]) -> Value {
    Value::Object(a.iter().filter(|(k, _)| !drop.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

fn one(key: &str, v: Value) -> Value {
    json!({ key: v })
}

// ---------------------------------------------------------------------------------- the tools

pub struct Tools<'a> {
    pub app: &'a Arc<App>,
    pub who: &'a Caller,
}

impl Tools<'_> {
    pub fn run(&self, name: &str, a: &Map<String, Value>) -> F<Value> {
        match name {
            "list_calendars" => self.list_collections("calendars", "events"),
            "list_lists" => self.list_collections("lists", "reminders"),
            "list_events" => self.list_events(a),
            "get_event" => self.get_event(a),
            "create_event" => self.create_event(a),
            "update_event" => self.update_event(a),
            "delete_event" => self.delete_event(a),
            "list_invitations" => self.list_invitations(),
            "respond_invitation" => self.respond(a),
            "free_busy" => self.free_busy(a),
            "list_people" => self.list_people(),
            "share_calendar" => self.share(a, "calendar"),
            "share_list" => self.share(a, "list"),
            "subscribe_ics" => self.subscribe(a),
            "import_ics" => self.import(a),
            "search" => self.search(a),
            "find_free_time" => self.find_free_time(a),
            "plan_week" => self.plan_week(a),
            "list_reminders" => self.list_reminders(a),
            "get_reminder" => self.get_reminder(a),
            "create_reminder" => self.create_reminder(a),
            "update_reminder" => self.update_reminder(a),
            "complete" => self.complete(a),
            "delete" => self.delete_reminder(a),
            "assign" => self.assign(a),
            "triage" => self.triage(a),
            _ => Err(Fail::new("not_found", format!("There is no tool {name}."))),
        }
    }

    fn w(&self) -> &crate::store::Who {
        &self.who.who
    }

    fn tz(&self) -> chrono_tz::Tz {
        self.app.cfg.tz
    }

    /// The `updatedBy` of an item's file, and the resource address, added to its JSON.
    fn decorate(&self, mut v: Value, kind: &str) -> Value {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        if let Ok((o, s, n)) = split3(&id) {
            if let Ok(Some((data, _))) = self.app.store.read(&o, &s, &n)
                && let Ok(cal) = ical::parse(&String::from_utf8_lossy(&data))
                && let Some(by) = model::parts(&cal).master.or_else(|| model::items(&cal).next()).and_then(model::actor_of)
            {
                v["updatedBy"] = json!(by);
            }
            v["uri"] = json!(ownwing::agent::resource_uri(self.who.which.id(), kind, &id));
        }
        v
    }

    fn uri_only(&self, mut v: Value, kind: &str) -> Value {
        if let Some(id) = v["id"].as_str() {
            v["uri"] = json!(ownwing::agent::resource_uri(self.who.which.id(), kind, id));
        }
        v
    }

    /// A person by id or username.
    fn person(&self, who: &str) -> F<String> {
        let s = &self.app.store;
        if s.person_by_sub(who).is_some() {
            return Ok(who.to_string());
        }
        if let Some((sub, _)) = s.person_by_username(who.trim_start_matches('@')) {
            return Ok(sub);
        }
        Err(Fail::bad(format!("There is nobody called {who} in the household: list_people shows who.")))
    }

    // ---- calendars and lists

    fn list_collections(&self, key: &str, kind: &str) -> F<Value> {
        let all = api::calendars_op(self.app, self.w())?;
        let items: Vec<Value> = all.into_iter().filter(|c| c["kind"] == kind).map(|mut c| {
            if let Some(o) = c.as_object_mut() {
                for k in ["grants", "ctag", "icon"] {
                    o.remove(k);
                }
            }
            c
        }).collect();
        Ok(json!({ key: items }))
    }

    fn list_events(&self, a: &Map<String, Value>) -> F<Value> {
        let from = match opt_str(a, "from")? {
            Some(f) => instant(f, "from")?,
            None => Utc::now(),
        };
        let to = match opt_str(a, "to")? {
            Some(t) => instant(t, "to")?,
            None => from + Duration::days(7),
        };
        let cals = opt_strings(a, "calendars")?;
        let q = RangeQ { from: Some(rfc(from)), to: Some(rfc(to)), calendars: if cals.is_empty() { None } else { Some(cals.join(",")) } };
        let mut v = api::events_op(self.app, self.w(), q)?.0;
        let events: Vec<Value> = v["events"].as_array().cloned().unwrap_or_default().into_iter().map(|e| self.uri_only(e, "event")).collect();
        v["count"] = json!(events.len());
        v["events"] = json!(events);
        Ok(v)
    }

    fn get_event(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let e = api::event_op(self.app, self.w(), &o, &s, &n)?.0;
        Ok(one("event", self.decorate(e, "event")))
    }

    fn create_event(&self, a: &Map<String, Value>) -> F<Value> {
        arg_str(a, "title")?;
        let mut b = body_of(a, &[]);
        if opt_str(a, "calendar")?.is_none() {
            b["calendar"] = json!(format!("{}/calendar", self.w().username));
        }
        let e = api::new_event_op(self.app, self.w(), &b, Some(&self.who.actor()))?.0;
        Ok(one("event", self.decorate(e, "event")))
    }

    fn update_event(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let this = opt_str(a, "scope")? == Some("this");
        if this && opt_str(a, "occurrence")?.is_none() {
            return Err(Fail::bad("scope \"this\" needs `occurrence`: the start of the occurrence, from list_events."));
        }
        let b = body_of(a, &["id"]);
        let e = api::change_event_op(self.app, self.w(), &o, &s, &n, &b, Some(&self.who.actor()))?.0;
        Ok(one("event", self.decorate(e, "event")))
    }

    fn delete_event(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let q = DeleteQ { occurrence: opt_str(a, "occurrence")?.map(str::to_string), scope: opt_str(a, "scope")?.map(str::to_string) };
        if q.scope.as_deref() == Some("this") && q.occurrence.is_none() {
            return Err(Fail::bad("scope \"this\" needs `occurrence`: the start of the occurrence, from list_events."));
        }
        Ok(api::delete_event_op(self.app, self.w(), &o, &s, &n, q)?.0)
    }

    fn list_invitations(&self) -> F<Value> {
        let mut v = api::invitations_op(self.app, self.w())?.0;
        let list: Vec<Value> = v["invitations"].as_array().cloned().unwrap_or_default().into_iter().map(|e| self.uri_only(e, "event")).collect();
        v["invitations"] = json!(list);
        Ok(v)
    }

    fn respond(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let status = arg_str(a, "status")?;
        let e = api::answer_op(self.app, self.w(), &o, &s, &n, &json!({ "status": status }))?.0;
        Ok(one("event", self.decorate(e, "event")))
    }

    fn list_people(&self) -> F<Value> {
        let people: Vec<Value> = self.app.store.people()?.into_iter().map(|(sub, username, name)| json!({ "sub": sub, "username": username, "name": name })).collect();
        Ok(json!({ "people": people }))
    }

    fn people_subs(&self, a: &Map<String, Value>) -> F<Vec<String>> {
        let mut subs = vec![self.w().sub.clone()];
        if opt_bool(a, "family")? == Some(true) {
            subs.extend(self.app.store.people()?.into_iter().map(|(s, _, _)| s));
        }
        for p in opt_strings(a, "people")? {
            subs.push(self.person(&p)?);
        }
        let mut seen = vec![];
        subs.retain(|s| {
            let new = !seen.contains(s);
            seen.push(s.clone());
            new
        });
        subs.truncate(20);
        Ok(subs)
    }

    fn free_busy(&self, a: &Map<String, Value>) -> F<Value> {
        let subs = self.people_subs(a)?;
        let from = match opt_str(a, "from")? {
            Some(f) => instant(f, "from")?,
            None => Utc::now(),
        };
        let to = match opt_str(a, "to")? {
            Some(t) => instant(t, "to")?,
            None => from + Duration::days(7),
        };
        Ok(api::freebusy_op(self.app, FreeBusyQ { from: Some(rfc(from)), to: Some(rfc(to)), people: Some(subs.join(",")) })?.0)
    }

    fn share(&self, a: &Map<String, Value>, key: &str) -> F<Value> {
        let (owner, slug) = split2(arg_str(a, key)?)?;
        let c = self.app.store.coll(self.w(), &owner, &slug)?;
        let current = self.app.store.grants(&owner, &slug)?;
        let asked = match a.get("grants") {
            None | Some(Value::Null) => None,
            Some(Value::Array(v)) => Some(v.clone()),
            _ => return Err(Fail::bad("`grants` must be a list.")),
        };
        if let Some(asked) = asked {
            let mut grants: Vec<(String, String, String)> = current;
            for g in asked {
                let role = g["role"].as_str().filter(|r| ["viewer", "editor", "none"].contains(r)).ok_or_else(|| Fail::bad("each grant needs a role: viewer, editor or none."))?;
                let (kind, sub) = if g["family"] == true {
                    ("family".to_string(), String::new())
                } else {
                    let p = g["person"].as_str().ok_or_else(|| Fail::bad("each grant names a `person` or has `family` true."))?;
                    ("person".to_string(), self.person(p)?)
                };
                grants.retain(|(k, s, _)| !(*k == kind && *s == sub));
                if role != "none" {
                    grants.push((kind, sub, role.to_string()));
                }
            }
            let body = json!({ "grants": grants.iter().map(|(k, s, r)| json!({ "grantee": { "kind": k, "sub": s }, "role": r })).collect::<Vec<_>>() });
            let _ = api::set_grants_op(self.app, self.w(), &owner, &slug, &body)?;
        } else if c.role != Role::Owner {
            return Err(Fail::new("forbidden", "Only the owner can see who a calendar is shared with."));
        }
        let people = self.app.store.people()?;
        let grants: Vec<Value> = self
            .app
            .store
            .grants(&owner, &slug)?
            .into_iter()
            .map(|(k, s, r)| {
                let name = people.iter().find(|(sub, _, _)| *sub == s).map(|(_, _, n)| n.clone());
                json!({ "grantee": { "kind": k, "sub": s, "name": name }, "role": r })
            })
            .collect();
        Ok(json!({ "grants": grants }))
    }

    fn subscribe(&self, a: &Map<String, Value>) -> F<Value> {
        let b = body_of(a, &[]);
        arg_str(a, "url")?;
        Ok(one("calendar", api::subscribe_op(self.app, self.w(), &b)?.0))
    }

    fn import(&self, a: &Map<String, Value>) -> F<Value> {
        let (owner, slug) = split2(arg_str(a, "calendar")?)?;
        let ics = arg_str(a, "ics")?;
        if ics.len() > 5 << 20 {
            return Err(Fail::new("too_large", "The .ics text is longer than 5 MB."));
        }
        Ok(api::import_op(self.app, self.w(), &owner, &slug, ics.as_bytes())?.0)
    }

    fn search(&self, a: &Map<String, Value>) -> F<Value> {
        let q = SearchQ { q: Some(arg_str(a, "query")?.to_string()), limit: opt_u64(a, "limit")?.map(|l| l as usize) };
        Ok(api::search_op(self.app, self.w(), self.who.which, q)?.0)
    }

    // ---- tasks

    /// Busy spans (UTC) of the given people over a range, merged.
    fn busy(&self, subs: &[String], from: DateTime<Utc>, to: DateTime<Utc>) -> F<Vec<(DateTime<Utc>, DateTime<Utc>)>> {
        let v = api::freebusy_op(self.app, FreeBusyQ { from: Some(rfc(from)), to: Some(rfc(to)), people: Some(subs.join(",")) })?.0;
        let mut spans: Vec<(DateTime<Utc>, DateTime<Utc>)> = vec![];
        for p in v["people"].as_array().into_iter().flatten() {
            for b in p["busy"].as_array().into_iter().flatten() {
                if let (Some(s), Some(e)) = (b["start"].as_str().and_then(model::api_instant), b["end"].as_str().and_then(model::api_instant)) {
                    spans.push((s, e));
                }
            }
        }
        Ok(merge(spans))
    }

    fn find_free_time(&self, a: &Map<String, Value>) -> F<Value> {
        let minutes = opt_u64(a, "minutes")?.filter(|m| (5..=1440).contains(m)).ok_or_else(|| Fail::bad("`minutes` is required: 5 to 1440."))? as i64;
        let subs = self.people_subs(a)?;
        let from = match opt_str(a, "from")? {
            Some(f) => instant(f, "from")?,
            None => Utc::now(),
        };
        let to = match opt_str(a, "to")? {
            Some(t) => instant(t, "to")?,
            None => from + Duration::days(14),
        };
        if to <= from || to - from > Duration::days(120) {
            return Err(Fail::bad("`to` must be after `from`, at most 120 days later."));
        }
        let (e, l) = (opt_u64(a, "earliest_hour")?.unwrap_or(8) as u32, opt_u64(a, "latest_hour")?.unwrap_or(21) as u32);
        if e >= l || l > 24 {
            return Err(Fail::bad("`earliest_hour` must be before `latest_hour`."));
        }
        let tz = zone(a, "timezone", self.tz())?;
        let weekdays = opt_bool(a, "weekdays_only")? == Some(true);
        let limit = opt_u64(a, "limit")?.unwrap_or(10).clamp(1, 50) as usize;
        let busy = self.busy(&subs, from, to)?;
        let mut slots = vec![];
        let mut day = from.with_timezone(&tz).date_naive();
        let last = to.with_timezone(&tz).date_naive();
        while day <= last && slots.len() < limit {
            if !(weekdays && day.weekday().number_from_monday() > 5) {
                let (ws, we) = (hour_of(day, e, tz).max(from), hour_of(day, l, tz).min(to));
                for (s, en) in gaps(&busy, ws, we) {
                    if (en - s).num_minutes() >= minutes && slots.len() < limit {
                        slots.push(json!({ "start": rfc(s), "end": rfc(en), "minutes": (en - s).num_minutes() }));
                    }
                }
            }
            day += Duration::days(1);
        }
        let names: Vec<String> = subs.iter().map(|s| self.app.store.person_by_sub(s).map(|(u, n)| if n.is_empty() { u } else { n }).unwrap_or_else(|| s.clone())).collect();
        Ok(json!({ "slots": slots, "count": slots.len(), "people": names }))
    }

    fn plan_week(&self, a: &Map<String, Value>) -> F<Value> {
        let tz = zone(a, "timezone", self.tz())?;
        let day0 = match opt_str(a, "from")? {
            Some(f) => NaiveDate::parse_from_str(f, "%Y-%m-%d").map_err(|_| Fail::bad("`from` must be a date: 2026-12-07."))?,
            None => Utc::now().with_timezone(&tz).date_naive(),
        };
        let (e, l) = (opt_u64(a, "earliest_hour")?.unwrap_or(8) as u32, opt_u64(a, "latest_hour")?.unwrap_or(21) as u32);
        if e >= l || l > 24 {
            return Err(Fail::bad("`earliest_hour` must be before `latest_hour`."));
        }
        let (from, to) = (model::day_start(day0, tz), model::day_start(day0 + Duration::days(7), tz));
        let events = api::events_op(self.app, self.w(), RangeQ { from: Some(rfc(from)), to: Some(rfc(to)), calendars: None })?.0;
        let events: Vec<Value> = events["events"].as_array().cloned().unwrap_or_default().into_iter().map(|e| self.uri_only(e, "event")).collect();
        let reminders: Vec<Value> = api::all_reminders(self.app, self.w(), None)?.into_iter().filter(|r| r["completed"] == false).map(|r| self.uri_only(r, "reminder")).collect();
        let busy = self.busy(&[self.w().sub.clone()], from, to)?;
        let timed = |e: &Value| e["allDay"] == false && e["busy"] == true;
        let span = |e: &Value| Some((e["start"].as_str().and_then(model::api_instant)?, e["end"].as_str().and_then(model::api_instant)?));
        let mut days = vec![];
        for i in 0..7 {
            let d = day0 + Duration::days(i);
            let (ds, de) = (model::day_start(d, tz), model::day_start(d + Duration::days(1), tz));
            let on_day: Vec<Value> = events.iter().filter(|ev| span(ev).is_some_and(|(s, en)| s < de && en > ds)).cloned().collect();
            let due: Vec<Value> = reminders
                .iter()
                .filter(|r| match r["due"].as_str().and_then(model::api_instant) {
                    Some(t) => (t >= ds && t < de) || (i == 0 && t < ds),
                    None => false,
                })
                .cloned()
                .collect();
            let free: Vec<Value> = gaps(&busy, hour_of(d, e, tz), hour_of(d, l, tz)).into_iter().filter(|(s, en)| (*en - *s).num_minutes() >= 30).map(|(s, en)| json!({ "start": rfc(s), "end": rfc(en), "minutes": (en - s).num_minutes() })).collect();
            let busy_minutes: i64 = busy.iter().filter(|(s, en)| *s < de && *en > ds).map(|(s, en)| ((*en).min(de) - (*s).max(ds)).num_minutes()).sum();
            days.push(json!({ "date": d.format("%Y-%m-%d").to_string(), "events": on_day, "reminders": due, "free": free, "busyMinutes": busy_minutes }));
        }
        let mut conflicts: Vec<Vec<String>> = vec![];
        let timed_events: Vec<&Value> = events.iter().filter(|ev| timed(ev)).collect();
        for (i, x) in timed_events.iter().enumerate() {
            for y in &timed_events[i + 1..] {
                if let (Some((xs, xe)), Some((ys, ye))) = (span(x), span(y))
                    && xs < ye
                    && ys < xe
                {
                    conflicts.push(vec![x["id"].as_str().unwrap_or_default().to_string(), y["id"].as_str().unwrap_or_default().to_string()]);
                }
            }
        }
        Ok(json!({ "from": rfc(from), "to": rfc(to), "days": days, "conflicts": conflicts }))
    }

    // ---- reminders

    fn list_reminders(&self, a: &Map<String, Value>) -> F<Value> {
        let tz = zone(a, "timezone", self.tz())?;
        let smart = opt_str(a, "smart")?.map(str::to_string);
        if smart.as_deref().is_some_and(|s| !["today", "scheduled", "flagged", "completed", "all"].contains(&s)) {
            return Err(Fail::bad("`smart` must be today, scheduled, flagged, completed or all."));
        }
        let q = RemindersQ { list: opt_str(a, "list")?.map(str::to_string), smart: smart.clone(), tz: Some(tz.name().to_string()) };
        let mut v = api::reminders_op(self.app, self.w(), q)?.0["reminders"].as_array().cloned().unwrap_or_default();
        // open ones unless asked otherwise (a smart list decides for itself)
        let completed = opt_bool(a, "completed")?;
        if smart.is_none() || completed.is_some() {
            let want = completed.unwrap_or(false);
            v.retain(|r| r["completed"] == want);
        }
        if let Some(b) = opt_str(a, "due_before")? {
            let b = instant(b, "due_before")?;
            v.retain(|r| r["due"].as_str().and_then(model::api_instant).is_some_and(|d| d < b));
        }
        if let Some(b) = opt_str(a, "due_after")? {
            let b = instant(b, "due_after")?;
            v.retain(|r| r["due"].as_str().and_then(model::api_instant).is_some_and(|d| d > b));
        }
        if let Some(f) = opt_bool(a, "flagged")? {
            v.retain(|r| r["flagged"] == f);
        }
        if let Some(p) = opt_str(a, "assignee")? {
            let sub = self.person(p)?;
            v.retain(|r| r["assignee"]["sub"] == sub.as_str());
        }
        if let Some(t) = opt_str(a, "query")? {
            let t = t.to_lowercase();
            v.retain(|r| r["title"].as_str().is_some_and(|x| x.to_lowercase().contains(&t)) || r["notes"].as_str().is_some_and(|x| x.to_lowercase().contains(&t)));
        }
        let (start, take) = (opt_str(a, "cursor")?.and_then(|c| c.parse::<usize>().ok()).unwrap_or(0), opt_u64(a, "limit")?.unwrap_or(20).clamp(1, 100) as usize);
        let total = v.len();
        let page: Vec<Value> = v.into_iter().skip(start).take(take).map(|r| self.uri_only(r, "reminder")).collect();
        let mut out = json!({ "reminders": page, "count": total });
        if start + take < total {
            out["nextCursor"] = json!((start + take).to_string());
        }
        Ok(out)
    }

    fn get_reminder(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let r = api::reminder_op(self.app, self.w(), &o, &s, &n)?.0;
        Ok(one("reminder", self.decorate(r, "reminder")))
    }

    fn create_reminder(&self, a: &Map<String, Value>) -> F<Value> {
        arg_str(a, "title")?;
        let mut b = body_of(a, &[]);
        if opt_str(a, "list")?.is_none() {
            b["list"] = json!(format!("{}/reminders", self.w().username));
        }
        if let Some(who) = opt_str(a, "assignee")? {
            b["assignee"] = json!(self.person(who)?);
        }
        let r = api::new_reminder_op(self.app, self.w(), &b, Some(&self.who.actor()))?.0;
        Ok(one("reminder", self.decorate(r, "reminder")))
    }

    fn change_reminder(&self, a: &Map<String, Value>, b: Value) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        let r = api::change_reminder_op(self.app, self.w(), &o, &s, &n, &b, Some(&self.who.actor()))?.0;
        Ok(one("reminder", self.decorate(r, "reminder")))
    }

    fn update_reminder(&self, a: &Map<String, Value>) -> F<Value> {
        let mut b = body_of(a, &["id"]);
        if let Some(who) = opt_str(a, "assignee")? {
            b["assignee"] = json!(self.person(who)?);
        }
        self.change_reminder(a, b)
    }

    fn complete(&self, a: &Map<String, Value>) -> F<Value> {
        let done = opt_bool(a, "completed")?.unwrap_or(true);
        self.change_reminder(a, json!({ "completed": done }))
    }

    fn assign(&self, a: &Map<String, Value>) -> F<Value> {
        let who = match opt_str(a, "assignee")? {
            Some(w) => json!(self.person(w)?),
            None => Value::Null,
        };
        self.change_reminder(a, json!({ "assignee": who }))
    }

    fn delete_reminder(&self, a: &Map<String, Value>) -> F<Value> {
        let (o, s, n) = split3(arg_str(a, "id")?)?;
        Ok(api::delete_reminder_op(self.app, self.w(), &o, &s, &n)?.0)
    }

    fn triage(&self, a: &Map<String, Value>) -> F<Value> {
        let tz = zone(a, "timezone", self.tz())?;
        let per_day = opt_u64(a, "per_day")?.unwrap_or(3).clamp(1, 20) as usize;
        let undated = opt_bool(a, "include_undated")? == Some(true);
        let today = Utc::now().with_timezone(&tz).date_naive();
        let day_start = model::day_start(today, tz);
        let mut late: Vec<(u8, DateTime<Utc>, Value)> = vec![];
        let mut none: Vec<Value> = vec![];
        for r in api::all_reminders(self.app, self.w(), None)?.into_iter().filter(|r| r["completed"] == false) {
            let r = self.uri_only(r, "reminder");
            // 1 high, 5 medium, 9 low, 0 none
            let rank = match r["priority"].as_u64().unwrap_or(0) {
                0 => 4,
                p => p as u8,
            };
            match r["due"].as_str().and_then(model::api_instant) {
                Some(d) if d < day_start => late.push((rank, d, r)),
                Some(_) => {}
                None => none.push(r),
            }
        }
        late.sort_by_key(|(rank, d, _)| (*rank, *d));
        let mut cursor = today;
        let mut used = 0;
        let mut next_date = |high: bool| -> NaiveDate {
            if high {
                return today;
            }
            loop {
                if cursor.weekday().number_from_monday() > 5 {
                    cursor += Duration::days(1);
                    used = 0;
                    continue;
                }
                if used < per_day {
                    used += 1;
                    return cursor;
                }
                cursor += Duration::days(1);
                used = 0;
            }
        };
        let overdue: Vec<Value> = late
            .into_iter()
            .map(|(rank, d, r)| {
                let days = (day_start - d).num_days().max(1);
                let when = next_date(rank == 1);
                json!({ "reminder": r, "daysOverdue": days, "suggestedDue": when.format("%Y-%m-%d").to_string() })
            })
            .collect();
        let undated_out: Vec<Value> = if undated { none.into_iter().map(|r| { let when = next_date(false); json!({ "reminder": r, "suggestedDue": when.format("%Y-%m-%d").to_string() }) }).collect() } else { vec![] };
        Ok(json!({ "today": today.format("%Y-%m-%d").to_string(), "count": overdue.len(), "overdue": overdue, "undated": undated_out }))
    }
}

// ---------------------------------------------------------------------------------- time helpers

type Span = (DateTime<Utc>, DateTime<Utc>);

/// Overlapping or touching spans joined, in order.
fn merge(mut v: Vec<Span>) -> Vec<Span> {
    v.sort();
    let mut out: Vec<Span> = vec![];
    for (s, e) in v {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// `hour:00` local on `day` (24 is the next midnight).
fn hour_of(day: NaiveDate, hour: u32, tz: chrono_tz::Tz) -> DateTime<Utc> {
    if hour >= 24 {
        return model::day_start(day + Duration::days(1), tz);
    }
    use chrono::TimeZone;
    tz.from_local_datetime(&day.and_hms_opt(hour, 0, 0).unwrap()).earliest().map(|t| t.with_timezone(&Utc)).unwrap_or_else(|| model::day_start(day, tz) + Duration::hours(hour as i64))
}

/// What is left of `[from, to)` when the (merged, sorted) `busy` spans are taken out.
fn gaps(busy: &[Span], from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Span> {
    let mut out = vec![];
    let mut at = from;
    for (s, e) in busy {
        if *e <= at {
            continue;
        }
        if *s >= to {
            break;
        }
        if *s > at {
            out.push((at, *s));
        }
        at = at.max(*e);
    }
    if at < to {
        out.push((at, to));
    }
    out
}

// ---------------------------------------------------------------------------------- resources

/// Percent-decoded `ownwing://<app>/<kind>/<id>` → (kind, id).
fn parse_uri(which: Which, uri: &str) -> F<(String, String)> {
    ownwing::agent::parse_resource_uri(uri, which.id()).ok_or_else(Fail::not_found)
}

pub fn list_resources(app: &Arc<App>, who: &Caller) -> F<Vec<Resource>> {
    app.store.seen(&who.who)?;
    app.store.ensure_defaults(&who.who)?;
    let t = Tools { app, who };
    let mut out = vec![];
    if who.which == Which::Calendar {
        for c in t.list_collections("calendars", "events")?["calendars"].as_array().into_iter().flatten() {
            let (Some(id), Some(name)) = (c["id"].as_str(), c["name"].as_str()) else { continue };
            if id.starts_with('_') && !id.contains('/') {
                continue;
            }
            out.push(Resource::new(ownwing::agent::resource_uri("calendar", "calendar", id), name.to_string()).with_mime_type("application/json").with_description("A calendar and its events in the next 30 days"));
        }
    } else {
        for c in t.list_collections("lists", "reminders")?["lists"].as_array().into_iter().flatten() {
            let (Some(id), Some(name)) = (c["id"].as_str(), c["name"].as_str()) else { continue };
            out.push(Resource::new(ownwing::agent::resource_uri("reminders", "list", id), name.to_string()).with_mime_type("application/json").with_description("A reminder list and its open reminders"));
        }
    }
    Ok(out)
}

/// What a resource holds, as JSON text (cut at 256 KB).
pub fn read_resource(app: &Arc<App>, who: &Caller, uri: &str) -> F<String> {
    let (kind, id) = parse_uri(who.which, uri)?;
    let t = Tools { app, who };
    let v = match (who.which, kind.as_str()) {
        (Which::Calendar, "event") => t.get_event(&Map::from_iter([("id".to_string(), json!(id))]))?["event"].clone(),
        (Which::Reminders, "reminder") => t.get_reminder(&Map::from_iter([("id".to_string(), json!(id))]))?["reminder"].clone(),
        (Which::Calendar, "calendar") => {
            let (o, s) = split2(&id)?;
            let c = app.store.coll(&who.who, &o, &s)?;
            let mut v = t.list_collections("calendars", "events")?["calendars"].as_array().and_then(|l| l.iter().find(|x| x["id"] == id.as_str()).cloned()).unwrap_or(Value::Null);
            if c.meta.kind != "events" {
                return Err(Fail::not_found());
            }
            let now = Utc::now();
            let q = RangeQ { from: Some(rfc(now)), to: Some(rfc(now + Duration::days(30))), calendars: Some(id.clone()) };
            v["events"] = api::events_op(app, &who.who, q)?.0["events"].clone();
            v
        }
        (Which::Reminders, "list") => {
            let (o, s) = split2(&id)?;
            if app.store.coll(&who.who, &o, &s)?.meta.kind != "reminders" {
                return Err(Fail::not_found());
            }
            let mut v = t.list_collections("lists", "reminders")?["lists"].as_array().and_then(|l| l.iter().find(|x| x["id"] == id.as_str()).cloned()).unwrap_or(Value::Null);
            v["reminders"] = json!(api::reminders_op(app, &who.who, RemindersQ { list: Some(id.clone()), smart: None, tz: None })?.0["reminders"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| r["completed"] == false).collect::<Vec<_>>());
            v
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

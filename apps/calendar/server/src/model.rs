//! Events and reminders: between their `.ics` files and the API's JSON (packages/contracts/calendar).
use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use serde_json::{Value, json};

use crate::ical::{self, Comp, Prop, When};
use crate::recur;

pub const PRODID: &str = "-//OwnWing//Calendar//EN";

/// The VEVENTs or VTODOs of a file: the series (no RECURRENCE-ID) and its changed occurrences.
pub struct Parts<'a> {
    pub master: Option<&'a Comp>,
    pub overrides: Vec<&'a Comp>,
}

pub fn items(cal: &[Comp]) -> impl Iterator<Item = &Comp> {
    cal.iter().flat_map(|c| c.comps.iter()).filter(|c| c.name == "VEVENT" || c.name == "VTODO")
}

pub fn parts(cal: &[Comp]) -> Parts<'_> {
    let mut p = Parts { master: None, overrides: vec![] };
    for c in items(cal) {
        if c.prop("RECURRENCE-ID").is_some() {
            p.overrides.push(c);
        } else if p.master.is_none() {
            p.master = Some(c);
        }
    }
    p
}

/// The one UID of a file (an `.ics` the DAV layer takes must have exactly one).
pub fn uid_of(cal: &[Comp]) -> Result<String, String> {
    let mut uids: Vec<String> = items(cal).filter_map(|c| c.text("UID")).collect();
    uids.dedup();
    match uids.as_slice() {
        [u] if !u.is_empty() => Ok(u.clone()),
        [] => Err("no UID".into()),
        _ => Err("more than one UID in one object".into()),
    }
}

/// Start and end of a VEVENT (end exclusive; a missing end: a day for a date, none for a time).
pub fn span(c: &Comp) -> Option<(When, When)> {
    let s = c.prop("DTSTART").and_then(ical::when_of)?;
    let e = if let Some(e) = c.prop("DTEND").or_else(|| c.prop("DUE")).and_then(ical::when_of) {
        e
    } else if let Some(d) = c.prop("DURATION").and_then(|p| ical::duration_secs(&p.value)) {
        shift(&s, d)
    } else if s.is_date() {
        shift(&s, 86_400)
    } else {
        s
    };
    Some((s, e))
}

pub fn shift(w: &When, secs: i64) -> When {
    match w {
        When::Date(d) => When::Date(*d + Duration::days(secs.div_euclid(86_400))),
        When::At(t, tz) => When::At(*t + Duration::seconds(secs), *tz),
    }
}

pub fn dur(s: &When, e: &When) -> i64 {
    (e.utc() - s.utc()).num_seconds().max(0)
}

/// One occurrence: the component that describes it, its original start (repeating only), its span.
pub struct Occ<'a> {
    pub comp: &'a Comp,
    pub recurrence: Option<When>,
    pub start: When,
    pub end: When,
}

/// The occurrences of an event file overlapping [from, to).
pub fn occurrences(cal: &[Comp], from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Occ<'_>> {
    let p = parts(cal);
    let mut out = Vec::new();
    let overridden: Vec<DateTime<Utc>> = p.overrides.iter().filter_map(|o| o.prop("RECURRENCE-ID").and_then(ical::when_of)).map(|w| w.utc()).collect();
    if let Some(m) = p.master
        && let Some((s, e)) = span(m)
    {
        let rule = m.prop("RRULE").and_then(|r| recur::parse(&r.value));
        let ex: Vec<When> = m.props_named("EXDATE").flat_map(ical::whens_of).collect();
        let rd: Vec<When> = m.props_named("RDATE").flat_map(ical::whens_of).collect();
        let repeating = rule.is_some() || !rd.is_empty();
        let d = dur(&s, &e);
        for w in recur::expand(&s, rule.as_ref(), &rd, &ex, d, from, to) {
            if overridden.contains(&w.utc()) {
                continue;
            }
            out.push(Occ { comp: m, recurrence: repeating.then_some(w), start: w, end: shift(&w, d) });
        }
    }
    for o in p.overrides {
        let (Some(r), Some((s, e))) = (o.prop("RECURRENCE-ID").and_then(ical::when_of), span(o)) else { continue };
        if s.utc() < to && e.utc().max(s.utc() + Duration::seconds(1)) > from {
            out.push(Occ { comp: o, recurrence: Some(r), start: s, end: e });
        }
    }
    out.sort_by_key(|o| o.start.utc());
    out
}

/// When an event file's last occurrence ends (`None`: never), for the index.
pub fn file_until(cal: &[Comp]) -> Option<i64> {
    let p = parts(cal);
    let mut until: Option<DateTime<Utc>> = None;
    if let Some(m) = p.master
        && let Some((s, e)) = span(m)
    {
        let rule = m.prop("RRULE").and_then(|r| recur::parse(&r.value));
        let rd: Vec<When> = m.props_named("RDATE").flat_map(ical::whens_of).collect();
        until = Some(recur::series_end(&s, rule.as_ref(), &rd, dur(&s, &e))?);
    }
    for o in p.overrides {
        if let Some((_, e)) = span(o) {
            until = Some(until.map_or(e.utc(), |u| u.max(e.utc())));
        }
    }
    until.map(|u| u.timestamp_millis())
}

pub fn file_start(cal: &[Comp]) -> Option<i64> {
    let p = parts(cal);
    let mut s = p.master.and_then(|m| m.prop("DTSTART").or_else(|| m.prop("DUE"))).and_then(ical::when_of).map(|w| w.utc());
    for o in p.overrides {
        if let Some(w) = o.prop("DTSTART").and_then(ical::when_of) {
            s = Some(s.map_or(w.utc(), |x| x.min(w.utc())));
        }
    }
    s.map(|t| t.timestamp_millis())
}

fn stamp(c: &Comp, n: &str) -> Value {
    c.prop(n).and_then(ical::when_of).map(|w| json!(w.utc().timestamp_millis())).unwrap_or(Value::Null)
}

/// The repeat rule as the editors show it.
pub fn repeat_json(rule: Option<&str>) -> Value {
    let Some(r) = rule.and_then(recur::parse) else { return Value::Null };
    let freq = match r.freq {
        recur::Freq::Daily => "daily",
        recur::Freq::Weekly => "weekly",
        recur::Freq::Monthly => "monthly",
        recur::Freq::Yearly => "yearly",
    };
    let by_day: Vec<String> = r.by_day.iter().map(|(n, d)| if *n == 0 { recur::day_code(*d).to_string() } else { format!("{n}{}", recur::day_code(*d)) }).collect();
    json!({ "freq": freq, "interval": r.interval, "byDay": by_day, "byMonthDay": r.by_month_day, "byMonth": r.by_month,
            "count": r.count, "until": r.until.map(|u| u.api()) })
}

/// The person an ORGANIZER or ATTENDEE names: OwnWing's own `X-OWNWING-SUB`, or `urn:ownwing:sub:`.
pub fn sub_of(p: &Prop) -> Option<String> {
    p.param("X-OWNWING-SUB").map(str::to_string).or_else(|| p.value.strip_prefix("urn:ownwing:sub:").map(str::to_string))
}

pub fn status_of(p: &Prop) -> &'static str {
    match p.param("PARTSTAT").unwrap_or("NEEDS-ACTION").to_ascii_uppercase().as_str() {
        "ACCEPTED" => "accepted",
        "DECLINED" => "declined",
        "TENTATIVE" => "tentative",
        _ => "needs-action",
    }
}

/// The ids an object is known by in the API.
pub struct Ids<'a> {
    pub calendar: &'a str,
    pub name: &'a str,
    pub etag: &'a str,
    pub readonly: bool,
    pub me: &'a str,
}

pub fn event_json(ids: &Ids, occ: &Occ, master: Option<&Comp>) -> Value {
    let c = occ.comp;
    let rule_src = master.unwrap_or(c);
    let rrule = rule_src.prop("RRULE").map(|p| p.value.clone());
    // the occurrences taken out of a repeating event (EXDATE), as `occurrence` writes them
    let exdates: Vec<String> = rule_src.props_named("EXDATE").flat_map(ical::whens_of).map(|w| w.api()).collect();
    let alerts: Vec<Value> = c
        .comps
        .iter()
        .filter(|a| a.name == "VALARM")
        .filter_map(|a| a.prop("TRIGGER"))
        .filter(|t| t.param("VALUE").is_none_or(|v| !v.eq_ignore_ascii_case("DATE-TIME")))
        .filter_map(|t| ical::duration_secs(&t.value))
        .map(|s| json!({ "before": -s }))
        .collect();
    let attendees: Vec<Value> = c.props_named("ATTENDEE").filter_map(|a| sub_of(a).map(|s| json!({ "sub": s, "name": a.param("CN").unwrap_or(""), "status": status_of(a) }))).collect();
    let my = c.props_named("ATTENDEE").find(|a| sub_of(a).as_deref() == Some(ids.me)).map(status_of);
    let organizer = c.prop("ORGANIZER").and_then(|o| sub_of(o).map(|s| json!({ "sub": s, "name": o.param("CN").unwrap_or("") })));
    json!({
        "id": format!("{}/{}", ids.calendar, ids.name),
        "uid": c.text("UID").unwrap_or_default(),
        "calendar": ids.calendar,
        "title": c.text("SUMMARY").unwrap_or_default(),
        "start": occ.start.api(),
        "end": occ.end.api(),
        "allDay": occ.start.is_date(),
        "timeZone": occ.start.tz().map(|z| z.name().to_string()),
        "location": c.text("LOCATION").unwrap_or_default(),
        "notes": c.text("DESCRIPTION").unwrap_or_default(),
        "url": c.text("URL").unwrap_or_default(),
        "repeat": repeat_json(rrule.as_deref()),
        "rrule": rrule,
        "occurrence": occ.recurrence.map(|r| r.api()),
        "exdates": exdates,
        "alerts": alerts,
        "organizer": organizer,
        "attendees": attendees,
        "myStatus": my,
        "busy": c.text("TRANSP").is_none_or(|t| !t.eq_ignore_ascii_case("TRANSPARENT")),
        "readonly": ids.readonly,
        "etag": ids.etag,
        "created": stamp(c, "CREATED"),
        "updated": if c.prop("LAST-MODIFIED").is_some() { stamp(c, "LAST-MODIFIED") } else { stamp(c, "DTSTAMP") },
    })
}

pub fn reminder_json(ids: &Ids, c: &Comp) -> Value {
    let due = c.prop("DUE").and_then(ical::when_of);
    let completed = c.text("STATUS").is_some_and(|s| s.eq_ignore_ascii_case("COMPLETED")) || c.prop("COMPLETED").is_some();
    let rrule = c.prop("RRULE").map(|p| p.value.clone());
    let assignee = c.prop("ATTENDEE").and_then(|a| sub_of(a).map(|s| json!({ "sub": s, "name": a.param("CN").unwrap_or("") })));
    json!({
        "id": format!("{}/{}", ids.calendar, ids.name),
        "uid": c.text("UID").unwrap_or_default(),
        "list": ids.calendar,
        "title": c.text("SUMMARY").unwrap_or_default(),
        "notes": c.text("DESCRIPTION").unwrap_or_default(),
        "due": due.map(|d| d.api()),
        "allDay": due.is_some_and(|d| d.is_date()),
        "priority": c.text("PRIORITY").and_then(|p| p.trim().parse::<u8>().ok()).map(priority_bucket).unwrap_or(0),
        "flagged": flagged(c),
        "order": c.text("X-APPLE-SORT-ORDER").and_then(|o| o.trim().parse::<i64>().ok()),
        "completed": completed,
        "completedAt": if completed { stamp(c, "COMPLETED") } else { Value::Null },
        "parent": c.props_named("RELATED-TO").find(|r| r.param("RELTYPE").is_none_or(|t| t.eq_ignore_ascii_case("PARENT"))).map(|r| ical::unescape(&r.value)),
        "assignee": assignee,
        "repeat": repeat_json(rrule.as_deref()),
        "rrule": rrule,
        "url": c.text("URL").unwrap_or_default(),
        "etag": ids.etag,
        "created": stamp(c, "CREATED"),
        "updated": if c.prop("LAST-MODIFIED").is_some() { stamp(c, "LAST-MODIFIED") } else { stamp(c, "DTSTAMP") },
    })
}

/// iCalendar's 1–9 into the three the apps show (1 high, 5 medium, 9 low).
fn priority_bucket(p: u8) -> u8 {
    match p {
        0 => 0,
        1..=4 => 1,
        5 => 5,
        _ => 9,
    }
}

pub fn flagged(c: &Comp) -> bool {
    c.text("X-OWNWING-FLAGGED").is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("TRUE"))
}

pub fn now_stamp() -> String {
    Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

/// A new VCALENDAR holding one component.
pub fn wrap(item: Comp) -> Vec<Comp> {
    let mut cal = Comp::new("VCALENDAR");
    cal.props.push(Prop::new("VERSION", "2.0"));
    cal.props.push(Prop::new("PRODID", PRODID));
    cal.comps.push(item);
    vec![cal]
}

/// Someone in the household, for ATTENDEE and ORGANIZER.
pub fn person_prop(name: &str, sub: &str, display: &str) -> Prop {
    Prop::new(name, &format!("urn:ownwing:sub:{sub}")).with_param("CN", display).with_param("X-OWNWING-SUB", sub)
}

/// Applies the API's event fields to a VEVENT. Errors are the field at fault.
pub fn apply_event(c: &mut Comp, b: &Value, people: &dyn Fn(&str) -> Option<String>, me: (&str, &str)) -> Result<(), &'static str> {
    let tz: Option<Tz> = match b.get("timeZone") {
        Some(Value::String(z)) if !z.is_empty() => Some(z.parse().map_err(|_| "timeZone")?),
        Some(_) => None,
        None => c.prop("DTSTART").and_then(ical::when_of).and_then(|w| w.tz()),
    };
    if let Some(t) = b.get("title").and_then(Value::as_str) {
        c.set_text("SUMMARY", t.trim());
    }
    for (k, prop) in [("location", "LOCATION"), ("notes", "DESCRIPTION"), ("url", "URL")] {
        if let Some(v) = b.get(k).and_then(Value::as_str) {
            c.set_text(prop, v);
        }
    }
    let all_day = b.get("allDay").and_then(Value::as_bool);
    if let Some(s) = b.get("start").and_then(Value::as_str) {
        let s = ical::parse_api(s, tz).ok_or("start")?;
        let s = if all_day == Some(true) { When::Date(s.utc().date_naive()) } else { s };
        c.set(Some(s.prop("DTSTART")), "DTSTART");
    }
    if let Some(e) = b.get("end").and_then(Value::as_str) {
        let e = ical::parse_api(e, tz).ok_or("end")?;
        let e = if all_day == Some(true) { When::Date(e.utc().date_naive()) } else { e };
        c.remove("DURATION");
        c.set(Some(e.prop("DTEND")), "DTEND");
    } else if b.get("timeZone").is_some()
        && let Some(e) = c.prop("DTEND").and_then(ical::when_of)
    {
        // a new zone, same moments
        let e = match e {
            When::At(t, _) => When::At(t, tz),
            d => d,
        };
        c.set(Some(e.prop("DTEND")), "DTEND");
    }
    if b.get("timeZone").is_some()
        && b.get("start").is_none()
        && let Some(When::At(t, _)) = c.prop("DTSTART").and_then(ical::when_of)
    {
        c.set(Some(When::At(t, tz).prop("DTSTART")), "DTSTART");
    }
    let (s, e) = span(c).ok_or("start")?;
    if e.utc() < s.utc() {
        return Err("end");
    }
    match b.get("rrule") {
        Some(Value::String(r)) if !r.trim().is_empty() => {
            let r = r.trim().trim_start_matches("RRULE:");
            recur::parse(r).ok_or("rrule")?;
            c.set(Some(Prop::new("RRULE", r)), "RRULE");
        }
        Some(Value::Null) | Some(Value::String(_)) => {
            c.remove("RRULE");
            c.remove("EXDATE");
        }
        _ => {}
    }
    if let Some(Value::Array(alerts)) = b.get("alerts") {
        c.comps.retain(|a| a.name != "VALARM");
        for a in alerts {
            let before = a.get("before").and_then(Value::as_i64).ok_or("alerts")?;
            let mut al = Comp::new("VALARM");
            al.props.push(Prop::new("ACTION", "DISPLAY"));
            al.props.push(Prop::new("DESCRIPTION", &ical::escape(&c.text("SUMMARY").unwrap_or_default())));
            al.props.push(Prop::new("TRIGGER", &ical::duration_text(-before)));
            c.comps.push(al);
        }
    }
    if let Some(busy) = b.get("busy").and_then(Value::as_bool) {
        c.set(Some(Prop::new("TRANSP", if busy { "OPAQUE" } else { "TRANSPARENT" })), "TRANSP");
    }
    if let Some(Value::Array(subs)) = b.get("attendees") {
        let old: Vec<Prop> = c.props_named("ATTENDEE").cloned().collect();
        c.remove("ATTENDEE");
        let subs: Vec<String> = subs.iter().filter_map(|v| v.as_str().map(str::to_string).or_else(|| v.get("sub").and_then(Value::as_str).map(str::to_string))).collect();
        if subs.is_empty() {
            c.remove("ORGANIZER");
        } else {
            if c.prop("ORGANIZER").is_none() {
                c.props.push(person_prop("ORGANIZER", me.0, me.1));
            }
            for s in subs {
                let kept = old.iter().find(|p| sub_of(p).as_deref() == Some(s.as_str())).cloned();
                let p = match kept {
                    Some(p) => p,
                    None => {
                        let name = people(&s).ok_or("attendees")?;
                        let status = if s == me.0 { "ACCEPTED" } else { "NEEDS-ACTION" };
                        person_prop("ATTENDEE", &s, &name).with_param("PARTSTAT", status).with_param("ROLE", "REQ-PARTICIPANT")
                    }
                };
                c.props.push(p);
            }
        }
    }
    touch(c);
    Ok(())
}

/// Applies the API's reminder fields to a VTODO.
pub fn apply_reminder(c: &mut Comp, b: &Value, people: &dyn Fn(&str) -> Option<String>) -> Result<(), &'static str> {
    if let Some(t) = b.get("title").and_then(Value::as_str) {
        c.set_text("SUMMARY", t.trim());
    }
    for (k, prop) in [("notes", "DESCRIPTION"), ("url", "URL")] {
        if let Some(v) = b.get(k).and_then(Value::as_str) {
            c.set_text(prop, v);
        }
    }
    match b.get("due") {
        Some(Value::String(d)) if !d.is_empty() => {
            let w = ical::parse_api(d, None).ok_or("due")?;
            let w = if b.get("allDay").and_then(Value::as_bool) == Some(true) { When::Date(w.utc().date_naive()) } else { w };
            c.set(Some(w.prop("DUE")), "DUE");
        }
        Some(Value::Null) | Some(Value::String(_)) => {
            c.remove("DUE");
            c.remove("DTSTART");
        }
        _ => {}
    }
    if let Some(p) = b.get("priority").and_then(Value::as_u64) {
        if !matches!(p, 0 | 1 | 5 | 9) {
            return Err("priority");
        }
        if p == 0 { c.remove("PRIORITY") } else { c.set(Some(Prop::new("PRIORITY", &p.to_string())), "PRIORITY") }
    }
    if let Some(f) = b.get("flagged").and_then(Value::as_bool) {
        if f { c.set(Some(Prop::new("X-OWNWING-FLAGGED", "1")), "X-OWNWING-FLAGGED") } else { c.remove("X-OWNWING-FLAGGED") }
    }
    // the hand-made order inside a list (Apple's own property, so its Reminders keeps the order too)
    match b.get("order") {
        Some(Value::Number(n)) => c.set(Some(Prop::new("X-APPLE-SORT-ORDER", &n.as_i64().ok_or("order")?.to_string())), "X-APPLE-SORT-ORDER"),
        Some(Value::Null) => c.remove("X-APPLE-SORT-ORDER"),
        Some(_) => return Err("order"),
        None => {}
    }
    match b.get("parent") {
        Some(Value::String(p)) if !p.is_empty() => c.set(Some(Prop::new("RELATED-TO", &ical::escape(p)).with_param("RELTYPE", "PARENT")), "RELATED-TO"),
        Some(Value::Null) | Some(Value::String(_)) => c.remove("RELATED-TO"),
        _ => {}
    }
    match b.get("assignee") {
        Some(Value::Null) => c.remove("ATTENDEE"),
        Some(v) => {
            let s = v.as_str().or_else(|| v.get("sub").and_then(Value::as_str)).ok_or("assignee")?;
            if s.is_empty() {
                c.remove("ATTENDEE");
            } else {
                let name = people(s).ok_or("assignee")?;
                c.set(Some(person_prop("ATTENDEE", s, &name)), "ATTENDEE");
            }
        }
        None => {}
    }
    match b.get("rrule") {
        Some(Value::String(r)) if !r.trim().is_empty() => {
            let r = r.trim().trim_start_matches("RRULE:");
            recur::parse(r).ok_or("rrule")?;
            c.set(Some(Prop::new("RRULE", r)), "RRULE");
        }
        Some(Value::Null) | Some(Value::String(_)) => c.remove("RRULE"),
        _ => {}
    }
    if let Some(done) = b.get("completed").and_then(Value::as_bool) {
        set_completed(c, done);
    }
    touch(c);
    Ok(())
}

/// Ticks a reminder off (or back on). A repeating one with a due date moves on to its next one
/// and stays open, like the phones do.
pub fn set_completed(c: &mut Comp, done: bool) {
    if done
        && let (Some(r), Some(due)) = (c.prop("RRULE").and_then(|r| recur::parse(&r.value)), c.prop("DUE").and_then(ical::when_of))
    {
        let far = due.utc() + Duration::days(366 * 30);
        let next = recur::expand(&due, Some(&r), &[], &[], 0, due.utc() + Duration::seconds(1), far).into_iter().find(|w| w.utc() > due.utc());
        if let Some(n) = next {
            c.set(Some(n.prop("DUE")), "DUE");
            if let Some(s) = c.prop("DTSTART").and_then(ical::when_of) {
                let d = dur(&due, &n);
                c.set(Some(shift(&s, d).prop("DTSTART")), "DTSTART");
            }
            return;
        }
    }
    if done {
        c.set(Some(Prop::new("STATUS", "COMPLETED")), "STATUS");
        c.set(Some(Prop::new("COMPLETED", &now_stamp())), "COMPLETED");
        c.set(Some(Prop::new("PERCENT-COMPLETE", "100")), "PERCENT-COMPLETE");
    } else {
        c.set(Some(Prop::new("STATUS", "NEEDS-ACTION")), "STATUS");
        c.remove("COMPLETED");
        c.remove("PERCENT-COMPLETE");
    }
}

/// Who made the last change when it was a coding agent ("Alice, through Claude Code"): kept in the
/// item as `X-OWNWING-CHANGED-BY`, gone again with the next change a person makes.
pub fn set_actor(c: &mut Comp, actor: Option<&str>) {
    match actor {
        Some(a) => c.set(Some(Prop::new("X-OWNWING-CHANGED-BY", &ical::escape(a))), "X-OWNWING-CHANGED-BY"),
        None => c.remove("X-OWNWING-CHANGED-BY"),
    }
}

pub fn actor_of(c: &Comp) -> Option<String> {
    c.text("X-OWNWING-CHANGED-BY").filter(|a| !a.is_empty())
}

pub fn touch(c: &mut Comp) {
    let now = now_stamp();
    c.set(Some(Prop::new("DTSTAMP", &now)), "DTSTAMP");
    c.set(Some(Prop::new("LAST-MODIFIED", &now)), "LAST-MODIFIED");
    let seq = c.text("SEQUENCE").and_then(|s| s.parse::<u32>().ok()).map_or(0, |s| s + 1);
    c.set(Some(Prop::new("SEQUENCE", &seq.to_string())), "SEQUENCE");
}

pub fn new_item(kind: &str, uid: &str) -> Comp {
    let mut c = Comp::new(kind);
    c.props.push(Prop::new("UID", uid));
    c.props.push(Prop::new("CREATED", &now_stamp()));
    if kind == "VTODO" {
        c.props.push(Prop::new("STATUS", "NEEDS-ACTION"));
    }
    c
}

/// A date for the API's `from` / `to`: RFC 3339 or a day (its midnight UTC).
pub fn api_instant(s: &str) -> Option<DateTime<Utc>> {
    ical::parse_api(s, None).map(|w| w.utc())
}

pub fn day_start(d: NaiveDate, tz: Tz) -> DateTime<Utc> {
    use chrono::TimeZone;
    tz.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap()).earliest().map(|t| t.with_timezone(&Utc)).unwrap_or_else(|| Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIES: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:s1\r\nDTSTART;TZID=America/Toronto:20261207T093000\r\nDTEND;TZID=America/Toronto:20261207T094500\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR\r\nEXDATE;TZID=America/Toronto:20261209T093000\r\nSUMMARY:Stand-up\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s1\r\nRECURRENCE-ID;TZID=America/Toronto:20261211T093000\r\nDTSTART;TZID=America/Toronto:20261211T110000\r\nDTEND;TZID=America/Toronto:20261211T111500\r\nSUMMARY:Stand-up (late)\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn a_series_with_an_exception_and_an_exdate() {
        let cal = ical::parse(SERIES).unwrap();
        let occ = occurrences(&cal, utc("2026-12-07T00:00:00Z"), utc("2026-12-14T00:00:00Z"));
        let v: Vec<(String, String)> = occ.iter().map(|o| (o.start.api(), o.comp.text("SUMMARY").unwrap())).collect();
        assert_eq!(v, [("2026-12-07T14:30:00Z".into(), "Stand-up".into()), ("2026-12-11T16:00:00Z".into(), "Stand-up (late)".into())]);
        let ids = Ids { calendar: "alex/work", name: "s1", etag: "\"e\"", readonly: false, me: "owner" };
        let j = event_json(&ids, &occ[1], parts(&cal).master);
        assert_eq!(j["occurrence"], "2026-12-11T14:30:00Z");
        assert_eq!(j["rrule"], "FREQ=WEEKLY;BYDAY=MO,WE,FR");
        assert_eq!(j["repeat"]["byDay"], json!(["MO", "WE", "FR"]));
        assert_eq!(event_json(&ids, &occ[0], None)["alerts"], json!([{ "before": 600 }]));
        assert_eq!(file_until(&cal), None);
    }

    #[test]
    fn apply_and_read_back_an_event() {
        let mut c = new_item("VEVENT", "u1");
        let people = |s: &str| (s == "u_samsamsams").then(|| "Sam".to_string());
        let b = json!({ "title": "Dinner", "start": "2026-12-05T23:00:00Z", "end": "2026-12-06T01:00:00Z", "timeZone": "America/Toronto",
                        "alerts": [{ "before": 900 }], "attendees": ["u_samsamsams"], "rrule": "FREQ=MONTHLY" });
        apply_event(&mut c, &b, &people, ("owner", "Alex")).unwrap();
        assert_eq!(c.prop("DTSTART").unwrap().value, "20261205T180000");
        let cal = wrap(c);
        let text = ical::write(&cal);
        let cal = ical::parse(&text).unwrap();
        let occ = occurrences(&cal, utc("2026-12-01T00:00:00Z"), utc("2027-01-31T00:00:00Z"));
        assert_eq!(occ.len(), 2);
        let ids = Ids { calendar: "alex/home", name: "u1", etag: "\"e\"", readonly: false, me: "u_samsamsams" };
        let j = event_json(&ids, &occ[0], None);
        assert_eq!(j["myStatus"], "needs-action");
        assert_eq!(j["organizer"]["sub"], "owner");
        assert_eq!(j["timeZone"], "America/Toronto");
        assert!(apply_event(&mut new_item("VEVENT", "x"), &json!({ "start": "2026-12-05T23:00:00Z", "end": "2026-12-04T00:00:00Z" }), &people, ("owner", "Alex")).is_err());
        assert_eq!(apply_event(&mut new_item("VEVENT", "x"), &json!({ "start": "2026-12-05", "end": "2026-12-06", "attendees": ["u_nobody"] }), &people, ("owner", "Alex")), Err("attendees"));
    }

    #[test]
    fn completing_a_repeating_reminder_moves_it_on() {
        let mut c = new_item("VTODO", "r1");
        let none = |_: &str| None;
        apply_reminder(&mut c, &json!({ "title": "Bins", "due": "2026-12-03", "allDay": true, "rrule": "FREQ=WEEKLY", "priority": 1, "flagged": true }), &none).unwrap();
        apply_reminder(&mut c, &json!({ "completed": true }), &none).unwrap();
        let ids = Ids { calendar: "alex/reminders", name: "r1", etag: "\"e\"", readonly: false, me: "owner" };
        let j = reminder_json(&ids, &c);
        assert_eq!((j["due"].as_str(), j["completed"].as_bool(), j["flagged"].as_bool(), j["priority"].as_u64()), (Some("2026-12-10"), Some(false), Some(true), Some(1)));
        apply_reminder(&mut c, &json!({ "rrule": null, "completed": true }), &none).unwrap();
        assert_eq!(reminder_json(&ids, &c)["completed"], true);
        assert_eq!(apply_reminder(&mut c, &json!({ "priority": 3 }), &none), Err("priority"));
    }
}

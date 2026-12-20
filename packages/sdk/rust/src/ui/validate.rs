//! Checks a screen document (packages/contracts/ui/README.md § 14): the JSON Schema (`schema.json`, a copy
//! of `packages/contracts/ui/schema.json`), then what a schema can't say: every expression parses, ids are
//! unique, interactive blocks have a label, the sources an action names exist, the limits. The
//! same rules and wording as `validateDocument` in `@ownwing/sdk/ui`.
use super::{expr_parse, pathdata, regex, richtext, shortcut};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Bytes of a document's JSON.
pub const MAX_BYTES: usize = 512 * 1024;
/// Blocks in one document.
pub const MAX_BLOCKS: usize = 5000;
/// Blocks inside blocks.
pub const MAX_DEPTH: usize = 48;

/// The roots an expression may read (README § Context); `repeat` adds its own names.
pub const ROOTS: [&str; 13] = ["state", "data", "status", "params", "env", "form", "value", "event", "result", "box", "item", "index", "rows"];

/// One thing wrong: where (a JSON Pointer, e.g. `/body/children/0/text`) and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
}

/// The answer: `ok` is "no errors". Warnings are worth fixing, never fatal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Validation {
    pub ok: bool,
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

/// The JSON Schema every screen document is checked against.
pub fn schema() -> &'static Value {
    static S: OnceLock<Value> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(include_str!("schema.json")).expect("schema.json"))
}

fn problem(path: &str, message: impl Into<String>) -> Problem {
    Problem { path: path.to_string(), message: message.into() }
}

// --- JSON Schema (the subset schema.json uses) ------------------------------------------------------

fn resolve_ref(r: &str) -> &'static Value {
    let mut at = schema();
    for part in r.strip_prefix("#/").expect("only local $ref").split('/') {
        at = &at[part.replace("~1", "/").replace("~0", "~")];
    }
    at
}

fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Array(_) => "array",
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        Value::Object(_) => "object",
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() || n.as_f64().is_some_and(|f| f.fract() == 0.0) {
                "integer"
            } else {
                "number"
            }
        }
    }
}

fn js(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

fn depth_of(e: &[Problem]) -> usize {
    e.iter().map(|p| p.path.len()).max().unwrap_or(0)
}

fn check(s: &Value, v: &Value, path: &str, out: &mut Vec<Problem>) {
    match s {
        Value::Bool(true) => return,
        Value::Bool(false) => {
            out.push(problem(path, "isn't allowed here"));
            return;
        }
        _ => {}
    }
    if let Some(r) = s.get("$ref").and_then(Value::as_str) {
        check(resolve_ref(r), v, path, out);
    }
    let t = json_type(v);
    if let Some(ty) = s.get("type") {
        let types: Vec<&str> = match ty {
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            other => other.as_str().into_iter().collect(),
        };
        if !types.iter().any(|x| *x == t || (*x == "number" && t == "integer")) {
            out.push(problem(path, format!("is a {t}, not a {}", types.join(" or "))));
            return;
        }
    }
    if let Some(c) = s.get("const") {
        if c != v {
            out.push(problem(path, format!("must be {}", js(c))));
        }
    }
    if let Some(e) = s.get("enum").and_then(Value::as_array) {
        if !e.iter().any(|x| x == v) {
            out.push(problem(path, format!("must be one of {}", e.iter().map(js).collect::<Vec<_>>().join(", "))));
        }
    }
    if let Value::String(text) = v {
        let n = text.chars().count() as u64;
        if let Some(m) = s.get("minLength").and_then(Value::as_u64) {
            if n < m {
                out.push(problem(path, format!("is shorter than {m}")));
            }
        }
        if let Some(m) = s.get("maxLength").and_then(Value::as_u64) {
            if n > m {
                out.push(problem(path, format!("is longer than {m}")));
            }
        }
        if let Some(p) = s.get("pattern").and_then(Value::as_str) {
            if !regex::is_match(p, text) {
                out.push(problem(path, format!("doesn't match {p}")));
            }
        }
    }
    if let Some(x) = v.as_f64() {
        let num = |k: &str| s.get(k).and_then(Value::as_f64);
        if let Some(m) = num("minimum").filter(|m| x < *m) {
            out.push(problem(path, format!("is below {}", fmt_num(m))));
        }
        if let Some(m) = num("maximum").filter(|m| x > *m) {
            out.push(problem(path, format!("is above {}", fmt_num(m))));
        }
        if let Some(m) = num("exclusiveMinimum").filter(|m| x <= *m) {
            out.push(problem(path, format!("must be above {}", fmt_num(m))));
        }
    }
    if let Value::Array(items) = v {
        let n = items.len() as u64;
        if let Some(m) = s.get("minItems").and_then(Value::as_u64).filter(|m| n < *m) {
            out.push(problem(path, format!("has fewer than {m} items")));
        }
        if let Some(m) = s.get("maxItems").and_then(Value::as_u64).filter(|m| n > *m) {
            out.push(problem(path, format!("has more than {m} items")));
        }
        if s.get("uniqueItems") == Some(&Value::Bool(true)) {
            let set: HashSet<String> = items.iter().map(js).collect();
            if set.len() != items.len() {
                out.push(problem(path, "has an item twice"));
            }
        }
        if let Some(it) = s.get("items") {
            for (i, x) in items.iter().enumerate() {
                check(it, x, &format!("{path}/{i}"), out);
            }
        }
    }
    if let Value::Object(o) = v {
        let n = o.len() as u64;
        if let Some(m) = s.get("minProperties").and_then(Value::as_u64).filter(|m| n < *m) {
            out.push(problem(path, format!("has fewer than {m} keys")));
        }
        if let Some(m) = s.get("maxProperties").and_then(Value::as_u64).filter(|m| n > *m) {
            out.push(problem(path, format!("has more than {m} keys")));
        }
        if let Some(r) = s.get("required").and_then(Value::as_array) {
            for k in r.iter().filter_map(Value::as_str) {
                if !o.contains_key(k) {
                    out.push(problem(path, format!("needs {k}")));
                }
            }
        }
        let props = s.get("properties").and_then(Value::as_object);
        for (k, x) in o {
            let p = format!("{path}/{}", k.replace('~', "~0").replace('/', "~1"));
            if let Some(pn) = s.get("propertyNames") {
                check(pn, &Value::String(k.clone()), &p, out);
            }
            if let Some(ps) = props.and_then(|m| m.get(k)) {
                check(ps, x, &p, out);
            } else if let Some(ap) = s.get("additionalProperties") {
                if ap == &Value::Bool(false) {
                    out.push(problem(&p, "isn't a property here"));
                } else {
                    check(ap, x, &p, out);
                }
            }
        }
    }
    if let Some(all) = s.get("allOf").and_then(Value::as_array) {
        for sub in all {
            check(sub, v, path, out);
        }
    }
    if let Some(any) = s.get("anyOf").and_then(Value::as_array) {
        let tries: Vec<Vec<Problem>> = any
            .iter()
            .map(|sub| {
                let mut e = Vec::new();
                check(sub, v, path, &mut e);
                e
            })
            .collect();
        if !tries.iter().any(Vec::is_empty) {
            // the one alternative of the value's own type says what is wrong with it (a number out of range, a missing property)
            if v.is_number() || v.is_object() {
                let own: Vec<&Vec<Problem>> = tries
                    .iter()
                    .filter(|e| !e.is_empty() && !e.iter().any(|p| p.path == path && (is_type_mismatch(&p.message) || p.message.starts_with("must be one of"))))
                    .collect();
                if own.len() == 1 {
                    out.extend(own[0].iter().cloned());
                    return;
                }
            }
            let mut best = &tries[0];
            for b in &tries[1..] {
                if depth_of(b) > depth_of(best) {
                    best = b;
                }
            }
            if depth_of(best) > path.len() {
                out.extend(best.iter().cloned());
            } else {
                out.push(problem(path, describe_any_of(any, v)));
            }
        }
    }
    if let Some(cond) = s.get("if") {
        let mut e = Vec::new();
        check(cond, v, path, &mut e);
        if e.is_empty() {
            if let Some(then) = s.get("then") {
                check(then, v, path, out);
            }
        } else if let Some(el) = s.get("else") {
            check(el, v, path, out);
        }
    }
}

/// `is a number, not a string`: the schema's type mismatch.
fn is_type_mismatch(m: &str) -> bool {
    let Some(rest) = m.strip_prefix("is a").map(|r| r.strip_prefix('n').unwrap_or(r)) else { return false };
    rest.strip_prefix(' ').is_some_and(|r| r.split_once(", not ").is_some_and(|(w, _)| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase())))
}

fn fmt_num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { x.to_string() }
}

fn describe_any_of(alts: &[Value], v: &Value) -> String {
    // an address is a string starting with / or an expression: say it as the pattern does
    let flat: Vec<Value>;
    let alts = if alts.iter().any(|a| a.get("$ref").and_then(Value::as_str) == Some("#/$defs/path")) {
        flat = alts
            .iter()
            .flat_map(|a| if a.get("$ref").and_then(Value::as_str) == Some("#/$defs/path") { resolve_ref("#/$defs/path")["anyOf"].as_array().cloned().unwrap_or_default() } else { vec![a.clone()] })
            .collect();
        &flat[..]
    } else {
        alts
    };
    let only_required = |a: &Value| a.as_object().is_some_and(|o| o.len() == 1 && o.contains_key("required"));
    if alts.iter().all(only_required) {
        let words: Vec<String> = alts
            .iter()
            .map(|a| a["required"].as_array().map(|r| r.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" and ")).unwrap_or_default())
            .collect();
        return format!("needs {}", words.join(" or "));
    }
    let words: Vec<String> = alts
        .iter()
        .map(|a| {
            let Some(o) = a.as_object() else { return "something else".to_string() };
            if let Some(r) = o.get("$ref").and_then(Value::as_str) {
                return if r == "#/$defs/expr" { "an expression (=…)".into() } else { r.rsplit('/').next().unwrap_or(r).to_string() };
            }
            if let Some(e) = o.get("enum").and_then(Value::as_array) {
                return format!("one of {}", e.iter().map(js).collect::<Vec<_>>().join(", "));
            }
            if let Some(c) = o.get("const") {
                return js(c);
            }
            let ty = o.get("type").and_then(Value::as_str).unwrap_or("value");
            match o.get("pattern").and_then(Value::as_str) {
                Some(p) => format!("a {ty} matching {p}"),
                None => format!("a {ty}"),
            }
        })
        .collect();
    let shown: String = js(v).chars().take(40).collect();
    format!("{shown} isn't {}", words.join(", or "))
}

// --- beyond the schema ------------------------------------------------------------------------------

const INTERACTIVE: [&str; 3] = ["onTap", "onLongPress", "onDrag"];
const TEXTUAL: [&str; 27] = [
    "text", "button", "row", "field", "menuButton", "segmented", "detail", "empty", "tabs", "list", "settings", "section", "form", "vstack", "hstack", "zstack",
    "overlay", "absolute", "grid", "scroll", "repeat", "if", "switch", "timer", "table", "richtext", "document",
];

struct Walk {
    errors: Vec<Problem>,
    warnings: Vec<Problem>,
    ids: HashMap<String, String>,
    blocks: usize,
    sources: HashSet<String>,
    state: HashSet<String>,
    /// revision 3: the photo fields (`<form id>.<name>` and bind paths), the state roots bound to a secret field,
    /// the `capture` actions, whether a text field is drawn
    photo_fields: HashSet<String>,
    secret_binds: HashSet<String>,
    captures: Vec<(String, String)>,
    text_field: bool,
    /// revision 5: where each scanner is
    scanners: Vec<String>,
}

const TEXT_KINDS: [&str; 8] = ["text", "multiline", "number", "email", "url", "phone", "secret", "tokens"];

fn expression_at(w: &mut Walk, src: &str, path: &str, names: &[String]) {
    match expr_parse::parse(&src[1..]) {
        Ok(read) => {
            for n in read {
                if !ROOTS.contains(&n.as_str()) && !names.contains(&n) {
                    let known: Vec<&str> = ROOTS.iter().copied().chain(names.iter().map(String::as_str)).collect();
                    w.warnings.push(problem(path, format!("reads {n}, which nothing here names ({})", known.join(", "))));
                }
            }
        }
        Err(e) => w.errors.push(problem(path, format!("the expression doesn't parse at {}: {}", e.at + 1, e.message))),
    }
}

/// Every string starting with "=" under `v`, checked; `names` are the repeat names in scope.
fn expressions(w: &mut Walk, v: &Value, path: &str, names: &[String]) {
    match v {
        Value::String(s) if s.starts_with('=') => expression_at(w, s, path, names),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| expressions(w, x, &format!("{path}/{i}"), names)),
        Value::Object(o) => o.iter().for_each(|(k, x)| expressions(w, x, &format!("{path}/{k}"), names)),
        _ => {}
    }
}

fn truthy_list(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Null | Value::Bool(false) => vec![],
        Value::String(s) if s.is_empty() => vec![],
        other => vec![other],
    }
}

fn actions(w: &mut Walk, v: &Value, path: &str) {
    for (i, a) in truthy_list(v).into_iter().enumerate() {
        let Value::Object(o) = a else { continue };
        let p = if v.is_array() { format!("{path}/{i}") } else { path.to_string() };
        let do_ = o.get("do").and_then(Value::as_str).unwrap_or("");
        let named: Vec<&Value> = match do_ {
            "more" => o.get("source").into_iter().collect(),
            "refresh" => o.get("sources").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default(),
            "http" => o.get("refresh").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default(),
            _ => vec![],
        };
        for s in named.into_iter().filter_map(Value::as_str) {
            if !w.sources.contains(s) {
                w.errors.push(problem(&p, format!("no data source named {s}")));
            }
        }
        let keys: Vec<String> = match do_ {
            "set" => o.get("state").and_then(Value::as_str).map(String::from).into_iter().chain(o.get("values").and_then(Value::as_object).map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default()).collect(),
            "http" => o.get("busy").and_then(Value::as_str).map(String::from).into_iter().collect(),
            _ => vec![],
        };
        for k in keys {
            if !w.state.contains(k.split('.').next().unwrap_or("")) {
                w.warnings.push(problem(&p, format!("sets {k}, which the document's state doesn't declare")));
            }
        }
        if matches!(do_, "http" | "download") {
            if let Some(pr) = o.get("progress").and_then(Value::as_str) {
                if !w.state.contains(pr.split('.').next().unwrap_or("")) {
                    w.warnings.push(problem(&format!("{p}/progress"), format!("sets {pr}, which the document's state doesn't declare (the progress path)")));
                }
            }
        }
        if do_ == "allowNotifications" && path.starts_with("/onAppear") {
            w.warnings.push(problem(&p, "notifications-on-appear: allowNotifications asks for a permission, which browsers only allow from a tap or key and which a person should choose: run it from a button or a toggle"));
        }
        if do_ == "capture" {
            if let Some(f) = o.get("field").and_then(Value::as_str) {
                w.captures.push((f.to_string(), format!("{p}/field")));
            }
        }
        if do_ == "toast" {
            if let Some(a) = o.get("action").and_then(|a| a.get("action")) {
                actions(w, a, &format!("{p}/action/action"));
            }
        }
        for k in ["then", "catch"] {
            if let Some(x) = o.get(k).filter(|x| !truthy_list(x).is_empty()) {
                actions(w, x, &format!("{p}/{k}"));
            }
        }
    }
}

fn has_label(n: &Map<String, Value>) -> bool {
    let a = n.get("a11y").and_then(Value::as_object);
    let labelled = a.is_some_and(|a| a.get("label").is_some_and(|l| !(l.is_null() || l.as_str() == Some(""))) || a.get("hidden") == Some(&Value::Bool(true)));
    let ty = n.get("type").and_then(Value::as_str).unwrap_or("");
    labelled || (ty == "icon" && n.get("label").is_some_and(|l| l != &Value::String(String::new()))) || TEXTUAL.contains(&ty)
}

/// A gradient's stops go in order of `at` (the schema checks the rest).
fn fill_checks(w: &mut Walk, v: Option<&Value>, path: &str) {
    if let Some(pat) = v.and_then(|v| v.get("pattern")).and_then(Value::as_object) {
        let gap = pat.get("gap").map_or(Some(6.0), Value::as_f64);
        if let (Some(width), Some(gap)) = (pat.get("width").and_then(Value::as_f64), gap) {
            if width > gap {
                w.errors.push(problem(&format!("{path}/pattern/width"), format!("a pattern's width is at most its gap ({})", fmt_num(gap))));
            }
        }
    }
    let Some(stops) = v.and_then(|v| v.get("gradient")).and_then(|g| g.get("stops")).and_then(Value::as_array) else { return };
    let mut last = 0.0_f64;
    for (i, s) in stops.iter().enumerate() {
        let Some(at) = s.get("at").and_then(Value::as_f64) else { continue };
        if at < last {
            w.errors.push(problem(&format!("{path}/gradient/stops/{i}/at"), "gradient stops go in order of at"));
        }
        last = last.max(at);
    }
}

fn bound(w: &mut Walk, v: Option<&Value>, path: &str, what: &str) {
    if let Some(b) = v.and_then(Value::as_str) {
        if !w.state.contains(b.split('.').next().unwrap_or("")) {
            w.warnings.push(problem(path, format!("{what} {b}, which the document's state doesn't declare")));
        }
    }
}

/// What the revision 2 blocks need beyond their schema (README § 4.7–4.10).
fn new_block_checks(w: &mut Walk, o: &Map<String, Value>, ty: &str, path: &str) {
    match ty {
        "timer" => {
            if o.contains_key("since") && o.contains_key("until") {
                w.errors.push(problem(path, "a timer counts up from since or down to until, not both"));
            }
            if let Some(size) = o.get("size").and_then(Value::as_f64) {
                if !(8.0..=400.0).contains(&size) {
                    w.errors.push(problem(&format!("{path}/size"), "a timer's size is 8 to 400 points"));
                }
            }
            if let Some(width) = o.get("ring").and_then(|r| r.get("width")).and_then(Value::as_f64) {
                if !(1.0..=40.0).contains(&width) {
                    w.errors.push(problem(&format!("{path}/ring/width"), "a ring's width is 1 to 40 points"));
                }
            }
        }
        "document" => {
            for k in ["onTap", "onLongPress", "onDrag", "onPinch"] {
                if o.contains_key(k) {
                    w.warnings.push(problem(&format!("{path}/{k}"), "a document viewer handles its own gestures: this is ignored"));
                }
            }
            bound(w, o.get("page"), &format!("{path}/page"), "binds");
        }
        "table" => {
            let cols: Vec<&Value> = o.get("columns").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
            let mut ids: HashSet<String> = HashSet::new();
            for (i, c) in cols.iter().enumerate() {
                let Some(c) = c.as_object() else { continue };
                if let Some(id) = c.get("id").and_then(Value::as_str) {
                    if !ids.insert(id.to_string()) {
                        w.errors.push(problem(&format!("{path}/columns/{i}/id"), format!("the column id {id} is used twice")));
                    }
                }
                let format = c.get("format").and_then(Value::as_str);
                if format == Some("currency") && !c.contains_key("currency") {
                    w.errors.push(problem(&format!("{path}/columns/{i}"), "a currency column needs currency (an ISO 4217 code, or an expression)"));
                }
                if c.contains_key("currency") && format != Some("currency") {
                    w.errors.push(problem(&format!("{path}/columns/{i}/currency"), "currency goes with format currency"));
                }
                if c.contains_key("dateStyle") && format != Some("date") && format != Some("datetime") {
                    w.errors.push(problem(&format!("{path}/columns/{i}/dateStyle"), "dateStyle goes with format date or datetime"));
                }
                if c.contains_key("durationFormat") && format != Some("duration") {
                    w.errors.push(problem(&format!("{path}/columns/{i}/durationFormat"), "durationFormat goes with format duration"));
                }
                if c.contains_key("sortValue") && c.get("sortable") != Some(&Value::Bool(true)) {
                    w.warnings.push(problem(&format!("{path}/columns/{i}/sortValue"), "sortValue does nothing unless the column is sortable"));
                }
            }
            if let Some(cells) = o.get("footer").and_then(|f| f.get("cells")).and_then(Value::as_object) {
                for k in cells.keys() {
                    if !ids.contains(k) {
                        w.errors.push(problem(&format!("{path}/footer/cells/{k}"), format!("no column with the id {k}")));
                    }
                }
            }
            let mode = o.get("selection").and_then(Value::as_str).unwrap_or("none");
            if mode != "none" && o.contains_key("onRowTap") {
                w.errors.push(problem(&format!("{path}/onRowTap"), "a table with a selection uses a tap to select: open a row from rowActions instead"));
            }
            if mode != "none" && !o.contains_key("selected") {
                w.errors.push(problem(path, "a selection needs selected (the state path that holds the chosen keys)"));
            }
            if mode == "none" && o.contains_key("selected") {
                w.warnings.push(problem(&format!("{path}/selected"), "selected does nothing without a selection"));
            }
            if !o.contains_key("id") && o.get("resizable") != Some(&Value::Bool(false)) {
                w.warnings.push(problem(path, "give the table an id so the column widths people choose are remembered"));
            }
            bound(w, o.get("sort"), &format!("{path}/sort"), "binds");
            bound(w, o.get("selected"), &format!("{path}/selected"), "binds");
        }
        "chart" => {
            let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
            let labelled = o.get("a11y").and_then(|a| a.get("label")).is_some_and(|l| !l.is_null() && l != &Value::String(String::new()));
            if (kind == "gauge" || kind == "donut" || o.get("compact") == Some(&Value::Bool(true))) && !labelled {
                let what = if kind == "gauge" || kind == "donut" { kind } else { "compact chart" };
                w.warnings.push(problem(path, format!("a {what} needs a11y.label (what it shows)")));
            }
            if kind == "gauge" {
                let bound = |k: &str, default: f64| match o.get(k) {
                    None => Some(default),
                    Some(v) => v.as_f64(),
                };
                if let (Some(lo), Some(hi)) = (bound("min", 0.0), bound("max", 1.0)) {
                    if lo >= hi {
                        w.errors.push(problem(path, "a gauge's min is below its max"));
                    }
                }
            }
        }
        "path" => {
            if let Some(d) = o.get("d").and_then(Value::as_str).filter(|d| !d.starts_with('=')) {
                if let Some(why) = pathdata::path_problem(d) {
                    w.errors.push(problem(&format!("{path}/d"), format!("the path data {why}")));
                }
            }
        }
        "field" => {
            let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
            if kind == "secret" && o.contains_key("value") {
                w.warnings.push(problem(&format!("{path}/value"), "a secret field's first value would travel in the screen document: leave it out"));
            }
            if kind == "picker" {
                if !o.contains_key("options") && !o.contains_key("optionsFrom") {
                    w.errors.push(problem(path, "a picker needs options or optionsFrom"));
                }
                if o.contains_key("options") && o.contains_key("optionsFrom") {
                    w.errors.push(problem(path, "a picker takes options or optionsFrom, not both"));
                }
            }
            if let Some(src) = o.get("optionsFrom").and_then(|f| f.get("source")).and_then(Value::as_str) {
                if !w.sources.contains(src) {
                    w.errors.push(problem(&format!("{path}/optionsFrom/source"), format!("no data source named {src}")));
                }
            }
            if kind == "tokens" && o.contains_key("suggestions") && o.contains_key("optionsFrom") {
                w.errors.push(problem(path, "tokens take suggestions or optionsFrom, not both"));
            }
            bound(w, o.get("search"), &format!("{path}/search"), "binds");
        }
        "richtext" => {
            if let Some(c) = o.get("content").filter(|c| c.is_object()) {
                w.errors.extend(richtext::limits(c, &format!("{path}/content")));
            }
        }
        "scanner" => {
            w.scanners.push(path.to_string());
            bound(w, o.get("bind"), &format!("{path}/bind"), "binds");
            if !o.contains_key("fallback") {
                w.warnings.push(problem(path, "scanner-fallback: give the scanner a fallback (a text field for the code): an app before revision 5, or a device without a camera, draws it instead"));
            }
            if !o.contains_key("bind") && !o.contains_key("onScan") {
                w.warnings.push(problem(path, "a scanner without bind or onScan reads codes nobody gets"));
            }
        }
        _ => {}
    }
}

fn walk_node(w: &mut Walk, n: &Value, path: &str, names: &[String], depth: usize, form: Option<&str>) {
    let Value::Object(o) = n else { return };
    w.blocks += 1;
    if depth > MAX_DEPTH {
        w.errors.push(problem(path, format!("blocks nested deeper than {MAX_DEPTH}")));
        return;
    }
    if let Some(id) = o.get("id").and_then(Value::as_str) {
        match w.ids.get(id) {
            Some(seen) if names.is_empty() => {
                let seen = seen.clone();
                w.errors.push(problem(path, format!("the id {id} is also at {seen}")));
            }
            _ => {
                w.ids.insert(id.to_string(), path.to_string());
            }
        }
    }
    let ty = o.get("type").and_then(Value::as_str).unwrap_or("");
    // accessibility: what a screen reader says (README § Accessibility)
    if ty == "image" && !o.get("alt").is_some_and(|a| a != &Value::String(String::new()) && !a.is_null()) && o.get("decorative") != Some(&Value::Bool(true)) {
        w.errors.push(problem(path, "an image needs alt (or decorative: true)"));
    }
    if ty == "button" && o.get("iconOnly").is_some_and(|x| x != &Value::Bool(false) && !x.is_null()) && !o.get("icon").is_some_and(|i| i != &Value::String(String::new())) {
        w.errors.push(problem(path, "iconOnly needs an icon"));
    }
    if INTERACTIVE.iter().any(|k| o.contains_key(*k)) && !has_label(o) {
        w.errors.push(problem(path, "something people can tap or drag needs a11y.label"));
    }
    if ty == "chart" && !o.get("a11y").and_then(|a| a.get("label")).is_some_and(|l| !matches!(l, Value::Null) && l != &Value::String(String::new())) {
        w.warnings.push(problem(path, "a chart reads better with a11y.label (what it shows)"));
    }
    new_block_checks(w, o, ty, path);
    if ty == "field" {
        let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
        if TEXT_KINDS.contains(&kind) {
            w.text_field = true;
        }
        if kind == "photo" {
            if let (Some(name), Some(form)) = (o.get("name").and_then(Value::as_str), form) {
                w.photo_fields.insert(format!("{form}.{name}"));
            }
            if let Some(b) = o.get("bind").and_then(Value::as_str) {
                w.photo_fields.insert(b.to_string());
            }
        }
        if kind == "secret" {
            if let Some(b) = o.get("bind").and_then(Value::as_str) {
                w.secret_binds.insert(b.split('.').next().unwrap_or("").to_string());
            }
        }
    }
    let here = if ty == "form" { o.get("id").and_then(Value::as_str).or(form) } else { form };
    fill_checks(w, o.get("color"), &format!("{path}/color"));
    fill_checks(w, o.get("background"), &format!("{path}/background"));
    fill_checks(w, o.get("fill"), &format!("{path}/fill"));
    if let Some(cs) = o.get("colors").and_then(Value::as_array) {
        for (i, c) in cs.iter().enumerate() {
            fill_checks(w, Some(c), &format!("{path}/colors/{i}"));
        }
    }
    let mut inner: Vec<String> = names.to_vec();
    if ty == "repeat" {
        inner.push(o.get("as").and_then(Value::as_str).unwrap_or("item").to_string());
        inner.push(o.get("indexAs").and_then(Value::as_str).unwrap_or("index").to_string());
    }
    for (k, v) in o {
        let p = format!("{path}/{k}");
        // rich text is literal data: nothing in it is an expression
        if k == "content" && ty == "richtext" && v.is_object() {
            continue;
        }
        match (k.as_str(), v) {
            ("children", Value::Array(c)) => c.iter().enumerate().for_each(|(i, c)| walk_node(w, c, &format!("{p}/{i}"), &inner, depth + 1, here)),
            ("template" | "then" | "else" | "default" | "body" | "content" | "trailing" | "leading" | "fallback" | "empty" | "compact", Value::Object(m)) if m.contains_key("type") => {
                walk_node(w, v, &p, if k == "template" { &inner } else { names }, depth + 1, here);
            }
            ("cases", Value::Object(m)) => m.iter().for_each(|(c, x)| walk_node(w, x, &format!("{p}/{c}"), names, depth + 1, here)),
            ("tabs", Value::Array(t)) => t.iter().enumerate().for_each(|(i, t)| {
                if let Some(b) = t.get("body") {
                    walk_node(w, b, &format!("{p}/{i}/body"), names, depth + 1, here);
                }
            }),
            _ => {
                expressions(w, v, &p, if k == "items" { names } else { &inner });
                if ["onTap", "onLongPress", "onRefresh", "onEnd", "onChange", "onDismiss", "action", "onPin", "onRowTap", "onScan"].contains(&k.as_str()) {
                    actions(w, v, &p);
                }
                if (k == "onDrag" || k == "onPinch") && let Value::Object(m) = v {
                    for (x, a) in m {
                        actions(w, a, &format!("{p}/{x}"));
                    }
                }
            }
        }
    }
}

/// Every `shortcut` string of a document (toolbar items, menu items, buttons) and each `shortcuts[].keys`, with where it is.
fn shortcuts_of(v: &Value, path: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| shortcuts_of(x, &format!("{path}/{i}"), out)),
        Value::Object(o) => {
            for (k, x) in o {
                if k == "shortcut" && x.is_string() {
                    out.push((x.as_str().unwrap_or("").to_string(), format!("{path}/{k}")));
                } else if k == "shortcuts" && path.is_empty() && x.is_array() {
                    for (i, s) in x.as_array().into_iter().flatten().enumerate() {
                        if let Some(keys) = s.get("keys").and_then(Value::as_str) {
                            out.push((keys.to_string(), format!("/shortcuts/{i}/keys")));
                        }
                    }
                } else {
                    shortcuts_of(x, &format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")), out);
                }
            }
        }
        _ => {}
    }
}

/// Validates an accessory document (README § 2.1): the same checks, and only the keys an accessory may have.
pub fn validate_accessory(doc: &Value) -> Validation {
    validate(doc, true)
}

/// Validates a screen document: the schema, then the rest of README § Validating.
pub fn validate_document(doc: &Value) -> Validation {
    validate(doc, false)
}

fn validate(doc: &Value, accessory: bool) -> Validation {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if js(doc).len() > MAX_BYTES {
        errors.push(problem("", format!("larger than {MAX_BYTES} bytes")));
    }
    if doc.get("version").and_then(Value::as_f64).is_some_and(|v| v > 1.0) {
        errors.push(problem("/version", "a newer version than this validator knows (1)"));
        return Validation { ok: false, errors, warnings };
    }
    check(if accessory { resolve_ref("#/$defs/accessory") } else { schema() }, doc, "", &mut errors);
    if let Value::Object(d) = doc {
        let keys = |k: &str| d.get(k).and_then(Value::as_object).map(|m| m.keys().cloned().collect::<HashSet<_>>()).unwrap_or_default();
        let mut w = Walk { errors, warnings, ids: HashMap::new(), blocks: 0, sources: keys("data"), state: keys("state"), photo_fields: HashSet::new(), secret_binds: HashSet::new(), captures: Vec::new(), text_field: false, scanners: Vec::new() };
        for k in ["title", "subtitle", "state", "data", "events", "search", "toolbar", "onAppear", "accent"] {
            if let Some(v) = d.get(k) {
                expressions(&mut w, v, &format!("/{k}"), &[]);
            }
        }
        if let Some(a) = d.get("onAppear") {
            actions(&mut w, a, "/onAppear");
        }
        if let Some(t) = d.get("toolbar").and_then(Value::as_array) {
            for (i, item) in t.iter().enumerate() {
                if let Some(a) = item.get("action") {
                    actions(&mut w, a, &format!("/toolbar/{i}/action"));
                }
            }
        }
        if let Some(b) = d.get("search").and_then(|s| s.get("bind")).and_then(Value::as_str) {
            if !w.state.contains(b.split('.').next().unwrap_or("")) {
                w.warnings.push(problem("/search/bind", format!("binds {b}, which the document's state doesn't declare")));
            }
        }
        for (i, sc) in d.get("shortcuts").and_then(Value::as_array).into_iter().flatten().enumerate() {
            if let Some(c) = sc.get("if") {
                expressions(&mut w, c, &format!("/shortcuts/{i}/if"), &[]);
            }
            if let Some(a) = sc.get("action") {
                actions(&mut w, a, &format!("/shortcuts/{i}/action"));
            }
        }
        if let Some(b) = d.get("body") {
            walk_node(&mut w, b, "/body", &[], 1, None);
        }
        // revision 4: ambient screens
        if let Some(amb) = d.get("ambient").filter(|a| a.is_object()) {
            expressions(&mut w, amb, "/ambient", &[]);
            if let Some(dim) = amb.get("dim").and_then(Value::as_f64) {
                if dim != 0.0 && !(10.0..=3600.0).contains(&dim) {
                    w.errors.push(problem("/ambient/dim", "dim is 0 (never) or 10 to 3600 seconds"));
                }
            }
        }
        // revision 3: persisted state, capture targets, shortcuts
        for k in d.get("persist").and_then(Value::as_object).into_iter().flat_map(Map::keys) {
            let root = k.split('.').next().unwrap_or("");
            if !w.state.contains(root) {
                w.errors.push(problem(&format!("/persist/{k}"), format!("persists {k}, which the document's state doesn't declare")));
            } else if w.secret_binds.contains(root) {
                w.errors.push(problem(&format!("/persist/{k}"), format!("{k} is bound to a secret field: a secret is never persisted")));
            }
        }
        // revision 5: one camera at a time
        if let Some((first, rest)) = w.scanners.split_first() {
            let found: Vec<Problem> = rest.iter().map(|at| problem(at, format!("a screen runs one camera: only one scanner shows at a time (the first is at {first})"))).collect();
            w.warnings.extend(found);
        }
        let captures = std::mem::take(&mut w.captures);
        for (field, at) in captures {
            if !w.photo_fields.contains(&field) {
                w.errors.push(problem(&at, format!("{field} names no photo field of this document (<form id>.<name>, or the field's bind)")));
            }
        }
        let mut keys = Vec::new();
        shortcuts_of(doc, "", &mut keys);
        let mut seen_keys: HashMap<String, String> = HashMap::new();
        for (text, at) in keys {
            match shortcut::parse_shortcut(&text) {
                Err((_, why)) => w.errors.push(problem(&at, format!("the shortcut {} is refused: {why}", js(&Value::String(text))))),
                Ok(sc) => {
                    if let Some(prev) = seen_keys.get(&sc.canonical) {
                        w.errors.push(problem(&at, format!("the shortcut {} is also at {prev}", sc.canonical)));
                    } else {
                        seen_keys.insert(sc.canonical.clone(), at.clone());
                    }
                    if sc.bare && (d.contains_key("search") && !d["search"].is_null() || w.text_field) {
                        w.warnings.push(problem(&at, format!("{} is a single key: it never fires while a text field has focus, and this screen has one", sc.canonical)));
                    }
                }
            }
        }
        if w.blocks > MAX_BLOCKS {
            w.errors.push(problem("/body", format!("more than {MAX_BLOCKS} blocks")));
        }
        errors = w.errors;
        warnings = w.warnings;
    }
    // one problem per place: the schema's alternatives can say the same thing twice
    let mut seen = HashSet::new();
    errors.retain(|e| seen.insert((e.path.clone(), e.message.clone())));
    Validation { ok: errors.is_empty(), errors, warnings }
}

// --- the live document (README § 2.2, revision 4) ----------------------------------------------------------

/// Bytes of a live activity's JSON (the Live Activity's budget).
pub const MAX_LIVE_ACTIVITY_BYTES: usize = 4096;
/// Controls an activity may have.
pub const MAX_LIVE_ACTIONS: usize = 3;
/// Alerts a live document may have.
pub const MAX_LIVE_ALERTS: usize = 16;

fn live_icons() -> &'static HashSet<String> {
    static I: OnceLock<HashSet<String>> = OnceLock::new();
    I.get_or_init(|| schema()["$defs"]["icon"]["anyOf"][0]["enum"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect())
}

fn live_id(s: &str, allowed: fn(char) -> bool, first_letter: bool) -> bool {
    let n = s.chars().count();
    (1..=64).contains(&n) && s.chars().all(allowed) && (!first_letter || s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
}

fn is_name(s: &str) -> bool {
    live_id(s, |c| c.is_ascii_alphanumeric() || c == '_' || c == '-', true)
}

fn is_alert_id(s: &str) -> bool {
    live_id(s, |c| c.is_ascii_alphanumeric() || "_.:-".contains(c), false)
}

fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn is_num(v: &Value) -> bool {
    v.as_f64().is_some_and(f64::is_finite)
}

/// Validates a live document (README § 2.2): plain data, so a string starting with `=` is text. The same rules and
/// wording as `validateLive` in `@ownwing/sdk/ui`.
pub fn validate_live(doc: &Value) -> Validation {
    let mut errors: Vec<Problem> = Vec::new();
    let mut warnings: Vec<Problem> = Vec::new();
    let mut bad = |path: &str, message: &str| errors.push(problem(path, message));
    fn keys(o: &Map<String, Value>, path: &str, known: &[&str], bad: &mut dyn FnMut(&str, &str)) {
        for k in o.keys() {
            if !known.contains(&k.as_str()) {
                bad(&format!("{path}/{k}"), &format!("no property {k} here"));
            }
        }
    }
    fn text(v: Option<&Value>, path: &str, max: usize, required: bool, bad: &mut dyn FnMut(&str, &str)) {
        match v {
            None => {
                if required {
                    bad(path, "is required");
                }
            }
            Some(Value::String(s)) => {
                if s.chars().count() > max {
                    bad(path, &format!("is longer than {max} characters"));
                }
            }
            Some(_) => bad(path, "isn't text"),
        }
    }
    fn path_ok(v: Option<&Value>, at: &str, bad: &mut dyn FnMut(&str, &str)) {
        match v {
            None => bad(at, "needs a path starting with /"),
            Some(Value::String(s)) if s.starts_with('/') && !s.chars().any(char::is_whitespace) && s.chars().count() <= 2000 => {}
            Some(other) => bad(at, &format!("{} isn't a path starting with /", js(other).chars().take(40).collect::<String>())),
        }
    }
    fn icon_ok(v: Option<&Value>, at: &str, bad: &mut dyn FnMut(&str, &str)) {
        if let Some(v) = v {
            if !v.as_str().is_some_and(|s| live_icons().contains(s)) {
                bad(at, &format!("{} isn't an icon of packages/contracts/ui/icons.json", js(v).chars().take(40).collect::<String>()));
            }
        }
    }
    let Value::Object(d) = doc else {
        bad("", "a live document is an object");
        return Validation { ok: false, errors, warnings };
    };
    if d.get("version").and_then(Value::as_f64).is_some_and(|v| v > 1.0) {
        bad("/version", "a newer version than this validator knows (1)");
        return Validation { ok: false, errors, warnings };
    }
    if d.get("version") != Some(&Value::from(1)) {
        bad("/version", "version is 1");
    }
    keys(d, "", &["$schema", "version", "activity", "alerts", "refreshAt"], &mut bad);
    if d.get("refreshAt").is_some_and(|v| !is_num(v)) {
        bad("/refreshAt", "isn't a number (epoch milliseconds)");
    }
    let mut controls = false;
    match d.get("activity") {
        None | Some(Value::Null) => {}
        Some(Value::Object(a)) => {
            keys(a, "/activity", &["id", "title", "subtitle", "icon", "color", "timer", "actions", "open", "sound", "volume"], &mut bad);
            if !a.get("id").and_then(Value::as_str).is_some_and(is_name) {
                bad("/activity/id", "is required: a name of letters, digits, _ and -, starting with a letter, at most 64");
            }
            text(a.get("title"), "/activity/title", 80, true, &mut bad);
            text(a.get("subtitle"), "/activity/subtitle", 120, false, &mut bad);
            icon_ok(a.get("icon"), "/activity/icon", &mut bad);
            if a.get("color").is_some_and(|c| !c.as_str().is_some_and(is_hex6)) {
                bad("/activity/color", "isn't a #RRGGBB colour");
            }
            if a.contains_key("open") {
                path_ok(a.get("open"), "/activity/open", &mut bad);
            }
            if a.get("sound").is_some_and(|s| !s.is_null() && !s.as_str().is_some_and(|s| ["white", "pink", "brown", "tick"].contains(&s))) {
                bad("/activity/sound", "is white, pink, brown, tick or null");
            }
            if a.get("volume").is_some_and(|v| !v.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x))) {
                bad("/activity/volume", "is a number from 0 to 1");
            }
            if let Some(t) = a.get("timer") {
                match t {
                    Value::Object(t) => {
                        keys(t, "/activity/timer", &["since", "until", "running", "base", "total"], &mut bad);
                        if t.contains_key("since") == t.contains_key("until") {
                            bad("/activity/timer", "has exactly one of since (count up) and until (countdown)");
                        }
                        for k in ["since", "until", "base", "total"] {
                            if t.get(k).is_some_and(|v| !is_num(v)) {
                                bad(&format!("/activity/timer/{k}"), "isn't a number (epoch milliseconds, or milliseconds for base and total)");
                            }
                        }
                        if t.get("running").is_some_and(|v| !v.is_boolean()) {
                            bad("/activity/timer/running", "isn't true or false");
                        }
                    }
                    _ => bad("/activity/timer", "is an object {since | until, running, base, total}"),
                }
            }
            if let Some(list) = a.get("actions") {
                match list {
                    Value::Array(list) => {
                        if list.len() > MAX_LIVE_ACTIONS {
                            bad("/activity/actions", &format!("has more than {MAX_LIVE_ACTIONS} controls"));
                        }
                        controls = !list.is_empty();
                        let mut ids = HashSet::new();
                        for (i, c) in list.iter().enumerate() {
                            let at = format!("/activity/actions/{i}");
                            let Value::Object(c) = c else {
                                bad(&at, "is an object {id, label, path}");
                                continue;
                            };
                            keys(c, &at, &["id", "label", "icon", "path", "method", "body"], &mut bad);
                            match c.get("id").and_then(Value::as_str).filter(|s| is_name(s)) {
                                None => bad(&format!("{at}/id"), "is required: a name of letters, digits, _ and -"),
                                Some(id) => {
                                    if !ids.insert(id.to_string()) {
                                        bad(&format!("{at}/id"), &format!("the control id {id} is used twice"));
                                    }
                                }
                            }
                            match c.get("label").and_then(Value::as_str) {
                                Some(l) if !l.is_empty() => text(c.get("label"), &format!("{at}/label"), 80, false, &mut bad),
                                _ => bad(&format!("{at}/label"), "needs a label: the control's text, spoken by screen readers"),
                            }
                            icon_ok(c.get("icon"), &format!("{at}/icon"), &mut bad);
                            path_ok(c.get("path"), &format!("{at}/path"), &mut bad);
                            if c.get("method").is_some_and(|m| !m.as_str().is_some_and(|m| ["POST", "PUT", "PATCH", "DELETE"].contains(&m))) {
                                bad(&format!("{at}/method"), "is POST, PUT, PATCH or DELETE");
                            }
                        }
                    }
                    _ => bad("/activity/actions", "is a list"),
                }
            }
            if js(&Value::Object(a.clone())).len() > MAX_LIVE_ACTIVITY_BYTES {
                bad("/activity", &format!("larger than {MAX_LIVE_ACTIVITY_BYTES} bytes of JSON"));
            }
        }
        Some(_) => bad("/activity", "is an object, or null when nothing runs"),
    }
    let mut alert_warnings: Vec<Problem> = Vec::new();
    if let Some(list) = d.get("alerts") {
        match list {
            Value::Array(list) => {
                if list.len() > MAX_LIVE_ALERTS {
                    bad("/alerts", &format!("has more than {MAX_LIVE_ALERTS} alerts"));
                }
                let mut ids = HashSet::new();
                for (i, al) in list.iter().enumerate() {
                    let at = format!("/alerts/{i}");
                    let Value::Object(al) = al else {
                        bad(&at, "is an object {id, at, title}");
                        continue;
                    };
                    keys(al, &at, &["id", "at", "title", "body", "sound", "actions"], &mut bad);
                    match al.get("id").and_then(Value::as_str).filter(|s| is_alert_id(s)) {
                        None => bad(&format!("{at}/id"), "is required: letters, digits and _ . : -, at most 64"),
                        Some(id) => {
                            if !ids.insert(id.to_string()) {
                                bad(&format!("{at}/id"), &format!("the alert id {id} is used twice"));
                            }
                        }
                    }
                    if !al.get("at").is_some_and(is_num) {
                        bad(&format!("{at}/at"), "is required: a number (epoch milliseconds)");
                    }
                    text(al.get("title"), &format!("{at}/title"), 80, true, &mut bad);
                    text(al.get("body"), &format!("{at}/body"), 240, false, &mut bad);
                    for k in ["sound", "actions"] {
                        if al.get(k).is_some_and(|v| !v.is_boolean()) {
                            bad(&format!("{at}/{k}"), "isn't true or false");
                        }
                    }
                    if al.get("actions") == Some(&Value::Bool(true)) && !controls {
                        alert_warnings.push(problem(&format!("{at}/actions"), "asks for the activity's controls, and the activity has none"));
                    }
                }
            }
            _ => bad("/alerts", "is a list"),
        }
    }
    warnings.extend(alert_warnings);
    Validation { ok: errors.is_empty(), errors, warnings }
}

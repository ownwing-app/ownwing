//! The gateway's own tools, built only from the apps' tools: `ownwing_search` (every granted
//! app's `search`), `ownwing_today` (the next events, reminders due, files and notes changed) and
//! `ownwing_whoami` (the person, the apps, this agent's grants). An app takes part by having the
//! tool (tools/agent/trees/mcp.md § What the gateway calls). `ownwing_validate_screen` calls no app: it
//! checks an adaptive UI screen document with the SDK's validator (packages/contracts/ui).
use crate::auth::Agent;
use crate::core::{Core, Granted};
use crate::gateway::{fail_result, routed_call};
use chrono::{Duration, Local, Utc};
use futures_util::future::join_all;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};
use std::sync::Arc;

fn schema(v: Value) -> Arc<JsonObject> {
    Arc::new(v.as_object().cloned().unwrap_or_default())
}

pub fn defs() -> Vec<Tool> {
    let ro = || ToolAnnotations::new().read_only(true).destructive(false).idempotent(true);
    let mut search = Tool::new(
        "ownwing_search",
        "Search every OwnWing app this agent may use with one query (each app's own search); the results come grouped by app.",
        schema(json!({"type":"object","properties":{"query":{"type":"string","description":"What to look for"},"limit":{"type":"integer","description":"At most this many results per app (default 10)"}},"required":["query"]})),
    );
    search.annotations = Some(ro());
    let mut today = Tool::new(
        "ownwing_today",
        "What is next: today's calendar events, reminders due, files and notes changed this week, from the apps that are installed and granted.",
        schema(json!({"type":"object","properties":{}})),
    );
    today.annotations = Some(ro());
    let mut who = Tool::new(
        "ownwing_whoami",
        "Who this agent acts for, which OwnWing apps are installed, and what this agent may do in each.",
        schema(json!({"type":"object","properties":{}})),
    );
    who.annotations = Some(ro());
    let mut validate = Tool::new(
        "ownwing_validate_screen",
        "Check a screen document of OwnWing's adaptive UI (packages/contracts/ui/README.md; what an extension's `ui.entry` and screens answer) before shipping it: returns `ok`, the `errors` (each a JSON Pointer `path` and a `message`; the screen won't draw until they are fixed) and `warnings` (worth fixing). Nothing is stored or sent anywhere.",
        schema(json!({"type":"object","properties":{"document":{"description":"The screen document: a JSON object {version: 1, title, state, data, body, …}, or the same as a JSON string","type":["object","string"]},"accessory":{"description":"true: check it as an accessory document (what `ui.accessory` answers, README § 2.1), with the accessory's rules","type":"boolean"},"live":{"description":"true: check it as a live document (what `ui.live` answers, README § 2.2: the activity shown outside the app and its alerts) instead of a screen","type":"boolean"}},"required":["document"]})),
    );
    validate.annotations = Some(ToolAnnotations::new().read_only(true).destructive(false).idempotent(true).open_world(false));
    vec![search, today, who, validate]
}

/// The value an app's answer stands for: its structured content, else its text (JSON when it is).
fn value_of(r: &CallToolResult) -> Value {
    if let Some(s) = &r.structured_content {
        return s.clone();
    }
    let text: Vec<String> = r.content.iter().filter_map(|c| serde_json::to_value(c).ok()).filter_map(|c| c.get("text").and_then(Value::as_str).map(str::to_string)).collect();
    let t = text.join("\n");
    serde_json::from_str(&t).unwrap_or(Value::String(t))
}

fn answer(v: Value) -> CallToolResult {
    let mut r = CallToolResult::success(vec![ContentBlock::text(serde_json::to_string_pretty(&v).unwrap_or_default())]);
    r.structured_content = Some(v);
    r
}

async fn has_tool(core: &Arc<Core>, agent: &Agent, g: &Granted, tool: &str) -> bool {
    core.on_app(agent, g, |c| async move { c.svc.list_all_tools().await }).await.map(|t| t.iter().any(|t| t.name == tool)).unwrap_or(false)
}

/// Calls `tool` on the app when it has it: `None` when it does not (or is down), else its answer or its error.
async fn ask(core: &Arc<Core>, agent: &Agent, g: &Granted, tool: &str, args: Value) -> Option<Result<Value, String>> {
    if !has_tool(core, agent, g, tool).await {
        return None;
    }
    Some(match routed_call(core, agent, g, tool, args.as_object().cloned()).await {
        Ok(r) if r.is_error == Some(true) => Err(value_of(&r).to_string()),
        Ok(r) => Ok(value_of(&r)),
        Err(f) => Err(f.code().1),
    })
}

/// A gateway tool's answer, or `None` when `name` is not one of them.
pub async fn run(core: &Arc<Core>, agent: &Agent, name: &str, args: Option<JsonObject>) -> Option<CallToolResult> {
    match name {
        "ownwing_search" => Some(search(core, agent, args).await),
        "ownwing_today" => Some(today(core, agent).await),
        "ownwing_whoami" => Some(whoami(core, agent).await),
        "ownwing_validate_screen" => Some(validate_screen(args)),
        _ => None,
    }
}

async fn search(core: &Arc<Core>, agent: &Agent, args: Option<JsonObject>) -> CallToolResult {
    let Some(q) = args.as_ref().and_then(|a| a.get("query")).and_then(Value::as_str).filter(|q| !q.trim().is_empty()) else {
        return fail_result("invalid_arguments", "ownwing_search needs a query.");
    };
    let limit = args.as_ref().and_then(|a| a.get("limit")).and_then(Value::as_u64).unwrap_or(10).min(50);
    let apps = core.granted(agent).await;
    let runs = apps.iter().map(|g| ask(core, agent, g, "search", json!({"query": q, "limit": limit})));
    let (mut results, mut errors) = (serde_json::Map::new(), serde_json::Map::new());
    for (g, r) in apps.iter().zip(join_all(runs).await) {
        match r {
            Some(Ok(v)) => { results.insert(g.id.clone(), v); }
            Some(Err(e)) => { errors.insert(g.id.clone(), Value::String(e)); }
            None => {}
        }
    }
    let mut out = json!({"query": q, "results": results});
    if !errors.is_empty() {
        out["errors"] = Value::Object(errors);
    }
    answer(out)
}

async fn today(core: &Arc<Core>, agent: &Agent) -> CallToolResult {
    let now = Utc::now();
    let end_of_day = Local::now().date_naive().and_hms_opt(23, 59, 59).and_then(|d| d.and_local_timezone(Local).single()).map(|d| d.with_timezone(&Utc)).unwrap_or(now + Duration::hours(24));
    let week_ago = (now - Duration::days(7)).to_rfc3339();
    let (from, to) = (now.to_rfc3339(), end_of_day.to_rfc3339());
    // (section, app, tool, arguments)
    let plan = [
        ("events", "calendar", "list_events", json!({"from": from, "to": to})),
        ("reminders_due", "reminders", "list_reminders", json!({"due_before": to, "completed": false})),
        ("files_changed", "files", "search", json!({"query": "", "modified_after": week_ago, "sort": "modified", "limit": 10})),
        ("notes_changed", "notes", "search", json!({"query": "", "modified_after": week_ago, "sort": "modified", "limit": 10})),
    ];
    let apps = core.granted(agent).await;
    let mut jobs = vec![];
    for (section, app, tool, a) in plan {
        if let Some(g) = apps.iter().find(|g| g.id == app) {
            jobs.push(async move { (section, ask(core, agent, g, tool, a).await) });
        }
    }
    let mut out = serde_json::Map::new();
    out.insert("at".into(), json!(now.to_rfc3339()));
    for (section, r) in join_all(jobs).await {
        match r {
            Some(Ok(v)) => { out.insert(section.into(), v); }
            Some(Err(e)) => { out.insert(section.into(), json!({"error": e})); }
            None => {}
        }
    }
    answer(Value::Object(out))
}

async fn whoami(core: &Arc<Core>, agent: &Agent) -> CallToolResult {
    let granted: Vec<String> = core.granted(agent).await.into_iter().map(|g| g.id).collect();
    let apps: Vec<Value> = core
        .registry(agent)
        .await
        .into_iter()
        .map(|a| json!({"id": a.id, "name": a.name, "core": a.core, "mcp": a.mcp.is_some(), "granted": granted.contains(&a.id), "scopes": agent.app_scopes(&a.id)}))
        .collect();
    answer(json!({
        "person": {"sub": agent.sub, "name": agent.name, "username": agent.usr, "kind": agent.kind},
        "agent": {"client_id": agent.client_id, "name": agent.agent_name, "scopes": agent.scopes, "token_expires": agent.exp},
        "apps": apps,
    }))
}

/// `{document}` (an object, or its JSON text) through the SDK's validator: `{ok, errors, warnings}`.
fn validate_screen(args: Option<JsonObject>) -> CallToolResult {
    let doc = match args.as_ref().and_then(|a| a.get("document")) {
        Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
            Ok(v) => v,
            Err(e) => return fail_result("invalid_arguments", &format!("document is a string, but not JSON: {e}")),
        },
        Some(v @ Value::Object(_)) => v.clone(),
        _ => return fail_result("invalid_arguments", "ownwing_validate_screen needs document: the screen as a JSON object."),
    };
    let accessory = args.as_ref().and_then(|a| a.get("accessory")).and_then(Value::as_bool).unwrap_or(false);
    let live = args.as_ref().and_then(|a| a.get("live")).and_then(Value::as_bool).unwrap_or(false);
    let v = if live {
        ownwing::ui::validate_live(&doc)
    } else if accessory {
        ownwing::ui::validate_accessory(&doc)
    } else {
        ownwing::ui::validate_document(&doc)
    };
    let lines = |label: &str, list: &[ownwing::ui::Problem]| list.iter().map(|p| format!("{label} {}: {}", if p.path.is_empty() { "/" } else { &p.path }, p.message)).collect::<Vec<_>>();
    let mut text = vec![if v.ok { format!("Valid: {} warning(s).", v.warnings.len()) } else { format!("Not valid: {} error(s), {} warning(s).", v.errors.len(), v.warnings.len()) }];
    text.extend(lines("error", &v.errors));
    text.extend(lines("warning", &v.warnings));
    let mut r = CallToolResult::success(vec![ContentBlock::text(text.join("\n"))]);
    r.structured_content = Some(serde_json::to_value(&v).unwrap_or(Value::Null));
    r
}

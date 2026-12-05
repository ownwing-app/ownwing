//! The people manager (ADR 0006), for admins only: create and invite, edit name, kind, apps and
//! roles, pause and resume, reset sign-in, remove; custom roles; the audit log. Changes need a fresh
//! sign-in (the last half hour, or Face ID just now on the phone). Admins manage accounts, never
//! other people's data: nothing here reads a person's photos or files.
use std::collections::BTreeMap;
use std::sync::Arc;

use axum::{
    Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{St, body_json, caller, err, not_fresh, ok, signed_out};
use crate::audit::Entry;
use crate::session as s;
use crate::users::{self, Kind, Status, User};
use crate::lang::t;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/admin/people", get(people).post(create))
        .route("/api/admin/people/{sub}", axum::routing::patch(edit))
        .route("/api/admin/people/{sub}/suspend", post(suspend))
        .route("/api/admin/people/{sub}/resume", post(resume))
        .route("/api/admin/people/{sub}/reset", post(reset))
        .route("/api/admin/roles", get(roles).post(role_create))
        .route("/api/admin/roles/{id}", put(role_edit).delete(role_delete))
        .route("/api/admin/audit", get(audit))
        .route("/api/admin/groups", get(groups).post(group_create))
        .route("/api/admin/groups/{id}", put(group_edit).delete(group_delete))
        .route("/api/admin/apps", get(apps_list).post(app_create))
        .route("/api/admin/apps/{id}", axum::routing::patch(app_edit).delete(app_delete))
        .route("/api/admin/apps/{id}/secret", post(app_secret))
}

/// The calling admin; `change`: they must also have proved who they are just now.
fn admin(st: &AppState, headers: &HeaderMap, change: bool) -> Result<User, Response> {
    let Some(c) = caller(st, headers) else { return Err(signed_out()) };
    if c.user.kind != Kind::Admin {
        return Err(err(StatusCode::FORBIDDEN, &t("err.only_ownwing_admin_can_do", "Only an OwnWing admin can do this.", &[])));
    }
    if change && !c.fresh {
        return Err(not_fresh());
    }
    Ok(c.user)
}

/// How an admin change reached OwnWing ID, for the audit trail: a browser or the phone (their
/// address), or a coding agent through OwnWing ID's MCP server (`mcp.rs`; the agent's id and name,
/// so the entry reads "<person>, through <agent>").
pub struct Via {
    pub ip: Option<String>,
    /// the agent's client id and the name it registered
    pub agent: Option<(String, String)>,
}

impl Via {
    fn web(headers: &HeaderMap) -> Via {
        Via { ip: Some(s::client_ip(headers)), agent: None }
    }
}

pub fn log_as(st: &AppState, via: &Via, event: &str, by: &User, subject: &str, detail: Value) {
    // any admin change may change who opens a protected site: nothing remembered counts any more
    st.outpost.forget_all();
    let mut detail = detail;
    if let Some((id, name)) = &via.agent {
        let mut d = match detail {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        d.insert("through".into(), json!({ "agent": id, "name": name }));
        d.insert("by".into(), json!(format!("{}, through {name}", by.name)));
        detail = Value::Object(d);
    }
    st.audit.log(Entry { event, actor: Some(&by.sub), subject: Some(subject), ip: via.ip.as_deref(), detail });
}

fn log(st: &AppState, headers: &HeaderMap, event: &str, by: &User, subject: &str, detail: Value) {
    log_as(st, &Via::web(headers), event, by, subject, detail);
}

pub fn setup_link(st: &AppState, code: &str) -> String {
    format!("{}/welcome#{code}", st.env.issuer)
}

/// Everything an admin sees about a person (never hashes or codes).
pub fn person(st: &AppState, u: &User) -> Value {
    let mut v = u.public();
    v["status"] = json!(u.status.as_str());
    v["apps"] = json!(u.apps);
    v["access"] = crate::api::apps_for(st, u);
    v["createdAt"] = json!(u.created_at);
    v["updatedAt"] = json!(u.updated_at);
    v["quotaBytes"] = json!(u.quota_bytes);
    v["hasPasscode"] = json!(u.passcode_hash.is_some() || u.is_owner());
    v["passkeys"] = json!(st.passkeys.count(&u.sub));
    v["devices"] = json!(st.devices.list(&u.sub).as_array().map_or(0, Vec::len) + st.browsers.list(&u.sub).as_array().map_or(0, Vec::len));
    v["owner"] = json!(u.is_owner());
    v["mfa"] = json!(u.totp.is_some());
    v["groups"] = json!(u.groups);
    if let Some(setup) = &u.setup {
        v["setup"] = json!({ "purpose": setup.purpose, "expiresAt": setup.expires_at });
    }
    v
}


async fn people(State(st): St, headers: HeaderMap) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    let all: Vec<Value> = st.users.all().iter().filter(|u| u.status != Status::Removed).map(|u| person(&st, u)).collect();
    ok(json!({ "people": all }))
}

fn apps_of(b: &Value) -> Result<Option<BTreeMap<String, String>>, Response> {
    match b.get("apps") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value::<BTreeMap<String, String>>(v.clone()).map(Some).map_err(|_| err(StatusCode::BAD_REQUEST, "apps is { app: role }.")),
    }
}

fn kind_of(b: &Value) -> Result<Option<Kind>, Response> {
    match b.get("kind").and_then(Value::as_str) {
        None => Ok(None),
        Some(k) => Kind::parse(k).map(Some).ok_or_else(|| err(StatusCode::BAD_REQUEST, "kind is admin, member, child or guest.")),
    }
}

/// A new person, invited: their invite link (shown once) and when it ends. The web's and the MCP
/// tool's one way in.
pub fn invite(st: &AppState, by: &User, via: &Via, username: &str, name: &str, kind: Kind, apps: Option<BTreeMap<String, String>>) -> anyhow::Result<(User, String, u64)> {
    let (u, code, exp) = st.users.create(username, name, kind, apps)?;
    log_as(st, via, "admin.create", by, &u.sub, json!({ "username": u.username, "kind": u.kind.as_str(), "apps": u.apps }));
    Ok((u, setup_link(st, &code), exp))
}

/// `{username, name, kind, apps?}` → the new person and their invite link (shown once).
async fn create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let b = body_json(&body);
    let (kind, apps) = match (kind_of(&b), apps_of(&b)) {
        (Ok(k), Ok(a)) => (k.unwrap_or(Kind::Member), a),
        (Err(r), _) | (_, Err(r)) => return r,
    };
    let username = b.get("username").and_then(Value::as_str).unwrap_or("");
    let name = b.get("name").and_then(Value::as_str).unwrap_or("");
    match invite(&st, &by, &Via::web(&headers), username, name, kind, apps) {
        Ok((u, link, exp)) => ok(json!({ "person": person(&st, &u), "setupLink": link, "expiresAt": exp })),
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// What an edit of a person may change; `None` leaves it as it is.
#[derive(Default)]
pub struct Edit {
    pub name: Option<String>,
    pub kind: Option<Kind>,
    pub apps: Option<BTreeMap<String, String>>,
    /// `Some(None)`: no quota
    pub quota: Option<Option<u64>>,
    pub groups: Option<Vec<String>>,
}

/// Edits a person. A change of kind, apps or groups makes every app sign them in again (silently),
/// so their new access applies at once. The web's and the MCP tool's one way in.
pub fn edit_person(st: &AppState, by: &User, via: &Via, sub: &str, e: Edit) -> anyhow::Result<User> {
    let access_changed = e.kind.is_some() || e.apps.is_some() || e.groups.is_some();
    if let Some(g) = &e.groups {
        st.users.set_groups(sub, g)?;
    }
    let u = st.users.edit(sub, e.name.as_deref(), e.kind, e.apps, e.quota)?;
    if access_changed {
        st.events.revoke(&u.sub);
    }
    log_as(st, via, "admin.edit", by, &u.sub, json!({ "kind": u.kind.as_str(), "apps": u.apps, "groups": u.groups, "name": u.name, "quotaBytes": u.quota_bytes }));
    Ok(u)
}

/// `{name?, kind?, apps?, quotaBytes?}`. A change of kind or apps makes every app sign them in again
/// (silently), so their new access applies at once.
async fn edit(State(st): St, headers: HeaderMap, Path(sub): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let b = body_json(&body);
    let (kind, apps) = match (kind_of(&b), apps_of(&b)) {
        (Ok(k), Ok(a)) => (k, a),
        (Err(r), _) | (_, Err(r)) => return r,
    };
    let quota = match b.get("quotaBytes") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => match v.as_u64() {
            Some(q) => Some(Some(q)),
            None => return err(StatusCode::BAD_REQUEST, "quotaBytes is a number of bytes, or null."),
        },
    };
    let groups = match b.get("groups") {
        None | Some(Value::Null) => None,
        Some(v) => match serde_json::from_value::<Vec<String>>(v.clone()) {
            Ok(g) => Some(g),
            Err(_) => return err(StatusCode::BAD_REQUEST, "groups is a list of group ids."),
        },
    };
    let e = Edit { name: b.get("name").and_then(Value::as_str).map(str::to_string), kind, apps, quota, groups };
    match edit_person(&st, &by, &Via::web(&headers), &sub, e) {
        Ok(u) => ok(json!({ "person": person(&st, &u) })),
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

fn not_self(by: &User, sub: &str) -> anyhow::Result<()> {
    anyhow::ensure!(by.sub != sub, t("err.you_cant_do_that_to", "You can't do that to your own account.", &[]));
    Ok(())
}

/// Pause: they can't sign in, every browser and phone is signed out, every app drops them, their
/// agents are disconnected. Data stays. The web's and the MCP tool's one way in.
pub fn pause(st: &AppState, by: &User, via: &Via, sub: &str) -> anyhow::Result<User> {
    not_self(by, sub)?;
    let u = st.users.set_status(sub, Status::Suspended)?;
    crate::api::sign_out_everywhere(st, &u.sub, "admin");
    log_as(st, via, "admin.suspend", by, &u.sub, Value::Null);
    Ok(u)
}

async fn suspend(State(st): St, headers: HeaderMap, Path(sub): Path<String>) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match pause(&st, &by, &Via::web(&headers), &sub) {
        Ok(u) => ok(json!({ "person": person(&st, &u) })),
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

async fn resume(State(st): St, headers: HeaderMap, Path(sub): Path<String>) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.users.set_status(&sub, Status::Active) {
        Ok(u) => {
            log(&st, &headers, "admin.resume", &by, &u.sub, Value::Null);
            ok(json!({ "person": person(&st, &u) }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ResetB {
    /// their passcode stops working now and every browser and phone is signed out (a lost phone)
    #[serde(default)]
    sign_out_everywhere: bool,
    /// their passkeys are forgotten too
    #[serde(default)]
    forget_passkeys: bool,
    /// their two-step codes are turned off too (a lost authenticator)
    #[serde(default)]
    forget_totp: bool,
}

/// A new setup link (the invite again, or a reset when they forgot their passcode).
async fn reset(State(st): St, headers: HeaderMap, Path(sub): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let opts: ResetB = serde_json::from_slice(&body).unwrap_or_default();
    if by.sub == sub && (opts.sign_out_everywhere || opts.forget_passkeys || opts.forget_totp) {
        return err(StatusCode::BAD_REQUEST, &t("err.use_your_own_account_page", "Use your own account page for that.", &[]));
    }
    match st.users.new_setup(&sub, opts.sign_out_everywhere) {
        Ok((u, code, exp)) => {
            if opts.forget_passkeys {
                let _ = st.passkeys.remove(&u.sub, None);
            }
            if opts.forget_totp {
                let _ = st.users.totp_remove(&u.sub);
            }
            if opts.sign_out_everywhere {
                crate::api::sign_out_everywhere(&st, &u.sub, "admin");
            }
            log(&st, &headers, "admin.reset", &by, &u.sub, json!({ "signOutEverywhere": opts.sign_out_everywhere, "forgetPasskeys": opts.forget_passkeys, "forgetTotp": opts.forget_totp }));
            ok(json!({ "person": person(&st, &u), "setupLink": setup_link(&st, &code), "expiresAt": exp }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

// --- roles ---------------------------------------------------------------------------------------

/// The apps with what each scope allows (and which only admins may have), and every role.
async fn roles(State(st): St, headers: HeaderMap) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    // each app under this install's client id (core apps, then extensions from their manifests),
    // named as its application is; `defaults`: the role a new account of each kind gets
    let apps: Vec<Value> = st
        .users
        .catalog()
        .iter()
        .map(|a| {
            let defaults: serde_json::Map<String, Value> = [Kind::Admin, Kind::Member, Kind::Child, Kind::Guest].into_iter().filter_map(|k| a.default_role(k).map(|r| (k.as_str().to_string(), json!(r)))).collect();
            json!({
                "id": a.id, "name": st.apps.get(&a.id).map_or(a.name.clone(), |x| x.name), "detail": a.detail,
                "ready": st.apps.multi_user(&a.id),
                "scopes": a.scopes.iter().map(|(s, what)| json!({ "id": s, "label": what, "adminOnly": a.admin_only.contains(s) })).collect::<Vec<_>>(),
                "defaults": defaults,
            })
        })
        .collect();
    ok(json!({ "apps": apps, "roles": st.users.roles() }))
}

fn role_body(b: &Value) -> (String, Vec<String>) {
    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let scopes = b.get("scopes").and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok()).unwrap_or_default();
    (name, scopes)
}

async fn role_create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let b = body_json(&body);
    let (name, scopes) = role_body(&b);
    match st.users.save_role(None, b.get("app").and_then(Value::as_str).unwrap_or(""), &name, &scopes) {
        Ok(r) => {
            log(&st, &headers, "admin.role", &by, &r.id, json!({ "name": r.name, "scopes": r.scopes }));
            ok(json!({ "role": r }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// Changing a role changes it for everyone who has it: each of them is signed in again everywhere.
async fn role_edit(State(st): St, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(existing) = st.users.role(&id) else { return err(StatusCode::NOT_FOUND, &t("err.no_such_role", "No such role.", &[])) };
    let (name, scopes) = role_body(&body_json(&body));
    match st.users.save_role(Some(&id), &existing.app, &name, &scopes) {
        Ok(r) => {
            let groups: Vec<String> = st.users.groups().into_iter().filter(|g| g.apps.values().any(|x| *x == r.id)).map(|g| g.id).collect();
            for u in st.users.all().iter().filter(|u| u.apps.values().any(|x| *x == r.id) || u.groups.iter().any(|g| groups.contains(g))) {
                st.events.revoke(&u.sub);
            }
            log(&st, &headers, "admin.role", &by, &r.id, json!({ "name": r.name, "scopes": r.scopes }));
            ok(json!({ "role": r }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

async fn role_delete(State(st): St, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.users.delete_role(&id) {
        Ok(()) => {
            log(&st, &headers, "admin.role.delete", &by, &id, Value::Null);
            ok(json!({}))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

#[derive(Deserialize)]
struct AuditQ {
    sub: Option<String>,
    before: Option<u64>,
    limit: Option<usize>,
}

async fn audit(State(st): St, headers: HeaderMap, Query(q): Query<AuditQ>) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    ok(json!({ "events": st.audit.recent(q.sub.as_deref(), q.before, q.limit.unwrap_or(100).min(500)) }))
}

// --- groups ------------------------------------------------------------------------------------

fn group_view(st: &AppState, g: &users::Group) -> Value {
    json!({ "id": g.id, "name": g.name, "apps": g.apps, "createdAt": g.created_at, "members": st.users.members(&g.id).iter().map(|u| u.sub.clone()).collect::<Vec<_>>() })
}

async fn groups(State(st): St, headers: HeaderMap) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    ok(json!({ "groups": st.users.groups().iter().map(|g| group_view(&st, g)).collect::<Vec<_>>() }))
}

/// `{name, apps, members?}`: the group's name, the role it gives in each app, and who is in it.
fn group_body(b: &Value) -> Result<(String, BTreeMap<String, String>, Option<Vec<String>>), Response> {
    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let apps = apps_of(b)?.unwrap_or_default();
    let members = match b.get("members") {
        None | Some(Value::Null) => None,
        Some(v) => Some(serde_json::from_value::<Vec<String>>(v.clone()).map_err(|_| err(StatusCode::BAD_REQUEST, "members is a list of people."))?),
    };
    Ok((name, apps, members))
}

/// Puts exactly `members` in the group; returns everyone whose groups changed.
fn set_members(st: &AppState, id: &str, members: &[String]) -> anyhow::Result<Vec<String>> {
    anyhow::ensure!(members.iter().all(|m| st.users.get(m).is_some_and(|u| u.status != Status::Removed)), t("err.no_such_person", "No such person.", &[]));
    let mut changed = vec![];
    for u in st.users.all().into_iter().filter(|u| u.status != Status::Removed) {
        let has = u.groups.iter().any(|g| g == id);
        let wants = members.contains(&u.sub);
        if has != wants {
            let mut g: Vec<String> = u.groups.iter().filter(|g| *g != id).cloned().collect();
            if wants {
                g.push(id.to_string());
            }
            st.users.set_groups(&u.sub, &g)?;
            changed.push(u.sub);
        }
    }
    Ok(changed)
}

async fn group_create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let (name, apps, members) = match group_body(&body_json(&body)) {
        Ok(x) => x,
        Err(r) => return r,
    };
    match st.users.save_group(None, &name, &apps) {
        Ok(g) => {
            for sub in set_members(&st, &g.id, &members.unwrap_or_default()).unwrap_or_default() {
                st.events.revoke(&sub);
            }
            log(&st, &headers, "admin.group", &by, &g.id, json!({ "name": g.name, "apps": g.apps }));
            ok(json!({ "group": group_view(&st, &g) }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// A change to a group changes its members' access: each of them is signed in again everywhere.
async fn group_edit(State(st): St, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let (name, apps, members) = match group_body(&body_json(&body)) {
        Ok(x) => x,
        Err(r) => return r,
    };
    let before: Vec<String> = st.users.members(&id).into_iter().map(|u| u.sub).collect();
    match st.users.save_group(Some(&id), &name, &apps) {
        Ok(g) => {
            let mut touched = before;
            if let Some(m) = members {
                match set_members(&st, &g.id, &m) {
                    Ok(c) => touched.extend(c),
                    Err(e) => return err(StatusCode::BAD_REQUEST, &e.to_string()),
                }
            }
            touched.sort();
            touched.dedup();
            for sub in &touched {
                st.events.revoke(sub);
            }
            log(&st, &headers, "admin.group", &by, &g.id, json!({ "name": g.name, "apps": g.apps, "members": st.users.members(&g.id).len() }));
            ok(json!({ "group": group_view(&st, &g) }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

async fn group_delete(State(st): St, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.users.delete_group(&id) {
        Ok(members) => {
            for u in &members {
                st.events.revoke(&u.sub);
            }
            log(&st, &headers, "admin.group.delete", &by, &id, json!({ "members": members.len() }));
            ok(json!({}))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

// --- applications (applications.rs) ----------------------------------------------------------

/// One application as admins see it, with how many people can use it.
fn app_view(st: &AppState, a: &crate::applications::Application) -> Value {
    let mut v = st.apps.admin_view(a);
    let people = match a.kind {
        crate::applications::AppKind::Web => st.users.all().iter().filter(|u| u.status != Status::Removed && !st.users.scopes(u, &a.id).is_empty()).count(),
        crate::applications::AppKind::Proxy => st.users.all().iter().filter(|u| crate::outpost::may_open(u, a)).count(),
        crate::applications::AppKind::Native => st.devices_live(),
    };
    v["people"] = json!(people);
    v["scopes"] = json!(st.users.app(&a.id).map(|d| d.scopes.iter().map(|(s, what)| json!({ "id": s, "label": what })).collect::<Vec<_>>()).unwrap_or_default());
    v
}

/// Every application: redirect and sign-out addresses, client type, lifetimes, consent, readiness
/// for more people, events address; and the protected sites.
async fn apps_list(State(st): St, headers: HeaderMap) -> Response {
    if let Err(r) = admin(&st, &headers, false) {
        return r;
    }
    ok(json!({ "apps": st.apps.all().iter().map(|a| app_view(&st, a)).collect::<Vec<_>>() }))
}

/// `{redirectUris?, postLogoutUris?, idTokenSeconds?, accessTokenSeconds?, refreshIdleDays?,
/// refreshMaxDays?, consent?, multiUser?, eventsUrl?, sessionLogout?, enabled?, name?, allow?}`.
/// Turning an app off, or making it owner-only again, signs the people it shuts out of it at once.
async fn app_edit(State(st): St, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let b = body_json(&body);
    match st.apps.update(&id, &b) {
        Ok((before, after)) => {
            let shut_out = |u: &User| (before.enabled && !after.enabled) || (before.multi_user && !after.multi_user && !u.is_owner());
            for u in st.users.all().iter().filter(|u| u.status != Status::Removed && !st.users.scopes(u, &id).is_empty() && shut_out(u)) {
                st.events.revoke(&u.sub);
            }
            st.events.set_targets(st.apps.event_targets());
            st.outpost.forget_all();
            let changed: Vec<&String> = b.as_object().map(|o| o.keys().collect()).unwrap_or_default();
            log(&st, &headers, "admin.app", &by, &id, json!({ "changed": changed, "enabled": after.enabled, "multiUser": after.multi_user }));
            ok(json!({ "app": app_view(&st, &after) }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `{id, name, host}`: a new protected site (admins may open it until its allow list says more).
async fn app_create(State(st): St, headers: HeaderMap, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let b = body_json(&body);
    let text = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match st.apps.create_proxy(&text("id"), &text("name"), &text("host"), &st.env.issuer) {
        Ok(a) => {
            log(&st, &headers, "admin.app.create", &by, &a.id, json!({ "host": a.host }));
            ok(json!({ "app": app_view(&st, &a) }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// Removes a protected site (the NPM snippet must go too, or the site answers 404 to everyone).
async fn app_delete(State(st): St, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    match st.apps.delete_proxy(&id) {
        Ok(()) => {
            st.outpost.forget_all();
            log(&st, &headers, "admin.app.delete", &by, &id, Value::Null);
            ok(json!({}))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// `{remove?}`: a new client secret for a web app (shown once; the app must send it from now on), or
/// none again (a public client, PKCE only).
async fn app_secret(State(st): St, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let by = match admin(&st, &headers, true) {
        Ok(u) => u,
        Err(r) => return r,
    };
    let remove = body_json(&body).get("remove").and_then(Value::as_bool).unwrap_or(false);
    match st.apps.set_secret(&id, remove) {
        Ok(secret) => {
            log(&st, &headers, "admin.app.secret", &by, &id, json!({ "remove": remove }));
            let app = st.apps.get(&id).map(|a| app_view(&st, &a));
            ok(json!({ "app": app, "secret": secret }))
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

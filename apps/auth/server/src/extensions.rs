//! Extensions (tools/agent/design/extensions.md): apps that plug into OwnWing without being part of it.
//! OwnWing knows them only from their manifests (`ownwing-extension.json`), read at start from
//! `OWNWING_EXTENSIONS_DIR` (the stack mounts each enabled extension's folder there, read-only:
//! `<dir>/<name>/ownwing-extension.json` and its icon). Nothing about any extension is in this
//! code.
//!
//! A manifest is checked against the rules of `extensions/schema/ownwing-extension.schema.json`
//! (the same rules, written out here; a test holds the two together) and a few the schema can't say
//! (the roles a preset names exist, the icon is an SVG in the folder). A bad one is logged and
//! skipped, never fatal.
//!
//! From a manifest OwnWing makes:
//! - an application (`applications.rs`: its address, redirect and sign-out addresses, events
//!   address), registered or brought up to date on every start (`env.rs` resolves it against the
//!   install's domain and overrides);
//! - its catalogue entry (`users.rs`: its roles as scopes, its presets as built-in roles, the
//!   roles each kind of account gets, which roles are admin-only), kept in `data/extensions.json`
//!   so that an extension whose manifest isn't mounted on some start keeps its people and roles;
//! - its launcher tile's colour and icon (served at `/icons/ext/<id>.svg`).
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::applications::NATIVE;
use crate::users::{Kind, write_private};

/// The manifest's file name in an extension's folder.
pub const MANIFEST: &str = "ownwing-extension.json";
/// The OwnWing framework version this OwnWing implements: a manifest's `ownwing` must take it.
pub const FRAMEWORK: [u64; 3] = [1, 0, 0];
/// Client ids no extension may take: the native apps' (`applications::NATIVE`), OwnWing's own (a step-up
/// audience; `ownwing`, its default host's name too) and the MCP gateway's.
pub const RESERVED: &[&str] = &[NATIVE[0], NATIVE[1], NATIVE[2], "ownwing-id", "ownwing", "mcp"];
/// The largest launcher icon OwnWing serves.
const ICON_MAX: usize = 64 * 1024;

/// What OwnWing keeps of an extension (`data/extensions.json`): everything people and roles
/// need, and its launcher tile. Rewritten from the manifest on every start that has it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// (role, what it lets them do), in the manifest's order: the words of a token's `scope`
    pub roles: Vec<(String, String)>,
    /// roles only admin accounts may hold
    #[serde(default)]
    pub admin_only: Vec<String>,
    /// the manifest's presets, in its order: OwnWing's built-in roles `<id>.<slug>`
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// kind of account ("admin", "member", "child", "guest") → the roles a new one gets
    #[serde(default)]
    pub default_roles: BTreeMap<String, Vec<String>>,
    /// the launcher's colour, `#RRGGBB`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// where it sits among the extensions (lower first)
    #[serde(default)]
    pub order: i64,
    /// the launcher icon (an SVG document), served at `/icons/ext/<id>.svg`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// `languages`: what it speaks besides English, BCP 47 tags from `users::LOCALES`; none: English only
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// `ui.entry`: the path of its first adaptive screen (packages/contracts/ui/README.md); None: it draws
    /// no adaptive UI
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<String>,
    /// `ui.accessory`: the path of the small screen drawn on every screen of it (README § 2.1)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_accessory: Option<String>,
    /// `ui.live`: the path of the live document, what runs outside the app and its alerts (README § 2.2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_live: Option<String>,
    /// `health`: what it reads of the phone's health data and where the phone posts it (packages/contracts/health/README.md)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<Health>,
}

/// The manifest's `health`: the phone asks the person, then posts each day's totals to `path`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Health {
    pub path: String,
    /// some of `HEALTH_KINDS`
    pub read: Vec<String>,
}

/// What an extension may ask to read (packages/contracts/health/README.md § What can be read).
pub const HEALTH_KINDS: &[&str] = &["activeEnergy", "restingEnergy", "steps", "workouts", "weight", "bodyFat"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Preset {
    pub slug: String,
    pub name: String,
    pub roles: Vec<String>,
}

impl Extension {
    /// The built-in roles it offers: (slug, name, roles). Its presets; without any, `full`.
    pub fn role_sets(&self) -> Vec<(String, String, Vec<String>)> {
        let mut out: Vec<(String, String, Vec<String>)> = self.presets.iter().map(|p| (p.slug.clone(), p.name.clone(), p.roles.clone())).collect();
        if out.is_empty() {
            out.push(("full".into(), "Full access".into(), self.roles.iter().map(|(r, _)| r.clone()).collect()));
        }
        // a default that no preset gives exactly becomes a role of its own
        for kind in ["admin", "member", "child"] {
            if let Some(want) = self.default_roles.get(kind).filter(|w| !w.is_empty()) {
                if !out.iter().any(|(_, _, r)| same_set(r, want)) {
                    out.push((format!("default-{kind}"), format!("Default for {kind}s"), want.clone()));
                }
            }
        }
        out
    }

    /// The built-in role a new account of `kind` gets (its slug), if any. A guest gets none: a guest
    /// only sees what core apps share with them.
    pub fn default_for(&self, kind: Kind) -> Option<String> {
        if kind == Kind::Guest {
            return None;
        }
        let want = self.default_roles.get(kind.as_str()).filter(|w| !w.is_empty())?;
        self.role_sets().into_iter().find(|(_, _, r)| same_set(r, want)).map(|(slug, _, _)| slug)
    }
}

fn same_set(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// A manifest as read: the extension, and where it lives on the stack.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub ext: Extension,
    /// its address under the install's domain: `<host>.<domain>`
    pub host: String,
    /// `container:port` on the stack's network
    pub service: String,
    /// `auth.redirect`: a path on its address
    pub redirect: String,
    /// `auth.postLogout`: a path on its address; "" for the address itself (the default, and "/")
    pub post_logout: String,
    /// `auth.events` without its `/auth/events` (what OwnWing adds when it posts): "" or a path
    pub events: Option<String>,
    /// `mcp.path`: where its MCP server answers on its service (`/mcp` by default); None: it has none
    pub mcp: Option<String>,
    /// `search.path`: where it answers the Home search on its service (`/api/search` by default,
    /// packages/contracts/workspace/README.md § Search); None: it isn't searched
    pub search: Option<String>,
    /// `notifications.kinds`: the kinds of notification it posts (packages/contracts/notifications/README.md);
    /// None: it posts none
    pub notifications: Option<Vec<String>>,
}

// --- reading --------------------------------------------------------------------------------------

/// Every valid manifest in `dir`: `<dir>/<folder>/ownwing-extension.json` (and one at `<dir>`
/// itself), ordered by `launcher.order`, then id. Bad ones are logged and skipped; a second
/// manifest with an id already taken is skipped.
pub fn load_dir(dir: &Path) -> Vec<Manifest> {
    let mut folders: Vec<PathBuf> = vec![dir.to_path_buf()];
    match std::fs::read_dir(dir) {
        Ok(rd) => {
            let mut subs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
            subs.sort();
            folders.extend(subs);
        }
        Err(e) => {
            tracing::warn!("extensions: can't read {}: {e}; no extensions this time", dir.display());
            return vec![];
        }
    }
    let mut out: Vec<Manifest> = vec![];
    for folder in folders {
        let file = folder.join(MANIFEST);
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        match parse(&text, &folder) {
            Ok(m) if out.iter().any(|x| x.ext.id == m.ext.id) => tracing::warn!("extensions: {} is skipped: another manifest already has the id {}", file.display(), m.ext.id),
            Ok(m) => out.push(m),
            Err(e) => tracing::warn!("extensions: {} is skipped: {e:#}", file.display()),
        }
    }
    out.sort_by(|a, b| a.ext.order.cmp(&b.ext.order).then_with(|| a.ext.id.cmp(&b.ext.id)));
    out
}

/// One manifest, checked; `folder` is where its icon is.
pub fn parse(text: &str, folder: &Path) -> anyhow::Result<Manifest> {
    let v: Value = serde_json::from_str(text).map_err(|e| anyhow!("not JSON: {e}"))?;
    validate(&v)?;
    let o = v.as_object().expect("validated");
    let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let id = s("id");
    ensure!(crate::users::core(&id).is_none() && !RESERVED.contains(&id.as_str()), "the id {id:?} belongs to OwnWing itself");
    let range = s("ownwing");
    ensure!(satisfies(&range, FRAMEWORK), "it needs OwnWing {range}; this is {}", FRAMEWORK.map(|n| n.to_string()).join("."));
    let auth = o["auth"].as_object().expect("validated");
    let words = |v: Option<&Value>| -> Vec<String> { v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let roles: Vec<(String, String)> = auth["roles"].as_object().expect("validated").iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect();
    let known = |list: &[String], what: &str| -> anyhow::Result<()> {
        for r in list {
            ensure!(roles.iter().any(|(x, _)| x == r), "{what} names {r:?}, which isn't one of auth.roles");
        }
        Ok(())
    };
    let admin_only = words(auth.get("adminOnly"));
    known(&admin_only, "auth.adminOnly")?;
    let mut presets = vec![];
    for (slug, p) in auth.get("presets").and_then(Value::as_object).into_iter().flatten() {
        let r = words(p.get("roles"));
        known(&r, &format!("auth.presets.{slug}"))?;
        presets.push(Preset { slug: slug.clone(), name: p["name"].as_str().unwrap_or("").to_string(), roles: r });
    }
    let mut default_roles = BTreeMap::new();
    for (kind, list) in auth.get("defaultRoles").and_then(Value::as_object).into_iter().flatten() {
        let r = words(Some(list));
        known(&r, &format!("auth.defaultRoles.{kind}"))?;
        default_roles.insert(kind.clone(), r);
    }
    let launcher = o.get("launcher").and_then(Value::as_object);
    let declared = launcher.and_then(|l| l.get("icon")).and_then(Value::as_str);
    let icon = read_icon(folder, declared.unwrap_or("icon.svg"), declared.is_some(), &id);
    let a = |k: &str| auth.get(k).and_then(Value::as_str).map(str::to_string);
    let post_logout = a("postLogout").filter(|p| p != "/").unwrap_or_default();
    let events = a("events").map(|e| e.trim_end_matches("/auth/events").to_string());
    let ext = Extension {
        id,
        name: s("name"),
        description: s("description"),
        roles,
        admin_only,
        presets,
        default_roles,
        color: launcher.and_then(|l| l.get("color")).and_then(Value::as_str).map(str::to_uppercase),
        order: launcher.and_then(|l| l.get("order")).and_then(Value::as_i64).unwrap_or(0),
        icon,
        languages: words(o.get("languages")),
        ui: o.get("ui").and_then(|u| u.get("entry")).and_then(Value::as_str).map(str::to_string),
        ui_accessory: o.get("ui").and_then(|u| u.get("accessory")).and_then(Value::as_str).map(str::to_string),
        ui_live: o.get("ui").and_then(|u| u.get("live")).and_then(Value::as_str).map(str::to_string),
        health: o.get("health").and_then(|h| Some(Health { path: h.get("path")?.as_str()?.to_string(), read: words(h.get("read")) })),
    };
    let mcp = o.get("mcp").and_then(Value::as_object).map(|m| m.get("path").and_then(Value::as_str).unwrap_or("/mcp").to_string());
    let search = o.get("search").and_then(Value::as_object).map(|m| m.get("path").and_then(Value::as_str).unwrap_or("/api/search").to_string());
    let notifications = o.get("notifications").map(|n| n["kinds"].as_object().map(|k| k.keys().cloned().collect()).unwrap_or_default());
    Ok(Manifest { ext, host: s("host"), service: s("service"), redirect: a("redirect").unwrap_or_default(), post_logout, events, mcp, search, notifications })
}

/// The launcher icon: an SVG document in the extension's folder, at most 64 KiB. A missing or bad
/// one is logged (when the manifest names it) and the tile gets OwnWing's generic icon.
fn read_icon(folder: &Path, rel: &str, declared: bool, id: &str) -> Option<String> {
    let path = folder.join(rel);
    let text = match std::fs::read(&path) {
        Ok(b) if b.len() <= ICON_MAX => String::from_utf8(b).ok(),
        Ok(_) => {
            tracing::warn!("extensions: {id}'s icon {} is larger than 64 KiB; it gets the generic icon", path.display());
            return None;
        }
        Err(_) => {
            if declared {
                tracing::warn!("extensions: {id}'s icon {} isn't there; it gets the generic icon", path.display());
            }
            return None;
        }
    };
    let svg = text.filter(|t| t.contains("<svg"));
    if svg.is_none() {
        tracing::warn!("extensions: {id}'s icon {} isn't an SVG; it gets the generic icon", path.display());
    }
    svg
}

// --- the schema's rules ----------------------------------------------------------------------------

fn at(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}.{key}") }
}

fn object<'a>(v: &'a Value, path: &str, allowed: &[&str]) -> anyhow::Result<&'a Map<String, Value>> {
    let o = v.as_object().ok_or_else(|| anyhow!("{} is an object", if path.is_empty() { "the manifest" } else { path }))?;
    for k in o.keys() {
        ensure!(allowed.contains(&k.as_str()), "{} isn't a field OwnWing knows", at(path, k));
    }
    Ok(o)
}

/// A string field: `required`, at most `max` characters, matching `ok`.
#[allow(clippy::too_many_arguments)]
fn text(o: &Map<String, Value>, path: &str, key: &str, required: bool, min: usize, max: usize, ok: fn(&str) -> bool, what: &str) -> anyhow::Result<()> {
    let Some(v) = o.get(key) else {
        ensure!(!required, "{} is missing", at(path, key));
        return Ok(());
    };
    let s = v.as_str().ok_or_else(|| anyhow!("{} is a string", at(path, key)))?;
    let n = s.chars().count();
    ensure!(n >= min && n <= max && ok(s), "{} ({s:?}) {what}", at(path, key));
    Ok(())
}

/// What an extension's iPhone module may ask iOS for (`ios.usage`; clients/ios/scripts/extensions.sh maps
/// each to its Info.plist key).
const IOS_USAGE: &[&str] = &["microphone", "camera", "speech", "location", "contacts", "bluetooth", "motion"];

fn sentence(s: &str) -> bool {
    s.trim() == s && s.ends_with('.')
}

fn any(_: &str) -> bool {
    true
}

fn lower_alnum(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit()
}

/// `^[a-z][a-z0-9-]{1,23}$`
pub fn valid_ext_id(s: &str) -> bool {
    crate::applications::valid_id(s)
}

/// A role (a scope word): `^[a-z][a-z0-9_-]{0,31}$`
pub fn valid_role(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.as_bytes()[0].is_ascii_lowercase() && s.bytes().all(|b| lower_alnum(b) || b == b'_' || b == b'-')
}

/// A preset's slug: `^[a-z][a-z0-9-]{0,23}$`
fn valid_slug(s: &str) -> bool {
    (1..=24).contains(&s.len()) && s.as_bytes()[0].is_ascii_lowercase() && s.bytes().all(|b| lower_alnum(b) || b == b'-')
}

/// `<label>(.<label>)*`, each label lowercase letters, digits and inner hyphens.
fn valid_host_name(s: &str) -> bool {
    s.len() <= 63 && s.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| lower_alnum(b) || b == b'-') && !l.starts_with('-') && !l.ends_with('-'))
}

/// A container or compose service name: `^[a-z0-9]([a-z0-9_.-]*[a-z0-9])?$`
fn valid_container(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| lower_alnum(b) || b"_.-".contains(&b)) && name.bytes().next().is_some_and(lower_alnum) && name.bytes().last().is_some_and(lower_alnum)
}

/// `container:port`
fn valid_service(s: &str) -> bool {
    let Some((name, port)) = s.split_once(':') else { return false };
    s.len() <= 128 && valid_container(name) && (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit())
}

/// A shell command on one line: no control characters, no space around it.
fn one_line(s: &str) -> bool {
    s.trim() == s && !s.chars().any(char::is_control)
}

/// A folder under the extension's data folder: `^[A-Za-z0-9_-][A-Za-z0-9_.-]*(/[A-Za-z0-9_-][A-Za-z0-9_.-]*)*$`,
/// so never `/…`, `.`, `..` or an empty part.
fn valid_relative_folder(s: &str) -> bool {
    s.len() <= 200 && s.split('/').all(|seg| seg.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)))
}

/// A path on the app's address: `/` then URL path characters, no query or fragment.
fn valid_path(s: &str) -> bool {
    s.starts_with('/') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~!$&'()*+,;=:@%/-".contains(&b))
}

/// `(/<segment>)*/auth/events`
fn valid_events(s: &str) -> bool {
    s.strip_suffix("/auth/events").is_some_and(|p| p.is_empty() || (p.starts_with('/') && p[1..].split('/').all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b)))))
}

/// `major.minor.patch[-pre|+build]`
fn valid_version(s: &str) -> bool {
    let (core, rest) = match s.find(['-', '+']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) && rest.is_none_or(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
}

/// One comparator of a `ownwing` range: (operator, version numbers).
fn comparator(c: &str) -> Option<(&str, Vec<u64>)> {
    let op = [">=", "<=", ">", "<", "=", "^", "~"].into_iter().find(|o| c.starts_with(o)).unwrap_or("");
    let nums: Vec<&str> = c[op.len()..].split('.').collect();
    if nums.is_empty() || nums.len() > 3 || nums.iter().any(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some((op, nums.iter().map(|n| n.parse().unwrap_or(u64::MAX)).collect()))
}

fn valid_range(s: &str) -> bool {
    !s.is_empty() && s.split(' ').all(|c| comparator(c).is_some())
}

/// Whether version `v` is in the range (every comparator holds; missing parts are 0, except that
/// `^1` and `~1.2` and a bare `1.2` take every version they start).
pub fn satisfies(range: &str, v: [u64; 3]) -> bool {
    range.split(' ').all(|c| {
        let Some((op, n)) = comparator(c) else { return false };
        let full = [n[0], n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0)];
        let prefix = v[..n.len()] == n[..];
        match op {
            ">=" => v >= full,
            ">" => v > full,
            "<=" => v <= full,
            "<" => v < full,
            "^" => v >= full && v[0] == full[0],
            "~" => v >= full && v[0] == full[0] && (n.len() < 2 || v[1] == full[1]),
            _ => prefix,
        }
    })
}

/// `^[A-Za-z0-9_-][A-Za-z0-9_.-]*(/[A-Za-z0-9_-][A-Za-z0-9_.-]*)*\.svg$`: inside the folder, no `..`
fn valid_icon(s: &str) -> bool {
    s.ends_with(".svg") && s.split('/').all(|seg| seg.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)))
}

fn valid_folder(s: &str) -> bool {
    s.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
}

fn valid_env(s: &str) -> bool {
    s.as_bytes()[0].is_ascii_uppercase() && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn valid_swift(s: &str) -> bool {
    !s.as_bytes()[0].is_ascii_digit() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A list of distinct roles.
fn role_list(v: &Value, path: &str, min: usize) -> anyhow::Result<()> {
    let a = v.as_array().ok_or_else(|| anyhow!("{path} is a list of roles"))?;
    ensure!(a.len() >= min, "{path} names at least {min} role");
    for (i, r) in a.iter().enumerate() {
        let r = r.as_str().filter(|r| valid_role(r)).ok_or_else(|| anyhow!("{path}[{i}] isn't a role (lowercase letters, digits, _ and -)"))?;
        ensure!(!a[..i].iter().any(|x| x == r), "{path} names {r:?} twice");
    }
    Ok(())
}

/// The rules of `extensions/schema/ownwing-extension.schema.json`.
pub fn validate(v: &Value) -> anyhow::Result<()> {
    let o = object(v, "", &["$schema", "id", "name", "description", "version", "languages", "ownwing", "host", "service", "auth", "launcher", "storage", "mcp", "search", "notifications", "health", "backup", "settings", "ios", "ui"])?;
    text(o, "", "$schema", false, 0, 512, any, "is too long")?;
    text(o, "", "id", true, 2, 24, valid_ext_id, "is 2–24 lowercase letters, digits or hyphens, starting with a letter")?;
    text(o, "", "name", true, 1, 40, any, "is 1–40 characters")?;
    text(o, "", "description", false, 0, 120, any, "is at most 120 characters")?;
    text(o, "", "version", true, 1, 64, valid_version, "isn't a version (1.2.3)")?;
    if let Some(v) = o.get("languages") {
        let list = v.as_array().ok_or_else(|| anyhow!("languages is a list"))?;
        for (i, l) in list.iter().enumerate() {
            ensure!(l.as_str().is_some_and(|l| l != "en" && crate::users::LOCALES.contains(&l)), "languages: {l} isn't a language OwnWing knows besides English (fr, pt-BR; tools/i18n/locales.json)");
            ensure!(!list[..i].contains(l), "languages names {l} twice");
        }
    }
    text(o, "", "ownwing", true, 1, 64, valid_range, "isn't a version range (>=1.0)")?;
    text(o, "", "host", true, 1, 63, valid_host_name, "isn't a host name under the domain (sample-notes)")?;
    text(o, "", "service", true, 3, 128, valid_service, "isn't container:port")?;

    let auth = object(o.get("auth").unwrap_or(&Value::Null), "auth", &["redirect", "postLogout", "events", "roles", "adminOnly", "presets", "defaultRoles"])?;
    text(auth, "auth", "redirect", true, 1, 200, valid_path, "isn't a path (/auth/callback)")?;
    text(auth, "auth", "postLogout", false, 1, 200, valid_path, "isn't a path (/)")?;
    text(auth, "auth", "events", false, 1, 200, valid_events, "isn't a path ending in /auth/events")?;
    let roles = auth.get("roles").ok_or_else(|| anyhow!("auth.roles is missing"))?.as_object().ok_or_else(|| anyhow!("auth.roles is an object"))?;
    ensure!((1..=32).contains(&roles.len()), "auth.roles has 1 to 32 roles");
    for (r, what) in roles {
        ensure!(valid_role(r), "auth.roles: {r:?} isn't a role (lowercase letters, digits, _ and -)");
        let n = what.as_str().map(|w| w.chars().count()).ok_or_else(|| anyhow!("auth.roles.{r} says what it lets them do, as a string"))?;
        ensure!((1..=120).contains(&n), "auth.roles.{r} is 1–120 characters");
    }
    if let Some(v) = auth.get("adminOnly") {
        role_list(v, "auth.adminOnly", 0)?;
    }
    if let Some(v) = auth.get("presets") {
        let p = v.as_object().ok_or_else(|| anyhow!("auth.presets is an object"))?;
        ensure!(p.len() <= 16, "auth.presets has at most 16 presets");
        for (slug, preset) in p {
            ensure!(valid_slug(slug), "auth.presets: {slug:?} isn't a slug (lowercase letters, digits and -, up to 24)");
            let path = format!("auth.presets.{slug}");
            let po = object(preset, &path, &["name", "roles"])?;
            text(po, &path, "name", true, 1, 40, any, "is 1–40 characters")?;
            role_list(po.get("roles").ok_or_else(|| anyhow!("{path}.roles is missing"))?, &format!("{path}.roles"), 1)?;
        }
    }
    if let Some(v) = auth.get("defaultRoles") {
        let d = object(v, "auth.defaultRoles", &["admin", "member", "child", "guest"])?;
        for (kind, list) in d {
            role_list(list, &format!("auth.defaultRoles.{kind}"), 0)?;
        }
    }

    if let Some(v) = o.get("launcher") {
        let l = object(v, "launcher", &["icon", "color", "order"])?;
        text(l, "launcher", "icon", false, 5, 200, valid_icon, "isn't an .svg path inside the extension's folder")?;
        text(l, "launcher", "color", false, 7, 7, crate::applications::valid_color, "isn't #RRGGBB")?;
        if let Some(n) = l.get("order") {
            ensure!(n.as_i64().is_some_and(|n| (-1000..=1000).contains(&n)), "launcher.order is a whole number from -1000 to 1000");
        }
    }
    if let Some(v) = o.get("mcp") {
        let m = object(v, "mcp", &["path"])?;
        text(m, "mcp", "path", false, 1, 200, valid_path, "isn't a path (/mcp)")?;
    }
    // the Home search (packages/contracts/workspace/README.md § Search): where it answers on its service
    if let Some(v) = o.get("search") {
        let m = object(v, "search", &["path"])?;
        text(m, "search", "path", false, 1, 200, valid_path, "isn't a path (/api/search)")?;
    }
    // the notifications it posts (packages/contracts/notifications/README.md § Posting): each kind and what it's for
    if let Some(v) = o.get("notifications") {
        let n = object(v, "notifications", &["kinds"])?;
        let kinds = n.get("kinds").ok_or_else(|| anyhow!("notifications.kinds is missing"))?.as_object().ok_or_else(|| anyhow!("notifications.kinds is an object"))?;
        ensure!((1..=32).contains(&kinds.len()), "notifications.kinds has 1 to 32 kinds");
        for (k, what) in kinds {
            ensure!(crate::notifications::valid_kind(k), "notifications.kinds: {k:?} isn't a kind (lowercase letters, digits, . _ and -, up to 40)");
            let len = what.as_str().map(|w| w.chars().count()).ok_or_else(|| anyhow!("notifications.kinds.{k} says when it is sent, as a string"))?;
            ensure!((1..=120).contains(&len), "notifications.kinds.{k} is 1–120 characters");
        }
    }
    // the phone's health data it reads (packages/contracts/health/README.md)
    if let Some(v) = o.get("health") {
        let h = object(v, "health", &["path", "read"])?;
        text(h, "health", "path", true, 1, 200, valid_path, "isn't a path on its address (/api/health)")?;
        let read = h.get("read").and_then(Value::as_array).ok_or_else(|| anyhow!("health.read is a list of what it reads"))?;
        ensure!(!read.is_empty(), "health.read names at least one of {}", HEALTH_KINDS.join(", "));
        for (i, k) in read.iter().enumerate() {
            ensure!(k.as_str().is_some_and(|k| HEALTH_KINDS.contains(&k)), "health.read[{i}] isn't one of {}", HEALTH_KINDS.join(", "));
            ensure!(!read[..i].contains(k), "health.read names {k} twice");
        }
        ensure!(o.contains_key("ui"), "health needs ui: the phones send it for the extensions they draw");
    }
    // its adaptive screens (packages/contracts/ui/README.md): the path of the first one on its service
    if let Some(v) = o.get("ui") {
        let u = object(v, "ui", &["entry", "accessory", "live"])?;
        text(u, "ui", "entry", true, 1, 200, valid_path, "isn't a path on its address (/api/ui/home)")?;
        text(u, "ui", "accessory", false, 1, 200, valid_path, "isn't a path on its address (/api/ui/accessory)")?;
        text(u, "ui", "live", false, 1, 200, valid_path, "isn't a path on its address (/api/live)")?;
    }
    if let Some(v) = o.get("storage") {
        let s = object(v, "storage", &["perPerson", "managed"])?;
        text(s, "storage", "perPerson", false, 1, 64, valid_folder, "isn't a folder name")?;
        if let Some(b) = s.get("managed") {
            ensure!(b.is_boolean(), "storage.managed is true or false");
        }
    }
    // how `./ownwing backup` saves its database (OwnWing only checks it)
    if let Some(v) = o.get("backup") {
        let b = object(v, "backup", &["service", "dump", "restore", "skip"])?;
        text(b, "backup", "service", true, 1, 63, valid_container, "isn't a compose service name (lowercase letters, digits, _ . -)")?;
        text(b, "backup", "dump", true, 1, 1000, one_line, "is a shell command on one line, 1–1000 characters")?;
        text(b, "backup", "restore", true, 1, 1000, one_line, "is a shell command on one line, 1–1000 characters")?;
        if let Some(s) = b.get("skip") {
            let a = s.as_array().ok_or_else(|| anyhow!("backup.skip is a list of folders"))?;
            ensure!(a.len() <= 32, "backup.skip has at most 32 folders");
            for (i, f) in a.iter().enumerate() {
                let f = f.as_str().filter(|f| valid_relative_folder(f)).ok_or_else(|| anyhow!("backup.skip[{i}] isn't a folder under its data folder (no leading /, no . or .. parts)"))?;
                ensure!(!a[..i].iter().any(|x| x == f), "backup.skip names {f:?} twice");
            }
        }
    }
    if let Some(v) = o.get("settings") {
        let a = v.as_array().ok_or_else(|| anyhow!("settings is a list"))?;
        ensure!(a.len() <= 64, "settings has at most 64 entries");
        for (i, s) in a.iter().enumerate() {
            let path = format!("settings[{i}]");
            let so = object(s, &path, &["env", "label", "optional"])?;
            text(so, &path, "env", true, 1, 64, valid_env, "isn't an environment variable name (CAPITALS_AND_DIGITS)")?;
            text(so, &path, "label", true, 1, 120, any, "is 1–120 characters")?;
            if let Some(b) = so.get("optional") {
                ensure!(b.is_boolean(), "{path}.optional is true or false");
            }
        }
    }
    if let Some(v) = o.get("ios") {
        let i = object(v, "ios", &["module", "product", "usage"])?;
        text(i, "ios", "module", true, 1, 64, valid_swift, "isn't a Swift type name")?;
        text(i, "ios", "product", true, 1, 64, valid_swift, "isn't a Swift product name")?;
        // what the module asks iOS for, each with the sentence the app's Info.plist shows
        // (clients/ios/scripts/extensions.sh writes them there)
        if let Some(u) = i.get("usage") {
            let u = object(u, "ios.usage", IOS_USAGE)?;
            for k in u.keys() {
                text(u, "ios.usage", k, true, 2, 300, sentence, "is one sentence ending in a full stop")?;
            }
        }
    }
    Ok(())
}

// --- what OwnWing keeps (data/extensions.json) --------------------------------------------------

#[derive(Serialize, Deserialize, Default)]
struct ExtensionsFile {
    extensions: Vec<Extension>,
}

fn file(data: &str) -> PathBuf {
    PathBuf::from(data).join("extensions.json")
}

fn load(data: &str) -> ExtensionsFile {
    std::fs::read_to_string(file(data)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// The catalogue entries this install has for its extensions: what the manifests last said.
pub fn records(data: &str) -> Vec<Extension> {
    let mut out = load(data).extensions;
    out.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Keeps what these manifests say (`Applications::open` calls it with the ones it registered). An
/// extension whose manifest is missing this time keeps its last entry: its people keep their roles.
pub fn sync(data: &str, now: &[Extension]) -> anyhow::Result<()> {
    let mut f = load(data);
    let mut all = records(data);
    for e in now {
        match all.iter_mut().find(|x| x.id == e.id) {
            Some(x) => *x = e.clone(),
            None => all.push(e.clone()),
        }
    }
    if all != f.extensions {
        f.extensions = all;
        write_private(&file(data), &serde_json::to_string_pretty(&f)?)?;
    }
    Ok(())
}


/// The manifests the configuration points at (`OWNWING_EXTENSIONS_DIR`); none when it isn't set.
pub fn from_env(dir: Option<&str>) -> Vec<Manifest> {
    match dir {
        None => {
            tracing::info!("extensions: OWNWING_EXTENSIONS_DIR isn't set; extensions keep what this install already has");
            vec![]
        }
        Some(d) => {
            let m = load_dir(Path::new(d));
            tracing::info!("extensions: {} from {d} ({})", m.len(), m.iter().map(|m| m.ext.id.as_str()).collect::<Vec<_>>().join(", "));
            m
        }
    }
}

/// The size of an extension's icon as a PNG (`/icons/ext/<id>.png`): Home's 60 pt tile at 3×.
pub const MARK_PX: u32 = 192;

/// An extension's launcher icon as a PNG of `MARK_PX` square, for the phones (they draw no SVG):
/// rendered once per extension (the manifests are read at start), without text or pictures inside.
pub fn icon_png(id: &str, svg: &str) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static DONE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    let done = DONE.get_or_init(Mutex::default);
    if let Some(png) = done.lock().unwrap().get(id) {
        return Some(png.clone());
    }
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(MARK_PX, MARK_PX)?;
    let size = tree.size();
    let scale = MARK_PX as f32 / size.width().max(size.height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let png = pixmap.encode_png().ok()?;
    done.lock().unwrap().insert(id.to_string(), png.clone());
    Some(png)
}

/// What `GET /icons/ext/<id>.png` answers with: the PNG (`icon_png`), or 404.
pub fn icon_png_response(png: Option<Vec<u8>>) -> axum::response::Response {
    use axum::http::{StatusCode, header};
    use axum::response::IntoResponse;
    match png {
        Some(png) => ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "public, max-age=3600")], png).into_response(),
        None => (StatusCode::NOT_FOUND, axum::Json(json!({ "ok": false, "error": "No such icon." }))).into_response(),
    }
}

/// What `GET /icons/ext/<id>.svg` answers with: the SVG, never run as a page.
pub fn icon_response(svg: Option<&str>) -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode, header};
    use axum::response::IntoResponse;
    let Some(svg) = svg else { return (StatusCode::NOT_FOUND, axum::Json(json!({ "ok": false, "error": "No such icon." }))).into_response() };
    let mut r = svg.to_string().into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/svg+xml"));
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=3600"));
    r
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// `packages/contracts/auth/pomodoro-mark.png`: what `/icons/ext/pomodoro.png` answers for Pomodoro,
    /// the example extension (the phones' screenshots draw it): `cargo test dump_pomodoro_mark -- --ignored`.
    #[test]
    #[ignore]
    fn dump_pomodoro_mark() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let svg = std::fs::read_to_string(root.join("extensions/pomodoro/icon.svg")).unwrap();
        std::fs::write(root.join("packages/contracts/auth/pomodoro-mark.png"), icon_png("pomodoro", &svg).unwrap()).unwrap();
    }

    #[test]
    fn an_icon_becomes_a_png_of_the_tile_size() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120"><rect width="120" height="120" rx="27" fill="#2FBF71"/></svg>"##;
        let png = icon_png("test-tile", svg).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), MARK_PX, "its width");
        assert_eq!(icon_png("not-svg", "<html>"), None);
    }

    /// Sample Notes, the tests' extension (`testdata/sample-notes`: its manifest and icon). It is fictional: the
    /// core names no real extension (`tools/scripts/agent/core-generic.py`). Six roles (`export` and
    /// `purge` admin-only), three presets, an events address, a launcher colour and icon.
    pub fn sample_notes_folder() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/sample-notes")
    }

    /// Sample Notes as its manifest describes it.
    pub fn sample_notes() -> Manifest {
        let folder = sample_notes_folder();
        parse(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap(), &folder).unwrap()
    }

    /// Every extension in this repo (`extensions/*/ownwing-extension.json`): (its folder, its manifest).
    fn in_repo() -> Vec<(PathBuf, Value)> {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../extensions");
        let mut out = vec![];
        for e in std::fs::read_dir(&base).unwrap().flatten() {
            let f = e.path().join(MANIFEST);
            if f.is_file() {
                out.push((e.path(), serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("hid-ext-{}", crate::token::random_b64(6).replace(['-', '_'], "x")));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Sample Notes at its smallest: what a manifest must say.
    fn minimal() -> Value {
        json!({
            "id": "sample-notes", "name": "Sample Notes", "version": "1.0.0", "ownwing": ">=1.0", "host": "sample-notes", "service": "sample-notes:8080",
            "auth": { "redirect": "/login/done", "roles": { "read": "Read the notes", "write": "Write notes" } },
        })
    }

    #[test]
    fn an_extension_reads_from_its_own_manifest() {
        let m = sample_notes();
        let e = &m.ext;
        assert_eq!((e.id.as_str(), e.name.as_str(), m.host.as_str(), m.service.as_str()), ("sample-notes", "Sample Notes", "sample-notes", "sample-notes:3000"));
        assert_eq!((m.redirect.as_str(), m.post_logout.as_str(), m.events.as_deref()), ("/auth/callback", "", Some("")));
        assert_eq!(e.roles.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), ["view", "edit", "share", "archive", "export", "purge"]);
        assert_eq!(e.admin_only, ["export", "purge"]);
        assert_eq!(e.role_sets().iter().map(|(s, _, _)| s.as_str()).collect::<Vec<_>>(), ["admin", "household", "viewer"]);
        assert_eq!(e.default_for(Kind::Admin).as_deref(), Some("admin"));
        assert_eq!(e.default_for(Kind::Member), None);
        assert_eq!(e.color.as_deref(), Some("#FFD60A"));
        assert!(e.icon.as_deref().is_some_and(|s| s.contains("<svg")), "its icon, from launcher.icon");
    }

    #[test]
    fn every_extension_in_the_repo_reads() {
        // whatever extensions this checkout holds: each manifest passes these rules and the schema's
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../extensions/schema/ownwing-extension.schema.json");
        let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let all = in_repo();
        assert!(!all.is_empty(), "the example extension at least");
        for (folder, v) in all {
            let m = parse(&v.to_string(), &folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
            assert!(m.ext.icon.is_some(), "{}: its launcher icon", folder.display());
            assert!(check(&schema, &schema, &v), "{}: the schema", folder.display());
        }
    }


    #[test]
    fn the_example_extension() {
        // extensions/pomodoro's manifest (Pomodoro, the example extension)
        let pomodoro = json!({
            "id": "pomodoro", "name": "Pomodoro", "description": "A focus timer: rounds, breaks, tasks and your streak", "version": "0.1.0", "ownwing": ">=1.0",
            "host": "pomodoro", "service": "pomodoro:3000",
            "auth": {
                "redirect": "/auth/callback", "postLogout": "/", "events": "/auth/events",
                "roles": { "use": "Use the timer and keep their own tasks and history" },
                "presets": { "user": { "name": "User", "roles": ["use"] } },
                "defaultRoles": { "admin": ["use"], "member": ["use"] }
            },
            "launcher": { "icon": "icon.svg", "color": "#EE5596", "order": 90 },
            "storage": { "perPerson": "Pomodoro" },
            "ui": { "entry": "/api/ui/home", "accessory": "/api/ui/accessory", "live": "/api/live" },
            "mcp": { "path": "/mcp" },
            "search": { "path": "/api/search" },
            "settings": [{ "env": "POMODORO_PUBLIC_URL", "label": "Its own address (default https://pomodoro.<your domain>)", "optional": true }]
        });
        let m = parse(&pomodoro.to_string(), &tmp()).unwrap();
        // events go to http://pomodoro:3000 + /auth/events, once: OwnWing adds /auth/events itself
        assert_eq!((m.events.as_deref(), m.post_logout.as_str()), (Some(""), ""));
        let (_, seed) = crate::env::configure(&|_| None, std::slice::from_ref(&m)).unwrap();
        assert_eq!(seed.event("pomodoro").as_deref(), Some("http://pomodoro:3000"));
        let def = crate::users::AppDef::from_extension(&m.ext);
        assert_eq!(def.builtin_roles().iter().map(|r| (r.id.as_str(), r.scopes.join(" "))).collect::<Vec<_>>(), [("pomodoro.user", "use".to_string())]);
        assert_eq!([Kind::Admin, Kind::Member, Kind::Child, Kind::Guest].map(|k| def.default_role(k)), [Some("pomodoro.user".to_string()), Some("pomodoro.user".to_string()), None, None]);
        assert!(def.allows(Kind::Child, "use") && !def.allows(Kind::Guest, "use"));
    }

    #[test]
    fn search_is_an_object_with_a_path() {
        let folder = sample_notes_folder();
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap()).unwrap();
        v["search"] = json!({});
        assert_eq!(parse(&v.to_string(), &folder).unwrap().search.as_deref(), Some("/api/search"), "the default path");
        v["search"] = json!({ "path": "/api/v1/search" });
        assert_eq!(parse(&v.to_string(), &folder).unwrap().search.as_deref(), Some("/api/v1/search"));
        v.as_object_mut().unwrap().remove("search");
        assert_eq!(parse(&v.to_string(), &folder).unwrap().search, None, "not searched without it");
        for bad in [json!(true), json!({ "path": "search" }), json!({ "path": "/a?b" }), json!({ "limit": 5 })] {
            v["search"] = bad;
            assert!(parse(&v.to_string(), &folder).unwrap_err().to_string().contains("search"));
        }
    }

    #[test]
    fn notifications_declare_their_kinds() {
        let folder = sample_notes_folder();
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(parse(&v.to_string(), &folder).unwrap().notifications, Some(vec!["note.shared".to_string()]));
        v.as_object_mut().unwrap().remove("notifications");
        assert_eq!(parse(&v.to_string(), &folder).unwrap().notifications, None, "it posts none without it");
        v["notifications"] = json!({ "kinds": { "note.shared": "When someone shares a note with you", "digest": "Every morning" } });
        let m = parse(&v.to_string(), &folder).unwrap();
        assert_eq!(m.notifications, Some(vec!["note.shared".to_string(), "digest".to_string()]), "in the manifest's order");
        let (_, seed) = crate::env::configure(&|_| None, std::slice::from_ref(&m)).unwrap();
        let n = seed.apps.iter().find(|a| a.id == "sample-notes").and_then(|a| a.notify.clone()).unwrap();
        assert_eq!((n.host.as_str(), n.kinds.len()), ("sample-notes", 2), "its container, without the port");
        for bad in [json!(true), json!({}), json!({ "kinds": {} }), json!({ "kinds": { "Bad Kind": "x" } }), json!({ "kinds": { "ok": "" } }), json!({ "kinds": { "ok": "x" }, "push": true })] {
            v["notifications"] = bad;
            assert!(parse(&v.to_string(), &folder).unwrap_err().to_string().contains("notifications"));
        }
    }

    #[test]
    fn mcp_is_an_object_with_a_path() {
        let folder = sample_notes_folder();
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(parse(&v.to_string(), &folder).unwrap().mcp.as_deref(), Some("/mcp"), "the default path");
        v["mcp"] = json!({ "path": "/agents/mcp" });
        assert_eq!(parse(&v.to_string(), &folder).unwrap().mcp.as_deref(), Some("/agents/mcp"));
        v.as_object_mut().unwrap().remove("mcp");
        assert_eq!(parse(&v.to_string(), &folder).unwrap().mcp, None);
        for bad in [json!(true), json!({ "path": "mcp" }), json!({ "path": "/a?b" }), json!({ "port": 1 })] {
            v["mcp"] = bad;
            assert!(parse(&v.to_string(), &folder).unwrap_err().to_string().contains("mcp"));
        }
    }

    #[test]
    fn ui_names_the_first_screen() {
        let folder = sample_notes_folder();
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(parse(&v.to_string(), &folder).unwrap().ext.ui.as_deref(), Some("/api/ui/home"));
        assert_eq!(parse(&v.to_string(), &folder).unwrap().ext.ui_accessory.as_deref(), Some("/api/ui/accessory"));
        assert_eq!(parse(&v.to_string(), &folder).unwrap().ext.ui_live.as_deref(), Some("/api/live"));
        v.as_object_mut().unwrap().remove("ui");
        v.as_object_mut().unwrap().remove("health");
        assert_eq!(parse(&v.to_string(), &folder).unwrap().ext.ui, None, "not adaptive");
        for bad in [json!(true), json!({}), json!({ "entry": "home" }), json!({ "entry": "/a b" }), json!({ "entry": "/x", "web": true }), json!({ "entry": "/x", "accessory": "acc" }), json!({ "entry": "/x", "accessory": "/a b" }), json!({ "entry": "/x", "live": "live" }), json!({ "entry": "/x", "live": "/a b" })] {
            v["ui"] = bad;
            assert!(parse(&v.to_string(), &folder).unwrap_err().to_string().contains("ui"));
        }
    }

    #[test]
    fn health_names_what_is_read_and_where_it_goes() {
        let folder = sample_notes_folder();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(folder.join(MANIFEST)).unwrap()).unwrap();
        let h = parse(&v.to_string(), &folder).unwrap().ext.health.unwrap();
        assert_eq!((h.path.as_str(), h.read), ("/api/health", vec!["steps".to_string(), "workouts".to_string()]));
        let mut alone = v.clone();
        alone.as_object_mut().unwrap().remove("ui");
        assert!(parse(&alone.to_string(), &folder).unwrap_err().to_string().contains("needs ui"), "no screens on the phone: nothing sends it");
    }

    #[test]
    fn bad_manifests_say_why() {
        let d = tmp();
        let ok = |v: &Value| parse(&v.to_string(), &d);
        let m = ok(&minimal()).unwrap();
        assert_eq!(m.ext.role_sets(), vec![("full".to_string(), "Full access".to_string(), vec!["read".to_string(), "write".to_string()])]);
        assert_eq!((m.events, m.post_logout.as_str()), (None, ""));
        for (change, why) in [
            (json!({ "id": "Sample Notes" }), "id"),
            (json!({ "id": "photos" }), "belongs to OwnWing"),
            (json!({ "id": "files" }), "belongs to OwnWing"),
            (json!({ "id": "ownwing-ios" }), "belongs to OwnWing"),
            (json!({ "id": "ownwing-android" }), "belongs to OwnWing"),
            (json!({ "id": "ownwing-drive" }), "belongs to OwnWing"),
            (json!({ "ownwing": ">=2.0" }), "needs OwnWing"),
            (json!({ "host": "Sample Notes" }), "host"),
            (json!({ "service": "sample-notes" }), "service"),
            (json!({ "auth": { "redirect": "https://x.example.com/cb", "roles": { "read": "Read" } } }), "auth.redirect"),
            (json!({ "auth": { "redirect": "/cb", "roles": {} } }), "auth.roles"),
            (json!({ "auth": { "redirect": "/cb", "roles": { "read": "Read" }, "events": "/events" } }), "auth.events"),
            (json!({ "auth": { "redirect": "/cb", "roles": { "read": "Read" }, "adminOnly": ["write"] } }), "auth.adminOnly"),
            (json!({ "auth": { "redirect": "/cb", "roles": { "read": "Read" }, "presets": { "all": { "name": "All", "roles": ["fly"] } } } }), "auth.presets.all"),
            (json!({ "auth": { "redirect": "/cb", "roles": { "read": "Read" }, "defaultRoles": { "owner": ["read"] } } }), "auth.defaultRoles.owner"),
            (json!({ "launcher": { "icon": "../icon.svg" } }), "launcher.icon"),
            (json!({ "launcher": { "color": "blue" } }), "launcher.color"),
            (json!({ "color": "#000000" }), "color isn't a field"),
            (json!({ "storage": { "managed": "yes" } }), "storage.managed"),
            (json!({ "backup": { "service": "Notes DB", "dump": "dump", "restore": "restore" } }), "backup.service"),
            (json!({ "backup": { "service": "db", "dump": "pg_dump\nrm -rf /", "restore": "psql" } }), "backup.dump"),
            (json!({ "backup": { "service": "db", "dump": "pg_dump" } }), "backup.restore is missing"),
            (json!({ "backup": { "service": "db", "dump": "pg_dump", "restore": "psql", "skip": ["../photos"] } }), "backup.skip[0]"),
            (json!({ "backup": { "service": "db", "dump": "pg_dump", "restore": "psql", "skip": ["cache", "cache"] } }), "twice"),
            (json!({ "backup": { "service": "db", "dump": "pg_dump", "restore": "psql", "when": "nightly" } }), "backup.when isn't a field"),
        ] {
            let mut v = minimal();
            for (k, x) in change.as_object().unwrap() {
                v[k] = x.clone();
            }
            let e = ok(&v).unwrap_err().to_string();
            assert!(e.contains(why), "{change}: {e}");
        }
        assert!(parse("{", &d).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_folder_of_extensions_skips_the_bad_ones() {
        let d = tmp();
        let put = |name: &str, v: &Value| {
            std::fs::create_dir_all(d.join(name)).unwrap();
            std::fs::write(d.join(name).join(MANIFEST), v.to_string()).unwrap();
        };
        let mut first = minimal();
        first["launcher"] = json!({ "order": 5, "color": "#aabbcc" });
        put("sample-notes", &first);
        std::fs::write(d.join("sample-notes/icon.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).unwrap();
        let mut again = minimal();
        again["name"] = json!("Sample Notes again");
        put("sample-notes-copy", &again);
        let mut timer = minimal();
        timer["id"] = json!("sample-timer");
        timer["host"] = json!("sample-timer");
        timer["launcher"] = json!({ "order": 1, "icon": "missing.svg" });
        put("sample-timer", &timer);
        put("broken", &json!({ "id": "broken" }));
        std::fs::create_dir_all(d.join("empty")).unwrap();
        let m = load_dir(&d);
        assert_eq!(m.iter().map(|m| m.ext.id.as_str()).collect::<Vec<_>>(), ["sample-timer", "sample-notes"], "by launcher.order; the copy and the broken one skipped");
        assert_eq!(m[1].ext.name, "Sample Notes");
        assert_eq!(m[1].ext.color.as_deref(), Some("#AABBCC"));
        assert!(m[1].ext.icon.is_some() && m[0].ext.icon.is_none(), "icon.svg by default; a missing one is no icon");
        assert!(load_dir(&d.join("nowhere")).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn framework_versions() {
        for (range, ok) in [(">=1.0", true), (">=1.0 <2", true), ("^1.0", true), ("~1.0", true), ("1", true), ("1.0.0", true), ("=1.0.0", true), (">1.0", false), ("<1", false), ("^2", false), ("~1.1", false), ("1.1", false)] {
            assert_eq!(satisfies(range, FRAMEWORK), ok, "{range}");
        }
        assert!(!valid_range("") && !valid_range(">= 1.0") && !valid_range("1.x"));
    }

    #[test]
    fn records_survive_a_missing_manifest() {
        let d = tmp();
        let data = d.to_str().unwrap();
        assert!(records(data).is_empty(), "a new install has none");
        std::fs::write(d.join("applications.json"), json!({ "apps": [{ "id": "sample-notes" }, { "id": "photos" }] }).to_string()).unwrap();
        assert!(records(data).is_empty(), "an application alone isn't an extension");
        assert!(!d.join("extensions.json").exists(), "reading writes nothing");
        // the manifest's entry is kept, and stays when the manifest goes away
        let mut m = sample_notes().ext;
        m.description = "From the manifest".into();
        sync(data, std::slice::from_ref(&m)).unwrap();
        sync(data, &[]).unwrap();
        assert_eq!(records(data), vec![m]);
        let _ = std::fs::remove_dir_all(d);
    }

    // --- the schema file and these rules agree ---------------------------------------------------

    /// A JSON Schema evaluator for the keywords the manifest schema uses (and only those).
    fn check(schema: &Value, root: &Value, v: &Value) -> bool {
        let s = match schema.get("$ref").and_then(Value::as_str) {
            Some(r) => &root["$defs"][r.trim_start_matches("#/$defs/")],
            None => schema,
        };
        let o = s.as_object().unwrap();
        for k in o.keys() {
            assert!(
                ["$schema", "$id", "$ref", "$defs", "title", "description", "type", "required", "properties", "additionalProperties", "pattern", "minLength", "maxLength", "minItems", "maxItems", "uniqueItems", "items", "minProperties", "maxProperties", "propertyNames", "minimum", "maximum"].contains(&k.as_str()),
                "the test's evaluator doesn't know {k}"
            );
        }
        let ty = |t: &str| match t {
            "object" => v.is_object(),
            "array" => v.is_array(),
            "string" => v.is_string(),
            "integer" => v.is_i64() || v.is_u64(),
            "boolean" => v.is_boolean(),
            _ => panic!("type {t}"),
        };
        if let Some(t) = o.get("type").and_then(Value::as_str) {
            if !ty(t) {
                return false;
            }
        }
        if let Some(st) = v.as_str() {
            let n = st.chars().count() as u64;
            if o.get("minLength").and_then(Value::as_u64).is_some_and(|m| n < m) || o.get("maxLength").and_then(Value::as_u64).is_some_and(|m| n > m) {
                return false;
            }
            if let Some(p) = o.get("pattern").and_then(Value::as_str) {
                if !regex::Regex::new(p).unwrap().is_match(st) {
                    return false;
                }
            }
        }
        if let Some(n) = v.as_i64() {
            if o.get("minimum").and_then(Value::as_i64).is_some_and(|m| n < m) || o.get("maximum").and_then(Value::as_i64).is_some_and(|m| n > m) {
                return false;
            }
        }
        if let Some(a) = v.as_array() {
            let n = a.len() as u64;
            if o.get("minItems").and_then(Value::as_u64).is_some_and(|m| n < m) || o.get("maxItems").and_then(Value::as_u64).is_some_and(|m| n > m) {
                return false;
            }
            if o.get("uniqueItems") == Some(&json!(true)) && a.iter().enumerate().any(|(i, x)| a[..i].contains(x)) {
                return false;
            }
            if let Some(items) = o.get("items") {
                if !a.iter().all(|x| check(items, root, x)) {
                    return false;
                }
            }
        }
        if let Some(m) = v.as_object() {
            let n = m.len() as u64;
            if o.get("minProperties").and_then(Value::as_u64).is_some_and(|x| n < x) || o.get("maxProperties").and_then(Value::as_u64).is_some_and(|x| n > x) {
                return false;
            }
            if let Some(req) = o.get("required").and_then(Value::as_array) {
                if !req.iter().all(|r| m.contains_key(r.as_str().unwrap())) {
                    return false;
                }
            }
            let props = o.get("properties").and_then(Value::as_object);
            for (k, x) in m {
                if let Some(pn) = o.get("propertyNames") {
                    if !check(pn, root, &json!(k)) {
                        return false;
                    }
                }
                match props.and_then(|p| p.get(k)) {
                    Some(ps) => {
                        if !check(ps, root, x) {
                            return false;
                        }
                    }
                    None => match o.get("additionalProperties") {
                        Some(Value::Bool(false)) => return false,
                        Some(ap @ Value::Object(_)) => {
                            if !check(ap, root, x) {
                                return false;
                            }
                        }
                        _ => {}
                    },
                }
            }
        }
        true
    }

    #[test]
    fn the_schema_file_and_these_rules_agree() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../extensions/schema/ownwing-extension.schema.json");
        let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let real: Value = serde_json::from_str(&std::fs::read_to_string(sample_notes_folder().join(MANIFEST)).unwrap()).unwrap();
        let mut cases: Vec<(Value, bool)> = vec![(real.clone(), true), (minimal(), true)];
        let mut with = |base: &Value, path: &[&str], x: Value, ok: bool| {
            let mut v = base.clone();
            let mut at = &mut v;
            for p in &path[..path.len() - 1] {
                at = &mut at[*p];
            }
            if x.is_null() {
                at.as_object_mut().unwrap().remove(path[path.len() - 1]);
            } else {
                at[path[path.len() - 1]] = x;
            }
            cases.push((v, ok));
        };
        let base = real.clone();
        with(&base, &["$schema"], json!("../schema/ownwing-extension.schema.json"), true);
        with(&base, &["description"], Value::Null, true);
        with(&base, &["launcher"], Value::Null, true);
        with(&base, &["ios"], Value::Null, true);
        with(&base, &["ios", "usage"], json!({ "microphone": "Your Mac hears this iPhone when you say so." }), true);
        with(&base, &["auth", "events"], json!("/api/v1/auth/events"), true);
        with(&base, &["auth", "postLogout"], json!("/signed-out"), true);
        with(&base, &["host"], json!("my-sample-notes.lab"), true);
        with(&base, &["launcher", "icon"], json!("icon.svg"), true);
        with(&base, &["launcher", "order"], json!(-3), true);
        with(&base, &["storage"], json!({ "perPerson": "Sample Notes" }), true);
        with(&base, &["storage"], json!({ "perPerson": "Sample Notes", "managed": true }), true);
        with(&base, &["storage"], json!({ "managed": false }), true);
        with(&base, &["mcp"], json!({}), true);
        with(&base, &["mcp"], json!({ "path": "/agents/mcp" }), true);
        with(&base, &["search"], json!({}), true);
        with(&base, &["search"], json!({ "path": "/api/v1/search" }), true);
        with(&base, &["health"], Value::Null, true);
        with(&base, &["health", "read"], json!(HEALTH_KINDS), true);
        with(&base, &["ui", "entry"], json!("/ui/screens/start"), true);
        with(&base, &["ui", "accessory"], json!("/ui/screens/accessory"), true);
        with(&base, &["ui", "live"], json!("/ui/live"), true);
        let backup = json!({ "service": "sample-notes-db", "dump": "pg_dump -U notes notes", "restore": "psql -U notes notes", "skip": ["db", "cache/thumbs", "_tmp", "cache-x.old"] });
        with(&base, &["backup"], backup.clone(), true);
        let mut base_b = base.clone();
        base_b["backup"] = backup;
        with(&base_b, &["backup", "skip"], Value::Null, true);
        with(&base_b, &["backup", "skip"], json!([]), true);
        for (path, x) in [
            (&["backup", "service"][..], json!("sample-notes-db:5432")),
            (&["backup", "service"], json!("Notes")),
            (&["backup", "service"], json!("-db")),
            (&["backup", "service"], Value::Null),
            (&["backup", "dump"], json!("")),
            (&["backup", "dump"], json!(" pg_dump")),
            (&["backup", "dump"], json!("pg_dump\nmore")),
            (&["backup", "restore"], json!("psql\t")),
            (&["backup", "restore"], Value::Null),
            (&["backup", "skip"], json!("db")),
            (&["backup", "skip"], json!(["/db"])),
            (&["backup", "skip"], json!([".."])),
            (&["backup", "skip"], json!(["db/../.."])),
            (&["backup", "skip"], json!(["db/"])),
            (&["backup", "skip"], json!(["a//b"])),
            (&["backup", "skip"], json!(["."])),
            (&["backup", "skip"], json!(["db", "db"])),
            (&["backup", "extra"], json!(1)),
            (&["storage", "managed"], json!("true")),
        ] {
            with(&base_b, path, x, false);
        }
        with(&base, &["ownwing"], json!(">=1.0 <2"), true);
        for (path, x) in [
            (&["id"][..], json!("D")),
            (&["id"], json!("a")),
            (&["id"], json!("-sample-notes")),
            (&["name"], json!("")),
            (&["version"], json!("1.0")),
            (&["ownwing"], json!("")),
            (&["ownwing"], json!(">= 1")),
            (&["host"], json!("Sample Notes")),
            (&["host"], json!("-sample-notes")),
            (&["service"], json!("sample-notes")),
            (&["service"], json!("sample-notes:")),
            (&["auth", "redirect"], json!("auth/callback")),
            (&["auth", "redirect"], json!("/auth?x=1")),
            (&["auth", "events"], json!("/events")),
            (&["auth", "events"], json!("auth/events")),
            (&["auth", "roles"], json!({})),
            (&["auth", "roles"], json!({ "View": "x" })),
            (&["auth", "roles", "view"], json!("")),
            (&["auth", "adminOnly"], json!(["purge", "purge"])),
            (&["auth", "presets", "admin", "roles"], json!([])),
            (&["auth", "presets", "admin", "name"], Value::Null),
            (&["auth", "presets"], json!({ "Admin": { "name": "A", "roles": ["view"] } })),
            (&["auth", "defaultRoles"], json!({ "owner": ["view"] })),
            (&["auth", "redirect"], Value::Null),
            (&["auth", "extra"], json!(true)),
            (&["launcher", "icon"], json!("/icon.svg")),
            (&["launcher", "icon"], json!("../icon.svg")),
            (&["launcher", "icon"], json!("icon.png")),
            (&["launcher", "color"], json!("#FFD60")),
            (&["launcher", "order"], json!(1.5)),
            (&["mcp"], json!(true)),
            (&["mcp"], json!({ "port": 1 })),
            (&["mcp", "path"], json!("mcp")),
            (&["mcp", "path"], json!("/a b")),
            (&["search"], json!(true)),
            (&["search"], json!("/api/search")),
            (&["search"], json!({ "limit": 5 })),
            (&["search", "path"], json!("api/search")),
            (&["notifications"], json!({})),
            (&["notifications"], json!({ "kinds": {} })),
            (&["notifications", "kinds"], json!({ "Bad Kind": "When" })),
            (&["notifications", "kinds"], json!({ "ok": "" })),
            (&["notifications", "push"], json!(true)),
            (&["health"], json!({})),
            (&["health"], json!({ "path": "/api/health" })),
            (&["health", "path"], json!("api/health")),
            (&["health", "read"], json!([])),
            (&["health", "read"], json!(["heartRate"])),
            (&["health", "read"], json!(["steps", "steps"])),
            (&["health", "write"], json!(["steps"])),
            (&["ui"], json!({})),
            (&["ui"], json!("/api/ui/home")),
            (&["ui", "entry"], json!("api/ui/home")),
            (&["ui", "accessory"], json!("api/ui/accessory")),
            (&["ui", "live"], json!("api/live")),
            (&["ui", "web"], json!(true)),
            (&["settings"], json!([{ "env": "lower", "label": "x" }])),
            (&["settings"], json!([{ "env": "X" }])),
            (&["ios"], json!({ "module": "SampleNotesModule" })),
            (&["ios", "module"], json!("1Module")),
            (&["ios", "usage"], json!({ "telepathy": "It reads minds." })),
            (&["ios", "usage"], json!({ "microphone": "" })),
            (&["ios", "usage"], json!({ "camera": "No full stop" })),
            (&["ios", "usage"], json!(["microphone"])),
            (&["storage"], json!({ "perPerson": "../x" })),
            (&["service"], Value::Null),
            (&["extra"], json!(1)),
        ] {
            with(&base, path, x, false);
        }
        for (v, ok) in &cases {
            assert_eq!(check(&schema, &schema, v), *ok, "the schema on {v}");
            assert_eq!(validate(v).is_ok(), *ok, "these rules on {v}: {:?}", validate(v).err());
        }
    }
}

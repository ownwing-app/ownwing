//! The people of this OwnWing server (ADR 0006): who they are, what kind of account they have, and which
//! apps they may use with which role. `data/users.json` (mode 600) and `data/roles.json`.
//!
//! The owner is `sub: "owner"` forever: their data in every app is in place under that id.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::env::now_ms;
use crate::token::random_b64;
use crate::lang::t;

pub const OWNER: &str = "owner";
/// How long an invite or a reset link works.
pub const SETUP_HOURS: u64 = 72;
pub const MIN_PASSCODE: usize = 8;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Admin,
    Member,
    Child,
    Guest,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Admin => "admin",
            Kind::Member => "member",
            Kind::Child => "child",
            Kind::Guest => "guest",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "admin" => Kind::Admin,
            "member" => Kind::Member,
            "child" => Kind::Child,
            "guest" => Kind::Guest,
            _ => return None,
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// created, waiting for them to open their invite and choose a passcode
    Invited,
    Active,
    /// can't sign in; data kept
    Suspended,
    /// gone; the id is never given to anyone else
    Removed,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Invited => "invited",
            Status::Active => "active",
            Status::Suspended => "suspended",
            Status::Removed => "removed",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// SHA-256 of the code in the link (the code itself is shown once)
    pub hash: String,
    pub expires_at: u64,
    /// "invite" or "reset"
    pub purpose: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub sub: String,
    pub username: String,
    pub name: String,
    pub kind: Kind,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub passcode_hash: Option<String>,
    /// app id → role id
    #[serde(default)]
    pub apps: BTreeMap<String, String>,
    /// the WebAuthn user handle of this person's passkeys
    pub webauthn_id: String,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub quota_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub setup: Option<Setup>,
    /// Light or dark for the whole suite (owner's decision 2026-11-30): "system", "light" or "dark".
    /// Set once here; every app follows it (Home tokens carry it, a `prefs` event updates it).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub theme: Option<String>,
    /// Their language for the whole suite, a BCP 47 tag from `LOCALES` (2026-12-01); none =
    /// automatic: each browser's Accept-Language, the phone's own language. Tokens carry it as the
    /// OIDC `locale` claim, a `prefs` event updates it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub locale: Option<String>,
    /// their second factor for passcode sign-ins (`totp.rs`), once confirmed
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub totp: Option<Totp>,
    /// a TOTP secret shown to them, waiting for its first code (ten minutes)
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub totp_pending: Option<Totp>,
    /// the groups they are in (`Group` ids); a group gives its members app roles
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub groups: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Totp {
    /// base32; the authenticator app holds the same
    pub secret: String,
    pub created_at: u64,
    /// the last step a code matched (a code is never taken twice)
    #[serde(default)]
    pub last_step: u64,
}

pub const THEMES: [&str; 3] = ["system", "light", "dark"];

/// The languages a person may pick (BCP 47), as tools/i18n/locales.json lists them; English first.
// <locales> written by tools/scripts/i18n/i18n build from tools/i18n/locales.json
pub const LOCALES: [&str; 54] = [
    "en", "ar", "ast", "be", "bg", "ca", "cs", "da", "de", "de-DE", "el", "en-GB", "es", "es-MX",
    "et-EE", "eu", "fa", "fi", "fr", "ga", "gl", "hr", "hu", "id", "is", "it", "ja", "ka", "ko",
    "lo", "lt-LT", "mk", "mn", "nb", "nl", "pl", "pt-BR", "pt-PT", "ro", "ru", "sk", "sl", "sr",
    "sv", "sw", "th", "tr", "ug", "uk", "uz", "vi", "zh-Hans-CN", "zh-Hant-HK", "zh-Hant-TW",
];
// </locales>

impl User {
    /// This person's light or dark choice for every app ("system" until they pick one).
    pub fn theme(&self) -> &str {
        self.theme.as_deref().filter(|t| THEMES.contains(t)).unwrap_or("system")
    }

    /// Their language, a BCP 47 tag; None = automatic (the browser's or the phone's).
    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref().filter(|l| LOCALES.contains(l))
    }

    pub fn is_owner(&self) -> bool {
        self.sub == OWNER
    }
    pub fn active(&self) -> bool {
        self.status == Status::Active
    }
    /// What any page or app may show about this person (never hashes or codes).
    pub fn public(&self) -> Value {
        json!({ "sub": self.sub, "username": self.username, "name": self.name, "kind": self.kind.as_str() })
    }
}

// --- apps, scopes and roles ----------------------------------------------------------------

/// A core app OwnWing ID knows the scopes and roles of: Photos and Files, each under
/// its one client id (`key`). Extensions bring their own from their manifests (`extensions.rs`).
pub struct CoreApp {
    /// the app's client id
    pub key: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    /// (scope, what it lets them do)
    pub scopes: &'static [(&'static str, &'static str)],
    /// the built-in roles: (slug, name, scopes); a role's id is `<client id>.<slug>`
    pub roles: &'static [(&'static str, &'static str, &'static [&'static str])],
    /// the role a new account of each kind gets (admin, member, child, guest), if any
    pub defaults: [Option<&'static str>; 4],
    /// scopes a child account never holds
    pub child_never: &'static [&'static str],
    /// the only scopes a guest account may hold
    pub guest: &'static [&'static str],
    /// its server answers MCP at `/mcp` on the stack's network: the gateway lists it, and an agent
    /// may be given it (`agents.rs`); an app without one has nothing to give an agent yet (every core app has one now)
    pub mcp: bool,
}

pub const CORE: &[CoreApp] = &[
    CoreApp {
        key: "photos",
        name: "Photos",
        detail: "Photos and videos",
        scopes: &[
            ("library", "Their own photo library and phone backup"),
            ("purge", "Delete photos for good"),
            ("links", "Make public links"),
            ("shared", "See albums shared with them"),
        ],
        roles: &[("library", "Own library", &["library", "purge", "links", "shared"]), ("child", "Child library", &["library", "shared"]), ("shared", "Shared albums only", &["shared"])],
        defaults: [Some("library"), Some("library"), Some("child"), Some("shared")],
        child_never: &["purge", "links"],
        guest: &["shared"],
        mcp: true,
    },
    CoreApp {
        key: "files",
        name: "Files",
        detail: "Your drive",
        scopes: &[
            ("files", "Their own drive"),
            ("share", "Share with family members"),
            ("links", "Make public links and file requests"),
            ("shared", "See what others share with them"),
        ],
        roles: &[("drive", "Own drive", &["files", "share", "links", "shared"]), ("child", "Child drive", &["files", "share", "shared"]), ("shared", "Shared files only", &["shared"])],
        defaults: [Some("drive"), Some("drive"), Some("child"), Some("shared")],
        child_never: &["links"],
        guest: &["shared"],
        mcp: true,
    },
    CoreApp {
        key: "notes",
        name: "Notes",
        detail: "Notes, lists and documents",
        scopes: &[("notes", "Their own notes"), ("share", "Share notes with family members"), ("shared", "See notes shared with them")],
        roles: &[("notes", "Own notes", &["notes", "share", "shared"]), ("shared", "Shared notes only", &["shared"])],
        defaults: [Some("notes"), Some("notes"), Some("notes"), Some("shared")],
        child_never: &[],
        guest: &["shared"],
        mcp: true,
    },
    // Calendar and Reminders: one server, two clients (tools/agent/design/workspace.md § 4)
    CoreApp {
        key: "calendar",
        name: "Calendar",
        detail: "Calendars and events",
        scopes: &[("calendar", "Their own calendars"), ("shared", "See calendars shared with them")],
        roles: &[("calendar", "Own calendars", &["calendar", "shared"]), ("shared", "Shared calendars only", &["shared"])],
        defaults: [Some("calendar"), Some("calendar"), Some("calendar"), Some("shared")],
        child_never: &[],
        guest: &["shared"],
        mcp: true,
    },
    CoreApp {
        key: "reminders",
        name: "Reminders",
        detail: "Lists and to-dos",
        scopes: &[("reminders", "Their own lists"), ("shared", "See lists shared with them")],
        roles: &[("reminders", "Own lists", &["reminders", "shared"]), ("shared", "Shared lists only", &["shared"])],
        defaults: [Some("reminders"), Some("reminders"), Some("reminders"), Some("shared")],
        child_never: &[],
        guest: &["shared"],
        mcp: true,
    },
    // Contacts (tools/agent/design/workspace.md § 5)
    CoreApp {
        key: "contacts",
        name: "Contacts",
        detail: "Address books and contacts",
        scopes: &[("contacts", "Their own address books"), ("shared", "See address books shared with them")],
        roles: &[("contacts", "Own address books", &["contacts", "shared"]), ("shared", "Shared address books only", &["shared"])],
        defaults: [Some("contacts"), Some("contacts"), Some("contacts"), Some("shared")],
        child_never: &[],
        guest: &["shared"],
        mcp: true,
    },
];

/// The core apps every users.json written before `appsSeen` existed already knew (see
/// `Users::open`); every extension it had then counts as known too.
const FIRST_CORE: &[&str] = &["photos"];

/// The core app a client id names.
pub fn core(id: &str) -> Option<&'static CoreApp> {
    CORE.iter().find(|a| a.key == id)
}

fn kind_index(kind: Kind) -> usize {
    match kind {
        Kind::Admin => 0,
        Kind::Member => 1,
        Kind::Child => 2,
        Kind::Guest => 3,
    }
}

/// One app's scopes and roles as this install names it: a core app or an extension, the same to
/// everything that reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct AppDef {
    /// its client id in this install
    pub id: String,
    pub name: String,
    pub detail: String,
    /// (scope, what it lets them do)
    pub scopes: Vec<(String, String)>,
    /// only admin accounts may be given these
    pub admin_only: Vec<String>,
    /// the built-in roles: (slug, name, scopes); a role's id is `<id>.<slug>`
    pub roles: Vec<(String, String, Vec<String>)>,
    /// the role slug a new account of each kind gets (admin, member, child, guest), if any
    pub defaults: [Option<String>; 4],
    /// scopes a child never holds
    pub child_never: Vec<String>,
    /// the only scopes a guest may hold
    pub guest: Vec<String>,
    /// an extension's (from its manifest), not a core app
    pub extension: bool,
}

fn strings(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

impl AppDef {
    fn from_core(c: &CoreApp) -> AppDef {
        AppDef {
            id: c.key.into(),
            name: c.name.into(),
            detail: c.detail.into(),
            scopes: c.scopes.iter().map(|(s, w)| (s.to_string(), w.to_string())).collect(),
            admin_only: vec![],
            roles: c.roles.iter().map(|(s, n, sc)| (s.to_string(), n.to_string(), strings(sc))).collect(),
            defaults: c.defaults.map(|d| d.map(str::to_string)),
            child_never: strings(c.child_never),
            guest: strings(c.guest),
            extension: false,
        }
    }

    /// An extension's entry: its roles are the scopes, its presets the built-in roles; a child
    /// holds anything but its admin-only roles, a guest nothing.
    pub fn from_extension(e: &crate::extensions::Extension) -> AppDef {
        AppDef {
            id: e.id.clone(),
            name: e.name.clone(),
            detail: e.description.clone(),
            scopes: e.roles.clone(),
            admin_only: e.admin_only.clone(),
            roles: e.role_sets(),
            defaults: [Kind::Admin, Kind::Member, Kind::Child, Kind::Guest].map(|k| e.default_for(k)),
            child_never: vec![],
            guest: vec![],
            extension: true,
        }
    }

    /// Whether an account of `kind` may ever hold `scope` here, whatever its role says.
    pub fn allows(&self, kind: Kind, scope: &str) -> bool {
        if !self.scopes.iter().any(|(s, _)| s == scope) {
            return false;
        }
        let admin_only = self.admin_only.iter().any(|s| s == scope);
        match kind {
            Kind::Admin => true,
            Kind::Member => !admin_only,
            Kind::Child => !admin_only && !self.child_never.iter().any(|s| s == scope),
            Kind::Guest => !admin_only && self.guest.iter().any(|s| s == scope),
        }
    }

    /// Its built-in roles.
    pub fn builtin_roles(&self) -> Vec<Role> {
        self.roles.iter().map(|(slug, name, scopes)| Role { id: format!("{}.{slug}", self.id), app: self.id.clone(), name: name.clone(), scopes: scopes.clone(), builtin: true }).collect()
    }

    /// The role a new account of `kind` gets here (its id), if any.
    pub fn default_role(&self, kind: Kind) -> Option<String> {
        self.defaults[kind_index(kind)].as_ref().map(|slug| format!("{}.{slug}", self.id))
    }
}

/// The catalogue of this install: the core apps, then its extensions
/// (`extensions::records`), in launcher order. An extension can't take a core app's id.
pub fn catalog(dir: &str) -> (Vec<AppDef>, Vec<crate::extensions::Extension>) {
    let mut defs: Vec<AppDef> = CORE.iter().map(AppDef::from_core).collect();
    let exts: Vec<crate::extensions::Extension> = crate::extensions::records(dir).into_iter().filter(|e| core(&e.id).is_none()).collect();
    defs.extend(exts.iter().map(AppDef::from_extension));
    (defs, exts)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    /// "<app>.<slug>"; built-in roles have fixed slugs, custom ones `c<random>`
    pub id: String,
    pub app: String,
    pub name: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub builtin: bool,
}

// --- the store -----------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default)]
struct UsersFile {
    users: Vec<User>,
    /// the apps that existed when this file was last opened; an app added since is given to the
    /// owner once (their admin role), so a new app needs no step in People. Absent = `FIRST_CORE`
    /// and every extension.
    #[serde(default, rename = "appsSeen", skip_serializing_if = "Option::is_none")]
    apps_seen: Option<Vec<String>>,
}

/// A group: its members get these app roles, on top of their own (their kind still limits them).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// `g_<random>`
    pub id: String,
    pub name: String,
    /// app id → role id
    #[serde(default)]
    pub apps: BTreeMap<String, String>,
    pub created_at: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct GroupsFile {
    groups: Vec<Group>,
}

#[derive(Serialize, Deserialize, Default)]
struct RolesFile {
    custom: Vec<Role>,
}

pub struct Users {
    file: PathBuf,
    roles_file: PathBuf,
    groups_file: PathBuf,
    lock: Mutex<()>,
    /// every app's scopes and roles in this install (`catalog`)
    catalog: Vec<AppDef>,
    /// the extensions' entries (their launcher tiles)
    extensions: Vec<crate::extensions::Extension>,
}

/// A username: a lowercase letter, then lowercase letters, digits or hyphens; 2 to 24 long.
pub fn valid_username(u: &str) -> bool {
    (2..=24).contains(&u.len()) && u.as_bytes()[0].is_ascii_lowercase() && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn clean_name(n: &str) -> String {
    n.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()
}

fn new_sub() -> String {
    const A: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut b = [0u8; 10];
    rand::fill(&mut b);
    format!("u_{}", b.iter().map(|x| A[(*x as usize) % 32] as char).collect::<String>())
}

pub fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn write_private(path: &PathBuf, body: &str) -> anyhow::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    f.write_all(body.as_bytes())?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

// --- the second factor ----------------------------------------------------------------------

impl Users {
    /// A new TOTP secret for them to add to their authenticator; it counts once confirmed.
    pub fn totp_begin(&self, sub: &str) -> anyhow::Result<String> {
        let secret = crate::totp::new_secret();
        self.change(sub, |u, _| {
            u.totp_pending = Some(Totp { secret: secret.clone(), created_at: now_ms(), last_step: 0 });
            Ok(())
        })?;
        Ok(secret)
    }

    /// Their first code: the pending secret becomes their second factor.
    pub fn totp_confirm(&self, sub: &str, code: &str) -> anyhow::Result<User> {
        let now = now_ms();
        self.change(sub, |u, _| {
            let p = u.totp_pending.clone().filter(|p| now < p.created_at + 10 * 60_000).ok_or_else(|| anyhow!(t("err.start_again_that_setup_expired", "Start again: that setup expired.", &[])))?;
            let step = crate::totp::check(&p.secret, code, now / 1000, 0).ok_or_else(|| anyhow!(t("err.that_code_is_not_right_clock", "That code is not right. Check the time on your device.", &[])))?;
            u.totp = Some(Totp { last_step: step, ..p });
            u.totp_pending = None;
            Ok(())
        })
    }

    /// Checks a sign-in code (and spends its step). Slow-free; the caller applies the policies.
    pub fn totp_check(&self, sub: &str, code: &str) -> bool {
        let now_s = now_ms() / 1000;
        self.change(sub, |u, _| {
            let t = u.totp.as_mut().ok_or_else(|| anyhow!("no second factor"))?;
            t.last_step = crate::totp::check(&t.secret, code, now_s, t.last_step).ok_or_else(|| anyhow!("wrong"))?;
            Ok(())
        })
        .is_ok()
    }

    /// Their second factor is gone (they turned it off, an admin reset it, or the break-glass).
    pub fn totp_remove(&self, sub: &str) -> anyhow::Result<User> {
        self.change(sub, |u, _| {
            u.totp = None;
            u.totp_pending = None;
            Ok(())
        })
    }
}

/// What a passcode sign-in found.
#[derive(Debug, PartialEq)]
pub enum PasscodeCheck {
    /// the username and passcode are right, and the account may sign in
    Ok(Box<UserBox>),
    /// right passcode, but the account is suspended (whose)
    Suspended(String),
    /// no such person, no passcode yet, or the wrong passcode (one answer for all three); whose
    /// account was tried, when there is one, for their activity log
    Wrong(Option<String>),
}

/// `User` in a box so `PasscodeCheck` stays small; compared by sub.
#[derive(Debug)]
pub struct UserBox(pub User);
impl PartialEq for UserBox {
    fn eq(&self, o: &Self) -> bool {
        self.0.sub == o.0.sub
    }
}

impl Users {
    /// Opens the store. A new install has nobody until the setup page makes the owner.
    pub fn open(dir: &str) -> anyhow::Result<Self> {
        let (catalog, extensions) = catalog(dir);
        let u = Users { file: PathBuf::from(dir).join("users.json"), roles_file: PathBuf::from(dir).join("roles.json"), groups_file: PathBuf::from(dir).join("groups.json"), lock: Mutex::new(()), catalog, extensions };
        u.give_new_apps_to_owner()?;
        Ok(u)
    }

    /// Every app's scopes and roles in this install: the core apps under its client ids, then the
    /// extensions.
    pub fn catalog(&self) -> &[AppDef] {
        &self.catalog
    }

    /// One app's scopes and roles, by its client id in this install.
    pub fn app(&self, id: &str) -> Option<&AppDef> {
        self.catalog.iter().find(|a| a.id == id)
    }

    /// An extension's entry (its launcher colour and icon).
    pub fn extension(&self, id: &str) -> Option<&crate::extensions::Extension> {
        self.extensions.iter().find(|e| e.id == id)
    }

    /// Whether an account of `kind` may ever hold `scope` in `app_id`, whatever its role says.
    pub fn kind_allows(&self, kind: Kind, app_id: &str, scope: &str) -> bool {
        self.app(app_id).is_some_and(|a| a.allows(kind, scope))
    }

    /// The built-in roles of every app.
    pub fn builtin_roles(&self) -> Vec<Role> {
        self.catalog.iter().flat_map(AppDef::builtin_roles).collect()
    }

    /// What a new account of `kind` gets unless the admin picks otherwise: app → role.
    pub fn default_apps(&self, kind: Kind) -> BTreeMap<String, String> {
        self.catalog.iter().filter_map(|a| a.default_role(kind).map(|r| (a.id.clone(), r))).collect()
    }

    /// Apps added to the catalogue (a core app in a new build, an extension's manifest) since
    /// users.json was last opened go to the owner with their admin role.
    fn give_new_apps_to_owner(&self) -> anyhow::Result<()> {
        if !self.file.exists() {
            return Ok(());
        }
        let _g = self.lock.lock().unwrap();
        let mut file = self.load();
        let seen: Vec<String> = file.apps_seen.clone().unwrap_or_else(|| FIRST_CORE.iter().map(|s| s.to_string()).chain(self.extensions.iter().map(|e| e.id.clone())).collect());
        let known = |id: &str| seen.iter().any(|s| s == id);
        let new: Vec<&str> = self.catalog.iter().map(|a| a.id.as_str()).filter(|id| !known(id)).collect();
        if new.is_empty() && file.apps_seen.is_some() {
            return Ok(());
        }
        let admin = self.default_apps(Kind::Admin);
        if let Some(o) = file.users.iter_mut().find(|u| u.sub == OWNER) {
            for id in &new {
                if let Some(role) = admin.get(*id) {
                    o.apps.entry(id.to_string()).or_insert_with(|| role.clone());
                    tracing::info!("people: the owner now has {id}");
                }
            }
        }
        let mut all = seen.clone();
        all.extend(new.iter().map(|s| s.to_string()));
        file.apps_seen = Some(all);
        self.save(&file)
    }

    /// Whether the owner's account exists (the setup page is closed for good once it does).
    pub fn has_owner(&self) -> bool {
        self.get(OWNER).is_some()
    }

    /// The setup page: the owner chooses their name, username and passcode (already hashed).
    pub fn create_owner(&self, username: &str, name: &str, passcode_hash: String, webauthn_id: &str) -> anyhow::Result<User> {
        let username = username.trim().to_lowercase();
        ensure!(valid_username(&username), t("err.username_is_2_24_lowercase", "A username is 2–24 lowercase letters, digits or hyphens, starting with a letter.", &[]));
        let name = clean_name(name);
        ensure!(!name.is_empty(), t("err.give_your_name", "Give your name.", &[]));
        let _g = self.lock.lock().unwrap();
        let mut file = self.load();
        ensure!(!file.users.iter().any(|u| u.sub == OWNER), t("err.ownwing_id_is_already_set_2", "OwnWing ID is already set up.", &[]));
        let now = now_ms();
        let owner = User {
            sub: OWNER.into(),
            username,
            name,
            kind: Kind::Admin,
            status: Status::Active,
            passcode_hash: Some(passcode_hash),
            apps: self.default_apps(Kind::Admin),
            webauthn_id: webauthn_id.into(),
            created_at: now,
            updated_at: now,
            quota_bytes: None,
            setup: None,
            theme: None,
            locale: None,
            totp: None,
            totp_pending: None,
            groups: vec![],
        };
        file.users.insert(0, owner.clone());
        self.save(&file)?;
        Ok(owner)
    }

    fn load(&self) -> UsersFile {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, f: &UsersFile) -> anyhow::Result<()> {
        write_private(&self.file, &serde_json::to_string_pretty(f)?)
    }

    fn load_roles(&self) -> RolesFile {
        std::fs::read_to_string(&self.roles_file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn get(&self, sub: &str) -> Option<User> {
        self.load().users.into_iter().find(|u| u.sub == sub)
    }

    pub fn by_username(&self, username: &str) -> Option<User> {
        let want = username.trim().to_lowercase();
        self.load().users.into_iter().find(|u| u.status != Status::Removed && u.username == want)
    }

    pub fn by_webauthn_id(&self, id: &str) -> Option<User> {
        self.load().users.into_iter().find(|u| u.status != Status::Removed && u.webauthn_id == id)
    }

    pub fn all(&self) -> Vec<User> {
        self.load().users
    }

    /// Checks a passcode sign-in (slow: scrypt; call it off the async threads).
    pub fn check_passcode(&self, username: &str, passcode: &str) -> PasscodeCheck {
        let user = Some(username.trim()).filter(|u| !u.is_empty()).and_then(|u| self.by_username(u));
        let Some(user) = user else {
            crate::session::waste_a_check(passcode);
            return PasscodeCheck::Wrong(None);
        };
        let Some(expected) = user.passcode_hash.clone() else {
            crate::session::waste_a_check(passcode);
            return PasscodeCheck::Wrong(Some(user.sub));
        };
        if !crate::session::hash_matches(passcode, &expected) {
            return PasscodeCheck::Wrong(Some(user.sub));
        }
        match user.status {
            Status::Active => PasscodeCheck::Ok(Box::new(UserBox(user))),
            Status::Suspended => PasscodeCheck::Suspended(user.sub),
            Status::Invited | Status::Removed => PasscodeCheck::Wrong(Some(user.sub)),
        }
    }

    // --- roles ---

    pub fn roles(&self) -> Vec<Role> {
        let mut r = self.builtin_roles();
        r.extend(self.load_roles().custom);
        r
    }

    pub fn role(&self, id: &str) -> Option<Role> {
        self.roles().into_iter().find(|r| r.id == id)
    }

    /// Adds or replaces a custom role; returns it.
    pub fn save_role(&self, id: Option<&str>, app_id: &str, name: &str, scopes: &[String]) -> anyhow::Result<Role> {
        let _g = self.lock.lock().unwrap();
        let a = self.app(app_id).cloned().ok_or_else(|| anyhow!(t("err.unknown_app", "Unknown app.", &[])))?;
        let name = clean_name(name);
        ensure!(!name.is_empty(), t("err.give_role_name", "Give the role a name.", &[]));
        ensure!(!scopes.is_empty(), t("err.pick_at_least_one_thing", "Pick at least one thing this role can do.", &[]));
        for s in scopes {
            ensure!(a.scopes.iter().any(|(x, _)| x == s), t("err.role_no_such_scope", "{app} has no \"{scope}\".", &[("app", a.name.as_str().into()), ("scope", s.as_str().into())]));
        }
        let mut f = self.load_roles();
        let role = match id {
            Some(id) => {
                ensure!(!self.builtin_roles().iter().any(|r| r.id == id), t("err.built_in_roles_cant_be", "Built-in roles can't be changed.", &[]));
                let r = f.custom.iter_mut().find(|r| r.id == id).ok_or_else(|| anyhow!(t("err.no_such_role", "No such role.", &[])))?;
                ensure!(r.app == app_id, t("err.role_stays_with_its_app", "A role stays with its app.", &[]));
                r.name = name;
                r.scopes = scopes.to_vec();
                r.clone()
            }
            None => {
                let r = Role { id: format!("{app_id}.c{}", random_b64(6).replace(['-', '_'], "x").to_lowercase()), app: app_id.into(), name, scopes: scopes.to_vec(), builtin: false };
                f.custom.push(r.clone());
                r
            }
        };
        write_private(&self.roles_file, &serde_json::to_string_pretty(&f)?)?;
        Ok(role)
    }

    /// Deletes a custom role nobody uses.
    pub fn delete_role(&self, id: &str) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        ensure!(!self.load().users.iter().any(|u| u.status != Status::Removed && u.apps.values().any(|r| r == id)), t("err.someone_still_has_this_role", "Someone still has this role.", &[]));
        ensure!(!self.load_groups().groups.iter().any(|g| g.apps.values().any(|r| r == id)), t("err.group_still_gives_this_role", "A group still gives this role.", &[]));
        let mut f = self.load_roles();
        let before = f.custom.len();
        f.custom.retain(|r| r.id != id);
        ensure!(f.custom.len() < before, t("err.no_such_role", "No such role.", &[]));
        write_private(&self.roles_file, &serde_json::to_string_pretty(&f)?)
    }

    /// The scopes `user` has in `app_id` right now: their own role's and their groups' roles',
    /// minus what their kind forbids, in catalogue order. Empty = no access (no token is minted).
    pub fn scopes(&self, user: &User, app_id: &str) -> Vec<String> {
        if !user.active() {
            return vec![];
        }
        let Some(a) = self.app(app_id) else { return vec![] };
        let groups = self.load_groups().groups;
        let role_ids = user.apps.get(app_id).into_iter().chain(user.groups.iter().filter_map(|g| groups.iter().find(|x| x.id == *g)).filter_map(|g| g.apps.get(app_id)));
        let roles: Vec<Role> = role_ids.filter_map(|r| self.role(r)).filter(|r| r.app == app_id).collect();
        a.scopes.iter().map(|(s, _)| s).filter(|s| roles.iter().any(|r| r.scopes.iter().any(|x| x == *s)) && a.allows(user.kind, s)).cloned().collect()
    }

    // --- groups: a group gives its members app roles ---

    fn load_groups(&self) -> GroupsFile {
        std::fs::read_to_string(&self.groups_file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn groups(&self) -> Vec<Group> {
        self.load_groups().groups
    }

    pub fn group(&self, id: &str) -> Option<Group> {
        self.groups().into_iter().find(|g| g.id == id)
    }

    /// The people in a group (not removed).
    pub fn members(&self, id: &str) -> Vec<User> {
        self.all().into_iter().filter(|u| u.status != Status::Removed && u.groups.iter().any(|g| g == id)).collect()
    }

    /// Adds (`id` None) or changes a group's name and apps; returns it.
    pub fn save_group(&self, id: Option<&str>, name: &str, apps: &BTreeMap<String, String>) -> anyhow::Result<Group> {
        let name = clean_name(name);
        ensure!(!name.is_empty(), t("err.give_group_name", "Give the group a name.", &[]));
        for (a, r) in apps {
            let def = self.app(a).ok_or_else(|| anyhow!(t("err.unknown_app_named", "Unknown app {app}.", &[("app", a.as_str().into())])))?;
            let role = self.role(r).ok_or_else(|| anyhow!(t("err.unknown_role_for", "Unknown role for {app}.", &[("app", def.name.as_str().into())])))?;
            ensure!(role.app == *a, t("err.that_role_belongs_to_another", "That role belongs to another app.", &[]));
        }
        let _g = self.lock.lock().unwrap();
        let mut f = self.load_groups();
        ensure!(!f.groups.iter().any(|g| g.name.eq_ignore_ascii_case(&name) && Some(g.id.as_str()) != id), t("err.group_name_taken", "There is already a group called {name}.", &[("name", name.as_str().into())]));
        let group = match id {
            Some(id) => {
                let g = f.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| anyhow!(t("err.no_such_group", "No such group.", &[])))?;
                g.name = name;
                g.apps = apps.clone();
                g.clone()
            }
            None => {
                let g = Group { id: format!("g_{}", random_b64(6).replace(['-', '_'], "x").to_lowercase()), name, apps: apps.clone(), created_at: now_ms() };
                f.groups.push(g.clone());
                g
            }
        };
        write_private(&self.groups_file, &serde_json::to_string_pretty(&f)?)?;
        Ok(group)
    }

    /// Deletes a group; returns who was in it (their access changes).
    pub fn delete_group(&self, id: &str) -> anyhow::Result<Vec<User>> {
        let members = self.members(id);
        let _g = self.lock.lock().unwrap();
        let mut f = self.load_groups();
        let before = f.groups.len();
        f.groups.retain(|g| g.id != id);
        ensure!(f.groups.len() < before, t("err.no_such_group", "No such group.", &[]));
        write_private(&self.groups_file, &serde_json::to_string_pretty(&f)?)?;
        let mut file = self.load();
        for u in file.users.iter_mut() {
            u.groups.retain(|g| g != id);
        }
        self.save(&file)?;
        Ok(members)
    }

    /// Puts a person in exactly these groups.
    pub fn set_groups(&self, sub: &str, groups: &[String]) -> anyhow::Result<User> {
        let known = self.groups();
        for g in groups {
            ensure!(known.iter().any(|k| k.id == *g), t("err.no_such_group", "No such group.", &[]));
        }
        let mut groups = groups.to_vec();
        groups.sort();
        groups.dedup();
        self.change(sub, |u, _| {
            u.groups = groups;
            Ok(())
        })
    }

    // --- changes (each returns the changed user) ---

    fn change(&self, sub: &str, f: impl FnOnce(&mut User, &[User]) -> anyhow::Result<()>) -> anyhow::Result<User> {
        let _g = self.lock.lock().unwrap();
        let mut file = self.load();
        let others: Vec<User> = file.users.iter().filter(|u| u.sub != sub).cloned().collect();
        let u = file.users.iter_mut().find(|u| u.sub == sub).ok_or_else(|| anyhow!(t("err.no_such_person", "No such person.", &[])))?;
        ensure!(u.status != Status::Removed, t("err.this_account_was_removed", "This account was removed.", &[]));
        f(u, &others)?;
        u.updated_at = now_ms();
        let out = u.clone();
        self.save(&file)?;
        Ok(out)
    }

    fn check_apps(&self, kind: Kind, apps: &BTreeMap<String, String>) -> anyhow::Result<()> {
        for (a, r) in apps {
            let def = self.app(a).ok_or_else(|| anyhow!(t("err.unknown_app_named", "Unknown app {app}.", &[("app", a.as_str().into())])))?;
            let role = self.role(r).ok_or_else(|| anyhow!(t("err.unknown_role_for", "Unknown role for {app}.", &[("app", def.name.as_str().into())])))?;
            ensure!(role.app == *a, t("err.that_role_belongs_to_another", "That role belongs to another app.", &[]));
            if !role.scopes.iter().any(|s| def.allows(kind, s)) {
                bail!(t("err.kind_cant_use", "A {kind} account can't use {app} with the role {role}.", &[("kind", kind.as_str().into()), ("app", def.name.as_str().into()), ("role", role.name.as_str().into())]));
            }
        }
        Ok(())
    }

    /// A new person, invited: returns them and the code for their setup link (shown once).
    pub fn create(&self, username: &str, name: &str, kind: Kind, apps: Option<BTreeMap<String, String>>) -> anyhow::Result<(User, String, u64)> {
        let username = username.trim().to_lowercase();
        ensure!(valid_username(&username), t("err.username_is_2_24_lowercase", "A username is 2–24 lowercase letters, digits or hyphens, starting with a letter.", &[]));
        let name = clean_name(name);
        ensure!(!name.is_empty(), t("err.give_them_name", "Give them a name.", &[]));
        let apps = apps.unwrap_or_else(|| self.default_apps(kind));
        self.check_apps(kind, &apps)?;
        let _g = self.lock.lock().unwrap();
        let mut file = self.load();
        // a removed person's folders are named after their username and kept, so a username is never reused
        ensure!(!file.users.iter().any(|u| u.username == username), t("err.someone_has_or_had_that", "Someone has (or had) that username. Pick another.", &[]));
        let mut sub = new_sub();
        while file.users.iter().any(|u| u.sub == sub) {
            sub = new_sub();
        }
        let now = now_ms();
        let (code, setup) = new_setup("invite");
        let user = User {
            sub,
            username,
            name,
            kind,
            status: Status::Invited,
            passcode_hash: None,
            apps,
            webauthn_id: random_b64(16),
            created_at: now,
            updated_at: now,
            quota_bytes: None,
            setup: Some(setup.clone()),
            theme: None,
            locale: None,
            totp: None,
            totp_pending: None,
            groups: vec![],
        };
        file.users.push(user.clone());
        self.save(&file)?;
        Ok((user, code, setup.expires_at))
    }

    /// Edits name, kind, apps and quota. The owner always stays an admin; there is always an admin.
    pub fn edit(&self, sub: &str, name: Option<&str>, kind: Option<Kind>, apps: Option<BTreeMap<String, String>>, quota: Option<Option<u64>>) -> anyhow::Result<User> {
        // validated against the kind it will have
        let current = self.get(sub).ok_or_else(|| anyhow!(t("err.no_such_person", "No such person.", &[])))?;
        let new_kind = kind.unwrap_or(current.kind);
        let new_apps = apps.clone().unwrap_or_else(|| current.apps.clone());
        self.check_apps(new_kind, &new_apps)?;
        self.change(sub, |u, others| {
            if let Some(n) = name {
                let n = clean_name(n);
                ensure!(!n.is_empty(), t("err.give_them_name", "Give them a name.", &[]));
                u.name = n;
            }
            if let Some(k) = kind {
                ensure!(!(u.is_owner() && k != Kind::Admin), t("err.owner_is_always_admin", "The owner is always an admin.", &[]));
                ensure!(k == Kind::Admin || u.kind != Kind::Admin || others.iter().any(|o| o.kind == Kind::Admin && o.active()), t("err.ownwing_needs_at_least_one", "OwnWing needs at least one admin.", &[]));
                u.kind = k;
            }
            if let Some(a) = apps {
                u.apps = a;
            }
            if let Some(q) = quota {
                u.quota_bytes = q;
            }
            Ok(())
        })
    }

    pub fn set_status(&self, sub: &str, status: Status) -> anyhow::Result<User> {
        self.change(sub, |u, others| {
            ensure!(!u.is_owner(), t("err.owners_account_cant_be_paused", "The owner's account can't be paused or removed.", &[]));
            match status {
                Status::Suspended => ensure!(u.status != Status::Suspended, t("err.already_paused", "Already paused.", &[])),
                Status::Active => {
                    ensure!(u.status == Status::Suspended, t("err.only_paused_account_can_be", "Only a paused account can be resumed.", &[]));
                    // an invite that was paused goes back to waiting for its passcode
                    if u.passcode_hash.is_none() {
                        u.status = Status::Invited;
                        return Ok(());
                    }
                }
                Status::Removed => ensure!(u.status == Status::Suspended, t("err.pause_account_before_removing_it", "Pause the account before removing it.", &[])),
                Status::Invited => bail!(t("err.use_reset_link_instead", "Use a reset link instead.", &[])),
            }
            if u.kind == Kind::Admin && status != Status::Active {
                ensure!(others.iter().any(|o| o.kind == Kind::Admin && o.active()), t("err.ownwing_needs_at_least_one", "OwnWing needs at least one admin.", &[]));
            }
            u.status = status;
            if status == Status::Removed {
                u.passcode_hash = None;
                u.setup = None;
                u.apps.clear();
            }
            Ok(())
        })
    }

    /// A new single-use setup link for `sub` (an invite again, or a reset). With `clear_passcode`
    /// their old passcode stops working now; otherwise it works until they choose a new one.
    pub fn new_setup(&self, sub: &str, clear_passcode: bool) -> anyhow::Result<(User, String, u64)> {
        let mut out = (String::new(), 0);
        let u = self.change(sub, |u, _| {
            ensure!(u.status != Status::Suspended, t("err.resume_account_first", "Resume the account first.", &[]));
            let purpose = if u.status == Status::Invited { "invite" } else { "reset" };
            let (code, setup) = new_setup(purpose);
            out = (code, setup.expires_at);
            u.setup = Some(setup);
            if clear_passcode && !u.is_owner() {
                u.passcode_hash = None;
            }
            Ok(())
        })?;
        Ok((u, out.0, out.1))
    }

    /// The person a setup code belongs to, if it is still good.
    pub fn by_setup_code(&self, code: &str) -> Option<User> {
        let h = sha256_hex(code);
        let now = now_ms();
        self.load().users.into_iter().find(|u| u.status != Status::Removed && u.status != Status::Suspended && u.setup.as_ref().is_some_and(|s| s.expires_at > now && s.hash == h))
    }

    /// Spends a setup code: sets their passcode (already hashed) and makes them active.
    pub fn redeem_setup(&self, code: &str, passcode_hash: String) -> anyhow::Result<User> {
        let u = self.by_setup_code(code).ok_or_else(|| anyhow!(t("err.this_link_has_expired_or", "This link has expired or was already used. Ask for a new one.", &[])))?;
        let h = sha256_hex(code);
        self.change(&u.sub, |u, _| {
            // checked again under the lock, so two uses of one link at once can't both succeed
            ensure!(u.setup.as_ref().is_some_and(|s| s.hash == h && s.expires_at > now_ms()), t("err.this_link_has_expired_or", "This link has expired or was already used. Ask for a new one.", &[]));
            u.passcode_hash = Some(passcode_hash);
            u.setup = None;
            u.status = Status::Active;
            Ok(())
        })
    }

    /// Light or dark for every app; returns the person as saved.
    pub fn set_theme(&self, sub: &str, theme: &str) -> anyhow::Result<User> {
        ensure!(THEMES.contains(&theme), t("err.pick_system_light_or_dark", "Pick system, light or dark.", &[]));
        self.change(sub, |u, _| {
            u.theme = Some(theme.to_string());
            Ok(())
        })
    }

    /// Their language for every app, a tag from `LOCALES`, or "" for automatic; returns the person as saved.
    pub fn set_locale(&self, sub: &str, locale: &str) -> anyhow::Result<User> {
        ensure!(locale.is_empty() || LOCALES.contains(&locale), t("err.pick_one_of_languages_ownwing", "Pick one of the languages OwnWing speaks.", &[]));
        self.change(sub, |u, _| {
            u.locale = (!locale.is_empty()).then(|| locale.to_string());
            Ok(())
        })
    }

    pub fn set_passcode(&self, sub: &str, passcode_hash: String) -> anyhow::Result<User> {
        self.change(sub, |u, _| {
            u.passcode_hash = Some(passcode_hash);
            Ok(())
        })
    }
}

/// Whether a new passcode is acceptable for `username`; an error says why not.
pub fn check_new_passcode(username: &str, passcode: &str) -> Result<(), String> {
    if passcode.chars().count() < MIN_PASSCODE {
        return Err(t("err.use_at_least_8_characters", "Use at least 8 characters.", &[]));
    }
    if passcode.to_lowercase().contains(&username.to_lowercase()) {
        return Err(t("err.dont_put_your_username", "Don't put your username in it.", &[]));
    }
    Ok(())
}

fn new_setup(purpose: &str) -> (String, Setup) {
    let code = random_b64(24);
    let s = Setup { hash: sha256_hex(&code), expires_at: now_ms() + SETUP_HOURS * 3_600_000, purpose: purpose.into() };
    (code, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::hash_passcode;

    impl Users {
        /// Makes an invited person active, as redeeming their link does.
        pub fn redeem_setup_for_test(&self, sub: &str) {
            self.change(sub, |u, _| {
                u.status = Status::Active;
                u.passcode_hash = Some("x".into());
                Ok(())
            })
            .unwrap();
        }
    }

    pub fn store() -> (Users, PathBuf) {
        let dir = std::env::temp_dir().join(format!("hid-users-{}", random_b64(6).replace(['-', '_'], "x")));
        // the tests' install has an extension, Sample Notes (fictional, testdata/sample-notes), from its manifest
        crate::extensions::sync(dir.to_str().unwrap(), &[crate::extensions::tests::sample_notes().ext]).unwrap();
        let u = Users::open(dir.to_str().unwrap()).unwrap();
        u.create_owner("owner", "Owner", crate::session::hash_passcode("owner-passcode-1"), "owner-handle").unwrap();
        (u, dir)
    }

    #[test]
    fn a_new_app_goes_to_the_owner_once() {
        // a users.json from before Files: the owner has three apps and no appsSeen
        let (u, dir) = store();
        let mut f = u.load();
        f.users[0].apps.remove("files");
        f.apps_seen = None;
        u.save(&f).unwrap();
        let sam = {
            let (s, _, _) = u.create("sam", "Sam", Kind::Member, Some([("photos".to_string(), "photos.library".to_string())].into())).unwrap();
            s
        };
        let again = Users::open(dir.to_str().unwrap()).unwrap();
        let o = again.get(OWNER).unwrap();
        assert_eq!(again.scopes(&o, "files"), ["files", "share", "links", "shared"]);
        assert!(again.scopes(&again.get(&sam.sub).unwrap(), "files").is_empty(), "only the owner is given a new app");
        // once recorded, taking it away sticks
        again.edit(OWNER, None, None, Some([("photos".to_string(), "photos.library".to_string())].into()), None).unwrap();
        let third = Users::open(dir.to_str().unwrap()).unwrap();
        assert!(third.get(OWNER).unwrap().apps.get("files").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn files_roles_follow_the_kind() {
        let (u, dir) = store();
        let drive: BTreeMap<_, _> = [("files".to_string(), "files.drive".to_string())].into();
        let (k, code, _) = u.create("kid", "Kid", Kind::Child, Some(drive.clone())).unwrap();
        u.redeem_setup(&code, hash_passcode("blue-kite-42")).unwrap();
        assert_eq!(u.scopes(&u.get(&k.sub).unwrap(), "files"), ["files", "share", "shared"], "no public links for a child");
        let (g, _, _) = u.create("guest", "Guest", Kind::Guest, None).unwrap();
        assert_eq!(u.get(&g.sub).unwrap().apps.get("files").map(String::as_str), Some("files.shared"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_owner_is_created_once_with_everything() {
        let (u, dir) = store();
        let o = u.get(OWNER).unwrap();
        assert_eq!((o.kind, o.status, o.webauthn_id.as_str()), (Kind::Admin, Status::Active, "owner-handle"));
        assert_eq!(u.scopes(&o, "sample-notes"), ["view", "edit", "share", "archive", "export", "purge"]);
        assert_eq!(u.scopes(&o, "photos"), ["library", "purge", "links", "shared"]);
        assert_eq!(u.scopes(&o, "files"), ["files", "share", "links", "shared"]);
        // opening again keeps the file
        u.edit(OWNER, Some("Alex"), None, None, None).unwrap();
        let again = Users::open(dir.to_str().unwrap()).unwrap();
        assert_eq!(again.get(OWNER).unwrap().name, "Alex");
        assert_eq!(again.get(OWNER).unwrap().webauthn_id, "owner-handle");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn invite_redeem_sign_in() {
        let (u, dir) = store();
        let (sam, code, _) = u.create("Sam", "Sam", Kind::Member, None).unwrap();
        assert_eq!((sam.username.as_str(), sam.status), ("sam", Status::Invited));
        assert!(valid_sub_like(&sam.sub));
        assert!(u.create("sam", "Other Sam", Kind::Member, None).is_err(), "usernames are unique");
        assert!(u.create("Bad Name", "x", Kind::Member, None).is_err());
        // no passcode yet: nothing signs in
        assert!(matches!(u.check_passcode("sam", "whatever123"), PasscodeCheck::Wrong(_)));
        assert_eq!(u.by_setup_code(&code).unwrap().sub, sam.sub);
        assert!(u.by_setup_code("nope").is_none());
        u.redeem_setup(&code, hash_passcode("blue-kite-42")).unwrap();
        assert!(u.redeem_setup(&code, hash_passcode("again-again")).is_err(), "single use");
        assert!(matches!(u.check_passcode("SAM ", "blue-kite-42"), PasscodeCheck::Ok(b) if b.0.sub == sam.sub));
        assert!(matches!(u.check_passcode("sam", "blue-kite-43"), PasscodeCheck::Wrong(_)));
        assert!(matches!(u.check_passcode("nobody", "blue-kite-42"), PasscodeCheck::Wrong(_)));
        // paused: the right passcode says so, the wrong one doesn't
        u.set_status(&sam.sub, Status::Suspended).unwrap();
        assert!(matches!(u.check_passcode("sam", "blue-kite-42"), PasscodeCheck::Suspended(_)));
        assert!(matches!(u.check_passcode("sam", "nope-nope-1"), PasscodeCheck::Wrong(_)));
        assert!(u.scopes(&u.get(&sam.sub).unwrap(), "photos").is_empty(), "a paused person gets no tokens");
        assert!(u.set_status(&sam.sub, Status::Active).is_ok());
        // removing needs a pause first; the username and the id never come back (their folders keep the name)
        assert!(u.set_status(&sam.sub, Status::Removed).is_err());
        u.set_status(&sam.sub, Status::Suspended).unwrap();
        u.set_status(&sam.sub, Status::Removed).unwrap();
        assert!(matches!(u.check_passcode("sam", "blue-kite-42"), PasscodeCheck::Wrong(_)));
        assert!(u.create("sam", "Sam", Kind::Member, None).is_err(), "a removed person's username isn't reused");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn valid_sub_like(s: &str) -> bool {
        crate::token::valid_sub(s) && s != OWNER
    }

    #[test]
    fn kinds_limit_what_roles_give() {
        let (u, dir) = store();
        // a member can't be given an admin-only role (Sample Notes' export, purge), even with the admin preset
        let apps: BTreeMap<_, _> = [("sample-notes".to_string(), "sample-notes.admin".to_string())].into();
        let (m, _, _) = u.create("max", "Max", Kind::Member, Some(apps.clone())).unwrap();
        let m = u.redeem_setup(&u.new_setup(&m.sub, false).unwrap().1, hash_passcode("long-enough")).unwrap();
        assert_eq!(u.scopes(&m, "sample-notes"), ["view", "edit", "share", "archive"]);
        assert!(u.scopes(&m, "files").is_empty(), "no role, no access");
        // a child: no purge or links in Photos, so a role giving only those is refused
        let cleanup = u.save_role(None, "photos", "Clean-up", &["purge".to_string(), "links".to_string()]).unwrap();
        let cleanup: BTreeMap<_, _> = [("photos".to_string(), cleanup.id)].into();
        assert!(u.create("kid", "Kid", Kind::Child, Some(cleanup)).is_err());
        let lib: BTreeMap<_, _> = [("photos".to_string(), "photos.library".to_string())].into();
        let (_, code, _) = u.create("kid", "Kid", Kind::Child, Some(lib)).unwrap();
        let k = u.redeem_setup(&code, hash_passcode("kid-passcode")).unwrap();
        assert_eq!(u.scopes(&k, "photos"), ["library", "shared"]);
        // a guest only sees what's shared
        let (g, code, _) = u.create("guest", "Guest", Kind::Guest, None).unwrap();
        let _ = g;
        let g = u.redeem_setup(&code, hash_passcode("guest-pass")).unwrap();
        assert_eq!(u.scopes(&g, "photos"), ["shared"]);
        assert!(u.edit(&g.sub, None, None, Some(apps), None).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_owner_and_the_last_admin_stay() {
        let (u, dir) = store();
        assert!(u.edit(OWNER, None, Some(Kind::Member), None, None).is_err());
        assert!(u.set_status(OWNER, Status::Suspended).is_err());
        let (a, code, _) = u.create("partner", "Partner", Kind::Admin, None).unwrap();
        u.redeem_setup(&code, hash_passcode("partner-pass")).unwrap();
        // a second admin can step down: the owner remains
        assert!(u.edit(&a.sub, None, Some(Kind::Member), None, None).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn groups_add_roles_within_the_kind() {
        let (u, dir) = store();
        let (kid, _, _) = u.create("adam", "Adam", Kind::Child, Some(BTreeMap::new())).unwrap();
        let (sam, _, _) = u.create("sam", "Sam", Kind::Member, Some([("photos".to_string(), "photos.shared".to_string())].into())).unwrap();
        for p in [&kid, &sam] {
            u.redeem_setup_for_test(&p.sub);
        }
        let family = u.save_group(None, "Family", &[("photos".to_string(), "photos.library".to_string()), ("files".to_string(), "files.drive".to_string())].into()).unwrap();
        assert!(u.save_group(None, "family", &BTreeMap::new()).is_err(), "names are unique");
        assert!(u.save_group(None, "Bad", &[("photos".to_string(), "files.drive".to_string())].into()).is_err());
        let kid = u.set_groups(&kid.sub, &[family.id.clone()]).unwrap();
        let sam = u.set_groups(&sam.sub, &[family.id.clone(), family.id.clone()]).unwrap();
        assert_eq!(sam.groups.len(), 1);
        // Sam: her own "shared only" plus the group's full library
        assert_eq!(u.scopes(&sam, "photos"), ["library", "purge", "links", "shared"]);
        // a child never gets purge or links, whatever the group says
        assert_eq!(u.scopes(&kid, "photos"), ["library", "shared"]);
        assert_eq!(u.scopes(&kid, "files"), ["files", "share", "shared"]);
        assert!(u.set_groups(&kid.sub, &["g_nope".to_string()]).is_err());
        assert_eq!(u.members(&family.id).len(), 2);
        assert!(u.delete_role("photos.library").is_err(), "built in");
        assert_eq!(u.delete_group(&family.id).unwrap().len(), 2);
        assert!(u.get(&kid.sub).unwrap().groups.is_empty());
        assert!(u.scopes(&u.get(&kid.sub).unwrap(), "photos").is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_roles() {
        let (u, dir) = store();
        let r = u.save_role(None, "sample-notes", "Sharing only", &["view".into(), "share".into()]).unwrap();
        assert!(r.id.starts_with("sample-notes.c") && !r.builtin);
        assert!(u.save_role(None, "sample-notes", "x", &["fly".into()]).is_err());
        assert!(u.save_role(Some("sample-notes.admin"), "sample-notes", "x", &["view".into()]).is_err(), "built-ins are fixed");
        let apps: BTreeMap<_, _> = [("sample-notes".to_string(), r.id.clone())].into();
        let (m, code, _) = u.create("max", "Max", Kind::Member, Some(apps)).unwrap();
        let _ = m;
        let m = u.redeem_setup(&code, hash_passcode("long-enough")).unwrap();
        assert_eq!(u.scopes(&m, "sample-notes"), ["view", "share"]);
        assert!(u.delete_role(&r.id).is_err(), "in use");
        u.save_role(Some(&r.id), "sample-notes", "Viewer plus", &["view".into(), "edit".into()]).unwrap();
        assert_eq!(u.scopes(&u.get(&m.sub).unwrap(), "sample-notes"), ["view", "edit"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn new_passcodes() {
        assert!(check_new_passcode("sam", "short").is_err());
        assert!(check_new_passcode("sam", "my-sam-pass").is_err());
        assert!(check_new_passcode("sam", "blue-kite-42").is_ok());
    }

    #[test]
    fn a_new_install_has_nobody_until_setup() {
        let dir = std::env::temp_dir().join(format!("hid-users-{}", random_b64(6).replace(['-', '_'], "x")));
        let u = Users::open(dir.to_str().unwrap()).unwrap();
        assert!(!u.has_owner() && u.all().is_empty());
        assert!(u.create_owner("Bad Name", "Alex", hash_passcode("blue-kite-42"), "h").is_err());
        let o = u.create_owner("alex", "Alex", hash_passcode("blue-kite-42"), "h").unwrap();
        assert_eq!((o.sub.as_str(), o.kind), (OWNER, Kind::Admin));
        assert!(u.has_owner());
        assert!(matches!(u.check_passcode("alex", "blue-kite-42"), PasscodeCheck::Ok(_)));
        assert!(u.create_owner("other", "Other", hash_passcode("blue-kite-42"), "h").is_err(), "setup happens once");
        let _ = std::fs::remove_dir_all(dir);
    }
}

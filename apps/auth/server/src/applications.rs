//! Applications (authentik's applications with their OAuth2/OIDC providers, tools/agent/design/sso.md):
//! every client that signs people in through OwnWing, with its exact redirect URIs, sign-out
//! return addresses, client type, token lifetimes, consent, readiness for more people and events
//! address, and the sites OwnWing protects (`outpost.rs`). `data/applications.json` (mode 600)
//! is the only source, edited in OwnWing › Single sign-on. A new install starts from `defaults()`, made
//! from the configured hosts (`Seed`, read by `env.rs`); a core app or site added to the code or to
//! the configuration later is added once on the next start, and nothing the file holds of them is
//! changed. An extension's application follows its manifest (`extensions.rs`): registered on the
//! first start that has it, and brought up to date when the manifest changes, except for what an
//! admin changed (`follow`). What each app's scopes mean stays in `users.rs` (`CORE`) and in the
//! extensions' manifests.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use anyhow::{anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::env::now_ms;
use crate::token::random_b64;
use crate::lang::t;

/// The iPhone (and iPad) OwnWing app: a native, public client.
pub const PHONE: &str = "ownwing-ios";
/// The Android OwnWing app: the iPhone's twin, its own native, public client.
pub const ANDROID: &str = "ownwing-android";
/// Where the native apps' codes are bound (never opened: they get their code from the native flow).
pub const PHONE_REDIRECT: &str = "ownwing://auth/callback";
/// OwnWing Drive (`clients/drive/`), the menu-bar app that puts Files in Finder or File Explorer
/// over WebDAV: a native, public client that signs in through the system browser (code + PKCE) at a
/// loopback address on any port (RFC 8252 § 7.3).
pub const DRIVE: &str = "ownwing-drive";
pub const DRIVE_REDIRECT: &str = "http://127.0.0.1/auth/callback";
/// Every native OwnWing app's client id, in the order a new install lists them; no extension may
/// take one (`extensions::RESERVED`).
pub const NATIVE: [&str; 3] = [PHONE, ANDROID, DRIVE];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppKind {
    /// a server-side web app (a core app or an extension)
    Web,
    /// the phone: runs the native flow, keeps a rotating refresh token, exchanges for modules
    Native,
    /// a site OwnWing protects in front of it (authentik's proxy outpost, `outpost.rs`): the
    /// reverse proxy asks OwnWing about every request (`auth_request`); the site itself knows
    /// nothing of OwnWing
    Proxy,
}

/// Who may open a protected site (a proxy application): admins, these groups, these people.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Allow {
    #[serde(default)]
    pub admins: bool,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub people: Vec<String>,
}

/// Where a protected site's sign-in lives on its own host (proxied to OwnWing). A wire name:
/// every proxy snippet already pasted uses it.
pub const OUTPOST_PREFIX: &str = "/.ownwing-auth";

/// One web application a new install registers: what an extension's manifest
/// (`ownwing-extension.json`, tools/agent/design/extensions.md) says about itself, resolved against the
/// install's domain. The core apps come from `env.rs` the same way; nothing else is special about them.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedApp {
    /// the OIDC client id (a-z0-9-)
    pub id: String,
    /// shown everywhere; None: the scope catalogue's name (`users.rs`), else the id
    pub name: Option<String>,
    /// its public origin, `https://<host>[:port]`
    pub url: String,
    /// the manifest's `auth.redirect` (a path on `url`)
    pub redirect: String,
    /// the manifest's `auth.postLogout` (a path on `url`; empty: the origin itself)
    pub post_logout: String,
    /// where it takes signed events: `POST <events>/auth/events` (`http://<service>[/path]`)
    pub events: Option<String>,
    /// the launcher's icon (an absolute address) and colour (`#RRGGBB`); None: `launcher()` decides
    pub icon: Option<String>,
    pub color: Option<String>,
    /// an extension's, from its manifest: its application follows the manifest (`follow`)
    pub extension: bool,
    /// an extension's MCP endpoint on the stack's network (`http://<service><mcp.path>`); None: it has none
    pub mcp: Option<String>,
    /// an extension's Home search on the stack's network (`http://<service><search.path>`); None: it isn't searched
    pub search: Option<String>,
    /// an extension that posts notifications (its manifest's `notifications`); None: it doesn't
    pub notify: Option<NotifySeed>,
}

/// What an extension's manifest says about the notifications it posts
/// (packages/contracts/notifications/README.md § Posting).
#[derive(Clone, Debug, PartialEq)]
pub struct NotifySeed {
    /// its container's name on the stack's network (the manifest's `service` without the port):
    /// a post must come from an address it resolves to
    pub host: String,
    /// the kinds it may post (`notifications.kinds`)
    pub kinds: Vec<String>,
}

/// What a new install's applications are made from (`env.rs` reads it from the configuration).
#[derive(Clone, Debug, PartialEq)]
pub struct Seed {
    /// OwnWing's own public address (`https://ownwing.<domain>`)
    pub id_url: String,
    /// the web apps to register, in order
    pub apps: Vec<SeedApp>,
    /// (id, name, host): the protected sites from the configuration; they can be turned off, not removed
    pub sites: Vec<(String, String, String)>,
    /// how a reverse proxy reaches OwnWing (the outpost's snippet)
    pub internal: String,
    /// the catalogue entries of the extensions in `apps` (their roles, presets, launcher tile)
    pub extensions: Vec<crate::extensions::Extension>,
    /// the MCP gateway's public origin (`https://mcp.<domain>`), the resource agents' tokens are for
    pub mcp_url: String,
    /// the gateway's client secret, from the configuration (`OWNWING_ID_MCP_SECRET_FILE`)
    pub mcp_secret: Option<String>,
}

impl Seed {
    pub fn app(&self, id: &str) -> Option<&SeedApp> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn url(&self, app: &str) -> Option<String> {
        self.app(app).map(|a| a.url.clone())
    }

    pub fn event(&self, app: &str) -> Option<String> {
        self.app(app).and_then(|a| a.events.clone())
    }

    /// The tests' install: everything under example.com, one protected site, and the reference
    /// extension (Sample Notes, the tests' fictional one, from its manifest in testdata/sample-notes).
    #[cfg(test)]
    pub fn example() -> Seed {
        let vars = [("OWNWING_DOMAIN", "example.com"), ("OWNWING_PROTECTED_SITES", "status=status.example.com:Status page"), ("OWNWING_ID_MCP_SECRET", "test-gateway-secret-0123456789abcdef")];
        crate::env::configure(&|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()), &[crate::extensions::tests::sample_notes()]).unwrap().1
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Consent {
    /// first-party: no question asked (authentik's default for its own apps)
    Implicit,
    /// the person approves once what the app will get (`/consent`)
    Explicit,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Application {
    pub id: String,
    pub name: String,
    pub kind: AppKind,
    /// exact matches only; no patterns
    pub redirect_uris: Vec<String>,
    /// where a sign-out may send the browser back (`/oauth/logout`), exactly
    #[serde(default)]
    pub post_logout_uris: Vec<String>,
    /// "none" (public: PKCE only) or "secret" (confidential: PKCE and its secret)
    pub client_auth: String,
    /// SHA-256 of the client secret, which is shown once
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_hash: Option<String>,
    /// an OwnWing token's life: 30 to 300 seconds (every verifier refuses longer)
    pub id_token_seconds: i64,
    pub access_token_seconds: i64,
    /// 0 = no refresh tokens
    pub refresh_idle_days: u32,
    pub refresh_max_days: u32,
    pub consent: Consent,
    /// the app keeps people apart (ADR 0006): anyone with a role may use it, not only the owner
    pub multi_user: bool,
    /// where the app listens for signed events (`POST <url>/auth/events`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events_url: Option<String>,
    /// the app drops one session on `{"evt":"logout","sid"}` (otherwise it only gets `revoke`)
    #[serde(default)]
    pub session_logout: bool,
    pub enabled: bool,
    #[serde(default)]
    pub updated_at: u64,
    /// proxy: the host it protects ("status.example.com")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// proxy: who may open it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<Allow>,
    /// the launcher's icon (an absolute address; an extension's `launcher.icon`) and colour
    /// (`#RRGGBB`); absent: `launcher()` picks OwnWing's own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// an extension's: what its manifest said when this application last followed it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<FromManifest>,
}

/// What an extension's manifest says of its application, resolved against the install (`follow`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FromManifest {
    pub name: String,
    pub redirect_uri: String,
    pub post_logout_uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events_url: Option<String>,
}

impl FromManifest {
    fn of(s: &SeedApp) -> FromManifest {
        FromManifest { name: s.name.clone().unwrap_or_else(|| s.id.clone()), redirect_uri: format!("{}{}", s.url, s.redirect), post_logout_uri: format!("{}{}", s.url, s.post_logout), events_url: s.events.clone() }
    }
}

/// Brings an extension's application up to what its manifest says now; whether anything changed.
/// A field follows the manifest only while it still holds what the manifest said last, so an
/// admin's own change stays. An application the file had before it followed a manifest (an
/// install from before extensions came from manifests) keeps every value, gains the manifest's
/// redirect and sign-out addresses if it lacks them, and follows from then on.
pub fn follow(a: &mut Application, s: &SeedApp) -> bool {
    let now = FromManifest::of(s);
    if a.manifest.as_ref() == Some(&now) {
        return false;
    }
    match a.manifest.take() {
        None => {
            if !a.redirect_uris.contains(&now.redirect_uri) {
                a.redirect_uris.push(now.redirect_uri.clone());
            }
            if !a.post_logout_uris.contains(&now.post_logout_uri) {
                a.post_logout_uris.push(now.post_logout_uri.clone());
            }
        }
        Some(last) => {
            if a.name == last.name {
                a.name = now.name.clone();
            }
            for (list, old, new) in [(&mut a.redirect_uris, &last.redirect_uri, &now.redirect_uri), (&mut a.post_logout_uris, &last.post_logout_uri, &now.post_logout_uri)] {
                if old != new && let Some(i) = list.iter().position(|u| u == old) {
                    if list.contains(new) {
                        list.remove(i);
                    } else {
                        list[i] = new.clone();
                    }
                }
            }
            if a.events_url == last.events_url {
                a.events_url = now.events_url.clone();
            }
        }
    }
    a.manifest = Some(now);
    a.updated_at = now_ms();
    true
}

/// The icons OwnWing serves for the core apps (`web/public/icons/<name>.svg`) and their
/// colours, by their plain names (`users::CORE`). An extension's come from its manifest
/// (`/icons/ext/<id>.svg`); any other app gets `app.svg` and its steel.
const ICONS: &[(&str, &str)] = &[("photos", "#FF7FA8"), ("files", "#36A9FF"), ("notes", "#9A7BFF"), ("calendar", "#FF6152"), ("reminders", "#2DBE8D"), ("contacts", "#17B8C4")];
const STEEL: &str = "#8FA9CC";

/// A colour as the launcher takes it: `#RRGGBB`.
pub fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// `scheme://host[:port]` of an absolute URI.
pub fn origin(uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next().filter(|h| !h.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

/// A redirect or sign-out address: absolute, https (http only for localhost), no fragment, no
/// spaces; a native app may use its own scheme.
pub fn valid_uri(uri: &str, kind: AppKind) -> bool {
    if uri.len() > 512 || uri.contains('#') || uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(o) = origin(uri) else { return false };
    if o.starts_with("https://") {
        return true;
    }
    if let Some(host) = o.strip_prefix("http://") {
        let name = host.rsplit_once(':').map_or(host, |(h, _)| h);
        return matches!(name, "localhost" | "127.0.0.1" | "[::1]");
    }
    let scheme = o.split("://").next().unwrap_or("");
    kind == AppKind::Native && scheme != "http" && scheme.starts_with(|c: char| c.is_ascii_lowercase()) && scheme.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+.-".contains(c))
}

/// RFC 8252 § 7.3: a native app's registered `http://127.0.0.1/<path>` matches the same address
/// on any port (the app listens where it can); everything else stays exact.
fn loopback_port_free(registered: &str, uri: &str) -> bool {
    let Some(path) = registered.strip_prefix("http://127.0.0.1/") else { return false };
    let Some((port, rest)) = uri.strip_prefix("http://127.0.0.1:").and_then(|r| r.split_once('/')) else { return false };
    !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()) && rest == path
}

/// What each core app speaks besides English, as BCP 47 tags: the languages its catalogs have
/// (written by `tools/scripts/i18n/i18n build`; this image has no other app's catalogs).
static CORE_LANGUAGES: LazyLock<BTreeMap<String, Vec<String>>> = LazyLock::new(|| serde_json::from_str(include_str!("languages.json")).expect("languages.json is generated"));

/// What an app speaks besides English: a core app's catalogs, an extension's manifest (`languages`; none
/// named: English only). None: an application OwnWing knows nothing of (one an admin registered).
pub fn languages(id: &str, ext: Option<&crate::extensions::Extension>) -> Option<Vec<String>> {
    match ext {
        Some(e) => Some(e.languages.clone()),
        None => crate::users::core(id).map(|_| CORE_LANGUAGES.get(id).cloned().unwrap_or_default()),
    }
}

impl Application {
    pub fn redirect_ok(&self, uri: &str) -> bool {
        self.redirect_uris.iter().any(|r| r == uri || (self.kind == AppKind::Native && loopback_port_free(r, uri)))
    }

    /// The app's home page, for links (its first redirect's origin).
    pub fn home_url(&self) -> String {
        self.redirect_uris.first().and_then(|r| origin(r)).unwrap_or_default()
    }

    /// Its tile in the launcher (`GET /api/apps`, tools/agent/design/extensions.md): `{id, name, url, icon,
    /// color, core, languages?, ui?, health?}`, `url` its public origin, `languages` what it speaks ([`languages`]), `ui` an adaptive extension's first screen (and its accessory and live document), `health` what it reads of the phone's health data. `issuer`: where OwnWing's own icons are; `ext`: the
    /// extension's entry, for an extension (its own icon and colour). An admin's icon or colour wins.
    pub fn launcher(&self, issuer: &str, ext: Option<&crate::extensions::Extension>) -> Value {
        let known = crate::users::core(&self.id).and_then(|c| ICONS.iter().find(|(k, _)| *k == c.key));
        let icon = self
            .icon
            .clone()
            .or_else(|| ext.filter(|e| e.icon.is_some()).map(|e| format!("{issuer}/icons/ext/{}.svg", e.id)))
            .unwrap_or_else(|| format!("{issuer}/icons/{}.svg", known.map_or("app", |(k, _)| k)));
        let color = self.color.clone().or_else(|| ext.and_then(|e| e.color.clone())).unwrap_or_else(|| known.map_or(STEEL, |(_, c)| c).to_string());
        let mut v = json!({ "id": self.id, "name": self.name, "url": self.home_url(), "icon": icon, "color": color, "core": crate::users::core(&self.id).is_some() });
        // the extension's own icon as a PNG, for the phones (they draw no SVG); none: they draw its letter on `color`
        if self.icon.is_none()
            && let Some(e) = ext.filter(|e| e.icon.is_some())
        {
            v["mark"] = json!(format!("{issuer}/icons/ext/{}.png", e.id));
        }
        if let Some(l) = languages(&self.id, ext) {
            v["languages"] = json!(l);
        }
        // an extension that describes its screens as data (packages/contracts/ui/README.md): the phones draw it natively
        if let Some(entry) = ext.and_then(|e| e.ui.as_deref()) {
            v["ui"] = json!({ "entry": entry });
            if let Some(accessory) = ext.and_then(|e| e.ui_accessory.as_deref()) {
                v["ui"]["accessory"] = json!(accessory);
            }
            if let Some(live) = ext.and_then(|e| e.ui_live.as_deref()) {
                v["ui"]["live"] = json!(live);
            }
        }
        // what it reads of the phone's health data, once the person says so there (packages/contracts/health/README.md)
        if let Some(health) = ext.and_then(|e| e.health.as_ref()) {
            v["health"] = json!(health);
        }
        v
    }

    pub fn refresh(&self) -> bool {
        self.refresh_max_days > 0
    }

    /// Everything an admin sees (never the secret's hash); a protected site also its proxy snippet.
    pub fn admin_view(&self, seed: &Seed) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            o.remove("secretHash");
            o.remove("manifest");
            o.insert("hasSecret".into(), json!(self.secret_hash.is_some()));
            o.insert("builtin".into(), json!(self.kind != AppKind::Proxy || seed.sites.iter().any(|(id, _, _)| *id == self.id)));
            if self.kind == AppKind::Proxy {
                o.insert("npmSnippet".into(), json!(npm_snippet(&seed.internal)));
            }
        }
        v
    }

    /// Applies an admin's change (`PATCH /api/admin/apps/<id>`), checking every value.
    pub fn apply(&mut self, b: &Value) -> anyhow::Result<()> {
        let o = b.as_object().ok_or_else(|| anyhow!("Send the changes as an object."))?;
        let uris = |k: &str| -> anyhow::Result<Option<Vec<String>>> {
            let Some(v) = o.get(k) else { return Ok(None) };
            let list: Vec<String> = serde_json::from_value(v.clone()).map_err(|_| anyhow!("{k} is a list of addresses."))?;
            let list: Vec<String> = list.into_iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).collect();
            ensure!(list.len() <= 10, t("err.at_most_ten_addresses", "At most ten addresses.", &[]));
            for u in &list {
                ensure!(valid_uri(u, self.kind), t("err.not_a_full_https_address", "\"{address}\" isn't a full https address (no # part, no spaces).", &[("address", u.as_str().into())]));
            }
            Ok(Some(list))
        };
        if let Some(l) = uris("redirectUris")? {
            ensure!(!l.is_empty(), t("err.app_needs_at_least_one", "An app needs at least one redirect address.", &[]));
            self.redirect_uris = l;
        }
        if let Some(l) = uris("postLogoutUris")? {
            self.post_logout_uris = l;
        }
        let num = |k: &str| o.get(k).map(|v| v.as_i64().ok_or_else(|| anyhow!("{k} is a whole number."))).transpose();
        if let Some(n) = num("idTokenSeconds")? {
            ensure!((30..=300).contains(&n), t("err.home_token_lives_30_to", "An OwnWing token lives 30 to 300 seconds.", &[]));
            self.id_token_seconds = n;
        }
        if let Some(n) = num("accessTokenSeconds")? {
            ensure!((60..=3600).contains(&n), t("err.access_token_lives_1_to", "An access token lives 1 to 60 minutes.", &[]));
            self.access_token_seconds = n;
        }
        if let Some(n) = num("refreshIdleDays")? {
            ensure!((0..=365).contains(&n), t("err.refresh_tokens_last_at_most", "Refresh tokens last at most a year.", &[]));
            self.refresh_idle_days = n as u32;
        }
        if let Some(n) = num("refreshMaxDays")? {
            ensure!((0..=365).contains(&n), t("err.refresh_tokens_last_at_most", "Refresh tokens last at most a year.", &[]));
            self.refresh_max_days = n as u32;
        }
        ensure!(
            (self.refresh_max_days == 0) == (self.refresh_idle_days == 0) && self.refresh_idle_days <= self.refresh_max_days,
            "The idle limit must be at most the absolute limit (both 0 for no refresh tokens)."
        );
        if let Some(v) = o.get("consent") {
            self.consent = serde_json::from_value(v.clone()).map_err(|_| anyhow!("consent is implicit or explicit."))?;
        }
        if let Some(v) = o.get("name") {
            let n: String = v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect::<String>().trim().to_string();
            ensure!(!n.is_empty(), t("err.give_app_name", "Give the app a name.", &[]));
            self.name = n;
        }
        if let Some(v) = o.get("eventsUrl") {
            self.events_url = match v {
                Value::Null => None,
                Value::String(s) if s.trim().is_empty() => None,
                Value::String(s) => {
                    let s = s.trim().trim_end_matches('/').to_string();
                    ensure!((s.starts_with("http://") || s.starts_with("https://")) && origin(&s).is_some() && !s.contains('#') && !s.contains(char::is_whitespace), "The events address is http(s)://host[:port][/path].");
                    Some(s)
                }
                _ => bail!("eventsUrl is an address or null."),
            };
        }
        if let Some(v) = o.get("icon") {
            self.icon = match v.as_str().map(str::trim) {
                None | Some("") => None,
                Some(u) => {
                    ensure!(valid_uri(u, AppKind::Web), "The icon is a full https address.");
                    Some(u.into())
                }
            };
        }
        if let Some(v) = o.get("color") {
            self.color = match v.as_str().map(str::trim) {
                None | Some("") => None,
                Some(c) => {
                    ensure!(valid_color(c), "A colour is #RRGGBB.");
                    Some(c.to_uppercase())
                }
            };
        }
        if let Some(v) = o.get("allow") {
            ensure!(self.kind == AppKind::Proxy, t("err.only_protected_site_has_allow", "Only a protected site has an allow list.", &[]));
            let a: Allow = serde_json::from_value(v.clone()).map_err(|_| anyhow!("allow is {{admins, groups, people}}."))?;
            self.allow = Some(a);
        }
        for (k, field) in [("multiUser", &mut self.multi_user), ("sessionLogout", &mut self.session_logout), ("enabled", &mut self.enabled)] {
            if let Some(v) = o.get(k) {
                *field = v.as_bool().ok_or_else(|| anyhow!("{k} is true or false."))?;
            }
        }
        self.updated_at = now_ms();
        Ok(())
    }
}

fn web(id: &str, redirect: &str, multi_user: bool, events_url: Option<String>) -> Application {
    Application {
        id: id.into(),
        name: crate::users::core(id).map_or(id, |a| a.name).into(),
        kind: AppKind::Web,
        redirect_uris: vec![redirect.into()],
        post_logout_uris: origin(redirect).into_iter().collect(),
        client_auth: "none".into(),
        secret_hash: None,
        id_token_seconds: 60,
        access_token_seconds: 600,
        refresh_idle_days: 0,
        refresh_max_days: 0,
        consent: Consent::Implicit,
        multi_user,
        events_url,
        // Photos and Files keep each session's `sid` and drop that one on `logout` (2026-12-03)
        session_logout: matches!(id, "photos" | "files"),
        enabled: true,
        updated_at: now_ms(),
        host: None,
        allow: None,
        icon: None,
        color: None,
        manifest: None,
    }
}

/// A web application from what it says about itself (`SeedApp`: a manifest, or a core app).
pub fn from_seed(s: &SeedApp) -> Application {
    let mut a = web(&s.id, &format!("{}{}", s.url, s.redirect), true, s.events.clone());
    if let Some(n) = &s.name {
        a.name = n.clone();
    }
    a.post_logout_uris = vec![format!("{}{}", s.url, s.post_logout)];
    a.icon = s.icon.clone();
    a.color = s.color.clone();
    if s.extension {
        a.manifest = Some(FromManifest::of(s));
    }
    a
}

/// An app id: 2–24 lowercase letters, digits or hyphens, starting with a letter.
pub fn valid_id(id: &str) -> bool {
    (2..=24).contains(&id.len()) && id.starts_with(|c: char| c.is_ascii_lowercase()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A host name: lowercase letters, digits, hyphens and dots, with a dot.
pub fn valid_host(h: &str) -> bool {
    (4..=253).contains(&h.len()) && h.contains('.') && !h.starts_with(['.', '-']) && !h.ends_with('.') && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

/// A protected site (proxy application) for `host`: admins may open it until told otherwise.
pub fn proxy(id: &str, name: &str, host: &str) -> Application {
    Application {
        id: id.into(),
        name: name.into(),
        kind: AppKind::Proxy,
        redirect_uris: vec![format!("https://{host}{OUTPOST_PREFIX}/callback")],
        post_logout_uris: vec![format!("https://{host}/")],
        client_auth: "none".into(),
        secret_hash: None,
        id_token_seconds: 60,
        access_token_seconds: 600,
        refresh_idle_days: 0,
        refresh_max_days: 0,
        consent: Consent::Implicit,
        multi_user: true,
        events_url: None,
        session_logout: false,
        enabled: true,
        updated_at: now_ms(),
        host: Some(host.into()),
        allow: Some(Allow { admins: true, ..Default::default() }),
        icon: None,
        color: None,
        manifest: None,
    }
}

/// What an admin adds to the site's server block in an nginx proxy (Nginx Proxy Manager: the proxy
/// host's Advanced tab), the same for every protected site; `internal` is how nginx reaches
/// OwnWing (apps/auth/README.md § Protecting a site).
pub fn npm_snippet(internal: &str) -> String {
    r#"# OwnWing in front of this site (apps/auth/README.md, Protecting a site)
auth_request /.ownwing-auth/check;
auth_request_set $ownwing_user $upstream_http_x_ownwing_user;
error_page 401 = @ownwing_signin;

location /.ownwing-auth/ {
    auth_request off;
    proxy_pass {internal};
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header X-Real-IP $remote_addr;
}

location = /.ownwing-auth/check {
    internal;
    auth_request off;
    proxy_pass {internal}/.ownwing-auth/check;
    proxy_pass_request_body off;
    proxy_set_header Content-Length "";
    proxy_set_header Host $host;
    proxy_set_header X-Original-URI $request_uri;
    proxy_set_header X-Forwarded-Proto $scheme;
}

location @ownwing_signin {
    auth_request off;
    add_header Cache-Control "no-store" always;
    return 302 https://$host/.ownwing-auth/start$request_uri;
}
"#
    .replace("{internal}", internal)
}

fn phone() -> Application {
    native(PHONE, "OwnWing app")
}

fn android() -> Application {
    native(ANDROID, "OwnWing for Android")
}

fn drive() -> Application {
    Application { redirect_uris: vec![DRIVE_REDIRECT.into()], ..native(DRIVE, "OwnWing Drive") }
}

/// A native OwnWing app (`NATIVE`): the native flow (OwnWing Drive: the system browser instead),
/// a rotating refresh token, token exchange.
fn native(id: &str, name: &str) -> Application {
    Application {
        id: id.into(),
        name: name.into(),
        kind: AppKind::Native,
        redirect_uris: vec![PHONE_REDIRECT.into()],
        post_logout_uris: vec![],
        client_auth: "none".into(),
        secret_hash: None,
        id_token_seconds: 300,
        access_token_seconds: 600,
        // like the device token it replaces: 180 days at most, and signed out after 60 unopened
        refresh_idle_days: 60,
        refresh_max_days: 180,
        consent: Consent::Implicit,
        multi_user: true,
        events_url: None,
        session_logout: false,
        enabled: true,
        updated_at: now_ms(),
        host: None,
        allow: None,
        icon: None,
        color: None,
        manifest: None,
    }
}

/// The MCP gateway (`agents.rs`, tools/agent/design/mcp.md): a confidential client that trades coding
/// agents' tokens for each app's (token exchange) and reads them (introspection). It signs nobody in:
/// it has no scopes, so no launcher tile and no person "has" it.
pub fn gateway(seed: &Seed) -> Application {
    let mut a = web(crate::agents::GATEWAY, &format!("{}/auth/callback", seed.mcp_url), true, None);
    a.name = "MCP gateway".into();
    a.post_logout_uris = vec![];
    if let Some(s) = &seed.mcp_secret {
        a.secret_hash = Some(crate::users::sha256_hex(s));
        a.client_auth = "secret".into();
    }
    a
}

/// The native apps every install has (`NATIVE`): the iPhone's, Android's and OwnWing Drive's.
fn natives() -> [Application; 3] {
    [phone(), android(), drive()]
}

/// What a new install starts with, from the configured hosts: the core apps and the extensions at their public
/// addresses, each ready for everyone and with its events address on the stack's network, the
/// phone, and the protected sites the configuration names.
pub fn defaults(seed: &Seed) -> Vec<Application> {
    let mut out: Vec<Application> = seed.apps.iter().map(from_seed).collect();
    out.push(phone());
    out.extend(natives());
    out.push(gateway(seed));
    out.extend(seed.sites.iter().map(|(id, name, host)| proxy(id, name, host)));
    out
}

#[derive(Serialize, Deserialize, Default)]
struct AppsFile {
    apps: Vec<Application>,
}

pub struct Applications {
    file: PathBuf,
    lock: Mutex<()>,
    seed: Seed,
}

impl Applications {
    /// Opens the registry: a new install gets `defaults()`, and an app the code or the configuration
    /// knows that the file doesn't yet is added once (a site whose host is already taken is not).
    /// The configuration never changes what the file already holds. Fields older builds wrote and
    /// this one doesn't know are dropped.
    ///
    /// An extension's application is added, or follows its manifest (`follow`); one whose id is
    /// another kind of application here, or whose address another app has, is skipped. The
    /// catalogue of the extensions registered is kept in `data/extensions.json` (`extensions::sync`).
    pub fn open(dir: &str, seed: Seed) -> anyhow::Result<Self> {
        let a = Applications { file: PathBuf::from(dir).join("applications.json"), lock: Mutex::new(()), seed };
        let _g = a.lock.lock().unwrap();
        let first = !a.file.exists();
        let mut f = a.load();
        let mut added = vec![];
        let mut followed = vec![];
        let mut registered = vec![];
        for app in defaults(&a.seed) {
            if let Some(s) = a.seed.apps.iter().find(|s| s.extension && s.id == app.id) {
                let taken = f.apps.iter().any(|x| x.home_url() == app.home_url());
                match f.apps.iter_mut().find(|x| x.id == app.id) {
                    Some(x) if x.kind == AppKind::Web => {
                        if follow(x, s) {
                            followed.push(app.id.clone());
                        }
                        registered.push(app.id.clone());
                    }
                    Some(_) => tracing::warn!("extensions: {} is skipped: a protected site or the phone already has that id", app.id),
                    None if taken => tracing::warn!("extensions: {} is skipped: another app already has {}", app.id, app.home_url()),
                    None => {
                        added.push(app.id.clone());
                        registered.push(app.id.clone());
                        f.apps.push(app);
                    }
                }
                continue;
            }
            if f.apps.iter().any(|x| x.id == app.id) {
                continue;
            }
            if let Some(h) = app.host.as_deref().filter(|h| f.apps.iter().any(|x| x.host.as_deref() == Some(*h) || x.redirect_uris.iter().any(|r| origin(r).as_deref() == Some(&format!("https://{h}"))))) {
                tracing::warn!("applications: {} isn't added: another app already has {h}", app.id);
                continue;
            }
            added.push(app.id.clone());
            f.apps.push(app);
        }
        // the gateway's secret comes from the configuration once there is one (an install from
        // before it, or before `./ownwing init` made it)
        if let Some(secret) = &a.seed.mcp_secret
            && let Some(g) = f.apps.iter_mut().find(|x| x.id == crate::agents::GATEWAY && x.secret_hash.is_none())
        {
            g.secret_hash = Some(crate::users::sha256_hex(secret));
            g.client_auth = "secret".into();
            g.updated_at = now_ms();
            added.push(format!("{} (its secret)", g.id));
        }
        if !added.is_empty() || a.file.exists() {
            a.save(&f)?;
            if first {
                tracing::info!("applications: a new install ({})", added.join(", "));
            } else if !added.is_empty() {
                tracing::info!("applications: added {}", added.join(", "));
            }
            if !followed.is_empty() {
                tracing::info!("applications: {} follow their manifests", followed.join(", "));
            }
        }
        let exts: Vec<crate::extensions::Extension> = a.seed.extensions.iter().filter(|e| registered.contains(&e.id)).cloned().collect();
        crate::extensions::sync(dir, &exts)?;
        drop(_g);
        Ok(a)
    }

    fn load(&self) -> AppsFile {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self, f: &AppsFile) -> anyhow::Result<()> {
        crate::users::write_private(&self.file, &serde_json::to_string_pretty(f)?)
    }

    pub fn all(&self) -> Vec<Application> {
        self.load().apps
    }

    /// An application, enabled or not.
    pub fn get(&self, id: &str) -> Option<Application> {
        self.load().apps.into_iter().find(|a| a.id == id)
    }

    /// An enabled application.
    pub fn enabled(&self, id: &str) -> Option<Application> {
        self.get(id).filter(|a| a.enabled)
    }

    pub fn multi_user(&self, id: &str) -> bool {
        self.get(id).is_some_and(|a| a.multi_user)
    }

    /// What an admin sees of one application (`Application::admin_view`).
    pub fn admin_view(&self, app: &Application) -> Value {
        app.admin_view(&self.seed)
    }

    /// Where each app with an events address listens (`events.rs`).
    pub fn event_targets(&self) -> Vec<(String, String)> {
        self.all().into_iter().filter(|a| a.enabled).filter_map(|a| a.events_url.clone().map(|u| (a.id, u))).collect()
    }

    /// The apps that drop one session on a `logout` event.
    pub fn session_logout_apps(&self) -> Vec<String> {
        self.all().into_iter().filter(|a| a.enabled && a.session_logout && a.events_url.is_some()).map(|a| a.id).collect()
    }

    /// The enabled protected site for a host (`outpost.rs`).
    pub fn by_host(&self, host: &str) -> Option<Application> {
        self.all().into_iter().find(|a| a.enabled && a.kind == AppKind::Proxy && a.host.as_deref() == Some(host))
    }

    /// A new protected site; returns it. Never OwnWing's own host.
    pub fn create_proxy(&self, id: &str, name: &str, host: &str, issuer: &str) -> anyhow::Result<Application> {
        let host = host.trim().to_lowercase();
        ensure!(valid_id(id), t("err.app_id_is_2_24", "An app id is 2–24 lowercase letters, digits or hyphens.", &[]));
        ensure!(valid_host(&host), t("err.not_a_host_name", "\"{host}\" isn't a host name.", &[("host", host.as_str().into())]));
        ensure!(origin(issuer).is_none_or(|o| o != format!("https://{host}")) && self.seed.id_url != format!("https://{host}"), t("err.ownwing_id_cant_be_behind", "OwnWing's own address can't be a protected site.", &[]));
        let name = name.chars().filter(|c| !c.is_control()).take(40).collect::<String>().trim().to_string();
        ensure!(!name.is_empty(), t("err.give_site_name", "Give the site a name.", &[]));
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        ensure!(!f.apps.iter().any(|a| a.id == id), t("err.app_id_taken", "There is already an app {id}.", &[("id", id.into())]));
        ensure!(!f.apps.iter().any(|a| a.host.as_deref() == Some(&host) || a.redirect_uris.iter().any(|r| origin(r).as_deref() == Some(&format!("https://{host}")))), t("err.host_already_an_app", "{host} is already an app.", &[("host", host.as_str().into())]));
        let a = proxy(id, &name, &host);
        f.apps.push(a.clone());
        self.save(&f)?;
        Ok(a)
    }

    /// Removes a protected site (built-in apps can only be turned off).
    pub fn delete_proxy(&self, id: &str) -> anyhow::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        ensure!(f.apps.iter().any(|a| a.id == id && a.kind == AppKind::Proxy), t("err.only_protected_site_can_be", "Only a protected site can be removed; turn an app off instead.", &[]));
        ensure!(!self.seed.sites.iter().any(|(s, _, _)| *s == id), t("err.site_from_servers_configuration_can", "A site from the server's configuration can be turned off, not removed.", &[]));
        f.apps.retain(|a| a.id != id);
        self.save(&f)
    }

    /// Changes one application; returns it before and after.
    pub fn update(&self, id: &str, b: &Value) -> anyhow::Result<(Application, Application)> {
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        let a = f.apps.iter_mut().find(|a| a.id == id).ok_or_else(|| anyhow!(t("err.no_such_app", "No such app.", &[])))?;
        let before = a.clone();
        let mut after = a.clone();
        after.apply(b)?;
        *a = after.clone();
        self.save(&f)?;
        Ok((before, after))
    }

    /// A new client secret (shown once; the old one stops working), or none (`remove`): a public client.
    pub fn set_secret(&self, id: &str, remove: bool) -> anyhow::Result<Option<String>> {
        let _g = self.lock.lock().unwrap();
        let mut f = self.load();
        let a = f.apps.iter_mut().find(|a| a.id == id).ok_or_else(|| anyhow!(t("err.no_such_app", "No such app.", &[])))?;
        ensure!(a.kind == AppKind::Web || remove, t("err.phone_app_cant_keep_secret", "A phone app can't keep a secret; it uses PKCE only.", &[]));
        let secret = (!remove).then(|| format!("hcs_{}", random_b64(32)));
        a.secret_hash = secret.as_deref().map(crate::users::sha256_hex);
        a.client_auth = if remove { "none" } else { "secret" }.into();
        a.updated_at = now_ms();
        self.save(&f)?;
        Ok(secret)
    }
}

/// Whether `secret` is the app's client secret.
pub fn secret_ok(app: &Application, secret: Option<&str>) -> bool {
    match (&app.secret_hash, secret) {
        (None, _) => app.client_auth == "none",
        (Some(h), Some(s)) => crate::session::ct_eq(&crate::users::sha256_hex(s), h),
        (Some(_), None) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> String {
        std::env::temp_dir().join(format!("hid-apps-{}", random_b64(6).replace(['-', '_'], "x"))).to_str().unwrap().to_string()
    }

    fn seed(vars: &[(&str, &str)]) -> Seed {
        crate::env::configure(&|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()), &[]).unwrap().1
    }

    #[test]
    fn a_new_install_from_the_configured_hosts_then_the_file_is_the_source() {
        let d = dir();
        let apps = Applications::open(&d, Seed::example()).unwrap();
        let photos = apps.get("photos").unwrap();
        assert!(photos.multi_user && photos.enabled);
        assert_eq!(photos.name, "Photos");
        assert_eq!(photos.redirect_uris, vec!["https://photos.example.com/auth/callback"]);
        assert_eq!(photos.events_url.as_deref(), Some("http://photos:8080"));
        assert_eq!(photos.post_logout_uris, vec!["https://photos.example.com"]);
        assert_eq!(apps.get("sample-notes").unwrap().events_url.as_deref(), Some("http://sample-notes:3000"));
        assert_eq!(apps.get("files").unwrap().events_url.as_deref(), Some("http://files:8080"));
        for id in NATIVE {
            let a = apps.get(id).unwrap();
            assert_eq!((a.kind, a.client_auth.as_str()), (AppKind::Native, "none"), "{id}");
            assert!(crate::extensions::RESERVED.contains(&id), "{id} is reserved");
        }
        let droid = apps.get(ANDROID).unwrap();
        assert_eq!((droid.kind, droid.client_auth.as_str(), droid.redirect_uris.as_slice()), (AppKind::Native, "none", [PHONE_REDIRECT.to_string()].as_slice()));
        // the MCP gateway: a confidential client at its own host, its secret from the configuration
        let gw = apps.get(crate::agents::GATEWAY).unwrap();
        assert_eq!((gw.home_url().as_str(), gw.client_auth.as_str()), ("https://mcp.example.com", "secret"));
        assert!(secret_ok(&gw, Some("test-gateway-secret-0123456789abcdef")) && !secret_ok(&gw, None));
        let site = apps.get("status").unwrap();
        assert_eq!((site.kind, site.host.as_deref(), site.name.as_str()), (AppKind::Proxy, Some("status.example.com"), "Status page"));
        assert_eq!(apps.admin_view(&site)["builtin"], true);
        assert!(apps.admin_view(&site)["npmSnippet"].as_str().unwrap().contains("proxy_pass http://id:3000/.ownwing-auth/check;"));
        assert!(apps.delete_proxy("status").is_err(), "a configured site is turned off, not removed");
        // an admin change survives the next start
        apps.update("photos", &json!({ "multiUser": false })).unwrap();
        assert!(!Applications::open(&d, Seed::example()).unwrap().multi_user("photos"));
        // an app the code gains later is added once; one an admin removed from the file comes back
        let mut f = apps.load();
        f.apps.retain(|a| a.id != "files");
        apps.save(&f).unwrap();
        assert_eq!(Applications::open(&d, Seed::example()).unwrap().get("files").unwrap().home_url(), "https://files.example.com");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn nothing_configured_is_a_laptop_with_no_protected_sites() {
        let d = dir();
        let apps = Applications::open(&d, seed(&[])).unwrap();
        assert_eq!(apps.get("files").unwrap().home_url(), "https://files.ownwing.localhost");
        assert_eq!(apps.all().iter().filter(|a| a.kind == AppKind::Proxy).count(), 0);
        assert_eq!(apps.all().len(), 10, "six core apps, the three native apps (iPhone, Android, Drive) and the MCP gateway; no extensions without manifests");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_launcher_tile() {
        let a = from_seed(&SeedApp { id: "sample-notes".into(), name: Some("Sample Notes".into()), url: "https://sample-notes.example.com".into(), redirect: "/login/done".into(), post_logout: "/".into(), events: None, icon: Some("https://sample-notes.example.com/icon.svg".into()), color: Some("#123ABC".into()), extension: false, mcp: None, search: None, notify: None });
        assert_eq!(a.redirect_uris, ["https://sample-notes.example.com/login/done"]);
        assert_eq!(a.post_logout_uris, ["https://sample-notes.example.com/"]);
        assert_eq!(a.launcher("https://ownwing.example.com", None), json!({ "id": "sample-notes", "name": "Sample Notes", "url": "https://sample-notes.example.com", "icon": "https://sample-notes.example.com/icon.svg", "color": "#123ABC", "core": false }));
        // an app OwnWing ships an icon for
        let mut photos = web("photos", "https://photos.lan.test/auth/callback", true, None);
        assert_eq!(photos.launcher("https://ownwing.lan.test", None)["icon"], "https://ownwing.lan.test/icons/photos.svg");
        assert!(photos.apply(&json!({ "color": "red" })).is_err());
        photos.apply(&json!({ "color": "#abcdef", "icon": "https://cdn.lan.test/p.svg" })).unwrap();
        assert_eq!((photos.launcher("x", None)["color"].as_str(), photos.launcher("x", None)["icon"].as_str()), (Some("#ABCDEF"), Some("https://cdn.lan.test/p.svg")));
        assert_eq!(web("other", "https://o.example.com/cb", true, None).launcher("https://ownwing.example.com", None)["icon"], "https://ownwing.example.com/icons/app.svg");
    }

    #[test]
    fn an_existing_install_loads_unchanged_whatever_the_configuration() {
        let d = dir();
        std::fs::create_dir_all(&d).unwrap();
        // an install with its own hosts, its own sites, and a field this build doesn't know
        let before = seed(&[
            ("OWNWING_DOMAIN", "lan.test"),
            ("OWNWING_HOST_PHOTOS", "photos.lan.test"),
            ("OWNWING_PROTECTED_SITES", "status=status.lan.test:Status page,wiki=wiki.lan.test"),
        ]);
        let mut old = serde_json::to_value(AppsFile { apps: defaults(&before) }).unwrap();
        for a in old["apps"].as_array_mut().unwrap() {
            a["legacyFlow"] = json!(true);
            if a["id"] == "photos" {
                a["name"] = json!("Pictures");
            }
        }
        let file = std::path::Path::new(&d).join("applications.json");
        std::fs::write(&file, old.to_string()).unwrap();
        let was: AppsFile = serde_json::from_value(old).unwrap();
        // started with nothing configured, or with other hosts: the file wins and nothing is added twice
        for now in [seed(&[]), seed(&[("OWNWING_DOMAIN", "example.com"), ("OWNWING_PROTECTED_SITES", "other=status.lan.test")])] {
            let apps = Applications::open(&d, now).unwrap();
            assert_eq!(apps.all(), was.apps);
            assert_eq!(apps.get("photos").unwrap().home_url(), "https://photos.lan.test");
            assert_eq!(apps.get("photos").unwrap().name, "Pictures");
            assert_eq!(apps.admin_view(&apps.get("wiki").unwrap())["builtin"], false, "no longer in the configuration: an admin may remove it");
        }
        let raw = std::fs::read_to_string(&file).unwrap();
        assert!(!raw.contains("legacyFlow"), "rewritten without fields this build doesn't know");
        // a site the configuration gains later is added once
        let apps = Applications::open(&d, seed(&[("OWNWING_PROTECTED_SITES", "git=git.lan.test:Git")])).unwrap();
        assert_eq!(apps.get("git").unwrap().host.as_deref(), Some("git.lan.test"));
        assert_eq!(apps.all().len(), was.apps.len() + 1);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn exact_redirects_and_sign_out_pages() {
        let a = web("photos", "https://photos.example.com/auth/callback", true, None);
        assert!(a.redirect_ok("https://photos.example.com/auth/callback"));
        for bad in ["https://photos.example.com/auth/callback/", "https://photos.example.com/auth/callback?x=1", "https://photos.example.com.evil.test/auth/callback", "HTTPS://photos.example.com/auth/callback"] {
            assert!(!a.redirect_ok(bad), "{bad}");
        }
    }

    #[test]
    fn admin_changes_are_checked() {
        let mut a = web("files", "https://files.example.com/auth/callback", false, None);
        assert!(a.apply(&json!({ "idTokenSeconds": 600 })).is_err(), "no verifier takes more than 300 s");
        assert!(a.apply(&json!({ "redirectUris": [] })).is_err());
        assert!(a.apply(&json!({ "redirectUris": ["http://files.example.com/cb"] })).is_err(), "https only");
        assert!(a.apply(&json!({ "redirectUris": ["https://files.example.com/cb#x"] })).is_err());
        assert!(a.apply(&json!({ "redirectUris": ["files://cb"] })).is_err(), "a custom scheme is for native apps");
        assert!(a.apply(&json!({ "refreshIdleDays": 30 })).is_err(), "idle without a maximum");
        a.apply(&json!({ "redirectUris": ["https://files.example.com/auth/callback", "http://localhost:5173/auth/callback"], "refreshIdleDays": 30, "refreshMaxDays": 90, "consent": "explicit", "eventsUrl": "http://files:8080/" })).unwrap();
        assert_eq!(a.redirect_uris.len(), 2);
        assert_eq!(a.events_url.as_deref(), Some("http://files:8080"));
        assert_eq!(a.consent, Consent::Explicit);
        assert!(a.apply(&json!({ "enabled": "yes" })).is_err());
        let mut p = phone();
        assert!(p.apply(&json!({ "redirectUris": ["ownwing://auth/callback", "home-app.dev://cb"] })).is_ok());
    }

    #[test]
    fn secrets() {
        let d = dir();
        let apps = Applications::open(&d, Seed::example()).unwrap();
        let photos = apps.get("photos").unwrap();
        assert!(secret_ok(&photos, None), "a public client needs none");
        let s = apps.set_secret("photos", false).unwrap().unwrap();
        let photos = apps.get("photos").unwrap();
        assert!(secret_ok(&photos, Some(&s)));
        assert!(!secret_ok(&photos, None) && !secret_ok(&photos, Some("hcs_nope")));
        assert!(!apps.admin_view(&photos).to_string().contains(photos.secret_hash.as_deref().unwrap()), "never shown");
        assert!(apps.set_secret(PHONE, false).is_err());
        assert!(apps.set_secret(ANDROID, false).is_err(), "a native app is a public client");
        apps.set_secret("photos", true).unwrap();
        assert!(secret_ok(&apps.get("photos").unwrap(), None));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_new_install_with_an_extension() {
        use crate::users::{OWNER, Users};
        let d = dir();
        let apps = Applications::open(&d, Seed::example()).unwrap();
        let a = apps.get("sample-notes").unwrap();
        assert_eq!((a.name.as_str(), a.redirect_uris.as_slice(), a.post_logout_uris.as_slice(), a.events_url.as_deref()), ("Sample Notes", &["https://sample-notes.example.com/auth/callback".to_string()][..], &["https://sample-notes.example.com".to_string()][..], Some("http://sample-notes:3000")));
        let u = Users::open(&d).unwrap();
        u.create_owner("owner", "Owner", "x".into(), "h").unwrap();
        assert_eq!(u.get(OWNER).unwrap().apps.get("sample-notes").map(String::as_str), Some("sample-notes.admin"), "the manifest's defaultRoles");
        assert_eq!(u.catalog().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["photos", "files", "notes", "calendar", "reminders", "contacts", "sample-notes"]);
        // an admin's rename stays when the manifest changes its name; the address follows
        apps.update("sample-notes", &json!({ "name": "Jottings" })).unwrap();
        let mut renamed = crate::extensions::tests::sample_notes();
        renamed.ext.name = "Notebook".into();
        renamed.redirect = "/login/done".into();
        let vars = [("OWNWING_DOMAIN", "example.com"), ("OWNWING_PROTECTED_SITES", "status=status.example.com:Status page"), ("OWNWING_ID_MCP_SECRET", "test-gateway-secret-0123456789abcdef")];
        let seed = crate::env::configure(&|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()), &[renamed]).unwrap().1;
        let a = Applications::open(&d, seed).unwrap().get("sample-notes").unwrap();
        assert_eq!((a.name.as_str(), a.redirect_uris.as_slice()), ("Jottings", &["https://sample-notes.example.com/login/done".to_string()][..]));
        let _ = std::fs::remove_dir_all(d);
    }
}

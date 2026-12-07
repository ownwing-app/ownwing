//! OwnWing configuration (tools/agent/design/ownwing.md § The configuration contract): only
//! environment variables, and secrets as files (NAME_FILE), like the other apps. Nothing here names
//! anyone's machine: the defaults are the suite's own (`ownwing.localhost`, `/data`).
//!
//! | Variable | Default | What |
//! |---|---|---|
//! | `OWNWING_DOMAIN` | `ownwing.localhost` | every host below is `<name>.<domain>` |
//! | `OWNWING_HOST_ID` | `ownwing.<domain>` | OwnWing's own host (the issuer, the passkeys' site) |
//! | `OWNWING_APPS` | `photos,files,notes,calendar,reminders,contacts` | the core apps a new install registers |
//! | `OWNWING_EXTENSIONS_DIR` | none | where the enabled extensions' folders are mounted (read-only): `<dir>/<name>/ownwing-extension.json` and its icon (`extensions.rs`) |
//! | `OWNWING_HOST_<APP>` (`_PHOTOS`, `_FILES`, `_NOTES`, `_CALENDAR`, `_REMINDERS`, `_CONTACTS`, or an extension's id in capitals with `_` for `-`) | `<app>.<domain>`, an extension's manifest `host` | each app's public host (a host name or an `https://host[:port]` address) |
//! | `OWNWING_EVENTS_<APP>` | `http://<app>:<port>` on the stack's network; an extension's `http://<service><events>` | where it takes signed events (`POST <it>/auth/events`) |
//! | `OWNWING_ID_ISSUER` | `https://<id host>` | the token issuer, when it isn't the id host's origin |
//! | `OWNWING_PROTECTED_SITES` | none | sites guarded by the outpost from the first start: `id=host[:Name]`, comma separated |
//! | `OWNWING_ID_APP_ID`, `OWNWING_ID_APP_ATTEST` | none; `required` with an app id, else `off` | App Attest for the phone's step-up key (`attest.rs`) |
//! | `OWNWING_ID_INTERNAL_URL` | `http://id:3000` | how a reverse proxy reaches OwnWing (the outpost's snippet) |
//! | `OWNWING_HOST_MCP` | `mcp.<domain>` | the MCP gateway's public host: the resource coding agents' tokens are bound to (`agents.rs`) |
//! | `OWNWING_ID_MCP_SECRET` (or `_FILE`) | none | the MCP gateway's client secret (`./ownwing init` makes it): seeds the `mcp` application's |
//! | `OWNWING_ID_CA_FILE` | `<data>/ca-root.crt` | the install's local CA root (PEM), put in setup profiles when present (`./ownwing up` and `./ownwing ca` keep it while Caddy uses its own CA) |
//! | `OWNWING_ID_ARCHIVE` | `<OWNWING_ID_DATA>/archive` | where removing a person for good saves each app's export (`workspace.rs`) |
//! | `OWNWING_ID_DATA`, `WEB_DIR`, `PORT` | `/data`, `/app/web`, `3000` | the container's own layout |
//!
//! A core app's OIDC client id is its name (`photos`, `files`); an extension's is its
//! manifest `id`. The hosts, events addresses and sites only seed `data/applications.json`
//! (`applications.rs`): once a core app or a site is there, the file is its only source. An
//! extension's application follows its manifest (`Applications::open`).
use std::{env, fs};

use anyhow::{anyhow, ensure};

use crate::applications::{Seed, SeedApp, valid_host, valid_id};
use crate::extensions::Manifest;

pub struct Env {
    /// https://ownwing.<domain>: the token issuer and the passkeys' origin
    pub issuer: String,
    /// passkeys.json and devices.json
    pub data: String,
    /// the built web app
    pub web: String,
    pub port: u16,
    /// what a new install's applications are made from, and the extensions' manifests
    pub seed: Seed,
}

/// The domain a new install lives under when nothing says otherwise: every browser sends
/// `*.localhost` to this machine, so a laptop needs no DNS.
pub const DEFAULT_DOMAIN: &str = "ownwing.localhost";

/// The core apps a new install registers, described as an extension's manifest describes itself
/// (tools/agent/design/extensions.md: `host`, `service`, `auth.events`): (app, host name under the
/// domain, where it takes events). Extensions come from their manifests (`extensions.rs`).
pub const APPS: &[(&str, &str, &str)] = &[
    ("photos", "photos", "http://photos:8080"),
    ("files", "files", "http://files:8080"),
    ("notes", "notes", "http://notes:8080"),
    // one server answers both (apps/calendar)
    ("calendar", "calendar", "http://calendar:8080"),
    ("reminders", "reminders", "http://calendar:8080"),
    ("contacts", "contacts", "http://contacts:8080"),
];

/// How a reverse proxy reaches OwnWing by default (its container on the stack's network).
pub const DEFAULT_INTERNAL_URL: &str = "http://id:3000";

fn var(name: &str, default: &str) -> String {
    env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
}

impl Env {
    pub fn from_env() -> anyhow::Result<Self> {
        let get = |k: &str| if k == "OWNWING_ID_MCP_SECRET" { secret(k).filter(|v| !v.is_empty()) } else { env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) };
        let manifests = crate::extensions::from_env(get("OWNWING_EXTENSIONS_DIR").as_deref());
        let (issuer, seed) = configure(&get, &manifests)?;
        Ok(Env { issuer, data: var("OWNWING_ID_DATA", "/data"), web: var("WEB_DIR", "/app/web"), port: var("PORT", "3000").parse().unwrap_or(3000), seed })
    }
}

/// `https://host[:port]` from a host name or an http(s) address with nothing after the host.
fn to_origin(v: &str) -> Option<String> {
    let v = v.trim().trim_end_matches('/').to_lowercase();
    let (scheme, rest) = v.split_once("://").unwrap_or(("https", &v));
    let (host, port) = rest.rsplit_once(':').map_or((rest, None), |(h, p)| (h, Some(p)));
    let local = matches!(host, "localhost" | "127.0.0.1");
    let ok = (scheme == "https" || (scheme == "http" && local))
        && (valid_host(host) || local)
        && port.is_none_or(|p| p.parse::<u16>().is_ok_and(|n| n > 0));
    ok.then(|| format!("{scheme}://{rest}"))
}

/// The variable naming something about an app: `OWNWING_HOST_MY_APP` for `my-app`.
fn key(prefix: &str, app: &str) -> String {
    format!("{prefix}_{}", app.to_uppercase().replace('-', "_"))
}

/// The issuer and the seed from configuration (`get` reads one variable; empty counts as unset)
/// and the extensions' manifests (`extensions::load_dir`). A manifest whose id or address another
/// app already has is skipped; a bad value in an app's variables stops the start.
pub fn configure(get: &dyn Fn(&str) -> Option<String>, manifests: &[Manifest]) -> anyhow::Result<(String, Seed)> {
    let domain = get("OWNWING_DOMAIN").unwrap_or_else(|| DEFAULT_DOMAIN.into()).trim_matches('.').to_lowercase();
    ensure!(valid_host(&domain), "OWNWING_DOMAIN={domain:?} isn't a domain name (for example ownwing.localhost or example.com).");
    let url = |app: &str, name: &str| -> anyhow::Result<String> {
        let key = key("OWNWING_HOST", app);
        match get(&key) {
            Some(v) => to_origin(&v).ok_or_else(|| anyhow!("{key}={v:?} isn't a host name (photos.example.com) or an https address (https://photos.example.com:8443).")),
            None => Ok(format!("https://{name}.{domain}")),
        }
    };
    let id_url = url("id", "ownwing")?;
    let mcp_url = url(crate::agents::GATEWAY, crate::agents::GATEWAY)?;
    ensure!(mcp_url != id_url, "OWNWING_HOST_MCP can't be OwnWing's own host.");
    let mcp_secret = get("OWNWING_ID_MCP_SECRET");
    ensure!(mcp_secret.as_ref().is_none_or(|s| s.len() >= 32), "OWNWING_ID_MCP_SECRET is shorter than 32 characters.");
    let issuer = match get("OWNWING_ID_ISSUER") {
        Some(v) => {
            let v = v.trim_end_matches('/').to_string();
            ensure!(v.starts_with("https://") || v.starts_with("http://localhost"), "OWNWING_ID_ISSUER={v:?} isn't an https address.");
            v
        }
        None => id_url.clone(),
    };
    let chosen: Vec<String> = match get("OWNWING_APPS") {
        Some(list) => list.split([',', ' ', '\n']).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect(),
        None => APPS.iter().map(|(a, _, _)| a.to_string()).collect(),
    };
    for c in &chosen {
        if !APPS.iter().any(|(a, _, _)| a == c) {
            ensure!(valid_id(c), "OWNWING_APPS: there is no app {c:?} (photos, files, notes, calendar, reminders, contacts).");
            tracing::warn!("OWNWING_APPS names {c}, which isn't a core app: an extension registers from its manifest (OWNWING_EXTENSIONS_DIR)");
        }
    }
    let mut apps = vec![];
    for (app, name, events) in APPS.iter().filter(|(a, _, _)| chosen.iter().any(|c| c == a)) {
        ensure!(crate::users::core(app).is_some(), "{app} has no scopes");
        let key = format!("OWNWING_EVENTS_{}", app.to_uppercase());
        let ev = get(&key).unwrap_or_else(|| events.to_string()).trim_end_matches('/').to_string();
        ensure!((ev.starts_with("http://") || ev.starts_with("https://")) && crate::applications::origin(&ev).is_some() && !ev.contains(['#', ' ']), "{key}={ev:?} isn't an http(s)://host[:port][/path] address.");
        apps.push(SeedApp { id: app.to_string(), name: None, url: url(app, name)?, redirect: "/auth/callback".into(), post_logout: String::new(), events: Some(ev), icon: None, color: None, extension: false, mcp: None, search: None, notify: None });
    }
    let mut sites: Vec<(String, String, String)> = vec![];
    for entry in get("OWNWING_PROTECTED_SITES").unwrap_or_default().split([',', '\n']).map(str::trim).filter(|e| !e.is_empty()) {
        let bad = || anyhow!("OWNWING_PROTECTED_SITES: {entry:?} isn't id=host or id=host:Name (for example status=status.example.com:Uptime Kuma).");
        let (id, rest) = entry.split_once('=').ok_or_else(bad)?;
        let (host, name) = rest.split_once(':').map_or((rest, None), |(h, n)| (h, Some(n.trim())));
        let (id, host) = (id.trim().to_string(), host.trim().to_lowercase());
        if !valid_id(&id) || !valid_host(&host) {
            return Err(bad());
        }
        ensure!(format!("https://{host}") != id_url, "OWNWING_PROTECTED_SITES: OwnWing's own host can't be a protected site ({host}).");
        ensure!(id != crate::agents::GATEWAY && format!("https://{host}") != mcp_url, "OWNWING_PROTECTED_SITES: {id} or {host} is the MCP gateway's.");
        ensure!(!sites.iter().any(|(i, _, h)| *i == id || *h == host) && !apps.iter().any(|a| a.id == id || a.url == format!("https://{host}")), "OWNWING_PROTECTED_SITES names {id} or {host} twice.");
        let name = name.filter(|n| !n.is_empty()).unwrap_or(&id).chars().filter(|c| !c.is_control()).take(40).collect();
        sites.push((id, name, host));
    }
    let mut extensions = vec![];
    for m in manifests {
        let id = m.ext.id.clone();
        let taken = apps.iter().any(|a| a.id == id)
            || crate::users::core(&id).is_some()
            || crate::extensions::RESERVED.contains(&id.as_str())
            || sites.iter().any(|(s, _, _)| *s == id);
        if taken {
            tracing::warn!("extensions: {id} is skipped: another app already has that id");
            continue;
        }
        let app_url = url(&id, &m.host)?;
        if app_url == id_url || app_url == mcp_url || apps.iter().any(|a| a.url == app_url) || sites.iter().any(|(_, _, h)| format!("https://{h}") == app_url) {
            tracing::warn!("extensions: {id} is skipped: another app already has {app_url}");
            continue;
        }
        let k = key("OWNWING_EVENTS", &id);
        let events = match get(&k) {
            Some(v) => {
                let v = v.trim_end_matches('/').to_string();
                ensure!((v.starts_with("http://") || v.starts_with("https://")) && crate::applications::origin(&v).is_some() && !v.contains(['#', ' ']), "{k}={v:?} isn't an http(s)://host[:port][/path] address.");
                Some(v)
            }
            None => m.events.as_ref().map(|path| format!("http://{}{path}", m.service)),
        };
        apps.push(SeedApp { id, name: Some(m.ext.name.clone()), url: app_url, redirect: m.redirect.clone(), post_logout: m.post_logout.clone(), events, icon: None, color: None, extension: true, mcp: m.mcp.as_ref().map(|path| format!("http://{}{path}", m.service)), search: m.search.as_ref().map(|path| format!("http://{}{path}", m.service)), notify: m.notifications.clone().map(|kinds| crate::applications::NotifySeed { host: m.service.rsplit_once(':').map_or(m.service.as_str(), |(h, _)| h).to_string(), kinds }) });
        extensions.push(m.ext.clone());
    }
    let internal = get("OWNWING_ID_INTERNAL_URL").unwrap_or_else(|| DEFAULT_INTERNAL_URL.into()).trim_end_matches('/').to_string();
    ensure!(internal.starts_with("http://") || internal.starts_with("https://"), "OWNWING_ID_INTERNAL_URL={internal:?} isn't an http(s) address.");
    Ok((issuer, Seed { id_url, apps, sites, internal, extensions, mcp_url, mcp_secret }))
}

/// An app's public origin from the configuration alone, for an app the registry doesn't have yet
/// (the setup profile's hosts, `app_passwords.rs`): `OWNWING_HOST_<APP>`, else `<app>.<domain>` on
/// OwnWing's own port (`id_url`).
pub fn configured_origin(app: &str, id_url: &str) -> Option<String> {
    origin_from(&|k| env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()), app, id_url)
}

fn origin_from(get: &dyn Fn(&str) -> Option<String>, app: &str, id_url: &str) -> Option<String> {
    if !crate::applications::valid_id(app) {
        return None;
    }
    if let Some(v) = get(&key("OWNWING_HOST", app)) {
        return to_origin(&v);
    }
    let domain = get("OWNWING_DOMAIN").unwrap_or_else(|| DEFAULT_DOMAIN.into()).trim_matches('.').to_lowercase();
    let port = id_url.strip_prefix("https://").and_then(|r| r.rsplit_once(':')).map(|(_, p)| p).filter(|p| p.parse::<u16>().is_ok());
    to_origin(&format!("https://{app}.{domain}{}", port.map(|p| format!(":{p}")).unwrap_or_default()))
}

pub fn secret(name: &str) -> Option<String> {
    if let Ok(v) = env::var(name) {
        if !v.is_empty() {
            return Some(v.trim().to_string());
        }
    }
    let file = env::var(format!("{name}_FILE")).ok()?;
    fs::read_to_string(file).ok().map(|s| s.trim().to_string())
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn now_s() -> i64 {
    (now_ms() / 1000) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &[(&str, &str)]) -> anyhow::Result<(String, Seed)> {
        let vars: Vec<(String, String)> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        configure(&move |k| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()), &[])
    }

    #[test]
    fn nothing_set_is_a_laptop() {
        let (issuer, seed) = with(&[]).unwrap();
        assert_eq!(issuer, "https://ownwing.ownwing.localhost");
        let ids: Vec<&str> = seed.apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["photos", "files", "notes", "calendar", "reminders", "contacts"], "extensions come from their manifests");
        assert_eq!(seed.event("reminders").as_deref(), Some("http://calendar:8080"), "one server for both");
        assert_eq!(seed.url("photos").as_deref(), Some("https://photos.ownwing.localhost"));
        assert_eq!(seed.url("files").as_deref(), Some("https://files.ownwing.localhost"));
        assert_eq!(seed.event("files").as_deref(), Some("http://files:8080"));
        assert!(seed.sites.is_empty());
        assert_eq!(seed.internal, "http://id:3000");
    }

    #[test]
    fn a_domain_and_its_overrides() {
        let (issuer, seed) = with(&[
            ("OWNWING_DOMAIN", "Example.com."),
            ("OWNWING_HOST_ID", "ownwing.example.com"),
            ("OWNWING_HOST_PHOTOS", "https://pictures.example.com:8443/"),
            ("OWNWING_EVENTS_PHOTOS", "http://photos:8080/"),
            ("OWNWING_APPS", "photos"),
            ("OWNWING_PROTECTED_SITES", "status=status.example.com:Uptime Kuma, git=git.example.com"),
        ])
        .unwrap();
        assert_eq!(issuer, "https://ownwing.example.com");
        let photos = &seed.apps[0];
        assert_eq!((photos.id.as_str(), photos.url.as_str(), photos.events.as_deref()), ("photos", "https://pictures.example.com:8443", Some("http://photos:8080")));
        assert_eq!((seed.apps.len(), seed.url("files")), (1, None), "no Files");
        assert_eq!(seed.sites, vec![("status".into(), "Uptime Kuma".into(), "status.example.com".into()), ("git".into(), "git".into(), "git.example.com".into())]);
        assert_eq!(with(&[("OWNWING_ID_ISSUER", "https://login.example.com/")]).unwrap().0, "https://login.example.com");
    }

    #[test]
    fn wrong_values_stop_the_start_with_a_reason() {
        for bad in [
            ("OWNWING_DOMAIN", "not a domain"),
            ("OWNWING_HOST_PHOTOS", "http://photos.example.com"),
            ("OWNWING_HOST_FILES", "https://files.example.com/files"),
            ("OWNWING_EVENTS_PHOTOS", "photos:8080"),
            ("OWNWING_APPS", "photos,m@il"),
            ("OWNWING_PROTECTED_SITES", "status"),
            ("OWNWING_PROTECTED_SITES", "Status=status.example.com"),
            ("OWNWING_PROTECTED_SITES", "a=status.example.com,b=status.example.com"),
            ("OWNWING_PROTECTED_SITES", "me=ownwing.ownwing.localhost"),
            ("OWNWING_PROTECTED_SITES", "photos=pics.example.com"),
            ("OWNWING_ID_ISSUER", "ownwing.example.com"),
        ] {
            let e = with(&[bad]).unwrap_err().to_string();
            assert!(e.contains(bad.0), "{bad:?}: {e}");
        }
    }

    #[test]
    fn an_app_not_registered_yet_from_the_configuration() {
        let vars = [("OWNWING_DOMAIN", "example.com"), ("OWNWING_HOST_CONTACTS", "people.example.com")];
        let get = |k: &str| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert_eq!(origin_from(&get, "calendar", "https://ownwing.example.com").as_deref(), Some("https://calendar.example.com"));
        assert_eq!(origin_from(&get, "calendar", "https://ownwing.example.com:8443").as_deref(), Some("https://calendar.example.com:8443"), "OwnWing's port");
        assert_eq!(origin_from(&get, "contacts", "https://ownwing.example.com").as_deref(), Some("https://people.example.com"));
        assert_eq!(origin_from(&|_| None, "calendar", "https://ownwing.ownwing.localhost").as_deref(), Some("https://calendar.ownwing.localhost"));
        assert!(origin_from(&get, "Not An App", "https://ownwing.example.com").is_none());
    }

    fn with_manifests(vars: &[(&str, &str)], manifests: &[Manifest]) -> anyhow::Result<(String, Seed)> {
        let vars: Vec<(String, String)> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        configure(&move |k| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()), manifests)
    }

    #[test]
    fn an_extension_from_its_manifest() {
        let sample = crate::extensions::tests::sample_notes();
        let (_, seed) = with_manifests(&[("OWNWING_DOMAIN", "example.com")], std::slice::from_ref(&sample)).unwrap();
        let d = seed.app("sample-notes").unwrap();
        assert_eq!((d.url.as_str(), d.redirect.as_str(), d.post_logout.as_str(), d.events.as_deref(), d.name.as_deref(), d.extension), ("https://sample-notes.example.com", "/auth/callback", "", Some("http://sample-notes:3000"), Some("Sample Notes"), true));
        assert_eq!(seed.extensions.len(), 1);
        // the install's own host and events address win; OWNWING_APPS naming it changes nothing
        let (_, seed) = with_manifests(&[("OWNWING_DOMAIN", "lan.test"), ("OWNWING_HOST_SAMPLE_NOTES", "jot.lan.test"), ("OWNWING_EVENTS_SAMPLE_NOTES", "http://ownwing-sample-notes:3000/"), ("OWNWING_APPS", "photos,files,sample-notes")], std::slice::from_ref(&sample)).unwrap();
        let d = seed.app("sample-notes").unwrap();
        assert_eq!((d.url.as_str(), d.events.as_deref()), ("https://jot.lan.test", Some("http://ownwing-sample-notes:3000")));
        assert!(with_manifests(&[("OWNWING_HOST_SAMPLE_NOTES", "not a host")], std::slice::from_ref(&sample)).is_err());
        // a manifest whose id or address is taken is skipped, never fatal
        let mut clash = sample.clone();
        clash.ext.id = "status".into();
        let mut same_host = sample.clone();
        same_host.ext.id = "other".into();
        same_host.host = "photos".into();
        let (_, seed) = with_manifests(&[("OWNWING_PROTECTED_SITES", "status=status.ownwing.localhost")], &[clash, same_host, sample]).unwrap();
        assert_eq!(seed.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["photos", "files", "notes", "calendar", "reminders", "contacts", "sample-notes"]);
        assert_eq!(seed.extensions.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["sample-notes"]);
    }
}

//! Where everything is, from the environment (the stack's compose.yaml sets them).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    /// `0.0.0.0:8080`
    pub bind: String,
    /// the SSD folder: files.db (sessions), spaces/<sub>/ (each person's index and thumbnails)
    pub data: PathBuf,
    /// the Users share: <users_root>/<username>/ is a person's drive (My Drive)
    pub users_root: PathBuf,
    /// how the people's folder is named on the server, for "Where is it" in the details pane
    pub users_label: String,
    /// the built web app
    pub web: PathBuf,
    /// the catalogs of the server's own pages (`<code>.json`, `tools/scripts/i18n/i18n build`)
    pub locales: PathBuf,
    /// https://files.ownwing.localhost: the origin state-changing requests must come from
    pub public_url: String,
    pub secure_cookies: bool,
    /// days an item stays in the trash
    pub trash_days: i64,
    /// a soft limit on each person's drive (bytes); none = the disk's free space
    pub quota: Option<u64>,
    /// upload chunk size (bytes)
    pub chunk: u64,
    /// seconds between full rescans of an open space (outside changes)
    pub rescan_secs: u64,
    /// the most one ZIP may hold: files and folders, and bytes
    pub zip: crate::serve::ZipLimits,
    /// the top-level folders other OwnWing apps keep in each home: Photos', and `OWNWING_APP_FOLDERS`
    pub app_folders: crate::names::AppFolders,
    /// where links answer (`FILES_LINK_NETWORKS`, links.rs): the home network and the tailnet
    pub link_networks: Vec<crate::links::Net>,
    /// OwnWing ID's app-password check, on the stack's network (WebDAV, webdav.rs)
    pub app_passwords_url: String,
    /// the proxy in front (`OWNWING_PROXY_HOST`: a host name or an address), the only peer whose
    /// X-Real-IP is believed (`stack::proxy`); empty: nobody's
    pub proxy: String,
    /// the folder Btrfs/ZFS snapshots of the Users share appear in (`FILES_SNAPSHOTS`, snapshots.rs); none: no "earlier days"
    pub snapshots: Option<PathBuf>,
    /// the models (P4, `ai/`): `photos-ml`'s address (`FILES_ML_URL`); `fake` (or `fake-gpu`, which
    /// also answers questions) is the deterministic stand-in of dev servers and tests; none: off
    pub ml: Option<String>,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        let (app_folders, warnings) = crate::names::AppFolders::parse(&var("OWNWING_APP_FOLDERS").unwrap_or_default());
        for w in warnings {
            tracing::warn!("OWNWING_APP_FOLDERS: {w}: left out");
        }
        let (link_networks, bad) = crate::links::networks(&var("FILES_LINK_NETWORKS").unwrap_or_default());
        for b in bad {
            tracing::warn!("FILES_LINK_NETWORKS: {b:?} isn't an address or a CIDR block: left out");
        }
        Config {
            bind: var("FILES_BIND").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data: var("FILES_DATA").unwrap_or_else(|| "/data".into()).into(),
            users_root: var("FILES_USERS_ROOT").unwrap_or_else(|| "/users".into()).into(),
            // what the details pane shows: the host's name for the folder when the deploy gives one
            users_label: var("FILES_USERS_LABEL").or_else(|| var("FILES_USERS_ROOT")).unwrap_or_else(|| "/users".into()),
            web: var("FILES_WEB").unwrap_or_else(|| "/app/web".into()).into(),
            locales: var("FILES_LOCALES").unwrap_or_else(|| "/app/locales".into()).into(),
            public_url: var("FILES_PUBLIC_URL").unwrap_or_else(|| "https://files.ownwing.localhost".into()).trim_end_matches('/').to_string(),
            secure_cookies: var("FILES_INSECURE_COOKIES").is_none(),
            trash_days: var("FILES_TRASH_DAYS").and_then(|v| v.parse().ok()).unwrap_or(30),
            quota: var("FILES_QUOTA_GB").and_then(|v| v.parse::<f64>().ok()).map(|g| (g * 1e9) as u64),
            chunk: var("FILES_CHUNK").and_then(|v| v.parse().ok()).unwrap_or(16 << 20),
            rescan_secs: var("FILES_RESCAN_SECS").and_then(|v| v.parse().ok()).unwrap_or(900),
            zip: crate::serve::ZipLimits {
                items: var("FILES_ZIP_MAX_ITEMS").and_then(|v| v.parse().ok()).unwrap_or(100_000),
                bytes: var("FILES_ZIP_MAX_GB").and_then(|v| v.parse::<f64>().ok()).map(|g| (g * 1e9) as u64).unwrap_or(50_000_000_000),
            },
            app_folders,
            link_networks,
            app_passwords_url: var("OWNWING_ID_APP_PASSWORDS_URL").unwrap_or_else(|| "http://id:3000/internal/app-passwords/verify".into()),
            proxy: var(stack::proxy::ENV).unwrap_or_default(),
            snapshots: var("FILES_SNAPSHOTS").map(PathBuf::from),
            ml: var("FILES_ML_URL"),
        }
    }

    /// A development server (`FILES_INSECURE_COOKIES`, plain http): the Origin check also takes the
    /// Host the browser used.
    pub fn insecure_dev(&self) -> bool {
        !self.secure_cookies
    }

    /// A config for tests, in a scratch folder.
    #[cfg(test)]
    pub fn scratch(root: &std::path::Path) -> Self {
        Config {
            bind: "127.0.0.1:0".into(),
            data: root.join("data"),
            users_root: root.join("users"),
            users_label: "/users".into(),
            web: root.join("web"),
            locales: root.join("locales"),
            public_url: "https://files.ownwing.localhost".into(),
            secure_cookies: true,
            trash_days: 30,
            quota: None,
            chunk: 64 << 10,
            rescan_secs: 3600,
            zip: crate::serve::ZipLimits { items: 100_000, bytes: 50_000_000_000 },
            app_folders: crate::names::AppFolders::parse("").0,
            link_networks: crate::links::networks("").0,
            app_passwords_url: "http://id.invalid/internal/app-passwords/verify".into(),
            proxy: crate::tests::PROXY.into(),
            snapshots: None,
            ml: None,
        }
    }
}

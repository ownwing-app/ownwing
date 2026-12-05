//! Where everything is, from the environment (the stack's compose.yaml sets them).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    /// `0.0.0.0:8080`
    pub bind: String,
    /// the app's data: notes.db (sessions, people, grants), people/<sub>/ (each person's notes.db
    /// and attachments/)
    pub data: PathBuf,
    /// the built web app
    pub web: PathBuf,
    /// the catalogs of the server's own pages (`<code>.json`, `tools/scripts/i18n/i18n build`)
    pub locales: PathBuf,
    /// https://notes.ownwing.localhost: the origin state-changing requests must come from
    pub public_url: String,
    pub secure_cookies: bool,
    /// days a note stays in the trash
    pub trash_days: i64,
    /// the largest attachment or import (bytes)
    pub max_upload: usize,
    /// how long an unlock opens locked notes (seconds)
    pub unlock_secs: i64,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            bind: var("NOTES_BIND").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data: var("NOTES_DATA").unwrap_or_else(|| "/data".into()).into(),
            web: var("NOTES_WEB").unwrap_or_else(|| "/app/web".into()).into(),
            locales: var("NOTES_LOCALES").unwrap_or_else(|| "/app/locales".into()).into(),
            public_url: var("NOTES_PUBLIC_URL").unwrap_or_else(|| "https://notes.ownwing.localhost".into()).trim_end_matches('/').to_string(),
            secure_cookies: var("NOTES_INSECURE_COOKIES").is_none(),
            trash_days: var("NOTES_TRASH_DAYS").and_then(|v| v.parse().ok()).unwrap_or(30),
            max_upload: var("NOTES_MAX_UPLOAD_MB").and_then(|v| v.parse::<usize>().ok()).unwrap_or(200) << 20,
            unlock_secs: 600,
        }
    }

    /// A development server (`NOTES_INSECURE_COOKIES`, plain http): the Origin check also takes the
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
            web: root.join("web"),
            locales: root.join("locales"),
            public_url: "https://notes.ownwing.localhost".into(),
            secure_cookies: true,
            trash_days: 30,
            max_upload: 8 << 20,
            unlock_secs: 600,
        }
    }
}

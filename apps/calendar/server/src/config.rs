//! Where everything is, from the environment (the stack's compose.yaml sets them).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    /// `0.0.0.0:8080`
    pub bind: String,
    /// sessions, the server's database, each owner's index
    pub data: PathBuf,
    /// the Users share: `<users>/<username>/Calendar/` holds a person's calendars
    pub users_root: PathBuf,
    pub web: PathBuf,
    pub locales: PathBuf,
    /// `https://calendar.ownwing.localhost`
    pub calendar_url: String,
    /// `https://reminders.ownwing.localhost`
    pub reminders_url: String,
    pub secure_cookies: bool,
    /// OwnWing ID's app-password check, on the stack's network
    pub app_passwords_url: String,
    /// minutes between two fetches of a subscribed calendar
    pub subscription_minutes: u64,
    /// Contacts' address on the stack's network, for its birthdays; empty: none
    pub contacts_url: String,
    /// "today" for reminders when the client doesn't say (the stack's `TZ`)
    pub tz: chrono_tz::Tz,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            bind: var("CALENDAR_BIND").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data: var("CALENDAR_DATA").unwrap_or_else(|| "/data".into()).into(),
            users_root: var("CALENDAR_USERS_ROOT").unwrap_or_else(|| "/users".into()).into(),
            web: var("CALENDAR_WEB").unwrap_or_else(|| "/app/web".into()).into(),
            locales: var("CALENDAR_LOCALES").unwrap_or_else(|| "/app/locales".into()).into(),
            calendar_url: var("CALENDAR_PUBLIC_URL").unwrap_or_else(|| "https://calendar.ownwing.localhost".into()).trim_end_matches('/').into(),
            reminders_url: var("REMINDERS_PUBLIC_URL").unwrap_or_else(|| "https://reminders.ownwing.localhost".into()).trim_end_matches('/').into(),
            secure_cookies: var("CALENDAR_INSECURE_COOKIES").is_none(),
            app_passwords_url: var("OWNWING_ID_APP_PASSWORDS_URL").unwrap_or_else(|| "http://id:3000/internal/app-passwords/verify".into()),
            subscription_minutes: var("CALENDAR_SUBSCRIPTION_MINUTES").and_then(|v| v.parse().ok()).filter(|m| *m >= 5).unwrap_or(60),
            contacts_url: var("CALENDAR_CONTACTS_URL").unwrap_or_default(),
            tz: var("TZ").and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::UTC),
        }
    }

    pub fn insecure_dev(&self) -> bool {
        !self.secure_cookies
    }
}

/// `https://calendar.example.com:8443` → `calendar.example.com:8443`.
pub fn authority(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

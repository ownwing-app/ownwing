//! Where everything is, from the environment (the stack's compose.yaml sets them).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    /// `0.0.0.0:8080`
    pub bind: String,
    /// sessions, the server's database, each owner's index
    pub data: PathBuf,
    /// the Users share: `<users>/<username>/Contacts/` holds a person's address books
    pub users_root: PathBuf,
    pub web: PathBuf,
    pub locales: PathBuf,
    /// `https://contacts.ownwing.localhost`
    pub contacts_url: String,
    pub secure_cookies: bool,
    /// OwnWing ID's app-password check, on the stack's network
    pub app_passwords_url: String,
    /// Photos' gateway on the stack's network (faces for contacts); empty: no Photos
    pub photos_url: String,
    /// Photos' public address, where a contact's person page opens; empty: no link
    pub photos_public_url: String,
    /// the key the stack's services (Calendar) send to Contacts' `/internal/` (`/run/service/contacts`)
    pub internal_key: stack::ServiceKey,
    /// the key to Photos' `/internal/` (`/run/service/photos`)
    pub photos_key: stack::ServiceKey,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            bind: var("CONTACTS_BIND").unwrap_or_else(|| "0.0.0.0:8080".into()),
            data: var("CONTACTS_DATA").unwrap_or_else(|| "/data".into()).into(),
            users_root: var("CONTACTS_USERS_ROOT").unwrap_or_else(|| "/users".into()).into(),
            web: var("CONTACTS_WEB").unwrap_or_else(|| "/app/web".into()).into(),
            locales: var("CONTACTS_LOCALES").unwrap_or_else(|| "/app/locales".into()).into(),
            contacts_url: var("CONTACTS_PUBLIC_URL").unwrap_or_else(|| "https://contacts.ownwing.localhost".into()).trim_end_matches('/').into(),
            secure_cookies: var("CONTACTS_INSECURE_COOKIES").is_none(),
            app_passwords_url: var("OWNWING_ID_APP_PASSWORDS_URL").unwrap_or_else(|| "http://id:3000/internal/app-passwords/verify".into()),
            photos_url: var("CONTACTS_PHOTOS_URL").unwrap_or_default().trim_end_matches('/').into(),
            photos_public_url: var("CONTACTS_PHOTOS_PUBLIC_URL").unwrap_or_default().trim_end_matches('/').into(),
            internal_key: stack::ServiceKey::load("contacts"),
            photos_key: stack::ServiceKey::load("photos"),
        }
    }

    pub fn insecure_dev(&self) -> bool {
        !self.secure_cookies
    }
}

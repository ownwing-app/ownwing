//! The pure parts, with no Windows in them (so their tests run on Linux): addresses, PKCE, the
//! authorize address, the WebDAV remote name and the registry names Explorer uses for it, drive
//! letters, the settings file, the tray menu's shape, the elevated command for large files.
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// This app's client id at OwnWing (a native, public client).
pub const CLIENT_ID: &str = "ownwing-drive";
/// The name the drive shows in File Explorer.
pub const DRIVE_LABEL: &str = "OwnWing";
/// The Run key value for "Start with Windows".
pub const RUN_VALUE: &str = "OwnWing Drive";
/// The most the server accepts for a device name is 60; the app password's name has the same limit.
const NAME_MAX: usize = 60;

/// Random bytes, base64url (PKCE verifiers, states).
pub fn random(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system's random source");
    URL_SAFE_NO_PAD.encode(b)
}

/// base64url(SHA-256(verifier)): the S256 challenge.
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The address the person typed → `scheme://host[:port]`, or `None` when it isn't one OwnWing can
/// be at: HTTPS (plain HTTP only for localhost, for a dev stack), no path, no query.
pub fn normalize_address(input: &str) -> Option<String> {
    let u = url::Url::parse(input.trim()).ok()?;
    let host = u.host_str()?;
    let local = matches!(host, "localhost" | "127.0.0.1") || host.ends_with(".localhost");
    let scheme_ok = u.scheme() == "https" || (u.scheme() == "http" && local);
    if !scheme_ok || !matches!(u.path(), "" | "/") || u.query().is_some() || u.fragment().is_some() || !u.username().is_empty() {
        return None;
    }
    Some(match u.port() {
        Some(p) => format!("{}://{host}:{p}", u.scheme()),
        None => format!("{}://{host}", u.scheme()),
    })
}

/// The loopback redirect with the port the app listens on.
pub fn loopback_redirect(port: u16) -> String {
    format!("http://127.0.0.1:{port}/auth/callback")
}

/// OwnWing's authorize address. `max_age=0` makes the person sign in afresh, which the server needs
/// to hand out the app password a moment later.
pub fn authorize_url(address: &str, redirect: &str, state: &str, verifier: &str) -> String {
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", redirect)
        .append_pair("scope", "openid offline_access")
        .append_pair("state", state)
        .append_pair("code_challenge", &challenge(verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("max_age", "0")
        .finish();
    format!("{}/oauth/authorize?{q}", address.trim_end_matches('/'))
}

/// `host` or `host:port` of an HTTPS address, in the two spellings WebDAV on Windows uses:
/// `(host, Some(port))`; `None` for anything but HTTPS (Windows maps WebDAV over HTTPS only, here).
fn https_host(files_url: &str) -> Option<(String, Option<u16>)> {
    let u = url::Url::parse(files_url).ok()?;
    if u.scheme() != "https" {
        return None;
    }
    let host = u.host_str()?;
    if host.starts_with('[') {
        return None;
    }
    Some((host.to_string(), u.port()))
}

/// The UNC name of Files' WebDAV for `WNetAddConnection2W`: `\\files.example.com@SSL\OwnWing`, with a
/// port `\\files.example.com@SSL@8443\OwnWing`.
pub fn remote_name(files_url: &str) -> Option<String> {
    let (host, port) = https_host(files_url)?;
    Some(match port {
        Some(p) => format!(r"\\{host}@SSL@{p}\OwnWing"),
        None => format!(r"\\{host}@SSL\OwnWing"),
    })
}

/// The key under `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\MountPoints2` Explorer
/// keeps for that drive: the path WebClient really connects to (`\\host@SSL\DavWWWRoot\OwnWing`) with
/// its backslashes as `#`.
pub fn mount_point_key(files_url: &str) -> Option<String> {
    let (host, port) = https_host(files_url)?;
    let server = match port {
        Some(p) => format!("{host}@SSL@{p}"),
        None => format!("{host}@SSL"),
    };
    Some(format!("##{server}#DavWWWRoot#OwnWing"))
}

pub const MOUNT_POINTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\MountPoints2";

/// `Software\Classes\Applications\Explorer.exe\Drives\Z`: where Explorer looks for a drive's own icon
/// and label.
pub fn drive_style_key(letter: char) -> String {
    format!(r"Software\Classes\Applications\Explorer.exe\Drives\{}", letter.to_ascii_uppercase())
}

/// `Z` → `Z:`.
pub fn local_name(letter: char) -> String {
    format!("{}:", letter.to_ascii_uppercase())
}

/// The letters D..Z that no drive uses (`mask`: `GetLogicalDrives`, bit 0 = A), in order.
pub fn free_letters(mask: u32) -> Vec<char> {
    ('D'..='Z').filter(|c| mask & (1 << (*c as u8 - b'A')) == 0).collect()
}

/// The default letter: the last free one, from Z down.
pub fn default_letter(mask: u32) -> Option<char> {
    free_letters(mask).last().copied()
}

/// The app password's name at OwnWing: "<PC> · OwnWing Drive", at most 60 characters.
pub fn app_password_name(device: &str) -> String {
    let suffix = " · OwnWing Drive";
    let room = NAME_MAX - suffix.chars().count();
    let d: String = device.chars().take(room).collect();
    format!("{d}{suffix}")
}

/// The command line (for `cmd.exe /c`) that raises WebClient's file size limit to 4 GB and restarts
/// the service. Run elevated.
pub const LARGE_FILES_PARAMETERS: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\WebClient\Parameters";
pub const LARGE_FILES_VALUE: &str = "FileSizeLimitInBytes";
pub const LARGE_FILES_LIMIT: u32 = u32::MAX;

pub fn large_files_command() -> String {
    format!(
        "/c reg add \"{LARGE_FILES_PARAMETERS}\" /v {LARGE_FILES_VALUE} /t REG_DWORD /d {LARGE_FILES_LIMIT} /f & net stop webclient & net start webclient"
    )
}

/// What the drive is doing, for the tray and Settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    SignedOut,
    Connecting,
    Connected,
    NotConnected,
    /// The reason, for the tooltip.
    Unreachable(String),
}

/// One line of the tray's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Status,
    Open,
    Connect,
    Disconnect,
    SignIn,
    Settings,
    Quit,
    Separator,
}

/// The tray menu for a status, top to bottom.
pub fn menu_items(status: &Status) -> Vec<Item> {
    let mut v = vec![Item::Status];
    match status {
        Status::SignedOut => v.push(Item::SignIn),
        Status::Connecting => {}
        Status::Connected => {
            v.push(Item::Open);
            v.push(Item::Disconnect);
        }
        Status::NotConnected | Status::Unreachable(_) => v.push(Item::Connect),
    }
    v.extend([Item::Separator, Item::Settings, Item::Separator, Item::Quit]);
    v
}

/// What is saved in `%APPDATA%\OwnWing Drive\settings.json` (never a secret: those are in
/// Credential Manager).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// OwnWing's address, `https://ownwing.example.com`; empty when signed out.
    pub address: String,
    pub username: String,
    /// Files' address, `https://files.example.com`.
    pub files_url: String,
    pub app_password_id: String,
    /// `Z`; empty until chosen (then the last free one).
    pub drive_letter: String,
    pub connect_on_start: bool,
    pub start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { address: String::new(), username: String::new(), files_url: String::new(), app_password_id: String::new(), drive_letter: String::new(), connect_on_start: true, start_with_windows: false }
    }
}

impl Settings {
    pub fn parse(json: &str) -> Settings {
        serde_json::from_str(json).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn signed_in(&self) -> bool {
        !self.address.is_empty() && !self.files_url.is_empty() && !self.username.is_empty()
    }

    /// The chosen letter, or the default one for `mask`.
    pub fn letter(&self, mask: u32) -> Option<char> {
        self.drive_letter.chars().next().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_uppercase()).or_else(|| default_letter(mask))
    }

    /// The host of OwnWing's address (`ownwing.example.com`).
    pub fn host(&self) -> String {
        url::Url::parse(&self.address).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| self.address.clone())
    }

    /// Forgets the account (not the drive's own choices).
    pub fn forget_account(&mut self) {
        self.address.clear();
        self.username.clear();
        self.files_url.clear();
        self.app_password_id.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(normalize_address(" https://ownwing.example.com/ ").as_deref(), Some("https://ownwing.example.com"));
        assert_eq!(normalize_address("https://Ownwing.example.com:8443").as_deref(), Some("https://ownwing.example.com:8443"));
        assert_eq!(normalize_address("http://localhost:8080").as_deref(), Some("http://localhost:8080"));
        assert_eq!(normalize_address("http://ownwing.example.com"), None);
        assert_eq!(normalize_address("https://ownwing.example.com/login"), None);
        assert_eq!(normalize_address("https://alice@ownwing.example.com"), None);
        assert_eq!(normalize_address("ownwing.example.com"), None);
        assert_eq!(normalize_address(""), None);
    }

    #[test]
    fn pkce_matches_the_rfc_example() {
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_ne!(random(32), random(32));
    }

    #[test]
    fn authorize_address() {
        let u = url::Url::parse(&authorize_url("https://ownwing.example.com/", "http://127.0.0.1:5000/auth/callback", "st", "v")).unwrap();
        assert_eq!(u.path(), "/oauth/authorize");
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], "ownwing-drive");
        assert_eq!(q["redirect_uri"], "http://127.0.0.1:5000/auth/callback");
        assert_eq!(q["scope"], "openid offline_access");
        assert_eq!(q["max_age"], "0");
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], challenge("v"));
        assert!(u.as_str().contains("scope=openid+offline_access"));
    }

    #[test]
    fn remote_names() {
        assert_eq!(remote_name("https://files.example.com").as_deref(), Some(r"\\files.example.com@SSL\OwnWing"));
        assert_eq!(remote_name("https://files.example.com/").as_deref(), Some(r"\\files.example.com@SSL\OwnWing"));
        assert_eq!(remote_name("https://files.example.com:8443").as_deref(), Some(r"\\files.example.com@SSL@8443\OwnWing"));
        assert_eq!(remote_name("https://files.example.com:443").as_deref(), Some(r"\\files.example.com@SSL\OwnWing"));
        assert_eq!(remote_name("http://files.example.com"), None);
        assert_eq!(mount_point_key("https://files.example.com").as_deref(), Some("##files.example.com@SSL#DavWWWRoot#OwnWing"));
        assert_eq!(mount_point_key("https://files.example.com:8443").as_deref(), Some("##files.example.com@SSL@8443#DavWWWRoot#OwnWing"));
        assert_eq!(drive_style_key('z'), r"Software\Classes\Applications\Explorer.exe\Drives\Z");
        assert_eq!(local_name('z'), "Z:");
    }

    #[test]
    fn letters() {
        // C: and D: used, plus Z:
        let mask = 1 << 2 | 1 << 3 | 1 << 25;
        let free = free_letters(mask);
        assert_eq!(free.first(), Some(&'E'));
        assert_eq!(free.last(), Some(&'Y'));
        assert!(!free.contains(&'Z') && !free.contains(&'A'));
        assert_eq!(default_letter(mask), Some('Y'));
        assert_eq!(default_letter(0), Some('Z'));
        assert_eq!(default_letter(u32::MAX), None);
        let s = Settings { drive_letter: "x".into(), ..Default::default() };
        assert_eq!(s.letter(0), Some('X'));
        assert_eq!(Settings::default().letter(0), Some('Z'));
    }

    #[test]
    fn password_names_fit() {
        assert_eq!(app_password_name("ALICE-PC"), "ALICE-PC · OwnWing Drive");
        let long = app_password_name(&"é".repeat(100));
        assert_eq!(long.chars().count(), 60);
        assert!(long.ends_with(" · OwnWing Drive"));
    }

    #[test]
    fn menus() {
        use Item::{Connect, Disconnect, Open, Quit, Separator, SignIn};
        assert_eq!(menu_items(&Status::SignedOut), [Item::Status, SignIn, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::Connected), [Item::Status, Open, Disconnect, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::NotConnected), [Item::Status, Connect, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::Unreachable("x".into()))[1], Connect);
        assert_eq!(menu_items(&Status::Connecting), [Item::Status, Separator, Item::Settings, Separator, Quit]);
    }

    #[test]
    fn settings_file() {
        let s = Settings { address: "https://ownwing.example.com".into(), username: "alice".into(), files_url: "https://files.example.com".into(), app_password_id: "ap_1".into(), drive_letter: "Z".into(), ..Default::default() };
        let json = s.to_json();
        assert!(json.contains("\"appPasswordId\": \"ap_1\"") && json.contains("\"connectOnStart\": true"));
        assert_eq!(Settings::parse(&json), s);
        assert!(s.signed_in());
        assert_eq!(s.host(), "ownwing.example.com");
        // a missing or broken file is the defaults, with connecting on
        assert!(Settings::parse("{").connect_on_start);
        assert!(Settings::parse("{\"username\":\"bob\"}").connect_on_start);
        let mut t = s.clone();
        t.forget_account();
        assert!(!t.signed_in() && t.drive_letter == "Z");
    }

    #[test]
    fn large_files() {
        let c = large_files_command();
        assert!(c.starts_with("/c reg add \"HKLM\\SYSTEM\\CurrentControlSet\\Services\\WebClient\\Parameters\" /v FileSizeLimitInBytes /t REG_DWORD /d 4294967295 /f"));
        assert!(c.ends_with("net stop webclient & net start webclient"));
    }
}

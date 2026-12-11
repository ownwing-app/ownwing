//! The pure parts, with no Windows in them (so their tests run on Linux): addresses, PKCE, the
//! authorize address, the registry entries that put OwnWing in File Explorer's navigation pane, the
//! settings file, the tray menu's shape.
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// This app's client id at OwnWing (a native, public client).
pub const CLIENT_ID: &str = "ownwing-drive";
/// Files' client id at OwnWing: the token exchange's audience, and its entry in `/api/apps`.
pub const FILES_CLIENT_ID: &str = "files";
/// The name File Explorer shows in its navigation pane, and the sync root's provider name.
pub const DRIVE_LABEL: &str = "OwnWing";
/// The Run key value for "Open with Windows".
pub const RUN_VALUE: &str = "OwnWing Drive";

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

/// OwnWing's authorize address. Every value is percent-encoded (a proxy in front of OwnWing blocks a
/// raw `=http://` in a query).
pub fn authorize_url(address: &str, redirect: &str, state: &str, verifier: &str) -> String {
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", redirect)
        .append_pair("scope", "openid offline_access")
        .append_pair("state", state)
        .append_pair("code_challenge", &challenge(verifier))
        .append_pair("code_challenge_method", "S256")
        .finish();
    format!("{}/oauth/authorize?{q}", address.trim_end_matches('/'))
}

/// The sync root: `%USERPROFILE%\OwnWing`.
pub fn sync_root(user_profile: &str) -> std::path::PathBuf {
    std::path::Path::new(user_profile).join(DRIVE_LABEL)
}

/// Where File Explorer's navigation pane entry lives in the registry (all under `HKCU`).
pub const NAV_PANE_CLSID: &str = "{6f776e77-696e-4700-8000-0000646976e1}";
pub const DESKTOP_NAMESPACE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Desktop\NameSpace";
pub const HIDE_DESKTOP_ICONS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";

/// A registry value to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegValue {
    Str(String),
    /// `REG_EXPAND_SZ`
    Expand(String),
    Dword(u32),
}

/// One value of the navigation pane entry: the key under `HKCU`, the value's name (`None`: the
/// key's default value) and the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegEntry {
    pub key: String,
    pub name: Option<&'static str>,
    pub value: RegValue,
}

/// The registry entries that make "OwnWing" appear in File Explorer's navigation pane with the app's
/// icon, opening `folder`: a shell folder class (like OneDrive's and Nextcloud's own) whose instance
/// is the generic folder at `TargetFolderPath`, pinned to the namespace tree and listed on the
/// desktop's namespace. `exe`: this program (the icon is its first icon resource).
pub fn nav_pane_entries(exe: &str, folder: &str) -> Vec<RegEntry> {
    let class = format!(r"Software\Classes\CLSID\{NAV_PANE_CLSID}");
    let e = |key: String, name: Option<&'static str>, value: RegValue| RegEntry { key, name, value };
    let s = |v: &str| RegValue::Str(v.to_string());
    vec![
        e(class.clone(), None, s(DRIVE_LABEL)),
        e(class.clone(), Some("System.IsPinnedToNameSpaceTree"), RegValue::Dword(1)),
        e(class.clone(), Some("SortOrderIndex"), RegValue::Dword(0x41)),
        e(format!(r"{class}\DefaultIcon"), None, RegValue::Expand(format!("\"{exe}\",0"))),
        e(format!(r"{class}\InProcServer32"), None, RegValue::Expand(r"%systemroot%\system32\shell32.dll".into())),
        // the generic folder, pointed at the sync root
        e(format!(r"{class}\Instance"), Some("CLSID"), s("{0E5AAE11-A475-4c5b-AB00-C66DE400274E}")),
        e(format!(r"{class}\Instance\InitPropertyBag"), Some("Attributes"), RegValue::Dword(0x11)),
        e(format!(r"{class}\Instance\InitPropertyBag"), Some("TargetFolderPath"), RegValue::Expand(folder.to_string())),
        e(format!(r"{class}\ShellFolder"), Some("FolderValueFlags"), RegValue::Dword(0x28)),
        e(format!(r"{class}\ShellFolder"), Some("Attributes"), RegValue::Dword(0xF080_004D)),
        e(format!(r"{DESKTOP_NAMESPACE}\{NAV_PANE_CLSID}"), None, s(DRIVE_LABEL)),
        // not as an icon on the desktop
        e(HIDE_DESKTOP_ICONS.to_string(), Some(NAV_PANE_CLSID), RegValue::Dword(1)),
    ]
}

/// The keys `nav_pane_entries` makes (to delete, with what's under them) and the one value in a shared key.
pub fn nav_pane_keys() -> [String; 2] {
    [format!(r"Software\Classes\CLSID\{NAV_PANE_CLSID}"), format!(r"{DESKTOP_NAMESPACE}\{NAV_PANE_CLSID}")]
}

/// What the drive is doing, for the tray and Settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    SignedOut,
    /// Signing in, or getting the folder ready.
    Connecting,
    Syncing,
    UpToDate,
    Paused,
    /// Some items couldn't sync (the first one's reason, for the tooltip).
    Problems(String),
    /// OwnWing or Files can't be reached, or refuses (the reason, for the tooltip).
    Unreachable(String),
}

/// One line of the tray's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Status,
    Open,
    OpenWeb,
    Pause,
    Resume,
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
        Status::Paused => v.extend([Item::Open, Item::OpenWeb, Item::Separator, Item::Resume]),
        _ => v.extend([Item::Open, Item::OpenWeb, Item::Separator, Item::Pause]),
    }
    v.extend([Item::Separator, Item::Settings, Item::Separator, Item::Quit]);
    v
}

/// What is saved in `%APPDATA%\OwnWing Drive\settings.json` (never a secret: the refresh token is in
/// Credential Manager).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// OwnWing's address, `https://ownwing.example.com`; empty when signed out.
    pub address: String,
    pub username: String,
    /// Files' address, `https://files.example.com`.
    pub files_url: String,
    pub start_with_windows: bool,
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

    /// The host of OwnWing's address (`ownwing.example.com`).
    pub fn host(&self) -> String {
        host_of(&self.address)
    }

    /// The host of Files' address (`files.example.com`).
    pub fn files_host(&self) -> String {
        host_of(&self.files_url)
    }

    /// Forgets the account (not the app's own choices).
    pub fn forget_account(&mut self) {
        self.address.clear();
        self.username.clear();
        self.files_url.clear();
    }
}

fn host_of(address: &str) -> String {
    url::Url::parse(address).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| address.to_string())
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
        assert_eq!(loopback_redirect(53682), "http://127.0.0.1:53682/auth/callback");
    }

    #[test]
    fn authorize_address() {
        let a = authorize_url("https://ownwing.example.com/", "http://127.0.0.1:5000/auth/callback", "st", "v");
        let u = url::Url::parse(&a).unwrap();
        assert_eq!(u.path(), "/oauth/authorize");
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], "ownwing-drive");
        assert_eq!(q["redirect_uri"], "http://127.0.0.1:5000/auth/callback");
        assert_eq!(q["scope"], "openid offline_access");
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], challenge("v"));
        // no forced fresh sign-in any more, and nothing left raw in the query (a proxy blocks `=http://`)
        assert!(!q.contains_key("max_age") && !a.contains("max_age"));
        assert!(a.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5000%2Fauth%2Fcallback"), "{a}");
        assert!(!a.contains("=http://") && a.contains("scope=openid+offline_access"));
    }

    #[test]
    fn the_sync_root_is_in_the_profile() {
        assert_eq!(sync_root(r"C:\Users\alice"), std::path::Path::new(r"C:\Users\alice").join("OwnWing"));
    }

    #[test]
    fn the_navigation_pane_entry() {
        let e = nav_pane_entries(r"C:\Apps\OwnWingDrive.exe", r"C:\Users\alice\OwnWing");
        let find = |key_end: &str, name: Option<&str>| e.iter().find(|x| x.key.ends_with(key_end) && x.name == name).map(|x| x.value.clone());
        assert_eq!(find(NAV_PANE_CLSID, None), Some(RegValue::Str("OwnWing".into())));
        assert_eq!(find(NAV_PANE_CLSID, Some("System.IsPinnedToNameSpaceTree")), Some(RegValue::Dword(1)));
        assert_eq!(find("DefaultIcon", None), Some(RegValue::Expand(r#""C:\Apps\OwnWingDrive.exe",0"#.into())));
        assert_eq!(find("InitPropertyBag", Some("TargetFolderPath")), Some(RegValue::Expand(r"C:\Users\alice\OwnWing".into())));
        assert_eq!(find("Instance", Some("CLSID")), Some(RegValue::Str("{0E5AAE11-A475-4c5b-AB00-C66DE400274E}".into())));
        assert_eq!(find(&format!(r"NameSpace\{NAV_PANE_CLSID}"), None), Some(RegValue::Str("OwnWing".into())));
        assert_eq!(find("NewStartPanel", Some(NAV_PANE_CLSID)), Some(RegValue::Dword(1)));
        assert!(e.iter().all(|x| !x.key.starts_with("HKEY") && !x.key.starts_with('\\')));
        // the keys to delete cover every key the entry makes (the desktop-icons value aside)
        let keys = nav_pane_keys();
        assert!(e.iter().filter(|x| x.key != HIDE_DESKTOP_ICONS).all(|x| keys.iter().any(|k| x.key.starts_with(k.as_str()))));
    }

    #[test]
    fn menus() {
        use Item::{Open, OpenWeb, Pause, Quit, Resume, Separator, SignIn};
        assert_eq!(menu_items(&Status::SignedOut), [Item::Status, SignIn, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::UpToDate), [Item::Status, Open, OpenWeb, Separator, Pause, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::Syncing)[4], Pause);
        assert_eq!(menu_items(&Status::Unreachable("x".into()))[4], Pause);
        assert_eq!(menu_items(&Status::Paused), [Item::Status, Open, OpenWeb, Separator, Resume, Separator, Item::Settings, Separator, Quit]);
        assert_eq!(menu_items(&Status::Connecting), [Item::Status, Separator, Item::Settings, Separator, Quit]);
    }

    #[test]
    fn settings_file() {
        let s = Settings { address: "https://ownwing.example.com".into(), username: "alice".into(), files_url: "https://files.example.com".into(), start_with_windows: true };
        let json = s.to_json();
        assert!(json.contains("\"filesUrl\": \"https://files.example.com\"") && json.contains("\"startWithWindows\": true"));
        assert_eq!(Settings::parse(&json), s);
        assert!(s.signed_in());
        assert_eq!((s.host().as_str(), s.files_host().as_str()), ("ownwing.example.com", "files.example.com"));
        // a missing or broken file is the defaults; keys it doesn't know are ignored
        assert_eq!(Settings::parse("{"), Settings::default());
        assert_eq!(Settings::parse("{\"username\":\"bob\",\"driveLetter\":\"Z\"}").username, "bob");
        let mut t = s.clone();
        t.forget_account();
        assert!(!t.signed_in() && t.start_with_windows);
    }
}

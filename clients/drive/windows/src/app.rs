//! The state (settings and what the drive is doing) and everything that happens to it, each thing on
//! a thread of its own so the tray never waits for the network. One at a time (`op`), so a connect
//! and a sign-out never overlap. Every change posts `WM_STATE` to the tray window, which redraws the
//! tooltip and the Settings window.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW, PostMessageW, WM_APP};
use windows::core::HSTRING;

use crate::account::{self, APP_PASSWORD, Api, Error, SignIn};
use crate::cred::CredStore;
use crate::http::Ureq;
use crate::logic::{self, Settings, Status};
use crate::reg;
use crate::signin;
use crate::texts::large_files_state;
use crate::words::t;
use crate::{drive, winutil};

pub const WM_STATE: u32 = WM_APP + 3;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

struct State {
    settings: Settings,
    status: Status,
}

struct App {
    file: PathBuf,
    state: Mutex<State>,
    api: Api,
    op: Mutex<()>,
    signing_in: AtomicBool,
    tray: AtomicIsize,
}

static APP: OnceLock<App> = OnceLock::new();

fn app() -> &'static App {
    APP.get().expect("started")
}

/// Loads the settings and works out the first status. Call once, first.
pub fn init() {
    let dir = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("OwnWing Drive");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("settings.json");
    let mut settings = std::fs::read_to_string(&file).map(|s| Settings::parse(&s)).unwrap_or_default();
    let api = Api::new(Arc::new(Ureq::new(concat!("OwnWing-Drive-Windows/", env!("CARGO_PKG_VERSION")))), Arc::new(CredStore));
    if settings.signed_in() && !api.has_session() {
        settings.forget_account();
    }
    let status = if settings.signed_in() { Status::NotConnected } else { Status::SignedOut };
    let _ = APP.set(App { file, state: Mutex::new(State { settings, status }), api, op: Mutex::new(()), signing_in: AtomicBool::new(false), tray: AtomicIsize::new(0) });
}

pub fn set_tray(hwnd: HWND) {
    app().tray.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn snapshot() -> (Settings, Status) {
    let s = app().state.lock().unwrap();
    (s.settings.clone(), s.status.clone())
}

fn notify() {
    let h = app().tray.load(Ordering::SeqCst);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_STATE, WPARAM(0), LPARAM(0)) };
    }
}

fn set_status(status: Status) {
    app().state.lock().unwrap().status = status;
    notify();
}

fn edit(f: impl FnOnce(&mut Settings)) {
    let a = app();
    let mut s = a.state.lock().unwrap();
    f(&mut s.settings);
    let _ = std::fs::write(&a.file, s.settings.to_json());
    drop(s);
    notify();
}

fn one_at_a_time() -> MutexGuard<'static, ()> {
    app().op.lock().unwrap_or_else(|e| e.into_inner())
}

fn message(text: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("OwnWing Drive"), MB_OK | icon) };
}

/// The letter in use (chosen, or the last free one, kept from then on).
pub fn letter() -> char {
    let (s, _) = snapshot();
    let l = s.letter(drive::used_mask()).unwrap_or('Z');
    if s.drive_letter.is_empty() {
        edit(|s| s.drive_letter = l.to_string());
    }
    l
}

/// Maps the drive; the caller holds `one_at_a_time`.
fn connect_locked() {
    let (s, _) = snapshot();
    let Some(password) = app().api.secrets().get(APP_PASSWORD).filter(|_| s.signed_in()) else {
        edit(|s| s.forget_account());
        return set_status(Status::SignedOut);
    };
    set_status(Status::Connecting);
    let l = letter();
    match drive::connect(l, &s.files_url, &s.username, &password) {
        Ok(()) => set_status(Status::Connected),
        Err(why) => set_status(Status::Unreachable(why)),
    }
}

/// At start: keeps the device session alive (a refresh), then connects when asked to.
pub fn startup() {
    std::thread::spawn(|| {
        let _g = one_at_a_time();
        let (s, _) = snapshot();
        if !s.signed_in() {
            return set_status(Status::SignedOut);
        }
        match app().api.refresh(&s.address) {
            Ok(_) => {}
            Err(Error::SignedOut) => {
                edit(|s| s.forget_account());
                return set_status(Status::SignedOut);
            }
            Err(e) => return set_status(Status::Unreachable(e.describe())),
        }
        if s.connect_on_start { connect_locked() } else { set_status(Status::NotConnected) }
    });
}

pub fn connect() {
    std::thread::spawn(|| {
        let _g = one_at_a_time();
        connect_locked();
    });
}

pub fn disconnect() {
    std::thread::spawn(|| {
        let _g = one_at_a_time();
        let (s, _) = snapshot();
        drive::disconnect(letter(), &s.files_url);
        set_status(Status::NotConnected);
    });
}

/// Opens the drive in File Explorer.
pub fn open_drive() {
    winutil::open(&format!("{}\\", logic::local_name(letter())));
}

/// What the tray does with a left click or "Open": opens the drive when it's connected.
pub fn is_connected() -> bool {
    snapshot().1 == Status::Connected
}

/// The drive may have been disconnected in Explorer: look, before the menu shows.
pub fn check_drive() {
    let (s, st) = snapshot();
    if st == Status::Connected && !drive::is_ours(letter(), &s.files_url) {
        set_status(Status::NotConnected);
    }
}

/// Signing in: the browser, the address, OwnWing's sign-in, then the drive.
pub fn sign_in() {
    if app().signing_in.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        run_sign_in();
        app().signing_in.store(false, Ordering::SeqCst);
    });
}

fn run_sign_in() {
    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    winutil::open(&format!("http://127.0.0.1:{port}/"));
    let mut chosen: Option<(String, SignIn)> = None;
    let known = snapshot().0.address;
    let known = Some(known.as_str()).filter(|a| !a.is_empty());
    let api = &app().api;
    let got = signin::serve(&listener, known, Duration::from_secs(600), &mut |typed, redirect| {
        let Some(address) = logic::normalize_address(typed) else {
            return Err(t("drive.signin.https", "The address starts with https://, like https://ownwing.example.com."));
        };
        api.check_address(&address).map_err(|e| e.describe())?;
        let s = account::begin(&address, redirect);
        let url = s.url.clone();
        chosen = Some((address, s));
        Ok(url)
    });
    let (Some((_, callback)), Some((address, si))) = (got, chosen) else { return };
    let _g = one_at_a_time();
    set_status(Status::Connecting);
    match api.complete(&address, &si, &callback, &winutil::device_name()) {
        Ok(l) => {
            edit(|s| {
                s.address = address;
                s.username = l.username;
                s.files_url = l.files_url;
                s.app_password_id = l.app_password_id;
            });
            connect_locked();
        }
        Err(e) => {
            set_status(Status::SignedOut);
            message(&e.describe(), true);
        }
    }
}

/// Signing out: the drive off, OwnWing told, everything forgotten here.
pub fn sign_out() {
    std::thread::spawn(|| {
        let _g = one_at_a_time();
        let (s, _) = snapshot();
        drive::disconnect(letter(), &s.files_url);
        let told = app().api.sign_out(&s.address, &s.app_password_id);
        edit(|s| s.forget_account());
        set_status(Status::SignedOut);
        if !told {
            message(&t("drive.signout.untold", "You're signed out on this PC, but OwnWing couldn't be reached. Revoke this PC's password in OwnWing › Sign-in & security › App passwords."), false);
        }
    });
}

/// Another drive letter: the drive moves when it's connected.
pub fn set_letter(new: char) {
    std::thread::spawn(move || {
        let _g = one_at_a_time();
        let (s, st) = snapshot();
        let old = letter();
        if old == new {
            return;
        }
        let was = st == Status::Connected;
        if was {
            drive::disconnect(old, &s.files_url);
        }
        edit(|s| s.drive_letter = new.to_string());
        if was {
            connect_locked();
        }
    });
}

pub fn set_connect_on_start(on: bool) {
    edit(|s| s.connect_on_start = on);
}

/// "Start with Windows": the Run key's "OwnWing Drive".
pub fn set_start_with_windows(on: bool) {
    if on {
        let _ = reg::set_string(RUN_KEY, Some(logic::RUN_VALUE), &format!("\"{}\"", winutil::exe_path().display()));
    } else {
        reg::delete_value(RUN_KEY, logic::RUN_VALUE);
    }
    edit(|s| s.start_with_windows = on);
}

pub fn starts_with_windows() -> bool {
    reg::has_value(RUN_KEY, logic::RUN_VALUE)
}

/// The file size limit WebClient has now.
pub fn large_files_limit() -> Option<u32> {
    reg::local_machine_dword(logic::LARGE_FILES_PARAMETERS.trim_start_matches("HKLM\\"), logic::LARGE_FILES_VALUE)
}

pub fn large_files_text() -> String {
    large_files_state(large_files_limit())
}

/// "Allow files up to 4 GB…": the elevated command (the person answers Windows' prompt); when the
/// value shows up, the drive connects again (restarting WebClient drops it).
pub fn allow_large_files() {
    let was = is_connected();
    winutil::run_elevated("cmd.exe", &logic::large_files_command());
    std::thread::spawn(move || {
        for _ in 0..90 {
            std::thread::sleep(Duration::from_secs(1));
            if large_files_limit() == Some(logic::LARGE_FILES_LIMIT) {
                std::thread::sleep(Duration::from_secs(5));
                notify();
                if was {
                    let _g = one_at_a_time();
                    connect_locked();
                }
                return;
            }
        }
    });
}

/// Quitting: the drive goes (it comes back when OwnWing Drive starts: "Connect when OwnWing Drive
/// starts"), so nothing stays mapped without the app that knows its password.
pub fn quit() {
    let _g = one_at_a_time();
    let (s, _) = snapshot();
    if s.signed_in() && drive::is_ours(letter(), &s.files_url) {
        drive::disconnect(letter(), &s.files_url);
    }
}

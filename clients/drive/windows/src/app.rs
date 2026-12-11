//! The state (settings, what the drive is doing) and everything that happens to it: signing in and
//! out, the sync root (Cloud Files) and its entry in Explorer's navigation pane, and the two threads
//! that keep the folder in sync: a pass every 15 seconds or when Files' change stream names a folder,
//! and the change stream itself. Each thing that waits for the network is on a thread of its own, so
//! the tray never waits. `pass` keeps a sync pass, a sign-in and a sign-out from overlapping. Every
//! change posts `WM_STATE` to the tray window, which redraws the tooltip and the Settings window.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Storage::CloudFilters::CF_CONNECTION_KEY;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MessageBoxW, PostMessageW, WM_APP};
use windows::core::HSTRING;

use crate::account::{self, Account};
use crate::cf::{self, CfSide, ENGINE};
use crate::cred::CredStore;
use crate::http::{Transport, Ureq};
use crate::logic::{self, DRIVE_LABEL, FILES_CLIENT_ID, Settings, Status};
use crate::sync::db::Db;
use crate::sync::engine::Engine;
use crate::sync::files::{Event, Files};
use crate::texts::conflict_template;
use crate::words::{t, tf};
use crate::{Error, Result, navpane, reg, signin, winutil};

pub const WM_STATE: u32 = WM_APP + 3;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// A full look at every folder (ETags make it cheap) now and then, whatever the change stream said.
const FULL_EVERY: u32 = 20;

struct State {
    settings: Settings,
    status: Status,
}

struct App {
    /// `%APPDATA%\OwnWing Drive\settings.json`
    file: PathBuf,
    /// `%LOCALAPPDATA%\OwnWing Drive`: the state database
    data: PathBuf,
    /// the sync root: `%USERPROFILE%\OwnWing`
    root: PathBuf,
    state: Mutex<State>,
    http: Arc<dyn Transport>,
    /// the callbacks' connection to the sync root
    connection: Mutex<Option<CF_CONNECTION_KEY>>,
    pass: Mutex<()>,
    signing_in: AtomicBool,
    wake: (Mutex<bool>, Condvar),
    tray: AtomicIsize,
}

static APP: OnceLock<App> = OnceLock::new();

fn app() -> &'static App {
    APP.get().expect("started")
}

fn user_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var(var).map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(winutil::user_profile()).join(fallback))
}

/// Loads the settings and works out the first status. Call once, first.
pub fn init() {
    let dir = user_dir("APPDATA", r"AppData\Roaming").join("OwnWing Drive");
    let data = user_dir("LOCALAPPDATA", r"AppData\Local").join("OwnWing Drive");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("settings.json");
    let settings = std::fs::read_to_string(&file).map(|s| Settings::parse(&s)).unwrap_or_default();
    let status = if settings.signed_in() { Status::Connecting } else { Status::SignedOut };
    let http: Arc<dyn Transport> = Arc::new(Ureq::new(concat!("OwnWing-Drive-Windows/", env!("CARGO_PKG_VERSION"))));
    let _ = APP.set(App {
        file,
        data,
        root: logic::sync_root(&winutil::user_profile()),
        state: Mutex::new(State { settings, status }),
        http,
        connection: Mutex::new(None),
        pass: Mutex::new(()),
        signing_in: AtomicBool::new(false),
        wake: (Mutex::new(false), Condvar::new()),
        tray: AtomicIsize::new(0),
    });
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
    let mut s = app().state.lock().unwrap();
    if s.status != status {
        s.status = status;
        drop(s);
        notify();
    }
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
    app().pass.lock().unwrap_or_else(|e| e.into_inner())
}

fn message(text: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("OwnWing Drive"), MB_OK | icon) };
}

fn wake() {
    let (m, c) = &app().wake;
    *m.lock().unwrap() = true;
    c.notify_all();
}

/// The engine, while signed in (the Cloud Files callbacks find it in the same place).
fn engine() -> Option<Arc<Engine>> {
    ENGINE.read().unwrap().clone()
}

// --- the sync root ---

fn db_files() -> [PathBuf; 3] {
    let db = app().data.join("sync.db");
    let with = |suffix: &str| {
        let mut p = db.clone().into_os_string();
        p.push(suffix);
        PathBuf::from(p)
    };
    [with(""), with("-wal"), with("-shm")]
}

/// Signed in: the state database, the sync root registered and connected, its entry in Explorer's
/// navigation pane, the engine where the callbacks find it. `fresh`: a new sign-in (the state of an
/// earlier one is forgotten); else the app starting again, where it left off.
fn start_session(account: Arc<Account>, files_url: &str, fresh: bool) -> Result<()> {
    let a = app();
    std::fs::create_dir_all(&a.data)?;
    if fresh {
        for f in db_files() {
            let _ = std::fs::remove_file(f);
        }
    }
    let db = Db::open(&a.data.join("sync.db"))?;
    let files = Files::new(files_url, FILES_CLIENT_ID, account.clone(), a.http.clone());
    let engine = Arc::new(Engine::new(files, db, &winutil::device_name(), &conflict_template()));
    cf::register(&a.root, DRIVE_LABEL)?;
    navpane::add(&winutil::exe_path(), &a.root).map_err(Error::Protocol)?;
    let key = cf::connect(&a.root)?;
    if let Some(old) = a.connection.lock().unwrap().replace(key) {
        cf::disconnect(old);
    }
    *ENGINE.write().unwrap() = Some(engine);
    set_status(Status::Syncing);
    wake();
    Ok(())
}

/// What a failure to set the folder up says.
fn setup_failed(e: &Error) -> String {
    tf("drive.error.setup", "Can't set up the OwnWing folder: {error}", &[("error", &e.describe())])
}

/// At start: back where it was left, when signed in; and the two threads.
pub fn startup() {
    std::thread::spawn(sync_loop);
    std::thread::spawn(events_loop);
    std::thread::spawn(|| {
        let _g = one_at_a_time();
        let (s, _) = snapshot();
        if !s.signed_in() {
            return set_status(Status::SignedOut);
        }
        let account = Arc::new(Account::new(&s.address, app().http.clone(), Arc::new(CredStore)));
        if !account.signed_in() {
            // signed out elsewhere, or the credential is gone
            edit(|s| s.forget_account());
            return set_status(Status::SignedOut);
        }
        if let Err(e) = start_session(account, &s.files_url, false) {
            set_status(Status::Unreachable(setup_failed(&e)));
        }
    });
}

/// A pass: what Files and this PC changed, brought together; its result is the status.
fn sync_loop() {
    let mut passes = 0u32;
    loop {
        {
            let _g = one_at_a_time();
            if let Some(e) = engine() {
                passes += 1;
                if passes.is_multiple_of(FULL_EVERY) {
                    e.note_all();
                }
                if !e.paused() {
                    set_status(Status::Syncing);
                }
                let side = CfSide { root: app().root.clone() };
                match e.sync_once(&side) {
                    Ok(r) if r.paused => set_status(Status::Paused),
                    Ok(r) if !r.errors.is_empty() => set_status(Status::Problems(r.errors[0].1.clone())),
                    Ok(_) => set_status(Status::UpToDate),
                    Err(Error::SignedOut) => signed_out_elsewhere(),
                    Err(err) => set_status(Status::Unreachable(err.describe())),
                }
            }
        }
        let (m, c) = &app().wake;
        let g = m.lock().unwrap();
        let (mut g, _) = c.wait_timeout_while(g, Duration::from_secs(15), |woken| !*woken).unwrap();
        *g = false;
    }
}

/// Files' change stream: a pass as soon as it names a folder.
fn events_loop() {
    loop {
        if let Some(e) = engine() {
            let _ = e.files.events(&mut |ev| {
                match ev {
                    // (re)connected: something may have been missed
                    Event::Hello => e.note_all(),
                    Event::Changed(f) => e.note_changed(&f),
                }
                wake();
                true
            });
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// OwnWing no longer knows this PC (signed out from the account page): the folder goes as it does
/// when signing out here, minus telling OwnWing. The caller holds `pass`.
fn signed_out_elsewhere() {
    end_session(false);
    edit(|s| s.forget_account());
    set_status(Status::SignedOut);
    // Settings opens on the sign-in, as when nobody has signed in yet
    let h = app().tray.load(Ordering::SeqCst);
    if h != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), crate::tray::WM_SHOW_SETTINGS, WPARAM(0), LPARAM(0)) };
    }
}

/// Quitting: what was waiting is uploaded (one more pass), the sync root disconnected and OwnWing's
/// entry leaves Explorer's navigation pane. The sign-in and the folder stay: starting again brings the
/// entry back where it left off (`startup`).
pub fn shutdown() {
    let _g = one_at_a_time();
    if let Some(e) = engine()
        && !e.paused()
    {
        let _ = e.sync_once(&CfSide { root: app().root.clone() });
    }
    if let Some(key) = app().connection.lock().unwrap().take() {
        cf::disconnect(key);
    }
    navpane::remove();
}

/// The sync root, its navigation pane entry and the state go. `last_pass`: first one more pass, to
/// upload what is waiting; the folder's files are only removed when that went through, else they stay
/// as an ordinary folder. Returns whether the folder was removed. The caller holds `pass`.
fn end_session(last_pass: bool) -> bool {
    let a = app();
    let engine = ENGINE.write().unwrap().take();
    let mut clean = false;
    if last_pass && let Some(e) = &engine {
        let _ = e.resume();
        clean = matches!(e.sync_once(&CfSide { root: a.root.clone() }), Ok(r) if r.errors.is_empty() && !r.paused);
    }
    if clean {
        clean = cf::wipe(&a.root).is_ok();
    }
    if let Some(key) = a.connection.lock().unwrap().take() {
        cf::disconnect(key);
    }
    cf::unregister(&a.root);
    navpane::remove();
    if clean {
        let _ = std::fs::remove_dir(&a.root);
    }
    drop(engine);
    for f in db_files() {
        let _ = std::fs::remove_file(f);
    }
    clean
}

// --- what the menu and Settings do ---

/// Opens the sync root in File Explorer.
pub fn open_drive() {
    winutil::open(&app().root.to_string_lossy());
}

/// Opens Files in the browser.
pub fn open_web() {
    let (s, _) = snapshot();
    if !s.files_url.is_empty() {
        winutil::open(&s.files_url);
    }
}

pub fn is_signed_in() -> bool {
    snapshot().0.signed_in()
}

/// Pause or resume the sync.
pub fn set_paused(paused: bool) {
    std::thread::spawn(move || {
        let Some(e) = engine() else { return };
        let _ = if paused { e.pause() } else { e.resume() };
        if paused {
            set_status(Status::Paused);
        }
        wake();
    });
}

/// Signing in: the browser, the address, OwnWing's sign-in, then the folder.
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
    let mut chosen: Option<(String, account::SignIn)> = None;
    let known = snapshot().0.address;
    let known = Some(known.as_str()).filter(|a| !a.is_empty());
    let http = app().http.clone();
    let got = signin::serve(&listener, known, Duration::from_secs(600), &mut |typed, redirect| {
        let Some(address) = logic::normalize_address(typed) else {
            return Err(t("drive.signin.https", "The address starts with https://, like https://ownwing.example.com."));
        };
        account::check_address(http.as_ref(), &address).map_err(|e| e.describe())?;
        let s = account::begin(&address, redirect);
        let url = s.url.clone();
        chosen = Some((address, s));
        Ok(url)
    });
    let (Some((_, callback)), Some((address, si))) = (got, chosen) else { return };
    let guard = one_at_a_time();
    set_status(Status::Connecting);
    let account = Arc::new(Account::new(&address, http, Arc::new(CredStore)));
    match account.complete(&si, &callback, &winutil::device_name()) {
        Ok(l) => {
            edit(|s| {
                s.address = address;
                s.username = l.username;
                s.files_url = l.files_url.clone();
            });
            if let Err(e) = start_session(account.clone(), &l.files_url, true) {
                end_session(false);
                account.sign_out();
                edit(|s| s.forget_account());
                set_status(Status::SignedOut);
                drop(guard);
                message(&setup_failed(&e), true);
            }
        }
        Err(e) => {
            set_status(Status::SignedOut);
            drop(guard);
            message(&e.describe(), true);
        }
    }
}

/// Signing out: one more pass for what is waiting, the folder off this PC, OwnWing told.
pub fn sign_out() {
    std::thread::spawn(|| {
        let guard = one_at_a_time();
        let (s, _) = snapshot();
        let account = Account::new(&s.address, app().http.clone(), Arc::new(CredStore));
        set_status(Status::Connecting);
        let removed = end_session(true);
        let told = account.sign_out();
        edit(|s| s.forget_account());
        set_status(Status::SignedOut);
        // (not while holding `pass`: a message waits for the person)
        drop(guard);
        if !told {
            message(&t("drive.signout.untold", "You're signed out on this PC, but OwnWing couldn't be reached. Remove this PC in OwnWing › Sign-in & security › Devices and sessions."), false);
        }
        if !removed {
            message(&t("drive.signout.kept", "Some changes couldn't be uploaded, so the OwnWing folder stays on this PC."), false);
        }
    });
}

/// "Open with Windows": the Run key's "OwnWing Drive".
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

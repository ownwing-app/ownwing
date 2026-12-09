//! The Settings window: plain Win32 controls in the system font, scaled for the monitor's DPI.
//! Account, Drive, Large files, About. A change applies at once (there is no OK button); the window
//! is built again from the state whenever the state changes (`rebuild`).
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_BTNFACE, CreateFontIndirectW, DEFAULT_GUI_FONT, DeleteObject, GetStockObject, HBRUSH, HFONT, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, SystemParametersInfoForDpi};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::logic::{self, Status};
use crate::words::{t, tf};
use crate::{app, drive};

const CLASS: PCWSTR = w!("OwnWingDriveSettings");

const ID_SIGN: i32 = 101;
const ID_LETTER: i32 = 102;
const ID_CONNECT_START: i32 = 103;
const ID_AUTOSTART: i32 = 104;
const ID_LIMIT: i32 = 105;

/// Window size, in 96-dpi units.
const WIDTH: i32 = 440;
const HEIGHT: i32 = 362;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static FONT: AtomicIsize = AtomicIsize::new(0);
/// The letters the combo lists, in order.
static LETTERS: Mutex<Vec<char>> = Mutex::new(Vec::new());

fn hwnd() -> Option<HWND> {
    let h = WINDOW.load(Ordering::SeqCst);
    (h != 0).then_some(HWND(h as _))
}

fn px(v: i32, dpi: u32) -> i32 {
    v * dpi as i32 / 96
}

fn client_size(dpi: u32) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: px(WIDTH, dpi), bottom: px(HEIGHT, dpi) };
    let _ = unsafe { AdjustWindowRectExForDpi(&mut r, window_style(), false, WINDOW_EX_STYLE(0), dpi) };
    (r.right - r.left, r.bottom - r.top)
}

fn window_style() -> WINDOW_STYLE {
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
}

/// Shows the Settings window (the one open, or a new one).
pub fn show() {
    unsafe {
        if let Some(h) = hwnd() {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
            return;
        }
        let Ok(module) = GetModuleHandleW(None) else { return };
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES });
        let icon = LoadIconW(Some(module.into()), crate::winutil::icon_resource()).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: module.into(), lpszClassName: CLASS, hIcon: icon, hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as _), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem();
        let (w, h) = client_size(dpi);
        let title = HSTRING::from(t("drive.settings.title", "OwnWing Drive settings"));
        let Ok(win) = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, &title, window_style() | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, w, h, None, None, Some(module.into()), None) else { return };
        let _ = SetForegroundWindow(win);
    }
}

/// Lets the keyboard (Tab, Enter, mnemonics) work in the window; `true` when it took the message.
pub fn dialog_message(msg: &MSG) -> bool {
    hwnd().is_some_and(|h| unsafe { IsDialogMessageW(h, msg) }.as_bool())
}

/// The state changed: draw it again.
pub fn state_changed() {
    if let Some(h) = hwnd() {
        unsafe { build(h, GetDpiForWindow(h)) };
    }
}

unsafe fn make_font(dpi: u32) -> HFONT {
    let mut ncm = NONCLIENTMETRICSW { cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
    let ok = unsafe { SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, ncm.cbSize, Some(&mut ncm as *mut _ as *mut _), 0, dpi) }.is_ok();
    if ok { unsafe { CreateFontIndirectW(&ncm.lfMessageFont) } } else { HFONT(unsafe { GetStockObject(DEFAULT_GUI_FONT) }.0) }
}

struct Ctx {
    parent: HWND,
    dpi: u32,
    font: HFONT,
}

impl Ctx {
    #[allow(clippy::too_many_arguments)]
    unsafe fn control(&self, class: PCWSTR, text: &str, style: u32, id: i32, x: i32, y: i32, w: i32, h: i32) -> HWND {
        let d = self.dpi;
        let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let c = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(text), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style), px(x, d), px(y, d), px(w, d), px(h, d), Some(self.parent), Some(HMENU(id as usize as _)), Some(module.into()), None)
        }
        .unwrap_or_default();
        unsafe { SendMessageW(c, WM_SETFONT, Some(WPARAM(self.font.0 as usize)), Some(LPARAM(1))) };
        c
    }

    unsafe fn text(&self, text: &str, x: i32, y: i32, w: i32, h: i32) {
        unsafe { self.control(w!("STATIC"), text, 0 /* SS_LEFT */, 0, x, y, w, h) };
    }

    unsafe fn group(&self, title: &str, y: i32, h: i32) {
        unsafe { self.control(w!("BUTTON"), title, BS_GROUPBOX as u32, 0, 12, y, WIDTH - 24, h) };
    }

    unsafe fn check(&self, text: &str, id: i32, y: i32, on: bool) {
        let c = unsafe { self.control(w!("BUTTON"), text, BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, id, 26, y, WIDTH - 52, 20) };
        let state = if on { BST_CHECKED } else { BST_UNCHECKED };
        unsafe { SendMessageW(c, BM_SETCHECK, Some(WPARAM(state.0 as usize)), Some(LPARAM(0))) };
    }
}

/// Makes every control from the state, for `dpi`.
unsafe fn build(parent: HWND, dpi: u32) {
    unsafe {
        while let Ok(c) = GetWindow(parent, GW_CHILD) {
            let _ = DestroyWindow(c);
        }
        let old = FONT.swap(0, Ordering::SeqCst);
        let font = make_font(dpi);
        FONT.store(font.0 as isize, Ordering::SeqCst);
        if old != 0 {
            let _ = DeleteObject(HGDIOBJ(old as _));
        }
        let cx = Ctx { parent, dpi, font };
        let (settings, status) = app::snapshot();
        let signed_in = settings.signed_in();

        cx.group(&t("drive.settings.account", "Account"), 8, 86);
        let who = if signed_in {
            tf("drive.settings.signedinas", "Signed in as {username} at {host}", &[("username", &settings.username), ("host", &settings.host())])
        } else if status == Status::Connecting {
            t("drive.status.connecting", "Connecting…")
        } else {
            t("drive.settings.signedout", "Sign in with OwnWing to see your Files drive in File Explorer.")
        };
        cx.text(&who, 26, 28, WIDTH - 52, 32);
        let (label, style) = if signed_in { (t("drive.settings.signout", "Sign out"), BS_PUSHBUTTON as u32) } else { (t("drive.settings.signin", "Sign in with OwnWing"), BS_DEFPUSHBUTTON as u32) };
        cx.control(w!("BUTTON"), &label, style | WS_TABSTOP.0, ID_SIGN, 26, 62, 200, 26);

        cx.group(&t("drive.settings.drive", "Drive"), 102, 112);
        cx.text(&t("drive.settings.letter", "Drive letter"), 26, 128, 150, 20);
        let current = settings.letter(drive::used_mask()).unwrap_or('Z');
        let mut letters = logic::free_letters(drive::used_mask());
        if !letters.contains(&current) {
            letters.push(current);
            letters.sort();
        }
        let combo = cx.control(w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0 | WS_TABSTOP.0, ID_LETTER, 180, 124, 80, 240);
        for l in &letters {
            let s = HSTRING::from(logic::local_name(*l));
            SendMessageW(combo, CB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(s.as_ptr() as isize)));
        }
        let sel = letters.iter().position(|l| *l == current).unwrap_or(0);
        SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(sel)), Some(LPARAM(0)));
        *LETTERS.lock().unwrap() = letters;
        cx.check(&t("drive.settings.connectonstart", "Connect when OwnWing Drive starts"), ID_CONNECT_START, 154, settings.connect_on_start);
        cx.check(&t("drive.settings.startwithwindows", "Start with Windows"), ID_AUTOSTART, 180, app::starts_with_windows());

        cx.group(&t("drive.settings.large", "Large files"), 222, 90);
        cx.text(&app::large_files_text(), 26, 242, WIDTH - 52, 32);
        cx.control(w!("BUTTON"), &t("drive.settings.allowlarge", "Allow files up to 4 GB…"), BS_PUSHBUTTON as u32 | WS_TABSTOP.0, ID_LIMIT, 26, 276, 240, 26);

        cx.text(&tf("drive.settings.version", "Version {version}", &[("version", env!("CARGO_PKG_VERSION"))]), 14, 326, WIDTH - 28, 20);
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            WINDOW.store(h.0 as isize, Ordering::SeqCst);
            unsafe { build(h, GetDpiForWindow(h)) };
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            let code = ((wparam.0 >> 16) & 0xffff) as u32;
            unsafe { command(h, id, code, HWND(lparam.0 as _)) };
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            let r = unsafe { &*(lparam.0 as *const RECT) };
            unsafe {
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                build(h, dpi);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(h) };
            LRESULT(0)
        }
        WM_DESTROY => {
            WINDOW.store(0, Ordering::SeqCst);
            let f = FONT.swap(0, Ordering::SeqCst);
            if f != 0 {
                let _ = unsafe { DeleteObject(HGDIOBJ(f as _)) };
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, msg, wparam, lparam) },
    }
}

unsafe fn command(_window: HWND, id: i32, code: u32, control: HWND) {
    match (id, code) {
        (ID_SIGN, BN_CLICKED) => {
            if app::snapshot().0.signed_in() { app::sign_out() } else { app::sign_in() }
        }
        (ID_LETTER, CBN_SELCHANGE) => {
            let i = unsafe { SendMessageW(control, CB_GETCURSEL, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
            if let Some(l) = usize::try_from(i).ok().and_then(|i| LETTERS.lock().unwrap().get(i).copied()) {
                app::set_letter(l);
            }
        }
        (ID_CONNECT_START, BN_CLICKED) => app::set_connect_on_start(checked(control)),
        (ID_AUTOSTART, BN_CLICKED) => app::set_start_with_windows(checked(control)),
        (ID_LIMIT, BN_CLICKED) => app::allow_large_files(),
        _ => {}
    }
}

fn checked(control: HWND) -> bool {
    unsafe { SendMessageW(control, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))) }.0 as u32 == BST_CHECKED.0
}

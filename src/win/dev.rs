//! Dev mode: an owl started with OWL_DEV=1 or --dev has one more menu, for seeing things when they are wanted and not
//! when their time comes. Nothing that is played there reaches the settings file. Nobody else ever sees any of it.
//!
//! In here, and only then, OWL_CLOCK sets the clock and OWL_HURRY makes the free owl's rests shorter; the tests need
//! that. Where updates come from, and the key they have to be signed with, cannot be changed by this either.
use super::{app, id, wide, App};
use owl::{calendar::Clock, mischief::PRANKS, update::Version, Hat};
use std::{ptr::{null, null_mut}, sync::OnceLock, time::{Duration, Instant}};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const ARG: &str = "--dev";
pub fn on() -> bool { static ON: OnceLock<bool> = OnceLock::new(); *ON.get_or_init(|| std::env::var("OWL_DEV").is_ok_and(|v| !matches!(v.trim(), "" | "0")) || std::env::args().skip(1).any(|a| a == ARG)) }
/// What the environment says, which counts for nothing in an ordinary owl.
pub fn var(name: &str) -> Option<String> { on().then(|| std::env::var(name).ok()).flatten() }

/// What is being played.
#[derive(Default)]
pub struct Dev { /** The introduction, once more. */ pub again: bool, /** An update that does not exist. */ pub update: bool, tries: u32, pub hat: Option<Hat>, dialog: Option<HWND> }

const CLOCKS: [(&str, &str); 6] = [("Midnight, in ten seconds", "12-31 23:59:49"), ("Coming back to the PC on January 1", "01-01 11:00:00"), ("December 20, noon", "12-20 12:00:00"), ("January 20, noon", "01-20 12:00:00"), ("June 21, noon", "06-21 12:00:00"), ("June 21, 2 at night", "06-21 02:00:00")];
const HATS: [(&str, Option<Hat>); 4] = [("By the clock", None), ("None", Some(Hat::None)), ("Winter hat", Some(Hat::Winter)), ("Party hat", Some(Hat::Party))];
const HOLD: usize = id::DEV; const AGAIN: usize = id::DEV + 1; const UPDATE: usize = id::DEV + 2; const REAL: usize = id::DEV + 3; const ASK: usize = id::DEV + 4; const CLOCK: usize = id::DEV + 10; const HAT: usize = id::DEV + 30; const PRANK: usize = id::DEV + 40;

impl App {
    /// The year that is nearest to being new.
    fn new_year(&self) -> u32 { let c = self.holiday.now(); if c.month > 6 { c.year + 1 } else { c.year } }
    pub unsafe fn dev_menu(&self) -> HMENU {
        let (m, clocks, hats, pranks) = (CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu()); let add = |m: HMENU, on: bool, i: usize, s: &str| { AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, i, wide(s).as_ptr()); }; let line = |m: HMENU| { AppendMenuW(m, MF_SEPARATOR, 0, null()); };
        for (i, c) in CLOCKS.iter().enumerate() { add(clocks, false, CLOCK + i, c.0); }
        line(clocks); add(clocks, false, ASK, "Set it…"); add(clocks, self.holiday.pretend.is_none(), REAL, "The real time");
        for (i, h) in HATS.iter().enumerate() { add(hats, self.dev.hat == h.1, HAT + i, h.0); }
        add(m, self.owl.hold, HOLD, &format!("Hold up {}", self.new_year()));
        AppendMenuW(m, MF_POPUP, clocks as usize, wide("Clock").as_ptr()); AppendMenuW(m, MF_POPUP, hats as usize, wide("Hat").as_ptr());
        for (i, p) in PRANKS.iter().enumerate() { add(pranks, false, PRANK + i, &format!("{p:?}")); } if self.set.free { AppendMenuW(m, MF_POPUP, pranks as usize, wide("Prank").as_ptr()); } else { DestroyMenu(pranks); } line(m);
        add(m, false, AGAIN, "Introduce yourself again"); add(m, self.dev.update, UPDATE, "Pretend there is an update");
        m
    }
    /// Something was picked there.
    pub unsafe fn dev_chosen(&mut self, pick: usize) {
        match pick {
            HOLD => { self.owl.hold = !self.owl.hold; if self.owl.hold { self.paused = false; } else { self.owl.stop_party(); } }
            AGAIN => { self.set.keep(); (self.set.settled, self.set.shown_home, self.dev.again) = (false, false, true); self.hide_sign(); self.news = None; self.welcome = Some(Instant::now()); }
            UPDATE => { self.set.keep(); self.hide_sign(); self.news = None; self.owl.mail = false; self.dev.tries = 0; self.dev.update = !self.dev.update; if self.dev.update { (self.set.update_shown, self.set.update_letter) = (None, 0); let v = Version::current(); self.new_version(Version(v.0, v.1 + 1, 0), false); } }
            REAL => self.set_clock(None),
            ASK => self.ask_for_the_time(),
            p if (CLOCK..CLOCK + CLOCKS.len()).contains(&p) => { let c = CLOCKS[p - CLOCK].1; let y = self.new_year() - c.starts_with("12-") as u32; self.set_clock(Clock::parse(&format!("{y}-{c}"))); }
            p if (HAT..HAT + HATS.len()).contains(&p) => self.dev.hat = HATS[p - HAT].1,
            p if (PRANK..PRANK + PRANKS.len()).contains(&p) => if self.set.free { (self.free.called, self.free.in_bed) = (false, false); self.wish(PRANKS[p - PRANK]); },
            _ => {}
        }
        self.tell_page();
    }
    pub unsafe fn set_clock(&mut self, to: Option<Clock>) { self.owl.stop_party(); self.owl.hold = false; self.set.keep_year(to.is_some()); self.holiday.pretend = to.map(|c| (c, Instant::now())); }

    /// The update that does not exist fails the first time, and the second time leaves everything as it was.
    pub fn pretend_to_install(&mut self) {
        self.dev.tries += 1; let host = self.host as isize;
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(2500)); unsafe { PostMessageW(host as HWND, super::WM_PRETENDED, 0, 0); } });
    }
    pub fn pretended(&mut self) {
        if !self.dev.update { return; }
        if self.dev.tries > 1 { self.hide_sign(); self.news = None; self.owl.mail = false; self.dev.update = false; self.owl.play(owl::Trick::Flap); return; }
        self.installing_failed();
    }

    // ---- a box to type a time into ----
    unsafe fn ask_for_the_time(&mut self) {
        if let Some(h) = self.dev.dialog { SetForegroundWindow(h); return; }
        let class = wide("OwlCursorClock"); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: self.inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: GetStockObject(WHITE_BRUSH), ..std::mem::zeroed() });
        let mut at = POINT { x: 0, y: 0 }; GetCursorPos(&mut at); let mon = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST); let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; GetMonitorInfoW(mon, &mut mi); let (mut d, mut same) = (96, 96); GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut d, &mut same); let px = |v: i32| (v * d as i32 + 48) / 96;
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU; let mut r = RECT { left: 0, top: 0, right: px(300), bottom: px(56) }; AdjustWindowRectExForDpi(&mut r, style, 0, 0, d); let (w, h, a) = (r.right - r.left, r.bottom - r.top, mi.rcWork);
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_CONTROLPARENT, class.as_ptr(), wide("What time is it?").as_ptr(), style, (a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2, w, h, null_mut(), null_mut(), self.inst, null()); if hwnd.is_null() { return; }
        let c = self.holiday.now(); let s = c.second as u32; let now = format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", c.year, c.month, c.day, s / 3600, s / 60 % 60, s % 60);
        let put = |class: &str, text: &str, style: u32, x: i32, w: i32, id: i32| { let h = CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | style, px(x), px(15), px(w), px(26), hwnd, id as isize as HMENU, self.inst, null()); SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 1); h };
        let edit = put("EDIT", &now, WS_BORDER | ES_AUTOHSCROLL as u32, 14, 190, 10); put("BUTTON", "Set it", BS_DEFPUSHBUTTON as u32, 214, 72, IDOK);
        self.dev.dialog = Some(hwnd); ShowWindow(hwnd, SW_SHOW); SetForegroundWindow(hwnd); SetFocus(edit);
    }
    /// Enter, Esc and Tab in that box.
    pub unsafe fn for_the_dialog(&self, m: &MSG) -> bool { self.dev.dialog.is_some_and(|h| IsDialogMessageW(h, m) != 0) }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app().filter(|a| a.dev.dialog == Some(h)) else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_COMMAND if (w & 0xFFFF) as i32 == IDOK => {
            let mut b = [0u16; 64]; let n = GetDlgItemTextW(h, 10, b.as_mut_ptr(), 64); let c = Clock::parse(&String::from_utf16_lossy(&b[..n as usize]));
            if c.is_none() { let e = GetDlgItem(h, 10); SetFocus(e); SendMessageW(e, 0xB1 /* EM_SETSEL */, 0, -1); return 0; } a.set_clock(c); SendMessageW(h, WM_CLOSE, 0, 0);
        }
        WM_COMMAND if (w & 0xFFFF) as i32 == IDCANCEL => { SendMessageW(h, WM_CLOSE, 0, 0); }
        WM_CLOSE => { a.dev.dialog = None; DestroyWindow(h); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

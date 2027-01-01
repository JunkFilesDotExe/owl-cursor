//! The Windows side: reads the pointer, moves a see-through window around, and owns the tray icon.
mod arrow;
mod card;
mod dev;
mod errand;
mod free;
mod holiday;
mod icon;
mod install;
mod lang;
mod layer;
mod mischief;
mod net;
mod page;
mod ring;
mod scout;
mod settings;
mod sign;
mod single;
mod updater;
mod window;
mod world;

use layer::Layer;
use owl::{draw::*, rig::SIZE as BODY_SIZE, CursorKind, Input, Owl, TRICKS};
use scout::Ask;
use settings::{Settings, SIZES, THEMES};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::DwmFlush, Gdi::*};
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Threading::*};
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, Input::*, Shell::*, WindowsAndMessaging::*};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

const WM_TRAY: u32 = WM_APP + 1;
const WM_FRAME: u32 = WM_APP + 4; // the screen has moved on while a menu has the message loop
const WM_PRETENDED: u32 = WM_APP + 6; // an update that does not exist has been put in, see dev.rs
const WM_HELLO: u32 = WM_APP + 2; // a second copy was started: open the settings
const HOST_CLASS: &str = "OwlCursorHost";
const ROOMY: f32 = 1.0e6;

mod id {
    pub const PAUSE: usize = 1; pub const YARN: usize = 2; pub const HIDE_ARROW: usize = 3; pub const AUTOSTART: usize = 4; pub const QUIT: usize = 5; pub const FAST: usize = 6; pub const SETTINGS: usize = 7; pub const CARD: usize = 8; pub const SMOOTH: usize = 9; pub const CHECK: usize = 10; pub const UPDATE: usize = 11; pub const HOLIDAYS: usize = 12; pub const CHECK_NOW: usize = 13; pub const INSTALL: usize = 14; pub const FREE: usize = 16; pub const CALL: usize = 17; pub const LOOSE: usize = 18; pub const BED: usize = 19; pub const MISCHIEF: usize = 30; pub const DEV: usize = 500;
    pub const THEME: usize = 100; pub const SIZE: usize = 200; pub const TRICK: usize = 300; pub const LANG: usize = 400;
}

/// What the raw mouse messages have told us since the last frame.
#[derive(Default)]
struct Heard { clicks: [u8; 3], wheel: f32, mouse: bool, /** How far, as the mouse counts it. */ moved: (f32, f32) }

struct Yarn { layer: Layer, x: f32, y: f32, vx: f32, vy: f32, rot: f32, placed: bool }
impl Yarn { fn new(inst: HINSTANCE) -> Option<Yarn> { Layer::new(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor yarn").as_ptr(), inst).map(|layer| Yarn { layer, x: 0., y: 0., vx: 0., vy: 0., rot: 0., placed: false }) } }

struct App {
    host: HWND, inst: HINSTANCE, set: Settings, paused: bool,
    owl: Owl, free: free::Free, ring: ring::Ring, layer: Layer, yarn: Option<Yarn>, asks: mpsc::Sender<Ask>, last_failed: Option<Instant>,
    heard: Heard, held: [bool; 3], last_raw_click: Instant,
    cursors: [(HCURSOR, CursorKind); 5], cursor_gone: Option<Instant>,
    dpi: f32, menu: bool,
    last: Instant, next_look: Instant,
    last_input: u32, maybe_key: bool, last_key: Instant,
    card: card::Card, meter: card::Meter, hidden_since: Option<Instant>,
    panel: Option<window::Panel>, page: Option<page::Page>, no_page: bool, /** Since when the introduction is due. */ welcome: Option<Instant>, install_failed: bool, dev: dev::Dev, keys_taken: [bool; 4],
    away: bool, taskbar_created: u32, in_tick: bool, last_pointer: (f32, f32), /** What pushed the ball last. */ last_push: (f32, f32),
    /// The frame that is on the screen: who drew it, when, and what it shows.
    drawn: Option<(bool, Instant, Look)>,
    news: Option<errand::News>, updates: mpsc::Sender<updater::Tell>, asked_where: Instant, /** What came of looking for an update by hand. */ asked: Option<updater::Answer>,
    holiday: holiday::Holiday, /** When the owl last got out of the lights. */ tangled_at: Option<Instant>, born: Instant,
}

// Window procedures have no other way to reach the state. Everything runs on one thread.
static mut APP: *mut App = null_mut();
fn app() -> Option<&'static mut App> { unsafe { APP.as_mut() } }

pub fn main() {
    if arrow::run_as_guard() { return; }
    if page::asked_for() { page::main(); return; }
    if install::asked_to_leave() { install::remove(); return; }
    let updated = updater::wait_for_the_old_one();
    unsafe {
        let host_class = wide(HOST_CLASS);
        let replaced = match single::start(updated) {
            single::Start::Another(other) => { if !other.is_null() { AllowSetForegroundWindow(ASFW_ANY); PostMessageW(other, WM_HELLO, 0, 0); } return; }
            single::Start::Replaced => true, single::Start::Alone => false,
        };
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); // also in the manifest
        DisableProcessWindowsGhosting(); // never swap the owl for a black stand-in, whatever happens
        arrow::install_crash_handlers();
        let set = Settings::load();
        if set.hide_arrow { arrow::restore(); } // in case the last run ended badly

        let inst = GetModuleHandleW(null());
        let (layer_class, card_class) = (wide("OwlCursorLayer"), wide(card::CLASS));
        for (name, f) in [(&card_class, layer_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (&host_class, host_proc), (&layer_class, layer_proc)] {
            let wc = WNDCLASSW { lpfnWndProc: Some(f), hInstance: inst, lpszClassName: name.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
            RegisterClassW(&wc);
        }
        window::register(inst); sign::register(inst);
        let title = wide("Owl Cursor");
        let host = CreateWindowExW(WS_EX_TOOLWINDOW, host_class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null_mut());
        let Some(layer) = Layer::new(layer_class.as_ptr(), title.as_ptr(), inst) else { return };
        if host.is_null() { return; }
        let cur = |n| LoadCursorW(null_mut(), n);
        let now = Instant::now();
        let (asks, inbox) = mpsc::channel();
        let host_id = host as isize;
        std::thread::spawn(move || scout::run(host_id, inbox));
        let (updates, orders) = mpsc::channel(); let (wanted, checked, found, shown) = (set.check_updates, set.update_checked, set.update_found, set.update_shown);
        std::thread::spawn(move || updater::run(host_id, orders, wanted, checked));
        let mut boxed = Box::new(App {
            host, inst, set, paused: false, owl: Owl::new(std::process::id() ^ 0x5bd1e995), free: Default::default(), ring: Default::default(), layer, yarn: None, asks, last_failed: None,
            heard: Default::default(), held: [false; 3], last_raw_click: now,
            cursors: [(cur(IDC_ARROW), CursorKind::Arrow), (cur(IDC_HAND), CursorKind::Hand), (cur(IDC_IBEAM), CursorKind::Text), (cur(IDC_WAIT), CursorKind::Busy), (cur(IDC_APPSTARTING), CursorKind::Busy)],
            cursor_gone: None, dpi: 0.0, menu: false, last: now, next_look: now, last_input: 0, maybe_key: false, last_key: now, card: card::Card::new(), meter: card::Meter::new(), hidden_since: None, panel: None, page: None, no_page: false, welcome: None, install_failed: false, dev: Default::default(), keys_taken: [false; 4], away: false,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), in_tick: false, last_pointer: (0., 0.), last_push: (0., 0.), drawn: None, news: None, updates, asked_where: now, asked: None, holiday: holiday::Holiday::new(), tangled_at: None, born: now,
        });
        APP = &mut *boxed;
        let a = &mut *APP;

        // Buttons and wheel, wherever the pointer is, without sitting in the path of the user's input.
        let dev = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: host };
        RegisterRawInputDevices(&dev, 1, size_of::<RAWINPUTDEVICE>() as u32);

        a.tray(NIM_ADD, None);
        // Whoever has it installed has made that choice. Everybody else is asked once, and shown once where it lives.
        if !a.set.settled && install::is_this_it() { a.set.settled = true; }
        a.welcome = (!a.set.shown_home).then(Instant::now); std::thread::spawn(install::freshen);
        a.apply_toys();
        a.set_keys();
        // An update that an earlier run found.
        if let Some(v) = found { if wanted && updater::possible() && v > owl::update::Version::current() { a.new_version(v, shown == Some(v)); } }
        if updated || replaced { a.owl.play(owl::Trick::Flap); }

        // Frames are paced by the screen's refresh, but waiting for it happens on a thread of its own. This thread
        // always waits for input and for the next frame together, which is what Windows expects of a healthy program.
        let next_frame = CreateEventW(null(), 0, 0, null());
        let frame_id = next_frame as isize;
        let pacer = std::thread::spawn(move || { let mut quick = 0; loop {
            while !ANIMATING.load(Relaxed) { std::thread::park(); }
            let t = Instant::now();
            DwmFlush();
            // One short wait is only a late start. Several in a row mean that nothing is being waited for.
            quick = if t.elapsed() < Duration::from_millis(1) { quick + 1 } else { 0 };
            if quick > 2 { std::thread::sleep(Duration::from_millis(7)); }
            // One message at a time, or they would pile up in front of the menu's own.
            if BORROWED.load(Relaxed) && !ASKED.swap(true, Relaxed) { PostMessageW(host_id as HWND, WM_FRAME, 0, 0); }
            SetEvent(frame_id as HANDLE);
        } });
        let _ = PACER.set(pacer.thread().clone());

        let mut msg: MSG = std::mem::zeroed();
        'run: loop {
            let a = &mut *APP;
            // A free owl that sits there has nothing to be quick for.
            let free = a.free.roam.is_some(); let idle = if a.away || a.paused { 250 } else if a.set.smooth { 0 } else if !a.litter_still() { 0 } else if a.owl.asleep() { if free { 100 } else { 60 } } else if a.owl.calm() && a.yarn_still() && (free || !a.set.fast) { if free { 50 } else { 33 } } else { 0 };
            let moving = idle == 0;
            if moving != ANIMATING.swap(moving, Relaxed) && moving { pacer.thread().unpark(); }
            // A gaming mouse sends a thousand messages a second or more. Waking up for each costs more than drawing the
            // owl, so they wait for the next frame. Only an owl that is resting with its eyes open wakes for them.
            let news = if moving || free || a.away || a.paused { QS_ALLINPUT & !QS_RAWINPUT } else { QS_ALLINPUT };
            // If the screen skips a refresh, or stops (locked, asleep), the time limit keeps things going.
            let woke = if moving { MsgWaitForMultipleObjectsEx(1, &next_frame, 25, news, MWMO_INPUTAVAILABLE) } else { MsgWaitForMultipleObjectsEx(0, null(), idle, news, MWMO_INPUTAVAILABLE) };
            a.raw_all();
            let mut n = 0;
            while n < 500 && PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT { break 'run; }
                if app().and_then(|a| a.panel.as_ref()).is_some_and(|p| IsDialogMessageW(p.hwnd, &msg) != 0) { n += 1; continue; } // Tab, Esc
                if app().is_some_and(|a| a.for_the_dialog(&msg)) { n += 1; continue; }
                TranslateMessage(&msg); DispatchMessageW(&msg); n += 1;
            }
            // While moving, only the screen's beat (or its absence) draws; a fast mouse sends far more messages than that.
            if !moving || woke != WAIT_OBJECT_0 + 1 || a.last.elapsed() > Duration::from_millis(30) { tick(); }
        }
        let a = &mut *APP;
        let (done, finished) = mpsc::channel();
        let _ = a.asks.send(Ask::Quit(done));
        let _ = finished.recv_timeout(Duration::from_secs(3));
        arrow::restore_if_hidden();
        APP = null_mut();
        drop(boxed);
    }
}
static ANIMATING: AtomicBool = AtomicBool::new(false);
static PACER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
static BORROWED: AtomicBool = AtomicBool::new(false); static ASKED: AtomicBool = AtomicBool::new(false);
/// An open menu, or a window being dragged, takes over the message loop. The screen's refresh goes on pacing the owl
/// through messages then, with a slow timer in case the screen stops.
unsafe fn lend_loop(host: HWND, on: bool) {
    BORROWED.store(on, Relaxed);
    if on { ASKED.store(false, Relaxed); ANIMATING.store(true, Relaxed); if let Some(p) = PACER.get() { p.unpark(); } SetTimer(host, 1, 30, None); } else { KillTimer(host, 1); }
}

fn tick() {
    let Some(a) = app() else { return };
    if a.in_tick { return; }
    a.in_tick = true; unsafe { a.frame() }; a.in_tick = false;
}

unsafe extern "system" fn layer_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Not passing WM_WINDOWPOSCHANGED on saves two more messages for every move.
    match m { WM_WINDOWPOSCHANGED => 0, WM_NCHITTEST if app().is_some_and(|a| a.free.under_hand || a.free.pranks.shielded.is_some()) => HTCLIENT as LRESULT, WM_NCHITTEST => HTTRANSPARENT as LRESULT, WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONUP | WM_RBUTTONUP if app().is_some_and(|a| a.free.pranks.shielded.is_some()) => 0, WM_SETCURSOR if app().is_some_and(|a| a.free.pranks.shielded.is_some()) => { SetCursor(LoadCursorW(null_mut(), IDC_ARROW)); 1 }
        WM_LBUTTONUP => { if let Some(a) = app() { a.poked(); } 0 } WM_RBUTTONUP => { if let Some(a) = app() { a.open_menu(); } 0 } WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_HAND)); 1 } _ => DefWindowProcW(h, m, w, l) }
}
unsafe extern "system" fn host_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_INPUT => { a.raw(l as HRAWINPUT); return DefWindowProcW(h, m, w, l); }
        WM_FRAME => { ASKED.store(false, Relaxed); tick(); }
        WM_TIMER if w == 2 => a.tell_page(), page::WM_PAGE => a.page_said(),
        WM_TIMER => if a.last.elapsed() > Duration::from_millis(25) { tick(); },
        WM_TRAY => if matches!(l as u32, WM_RBUTTONUP | WM_LBUTTONUP | WM_CONTEXTMENU) { a.open_menu(); },
        WM_HELLO => { a.paused = false; a.owl.play(owl::Trick::Hoot); a.open_panel(); }
        updater::WM_NEWS => a.hear_news(), WM_PRETENDED => a.pretended(),
        WM_DISPLAYCHANGE => a.replant(),
        WM_HOTKEY => a.key_pressed(w), WM_COMMAND if dev::on() => a.chosen(w & 0xFFFF),
        WM_ENDSESSION => if w != 0 { arrow::restore_if_hidden(); },
        WM_CLOSE => { EndMenu(); PostQuitMessage(0); } // an open menu would hold on to the program
        m if m == a.taskbar_created => a.tray(NIM_ADD, None), // Explorer restarted
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

impl App {
    unsafe fn raw(&mut self, h: HRAWINPUT) {
        let mut r: RAWINPUT = std::mem::zeroed();
        let mut n = size_of::<RAWINPUT>() as u32;
        let got = GetRawInputData(h, RID_INPUT, (&raw mut r).cast(), &mut n, size_of::<RAWINPUTHEADER>() as u32);
        if got != u32::MAX && got != 0 { self.hear(&r); }
    }
    /// All the mouse messages that are waiting, in one go.
    unsafe fn raw_all(&mut self) {
        let mut room = [0u64; 1024];
        loop {
            let mut n = size_of_val(&room) as u32; let got = GetRawInputBuffer(room.as_mut_ptr().cast(), &mut n, size_of::<RAWINPUTHEADER>() as u32);
            if got == u32::MAX || got == 0 { return; }
            let mut p = room.as_ptr().cast::<RAWINPUT>();
            for _ in 0..got { self.hear(&*p); p = p.byte_add(((*p).header.dwSize as usize + 7) & !7); }
        }
    }
    unsafe fn hear(&mut self, r: &RAWINPUT) {
        if r.header.dwType != RIM_TYPEMOUSE { return; }
        self.heard.mouse = true;
        if r.data.mouse.usFlags & MOUSE_MOVE_ABSOLUTE == 0 { self.heard.moved.0 += r.data.mouse.lLastX as f32; self.heard.moved.1 += r.data.mouse.lLastY as f32; }
        let b = r.data.mouse.Anonymous.Anonymous;
        let f = b.usButtonFlags as u32;
        if f == 0 { return; }
        let swap = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        for (bit, ix) in [(RI_MOUSE_LEFT_BUTTON_DOWN, swap as usize), (RI_MOUSE_RIGHT_BUTTON_DOWN, 1 - swap as usize), (RI_MOUSE_MIDDLE_BUTTON_DOWN, 2)] {
            if f & bit != 0 { self.heard.clicks[ix] = self.heard.clicks[ix].saturating_add(1); self.last_raw_click = Instant::now(); }
        }
        if f & RI_MOUSE_WHEEL != 0 { self.heard.wheel += b.usButtonData as i16 as f32 / 120.0; }
    }

    unsafe fn frame(&mut self) {
        let now = Instant::now();
        let dt = now - self.last;
        // On very fast screens every other refresh is plenty, unless asked for all of them.
        if dt < Duration::from_micros(if self.set.fast { 1500 } else { 5000 }) { return; }
        self.last = now;

        // --- pointer ---
        let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..std::mem::zeroed() };
        let mut pt = POINT { x: 0, y: 0 };
        let seen = GetCursorInfo(&mut ci) != 0 && GetCursorPos(&mut pt) != 0; // fails on the lock screen
        let visible = seen && ci.flags & CURSOR_SHOWING != 0;
        if visible { self.cursor_gone = None; } else if self.cursor_gone.is_none() { self.cursor_gone = Some(now); }
        if self.free.called && self.idle_for() > 25.0 { self.call(); } // left alone for a while, it goes its own way again
        let free = self.is_free(); if !free { self.end_roaming(); }
        let away = !seen || scout::FULL_SCREEN.load(Relaxed) || if free { !self.look_around() } else { self.cursor_gone.is_some_and(|t| now - t > Duration::from_millis(900)) };
        if self.paused || away {
            self.away = away; self.drawn = None; self.owl.stop_party(); self.end_mischief(); self.free.pranks.shield_down();
            self.layer.hide(); self.card.hide(); self.ring.hide(); self.interrupt_errand(false); if let Some(y) = &mut self.yarn { y.layer.hide(); }
            scout::HIDE_ARROW.store(false, Relaxed); self.heard = Default::default();
            // Out of sight for a while: give the graphics card back.
            if now - *self.hidden_since.get_or_insert(now) > Duration::from_secs(10) && self.card.window().is_some() { self.card.stop(); }
            return;
        }
        self.hidden_since = None; self.meter.frame();
        let (px, py) = (pt.x as f32, pt.y as f32);
        if self.away || self.dpi == 0.0 { self.away = false; self.holiday.fresh = true; if self.dpi == 0.0 || !free { self.owl.place(px, py); } self.last_pointer = (px, py); self.last_push = (self.owl.x, self.owl.y); }
        let at = if free { POINT { x: self.owl.x as i32, y: self.owl.y as i32 - 1 } } else { pt };

        // --- screen ---
        let mon = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(mon, &mut mi);
        let rc = mi.rcMonitor;
        let (mut dx, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let want = dx as f32 / 96.0;
        self.dpi = if self.dpi == 0.0 { want } else { self.dpi + (want - self.dpi) * (1.0 - (-dt.as_secs_f32() * 10.0).exp()) };
        if (self.dpi - want).abs() < 0.005 { self.dpi = want; }
        let k = self.set.scale * self.dpi;
        let open = |x, y| !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_null();
        let room_top = if open(pt.x, rc.top - 8) { ROOMY } else { (pt.y - rc.top) as f32 };
        let room_right = if open(rc.right + 8, pt.y) { ROOMY } else { (rc.right - pt.x) as f32 };

        let room_left = if open(rc.left - 8, pt.y) { ROOMY } else { (pt.x - rc.left) as f32 };
        let room_bottom = if open(pt.x, rc.bottom + 8) { ROOMY } else { (rc.bottom - pt.y) as f32 };

        // --- what is under the pointer; and keep our place on top ---
        if now >= self.next_look {
            self.next_look = now + Duration::from_millis(90);
            let was = self.menu;
            self.menu = scout::OVER_MENU.load(Relaxed);
            if self.menu != was || GetWindow(self.card.window().unwrap_or(self.layer.hwnd), GW_HWNDPREV) != null_mut() {
                let top = self.card.window().unwrap_or(self.layer.hwnd);
                if top == self.layer.hwnd { self.layer.raise(HWND_TOPMOST); } else { Layer::raise_window(top, HWND_TOPMOST); }
                if let Some(y) = &self.yarn { y.layer.raise(top); }
            }
        }

        // --- buttons ---
        let swap = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        let keys = if swap { [VK_RBUTTON, VK_LBUTTON, VK_MBUTTON] } else { [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON] };
        let mut heard = std::mem::take(&mut self.heard);
        for (ix, key) in keys.iter().enumerate() {
            let down = GetAsyncKeyState(*key as i32) < 0;
            // Clicks made by software or a touchpad may not show up as raw input.
            if down && !self.held[ix] && heard.clicks[ix] == 0 && now - self.last_raw_click > Duration::from_millis(150) { heard.clicks[ix] = 1; }
            self.held[ix] = down;
        }

        let keys = self.key_taps((px, py) != self.last_pointer || heard.mouse);
        if keys > 0 { scout::TYPING.store(true, Relaxed); } else if now - self.last_key > Duration::from_secs(2) { scout::TYPING.store(false, Relaxed); }

        scout::HIDE_ARROW.store(self.set.hide_arrow && !self.needs_arrow(), Relaxed);
        let hidden = arrow::hidden();
        let kind = self.cursors.iter().find(|c| c.0 == ci.hCursor).map_or(CursorKind::Other, |c| c.1);
        // With the arrow hidden the owl is the pointer, and cannot stand beside itself.
        // Anywhere but on it is still not on it.
        let zone = if self.set.hide_arrow || hidden { 0.0 } else { self.set.distance.max(if self.set.loose { 14 } else { 0 }) as f32 * self.dpi }; self.ring.frame(self.inst, (pt.x, pt.y), zone, self.dpi);
        let input = Input {
            x: px, y: py, unit: k, left: self.held[0], right: self.held[1], middle: self.held[2], clicks: heard.clicks, wheel: heard.wheel,
            cursor: kind, menu: self.menu, glued: hidden, room_top, room_right, room_left, room_bottom, zone, loose: self.set.loose, side: (self.set.side as f32).to_radians(),
            keys, caret: scout::caret(), hour: self.holiday.hour(), second: (self.holiday.now().second % 60.0) as f32, ..Default::default()
        };
        if self.news.as_ref().is_some_and(|n| matches!(n.stage, errand::Stage::Waiting(_))) && now - self.asked_where > Duration::from_secs(1) { self.asked_where = now; let _ = self.asks.send(Ask::Where); }
        self.introduce(); self.celebrate();
        let input = if free { self.roam(now, dt, input, (pt.x, pt.y), &heard) } else { input };
        let input = self.plan_errand(now, dt, input);
        let dt = dt.as_secs_f32();
        self.owl.update(dt, &input); self.move_sign(); if free { self.follow_pranks(dt, k); } self.lower_shield();
        let push = if free { (self.owl.x, self.owl.y - 6.0 * k) } else { (px, py) }; if !free { self.last_push = self.last_pointer; }
        self.move_yarn(dt, k, push);
        self.last_pointer = (px, py); self.last_push = push;

        // --- paint. ---
        let reach = self.owl.reach(); let (l, t) = ((reach.0 * k).ceil(), (reach.1 * k).ceil());
        let (w, h) = ((l * 2.0) as u32, (t + reach.2 * k).ceil() as u32);
        let (wx, wy) = ((self.owl.x - l).floor(), (self.owl.y - t).floor());
        let (ox, oy) = (self.owl.x - wx, self.owl.y - wy); // keeps sub-pixel motion smooth
        let size = self.owl.rig.x[BODY_SIZE]; let ks = k * size;
        let spot = (hidden && matches!(kind, CursorKind::Arrow | CursorKind::Hand | CursorKind::Busy)).then_some(((px - self.owl.x) / ks, -(py - self.owl.y) / ks, self.dpi));
        if !self.set.card && self.card.state != card::State::Off { self.card.stop(); }
        let on_card = self.set.card && self.card.ready(mon as isize, self.inst, (w, h));
        // A frame that would look just like the one on the screen is not worth drawing. Now and then draw it anyway.
        let look = Look { pose: *self.owl.pose(), at: (self.owl.x, self.owl.y), k: ks, theme: THEMES[self.set.theme].1, marker: spot, bits: !self.owl.bits.is_empty() };
        if self.drawn.as_ref().is_some_and(|(card, when, d)| *card == on_card && now - *when < Duration::from_millis(250) && d.same(&look)) { return; }
        self.drawn = Some((on_card, now, look));
        if on_card {
            list_owl(&mut self.card.list, (w, h), (ox, oy, ks), self.owl.pose(), THEMES[self.set.theme].1, &self.owl.bits, spot);
            if self.card.present(wx as i32, wy as i32, w, h, self.panel.is_some() || self.page.is_some()) { self.layer.hide(); return; }
            self.drawn = None;
        }
        if !self.layer.begin(w, h) { return; }
        let mut cv = Canvas { px: &mut self.layer.pix, ox, oy, k: ks, alpha: 1.0 };
        draw_owl(&mut cv, self.owl.pose(), THEMES[self.set.theme].1, &self.owl.bits);
        if let Some((x, y, d)) = spot { cv.marker(x, y, d); }
        if self.layer.present(wx as i32, wy as i32) { self.last_failed = None; }
        else if self.last_failed.is_none_or(|t| now - t > Duration::from_secs(1)) {
            // Windows refused the picture. Start again with a fresh window rather than leave a broken one up.
            self.last_failed = Some(now); self.drawn = None;
            if let Some(l) = Layer::new(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor").as_ptr(), self.inst) { self.layer = l; }
        }
    }

    /// Notice that somebody is typing, without being able to see what. Windows keeps one number, the time
    /// of the latest input of any kind. If it moved and the mouse did not, it was the keyboard.
    unsafe fn key_taps(&mut self, mouse: bool) -> u8 {
        let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        GetLastInputInfo(&mut li);
        let news = self.last_input != 0 && li.dwTime != self.last_input;
        self.last_input = li.dwTime;
        // The mouse message can arrive a frame after the time changes, so wait one frame before deciding.
        // Letting a key go counts as input too; skip what follows a press too closely to be the next one.
        let now = Instant::now();
        let key = self.maybe_key && !mouse && now - self.last_key > Duration::from_millis(75);
        if key { self.last_key = now; }
        self.maybe_key = news && !mouse && !self.held.contains(&true);
        key as u8
    }

    /// Seconds since anybody touched the mouse or the keyboard.
    unsafe fn idle_for(&self) -> f32 { windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(self.last_input) as f32 / 1000.0 }

    // --- the ball of yarn ---
    fn yarn_still(&self) -> bool { self.yarn.as_ref().is_none_or(|y| y.vx.hypot(y.vy) < 2.0) }
    fn apply_toys(&mut self) {
        if self.set.yarn && self.yarn.is_none() {
            self.yarn = Yarn::new(self.inst);
        } else if !self.set.yarn { self.yarn = None; }
    }
    unsafe fn move_yarn(&mut self, dt: f32, k: f32, p: (f32, f32)) {
        let Some(b) = &mut self.yarn else { return };
        // In the holidays it is a string of lights instead, and the owl can get tangled in that.
        let lights = self.set.holidays && self.holiday.now().festive(); let r = 13.0 * k;
        if self.owl.just_freed() { let s = if b.x < self.owl.x { -1.0 } else { 1.0 }; (b.x, b.y, b.vx, b.vy) = (self.owl.x + s * 40.0 * k, self.owl.y - 10.0 * k, s * 420.0 * self.dpi, -110.0 * self.dpi); self.tangled_at = Some(Instant::now()); }
        if self.owl.is_tangled() { b.layer.hide(); return; }
        let mon = MonitorFromPoint(POINT { x: b.x as i32, y: b.y as i32 }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(mon, &mut mi);
        let wa = mi.rcWork;
        let (x0, y0, x1, y1) = (wa.left as f32 + r, wa.top as f32 + r, wa.right as f32 - r, wa.bottom as f32 - r);
        if !b.placed { b.placed = true; b.x = (x0 + x1) * 0.5; b.y = y0 + (y1 - y0) * 0.62; b.vx = 260.0 * self.dpi; }
        // The owl may have hold of it, and roll it along.
        let led = self.free.pranks.ball; if let Some((x, y)) = led { b.rot -= ((x - b.x) + (y - b.y) * 0.3) / r; (b.x, b.y, b.vx, b.vy) = (x.clamp(x0, x1), y.clamp(y0, y1), 0.0, 0.0); }
        // Nudged by whatever the owl runs into it with. Check along the whole path so a fast flick can't jump past.
        let q = self.last_push; let (sx, sy) = (p.0 - q.0, p.1 - q.1);
        let len2 = sx * sx + sy * sy;
        let t = if len2 > 0.0 { (((b.x - q.0) * sx + (b.y - q.1) * sy) / len2).clamp(0.0, 1.0) } else { 1.0 };
        let (nx, ny) = (b.x - (q.0 + sx * t), b.y - (q.1 + sy * t));
        let d = nx.hypot(ny); let reach = r + 11.0 * k;
        if d < reach && lights && led.is_none() && b.vx.hypot(b.vy) < 60.0 * self.dpi && self.tangled_at.is_none_or(|t| t.elapsed() > Duration::from_secs(12)) && self.owl.tangle() { return; }
        if d < reach && led.is_none() {
            let (nx, ny) = if d > 0.5 { (nx / d, ny / d) } else { (0.0, -1.0) };
            let push = ((sx * nx + sy * ny) / dt.max(0.004)).clamp(0.0, 3500.0 * self.dpi) * 0.85 + 60.0 * self.dpi;
            let along = b.vx * nx + b.vy * ny;
            if push > along { b.vx += (push - along) * nx; b.vy += (push - along) * ny; }
            if let Some(r) = self.free.roam.as_mut().filter(|r| r.kick) { r.kick = false; (b.vx, b.vy) = (nx * 420.0 * self.dpi, ny * 420.0 * self.dpi); }
            b.x += nx * (reach - d); b.y += ny * (reach - d);
        }
        let drag = (-1.5 * dt).exp(); b.vx *= drag; b.vy *= drag;
        if b.vx.hypot(b.vy) < 4.0 { b.vx = 0.0; b.vy = 0.0; }
        b.x += b.vx * dt; b.y += b.vy * dt; b.rot -= b.vx * dt / r;
        if b.x < x0 { b.x = x0; b.vx = b.vx.abs() * 0.7; } else if b.x > x1 { b.x = x1; b.vx = -b.vx.abs() * 0.7; }
        if b.y < y0 { b.y = y0; b.vy = b.vy.abs() * 0.7; } else if b.y > y1 { b.y = y1; b.vy = -b.vy.abs() * 0.7; }
        let c = (r + 5.0 * k).ceil(); let side = (c * 2.0) as u32 + 1;
        if !b.layer.begin(side, side) { return; }
        let (wx, wy) = ((b.x - c).floor(), (b.y - c).floor());
        let mut cv = Canvas { px: &mut b.layer.pix, ox: b.x - wx, oy: b.y - wy, k, alpha: 1.0 };
        if lights { cv.lights(13.0, b.rot, (self.last - self.born).as_millis() as u32 / 590); } else { cv.yarn(13.0, b.rot); }
        b.layer.present(wx as i32, wy as i32);
    }

    // --- tray ---
    fn save(&self) { let _ = self.asks.send(Ask::Save(self.set.text())); }
    fn tray(&self, what: u32, say: Option<&'static str>) {
        let _ = self.asks.send(Ask::Tray { what, theme: self.set.theme, paused: self.paused, lang: self.set.lang, say });
    }
    unsafe fn open_menu(&mut self) {
        let add = |m: HMENU, on: bool, i: usize, s: &str| { AppendMenuW(m, MF_STRING | if on { MF_CHECKED } else { 0 }, i, wide(s).as_ptr()); };
        let sub = |m: HMENU, c: HMENU, s: &str| { AppendMenuW(m, MF_POPUP, c as usize, wide(s).as_ptr()); };
        let l = lang::resolve(self.set.lang); let w = l.words();
        let (m, colours, sizes, tricks, langs) = (CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu(), CreatePopupMenu());
        for (i, t) in w.themes.iter().enumerate() { add(colours, i == self.set.theme, id::THEME + i, t); }
        for (i, t) in w.sizes.iter().enumerate() { add(sizes, (SIZES[i].1 - self.set.scale).abs() < 0.01, id::SIZE + i, t); }
        for (i, t) in TRICKS.iter().enumerate() { add(tricks, false, id::TRICK + i, l.trick(t.1, t.0)); }
        for (i, t) in [w.automatic, "English", "Русский"].iter().enumerate() { add(langs, i == self.set.lang, id::LANG + i, t); }
        if let Some(n) = self.news.as_ref().filter(|n| n.stage != errand::Stage::Working && !n.home) { add(m, false, id::UPDATE, &(w.update_to)(&n.version.to_string(), n.failed)); AppendMenuW(m, MF_SEPARATOR, 0, null()); }
        if dev::on() { sub(m, self.dev_menu(), "Dev"); AppendMenuW(m, MF_SEPARATOR, 0, null()); }
        add(m, self.paused, id::PAUSE, w.pause);
        if self.set.free { add(m, false, id::CALL, if self.free.called { w.let_go } else { w.come_here }); add(m, false, id::BED, if self.free.in_bed { w.wake_up } else { w.to_bed }); }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        sub(m, colours, w.colour); sub(m, sizes, w.size); sub(m, tricks, w.trick);
        add(m, self.set.yarn, id::YARN, w.yarn);
        if self.set.free { let levels = CreatePopupMenu(); for (i, t) in w.levels.iter().enumerate() { add(levels, i == self.set.mischief, id::MISCHIEF + i, t); } sub(m, levels, w.mischief); }
        add(m, self.set.fast, id::FAST, w.fast);
        add(m, self.set.hide_arrow, id::HIDE_ARROW, w.hide_arrow);
        add(m, settings::autostart(), id::AUTOSTART, w.autostart);
        sub(m, langs, w.language);
        add(m, false, id::SETTINGS, w.settings);
        if !install::is_this_it() { add(m, false, id::INSTALL, w.install); }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        add(m, false, id::QUIT, w.quit);
        let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p);
        SetForegroundWindow(self.host);
        lend_loop(self.host, true);
        let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, self.host, null()) as usize;
        lend_loop(self.host, false);
        PostMessageW(self.host, WM_NULL, 0, 0);
        DestroyMenu(m);
        self.chosen(pick);
    }
    /// First the settings, with the choice between installing and just running. When they are closed, or that has been
    /// settled already, the owl shows where it lives.
    unsafe fn introduce(&mut self) {
        if self.welcome.is_none_or(|t| t.elapsed() < Duration::from_millis(1500)) || scout::WATCHING.load(Relaxed) || self.away { return; }
        self.welcome = None; if self.set.settled { self.show_home(); } else { self.open_panel(); }
    }
    unsafe fn settings_closed(&mut self) { if !self.set.shown_home { self.show_home(); } }
    unsafe fn install(&mut self) {
        let was = self.set.settled; self.set.settled = true; self.save();
        if install::install().is_some() { PostQuitMessage(0); } else { self.set.settled = was; self.install_failed = true; self.save(); }
    }
    unsafe fn chosen(&mut self, pick: usize) {
        match pick {
            0 => return,
            id::PAUSE => { self.paused = !self.paused; if !self.paused { self.away = true; } }
            id::YARN => { self.set.yarn = !self.set.yarn; self.apply_toys(); }
            id::FREE => { self.set.free = !self.set.free; self.free.called = false; self.set_keys(); } id::CALL => { self.call(); return; } id::BED => { self.to_bed(); return; }
            l if (id::MISCHIEF..id::MISCHIEF + 3).contains(&l) => { self.set.mischief = l - id::MISCHIEF; self.set_keys(); }
            id::HIDE_ARROW => self.set.hide_arrow = !self.set.hide_arrow, id::LOOSE => { self.set.loose = !self.set.loose; self.ring.show(); }
            id::AUTOSTART => settings::set_autostart(!settings::autostart()),
            id::FAST => self.set.fast = !self.set.fast, id::SMOOTH => self.set.smooth = !self.set.smooth,
            id::HOLIDAYS => self.set.holidays = !self.set.holidays,
            p if (id::DEV..id::DEV + 100).contains(&p) => { self.dev_chosen(p); return; }
            id::CARD => { self.set.card = !self.set.card; self.card.stop(); }
            id::SETTINGS => { self.open_panel(); return; }
            id::UPDATE => { self.install_update(); return; }
            id::INSTALL => { self.install(); return; }
            id::CHECK_NOW => { self.asked = Some(updater::Answer::Asking); let _ = self.updates.send(updater::Tell::Now); self.show_answer(); return; }
            id::CHECK => { self.set.check_updates = !self.set.check_updates; let _ = self.updates.send(updater::Tell::Check(self.set.check_updates)); if !self.set.check_updates && self.news.as_ref().is_some_and(|n| n.stage != errand::Stage::Working && !n.home) { self.news = None; self.owl.mail = false; self.set.update_found = None; } }
            id::QUIT => PostQuitMessage(0),
            t if (id::THEME..id::THEME + THEMES.len()).contains(&t) => self.set.theme = t - id::THEME,
            s if (id::SIZE..id::SIZE + SIZES.len()).contains(&s) => self.set.scale = SIZES[s - id::SIZE].1,
            l if (id::LANG..id::LANG + lang::CHOICES.len()).contains(&l) => self.set.lang = l - id::LANG,
            t if (id::TRICK..id::TRICK + TRICKS.len()).contains(&t) => self.owl.play(TRICKS[t - id::TRICK].1),
            _ => {}
        }
        self.save();
        self.tray(NIM_MODIFY, None);
        self.show_panel(); self.tell_page();
    }
}

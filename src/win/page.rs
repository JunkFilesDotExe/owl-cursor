//! The settings as a web page. It runs in a process of its own that is started when the settings open and ends when they
//! close, so that the owl itself never carries a web view around. The two talk through the new process's input and
//! output, one line at a time: the owl says what the settings are, and the page says what was clicked.
use super::{lang, settings::*, updater::Answer, App};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::sync::{mpsc::Sender, Mutex};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const ARG: &str = "--settings";
/// Something came from the page.
pub const WM_PAGE: u32 = WM_APP + 5;
static SAID: Mutex<Vec<(u32, Said)>> = Mutex::new(Vec::new());
enum Said { Line(String), Gone }

/// The owl's end of it.
pub struct Page { pid: u32, to: Sender<String>, told: String }

impl App {
    /// True if a page is open or on its way.
    pub unsafe fn open_page(&mut self) -> bool {
        if let Some(p) = &self.page { AllowSetForegroundWindow(p.pid); let _ = p.to.send("front".into()); return true; }
        if self.no_page || self.set.plain { return false; }
        let Some(mut c) = std::env::current_exe().ok().and_then(|exe| std::process::Command::new(exe).arg(ARG).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).creation_flags(0x0800_0000 /* no console */).spawn().ok()) else { return false };
        let (pid, host) = (c.id(), self.host as isize); let (Some(mut to), Some(from)) = (c.stdin.take(), c.stdout.take()) else { return false };
        let (tell, lines) = std::sync::mpsc::channel::<String>();
        // On threads, because the other side may be slow, and the owl must not wait.
        std::thread::spawn(move || { for l in lines { if writeln!(to, "{l}").and_then(|_| to.flush()).is_err() { break; } } });
        std::thread::spawn(move || {
            let say = |s: Said| { SAID.lock().unwrap_or_else(|e| e.into_inner()).push((pid, s)); PostMessageW(host as HWND, WM_PAGE, 0, 0); };
            for l in BufReader::new(from).lines() { match l { Ok(l) if l.len() < 200 => say(Said::Line(l)), Ok(_) => {} Err(_) => break } }
            let _ = c.wait(); say(Said::Gone);
        });
        AllowSetForegroundWindow(pid); self.page = Some(Page { pid, to: tell, told: String::new() }); self.meter = super::card::Meter::new(); SetTimer(self.host, 2, 200, None); self.tell_page(); true
    }
    pub unsafe fn page_said(&mut self) {
        for (pid, s) in std::mem::take(&mut *SAID.lock().unwrap_or_else(|e| e.into_inner())) {
            if self.page.as_ref().is_none_or(|p| p.pid != pid) { continue; }
            match s {
                Said::Line(l) if l == "no web view" => { self.page = None; KillTimer(self.host, 2); self.no_page = true; self.set.settled = true; self.open_panel(); }
                // Its end can only be seen once the web view has cleared up behind itself, which takes a while.
                Said::Line(l) if l == "closed" => self.close_page(),
                Said::Line(l) => self.page_changed(&l),
                Said::Gone => self.close_page(),
            }
        }
    }
    unsafe fn close_page(&mut self) { self.page = None; KillTimer(self.host, 2); self.set_keys(); if self.asked != Some(Answer::Asking) { self.asked = None; } self.save(); self.settings_closed(); }

    /// One word and its numbers. Anything else is ignored: the page has no other say.
    unsafe fn page_changed(&mut self, l: &str) {
        use super::id; let mut w = l.split(' '); let what = w.next().unwrap_or(""); let n: Vec<usize> = w.map_while(|n| n.parse().ok()).collect(); let first = n.first().copied().unwrap_or(0);
        let s = &self.set; let on = first != 0;
        for (name, is, pick) in [("yarn", s.yarn, id::YARN), ("free", s.free, id::FREE), ("loose", s.loose, id::LOOSE), ("hide", s.hide_arrow, id::HIDE_ARROW), ("holidays", s.holidays, id::HOLIDAYS), ("auto", autostart(), id::AUTOSTART), ("check", s.check_updates, id::CHECK), ("fast", s.fast, id::FAST), ("smooth", s.smooth, id::SMOOTH), ("card", s.card, id::CARD)] {
            if name == what { if is != on { self.chosen(pick); } return; }
        }
        match what {
            "colour" if first < THEMES.len() => self.chosen(id::THEME + first), "language" if first < lang::CHOICES.len() => self.chosen(id::LANG + first),
            "distance" if first <= FARTHEST as usize => { self.set.distance = first as u16; self.ring.show(); } "side" if first < 360 => { self.set.side = first as u16; self.ring.show(); }
            "size" if (40..=200).contains(&first) => self.set.scale = first as f32 / 100.0, "save" => self.save(),
            // While the keys go into a box they are not meant yet.
            "listen" => if first != 0 { self.drop_keys(); } else { self.set_keys(); },
            "key" => if let [i, k] = n[..] { if i < self.set.keys.len() && k <= 0xFFFF && (k == 0 || k & 0xFF != 0) { self.set.keys[i] = k as u16; self.set_keys(); self.save(); } },
            // It has just been loaded and knows nothing yet.
            "ready" => if let Some(p) = &mut self.page { p.told.clear(); },
            "just-run" => { self.set.settled = true; self.save(); }
            "install" => self.install(),
            "check-now" => if self.asked != Some(Answer::Asking) { self.chosen(id::CHECK_NOW) },
            _ => return,
        }
        self.tell_page();
    }
    /// Say how things are, if that is news.
    pub unsafe fn tell_page(&mut self) {
        if self.page.is_none() { return; } let _ = self.meter.look();
        let l = lang::resolve(self.set.lang); let w = l.words(); let now = self.holiday.now(); let s = &self.set;
        let answer = match self.asked { None => String::new(), Some(Answer::Asking) => w.answers[0].into(), Some(Answer::Newest) => w.answers[1].into(), Some(Answer::Silence) => w.answers[2].into(), Some(Answer::Newer(v)) => (w.is_here)(&v.to_string()) };
        let text = format!("{{\"version\":\"{}\",\"lang\":\"{}\",\"choice\":{},\"colour\":{},\"size\":{:.0},\"yarn\":{},\"free\":{},\"hide\":{},\"distance\":{},\"side\":{},\"loose\":{},\"holidays\":{},\"auto\":{},\"check\":{},\"fast\":{},\"smooth\":{},\"card\":{},\"keys\":[{},{},{}],\"taken\":{},\"answer\":{},\"asking\":{},\"cost\":{},\"hat\":{},\"festive\":{},\"hour\":{},\"install\":\"{}\"}}",
            env!("CARGO_PKG_VERSION"), if l == lang::Lang::Ru { "ru" } else { "en" }, s.lang, s.theme, s.scale * 100.0, s.yarn, s.free, s.hide_arrow, s.distance, s.side, s.loose, s.holidays, autostart(), s.check_updates, s.fast, s.smooth, s.card, s.keys[0], s.keys[1], s.keys[2], self.keys_taken.contains(&true), quoted(&answer), self.asked == Some(Answer::Asking), quoted(&self.cost_text()), self.owl.hat as u8, now.festive(), (now.second / 3600.0) as u32,
            if self.asks_again() { "ask" } else if super::install::is_this_it() { "done" } else if self.install_failed { "failed" } else if s.settled { "offer" } else { "ask" });
        let p = self.page.as_mut().unwrap(); if p.told != text { let _ = p.to.send(text.clone()); p.told = text; }
    }
}
impl App {
    /// The introduction, played once more in a build that is only for trying it out.
    #[cfg(feature = "try-out")] fn asks_again(&self) -> bool { self.again && !self.set.settled }
    #[cfg(not(feature = "try-out"))] fn asks_again(&self) -> bool { false }
}
/// As JSON has it. The name of a graphics card can hold anything.
fn quoted(s: &str) -> String { let mut o = String::from("\""); for c in s.chars() { match c { '"' | '\\' => { o.push('\\'); o.push(c); } c if (c as u32) < 0x20 => o.push(' '), c => o.push(c) } } o.push('"'); o }

// ---- the page's end, in its own process ----

pub fn asked_for() -> bool { std::env::args().nth(1).as_deref() == Some(ARG) }

#[cfg(not(feature = "page"))]
pub fn main() { println!("no web view"); }

#[cfg(feature = "page")]
pub use web::main;
#[cfg(feature = "page")]
mod web {
    use super::{super::wide, *};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
    use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Registry::*};
    use windows_sys::Win32::UI::HiDpi::*;
    use wry::{http::Response, raw_window_handle::*, *};

    const FILES: [(&str, &str, &[u8]); 5] = [
        ("/", "text/html; charset=utf-8", include_bytes!("../../page/index.html")), ("/page.css", "text/css; charset=utf-8", include_bytes!("../../page/page.css")), ("/words.js", "text/javascript; charset=utf-8", include_bytes!("../../page/words.js")),
        ("/page.js", "text/javascript; charset=utf-8", include_bytes!("../../page/page.js")), ("/owl.wasm", "application/wasm", include_bytes!(concat!(env!("OUT_DIR"), "/owl.wasm"))),
    ];
    const HOME: &str = "http://owl.localhost/"; // never leaves this process
    /// The page may use what came with it and nothing else.
    const RULES: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'";
    const WIDE: i32 = 880; const TALL: i32 = 620;
    const WM_TOLD: u32 = WM_APP + 1; const WM_READY: u32 = WM_APP + 2;
    static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static mut VIEW: *mut WebView = null_mut();
    static mut WORN: usize = usize::MAX; // the colour of the window's icons
    /// The owl's colour, from what the page is told.
    fn colour(told: &str) -> Option<usize> { let t = told.split_once("\"colour\":")?.1; t[..t.find(|c: char| !c.is_ascii_digit())?].parse().ok().filter(|c| *c < THEMES.len()) }

    struct Frame(isize);
    impl HasWindowHandle for Frame { fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> { let h = Win32WindowHandle::new(std::num::NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?); Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(h)) }) } }

    fn dark() -> bool { let (mut v, mut n) = (1u32, 4u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(), wide("AppsUseLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut v).cast(), &mut n); } v == 0 }
    unsafe fn dress(h: HWND) { let on = dark() as i32; DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const on).cast(), 4); }

    /// Windows lets a program take the front only if somebody has just clicked something of it, and after an update nobody
    /// has. Being the topmost window for a moment puts it above the others all the same, without taking the keyboard.
    unsafe fn to_the_front(h: HWND) {
        if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h { return; }
        for z in [HWND_TOPMOST, HWND_NOTOPMOST] { SetWindowPos(h, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_TOLD => for t in std::mem::take(&mut *TOLD.lock().unwrap_or_else(|e| e.into_inner())) {
                if t == "front" { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } to_the_front(h); }
                else { if let Some(c) = colour(&t) { if WORN != c { WORN = c; super::super::icon::wear(h, c); } } if let Some(v) = VIEW.as_ref() { let _ = v.evaluate_script(&format!("window.owl({t})")); } }
            },
            // Only now, so that nobody sees it empty.
            WM_READY | WM_TIMER => if KillTimer(h, 1) != 0 || IsWindowVisible(h) == 0 { ShowWindow(h, SW_SHOW); to_the_front(h); if let Some(v) = VIEW.as_ref() { let _ = v.focus(); } },
            // Minimised: nothing to draw for. wry keeps the page at its size.
            WM_SIZE => { if let Some(v) = VIEW.as_ref() { let _ = v.evaluate_script(if w == SIZE_MINIMIZED as usize { "window.rest(true)" } else { "window.rest(false)" }); } return DefWindowProcW(h, m, w, l); }
            WM_SETTINGCHANGE => dress(h),
            WM_SETFOCUS => if let Some(v) = VIEW.as_ref() { let _ = v.focus(); },
            WM_DPICHANGED => { let r = &*(l as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); if WORN < THEMES.len() { super::super::icon::wear(h, WORN); } }
            WM_DESTROY => { super::super::icon::take_off(h); let mut o = std::io::stdout(); let _ = writeln!(o, "closed").and_then(|_| o.flush()); PostQuitMessage(0); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }

    pub fn main() {
        if webview_version().is_err() { println!("no web view"); return; }
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let (inst, class) = (GetModuleHandleW(null()), wide("OwlCursorPage"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), hbrBackground: CreateSolidBrush(if dark() { 0x1f1517 } else { 0xf6f0f1 }), ..std::mem::zeroed() });
            let mut at = POINT { x: 0, y: 0 }; GetCursorPos(&mut at); let mon = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST); let (mut dpi, mut same) = (96, 96); GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; GetMonitorInfoW(mon, &mut mi); let a = mi.rcWork;
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN; let px = |v: i32| (v * dpi as i32 + 48) / 96;
            let mut r = RECT { left: 0, top: 0, right: px(WIDE), bottom: px(TALL) }; AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi); let (w, h) = ((r.right - r.left).min(a.right - a.left), (r.bottom - r.top).min(a.bottom - a.top));
            let hwnd = CreateWindowExW(0, class.as_ptr(), wide("Owl Cursor").as_ptr(), style, (a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2, w, h, null_mut(), null_mut(), inst, null());
            if hwnd.is_null() { println!("no web view"); return; } dress(hwnd); super::super::icon::name(hwnd); let id = hwnd as isize;
            // Its own folder, or it would make one beside the program.
            let mut context = WebContext::new(std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("OwlCursor").join("WebView")));
            let view = WebViewBuilder::new_with_web_context(&mut context)
                .with_custom_protocol("owl".into(), |_, q| {
                    let f = FILES.iter().find(|f| f.0 == q.uri().path()); let r = Response::builder().header("Content-Security-Policy", RULES).header("X-Content-Type-Options", "nosniff");
                    match f { Some((_, kind, body)) => r.header("Content-Type", *kind).body((*body).into()), None => r.status(404).body((&[][..]).into()) }.unwrap()
                })
                .with_url("owl://localhost/")
                .with_navigation_handler(|to| to.starts_with(HOME) || to.starts_with("owl://localhost/")).with_new_window_req_handler(|_, _| NewWindowResponse::Deny).with_download_started_handler(|_, _| false)
                .with_ipc_handler(move |q| { let l = q.body(); if l.len() < 200 && !l.contains(['\n', '\r']) { if l == "shown" { PostMessageW(id as HWND, WM_READY, 0, 0); } let mut o = std::io::stdout(); let _ = writeln!(o, "{l}").and_then(|_| o.flush()); } })
                .with_background_color(if dark() { (0x17, 0x15, 0x1f, 255) } else { (0xf1, 0xf0, 0xf6, 255) })
                .with_devtools(false).with_hotkeys_zoom(false).with_browser_accelerator_keys(false).with_default_context_menus(false).with_general_autofill_enabled(false)
                // The first part is what wry would say by itself. The rest keeps the web view off the network: there is nothing there for it.
                .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --no-pings")
                .build(&Frame(id));
            let Ok(view) = view else { println!("no web view"); return };
            VIEW = Box::into_raw(Box::new(view)); SetTimer(hwnd, 1, 4000, None); // show it even if the page never says that it is ready
            // The owl's end is gone when the owl is: then this has no use either.
            std::thread::spawn(move || {
                for l in std::io::stdin().lines() { let Ok(l) = l else { break }; TOLD.lock().unwrap_or_else(|e| e.into_inner()).push(l); PostMessageW(id as HWND, WM_TOLD, 0, 0); }
                PostMessageW(id as HWND, WM_CLOSE, 0, 0);
            });
            let mut m: MSG = std::mem::zeroed(); while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
            drop(Box::from_raw(std::ptr::replace(&raw mut VIEW, null_mut())));
        }
    }
}

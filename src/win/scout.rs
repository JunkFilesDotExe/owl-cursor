//! Everything that has to ask other programs something, and so may have to wait for them.
//!
//! The owl's window lives on the main thread. If that thread ever stops answering for about five seconds,
//! Windows replaces the window with a stand-in that cannot be see-through: a black box. So the main thread
//! asks nobody anything. This thread does the asking and leaves the answers where the main thread can read them.
use super::{arrow, layer, lang, settings, sign, wide};
use owl::{draw::*, rig::*};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::*};

pub static OVER_MENU: AtomicBool = AtomicBool::new(false);
pub static FULL_SCREEN: AtomicBool = AtomicBool::new(false);
/// Any full-screen window, a video or a borderless game too. The owl stays, but this is no time to celebrate.
pub static WATCHING: AtomicBool = AtomicBool::new(false);
pub static MINUTES: AtomicU32 = AtomicU32::new(0); // local time since midnight
pub static TYPING: AtomicBool = AtomicBool::new(false); // set by the main thread: worth looking for the text cursor
static CARET: AtomicI64 = AtomicI64::new(i64::MIN);
pub static HIDE_ARROW: AtomicBool = AtomicBool::new(false); // set by the main thread

static WHERE: std::sync::Mutex<Option<sign::Whereabouts>> = std::sync::Mutex::new(None);
/// The answer to `Ask::Where`, once.
pub fn whereabouts() -> Option<sign::Whereabouts> { WHERE.lock().unwrap_or_else(|e| e.into_inner()).take() }
pub fn caret() -> Option<(f32, f32)> { let c = CARET.load(Relaxed); (c != i64::MIN).then_some(((c >> 32) as i32 as f32, c as i32 as f32)) }

pub enum Ask { Tray { what: u32, theme: usize, paused: bool, lang: usize, say: Option<&'static str> }, Where, Save(String), Quit(Sender<()>) }

pub fn run(host: isize, asks: Receiver<Ask>) {
    let host = host as HWND;
    let mut hider = arrow::Hider::default();
    let mut next_slow = Instant::now(); let mut next_look = Instant::now();
    loop {
        match asks.recv_timeout(Duration::from_millis(80)) {
            Ok(Ask::Tray { what, theme, paused, lang, say }) => unsafe { tray(host, what, theme, paused, lang, say) },
            Ok(Ask::Where) => { let w = unsafe { sign::look(host) }; *WHERE.lock().unwrap_or_else(|e| e.into_inner()) = Some(w); }
            Ok(Ask::Save(text)) => settings::write(&text),
            Ok(Ask::Quit(done)) => { hider.set(false); unsafe { tray(host, NIM_DELETE, 0, false, 0, None); } let _ = done.send(()); return; }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => { hider.set(false); return; }
        }
        hider.set(HIDE_ARROW.load(Relaxed));
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            OVER_MENU.store(GetCursorPos(&mut pt) != 0 && is_menu(WindowFromPoint(pt)), Relaxed);
            if TYPING.load(Relaxed) { CARET.store(text_caret().map_or(i64::MIN, |p| (p.x as i64) << 32 | p.y as u32 as i64), Relaxed); }
            if super::world::WANTED.load(Relaxed) && Instant::now() >= next_look { next_look = Instant::now() + Duration::from_millis(super::world::LASTS.load(Relaxed) as u64); super::world::look(); }
            if Instant::now() >= next_slow {
                next_slow = Instant::now() + Duration::from_secs(1);
                let mut t = std::mem::zeroed(); GetLocalTime(&mut t); MINUTES.store(t.wHour as u32 * 60 + t.wMinute as u32, Relaxed);
                let mut q = 0;
                let known = SHQueryUserNotificationState(&mut q) == 0; let full = known && (q == QUNS_RUNNING_D3D_FULL_SCREEN || q == QUNS_PRESENTATION_MODE);
                FULL_SCREEN.store(full, Relaxed); WATCHING.store(full || (known && q == QUNS_BUSY) || fills_the_screen(GetForegroundWindow()), Relaxed);
            }
        }
    }
}

/// Windows' own answer leaves some out, for example all of them in a new user's first hour. A maximised window does not
/// count, even where the taskbar hides itself: it still has a title bar.
unsafe fn fills_the_screen(h: HWND) -> bool {
    let mut b = [0u16; 32]; let n = GetClassNameW(h, b.as_mut_ptr(), 32) as usize; let class = String::from_utf16_lossy(&b[..n]);
    if h.is_null() || ["Progman", "WorkerW"].contains(&class.as_str()) || IsWindowVisible(h) == 0 || GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { return false; }
    let mut r = std::mem::zeroed::<RECT>(); let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; if GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) == 0 { return false; }
    let s = m.rcMonitor; r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom
}
unsafe fn icon(theme: usize) -> HICON {
    let s = GetSystemMetrics(SM_CXSMICON).max(16) as u32 * 2; // drawn large, Windows scales it down cleanly
    let Some(mut px) = Pixmap::new(s, s) else { return std::ptr::null_mut() };
    let mut pose = REST; pose[LID] = 0.0;
    let k = s as f32 / 74.0;
    draw_owl(&mut Canvas { px: &mut px, ox: s as f32 * 0.5, oy: s as f32 + 26.0 * k, k, alpha: 1.0 }, &pose, settings::THEMES[theme].1, &[]);
    let (color, bits) = layer::dib(s as i32, s as i32);
    if color.is_null() { return std::ptr::null_mut(); }
    layer::copy_bgra(&px, bits);
    let mask = CreateBitmap(s as i32, s as i32, 1, 1, null());
    let h = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
    DeleteObject(mask); DeleteObject(color);
    h
}
unsafe fn tray(host: HWND, what: u32, theme: usize, paused: bool, lang: usize, say: Option<&str>) {
    let mut n: NOTIFYICONDATAW = std::mem::zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = host; n.uID = 1;
    if what != NIM_DELETE {
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = super::WM_TRAY; n.hIcon = icon(theme);
        let put = |dst: &mut [u16], s: &str| for (d, c) in dst.iter_mut().zip(wide(s)) { *d = c; };
        let name = concat!("Owl Cursor ", env!("CARGO_PKG_VERSION"));
        put(&mut n.szTip, &if paused { format!("{name} ({})", lang::resolve(lang).words().paused) } else { name.into() });
        if let Some(s) = say { n.uFlags |= NIF_INFO; n.dwInfoFlags = NIIF_NONE; put(&mut n.szInfoTitle, "Owl Cursor"); put(&mut n.szInfo, s); }
    }
    Shell_NotifyIconW(what, &n);
    if !n.hIcon.is_null() { DestroyIcon(n.hIcon); }
}

unsafe fn is_menu(h: HWND) -> bool {
    if h.is_null() { return false; }
    [h, GetAncestor(h, GA_ROOT)].iter().any(|h| {
        let mut b = [0u16; 128];
        let n = GetClassNameW(*h, b.as_mut_ptr(), 128).max(0) as usize;
        let c = String::from_utf16_lossy(&b[..n]);
        c == "#32768" || c.contains("PopupWindowSiteBridge") || c.contains("Xaml_WindowedPopup")
    })
}
/// Where the text cursor is blinking. Classic apps such as Notepad say; browsers mostly do not.
unsafe fn text_caret() -> Option<POINT> {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..std::mem::zeroed() };
    if GetGUIThreadInfo(0, &mut g) == 0 || g.hwndCaret.is_null() { return None; }
    let mut p = POINT { x: g.rcCaret.left, y: g.rcCaret.bottom };
    (ClientToScreen(g.hwndCaret, &mut p) != 0).then_some(p)
}

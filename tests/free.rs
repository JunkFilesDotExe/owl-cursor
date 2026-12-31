//! The free owl on a real desktop, with windows that this test puts up. Other programs' windows are only looked at.
//! cargo test --release --features pretend-holidays --test free -- --nocapture --test-threads=1
#![cfg(all(windows, feature = "pretend-holidays"))]
use std::{path::PathBuf, process::{Child, Command}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static DESK: Mutex<()> = Mutex::new(());
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
/// Waits, and answers what Windows wants to know from the windows of this test.
fn nap(ms: u64) { let t = Instant::now(); loop { unsafe { let mut m: MSG = std::mem::zeroed(); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } } if t.elapsed() >= Duration::from_millis(ms) { return; } std::thread::sleep(Duration::from_millis(5)); } }
fn owl() -> HWND { unsafe { FindWindowW(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor").as_ptr()) } }
/// Where its feet are, about: the picture has a fixed margin around them.
fn feet() -> (i32, i32) { unsafe { let mut r: RECT = std::mem::zeroed(); GetWindowRect(owl(), &mut r); let (w, h) = (r.right - r.left, r.bottom - r.top); ((r.left + r.right) / 2, r.top + (h as f32 * SPOT.1) as i32 + if w > 0 { 0 } else { 9999 }) } }
const SPOT: (f32, f32) = (0.5, reach());
const fn reach() -> f32 { let r = owl::draw::REACH; r.1 / (r.1 + r.2) }
fn mouse(f: u32, d: i32) { unsafe { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: d as u32, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); } }
fn go(x: i32, y: i32) { unsafe { let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: (x * 65536 + 32768) / w, dy: (y * 65536 + 32768) / h, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); } }
fn until(what: &str, s: u64, mut f: impl FnMut() -> bool) { let t = Instant::now(); let mut n = 0; while !f() { assert!(t.elapsed().as_secs() < s, "waited in vain: {what}; the owl is at {:?}", feet()); n += 1; go(1000 + n % 2 * 2, 40); nap(40); } println!("{what}: after {:.1?}, at {:?}", t.elapsed(), feet()); }
/// It has come to rest.
fn still() -> bool { let a = feet(); nap(500); let b = feet(); (a.0 - b.0).abs() < 3 && (a.1 - b.1).abs() < 3 }
static CLICKS: Mutex<Vec<(isize, u32)>> = Mutex::new(vec![]);
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { if [WM_LBUTTONDOWN, WM_MOUSEWHEEL].contains(&m) { CLICKS.lock().unwrap().push((h as isize, m)); } DefWindowProcW(h, m, w, l) }
struct Win(HWND);
impl Drop for Win { fn drop(&mut self) { unsafe { DestroyWindow(self.0); } } }
fn window(name: &str, x: i32, y: i32, w: i32, h: i32) -> Win { unsafe {
    let class = wide("OwlTestWindow"); let inst = GetModuleHandleW(null()); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: GetStockObject(WHITE_BRUSH), ..std::mem::zeroed() });
    let h = CreateWindowExW(0, class.as_ptr(), wide(name).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, x, y, w, h, null_mut(), null_mut(), inst, null()); assert!(!h.is_null()); SetForegroundWindow(h); nap(300); Win(h) } }
fn shoot(name: &str) { unsafe {
    let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let b = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b as _); BitBlt(dc, 0, 0, w, h, scr, 0, 0, SRCCOPY | CAPTUREBLT); GdiFlush(); let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
    for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } DeleteDC(dc); DeleteObject(b as _); ReleaseDC(null_mut(), scr);
    let dir = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&dir).unwrap(); let png = p.encode_png().unwrap(); std::fs::write(dir.join(format!("13-{name}.png")), &png).unwrap();
    if std::env::var_os("OWL_PRINT").is_some_and(|v| !v.is_empty()) { for (i, x) in png.chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
} }
struct Home(Child, PathBuf);
impl Home { fn new(settings: &str, hurry: &str) -> Home {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } let dir = std::env::temp_dir().join(format!("owl free {}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap();
    std::fs::write(dir.join("OwlCursor/settings.txt"), format!("free_owl=yes\ngreeted=yes\nlanguage=en\nholidays=no\ncheck_for_updates=no\nplain_settings=yes\nsettled=yes\nshown_home=yes\n{settings}")).unwrap(); go(1000, 40);
    let c = Command::new(env!("CARGO_BIN_EXE_owl-cursor")).env("APPDATA", &dir).env("OWL_HURRY", hurry).env("OWL_CLOCK", "2026-07-01 12:00:00").spawn().unwrap(); let h = Home(c, dir); until("the owl", 15, || unsafe { IsWindowVisible(owl()) } != 0); h } }
impl Drop for Home { fn drop(&mut self) { unsafe { PostMessageW(FindWindowW(wide("OwlCursorHost").as_ptr(), null()), WM_CLOSE, 0, 0); } for _ in 0..40 { if self.0.try_wait().is_ok_and(|x| x.is_some()) { break; } std::thread::sleep(Duration::from_millis(50)); } let _ = self.0.kill(); let _ = self.0.wait(); let _ = std::fs::remove_dir_all(&self.1); } }
/// The upper edge of a window, as it looks.
fn top(w: &Win) -> i32 { let mut r: RECT = unsafe { std::mem::zeroed() }; unsafe { if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(w.0, 9, (&raw mut r).cast(), 16) != 0 { GetWindowRect(w.0, &mut r); } } r.top }

#[test]
fn sits_on_windows_and_leaves_when_they_move() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let w = window("One to sit on", 260, 260, 520, 330); let _h = Home::new("", "20");
    let on = |w: &Win| (feet().1 - top(w)).abs() <= 3; until("it sits on the window", 150, || on(&w) && still() && on(&w)); shoot("on-a-window");
    unsafe { SetWindowPos(w.0, null_mut(), 300, 330, 0, 0, SWP_NOSIZE | SWP_NOZORDER); } let was = feet(); nap(1800); let now = feet(); println!("the window moved: from {was:?} to {now:?}"); assert!((now.0 - was.0).abs() + (now.1 - was.1).abs() > 60); until("it sits somewhere again", 20, still);
    until("it is back on the window", 200, || on(&w) && still() && on(&w)); unsafe { ShowWindow(w.0, SW_MAXIMIZE); } nap(2500); until("it is out of the way", 20, still); shoot("maximised"); let (_, y) = feet(); let mut work: RECT = unsafe { std::mem::zeroed() }; unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0); } println!("under a maximised window: {:?}, the work area ends at {}", feet(), work.bottom); assert!(y >= work.bottom - 2);
}
#[test]
fn can_be_clicked_and_blocks_nothing_else() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let back = window("Behind", 120, 120, 800, 560); let _h = Home::new("", "1"); until("it sits", 40, still); let me = owl();
    let under = |x, y| unsafe { WindowFromPoint(POINT { x, y }) }; let (x, y) = feet(); println!("the owl is at {x},{y}"); go(x, y - 30); nap(500); assert!(under(x, y - 30) == me, "a click on it is not for it");
    for (dx, dy) in [(70, -30), (-70, -30), (0, -130)] { go(x + dx, y + dy); nap(400); assert!(under(x + dx, y + dy) != me, "it takes a click beside it, at {dx},{dy}"); }
    // A click plays with it, and the window behind hears nothing of it.
    go(x, y - 30); nap(500); CLICKS.lock().unwrap().clear(); mouse(MOUSEEVENTF_LEFTDOWN, 0); nap(60); mouse(MOUSEEVENTF_LEFTUP, 0); nap(350); shoot("clicked"); assert!(CLICKS.lock().unwrap().is_empty());
    // Whoever scrolls means what is behind it: it goes away.
    nap(3000); let (x, y) = feet(); go(x, y - 30); nap(500); for _ in 0..4 { mouse(MOUSEEVENTF_WHEEL, -120); nap(60); } nap(1500); let now = feet(); println!("scrolled on it: from {x},{y} to {now:?}"); assert!((now.0 - x).abs() + (now.1 - y).abs() > 60 && under(x, y - 30) != me); drop(back);
}
#[test]
fn costs_next_to_nothing_while_it_sits() {
    use std::os::windows::io::AsRawHandle; let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let _w = window("Quiet", 260, 260, 520, 330);
    for (what, settings) in [("free", ""), ("at the pointer", "free_owl=no\n")] {
        let h = Home::new(settings, "0.01"); let cycles = |c: &Child| { let mut n = 0; unsafe { windows_sys::Win32::System::WindowsProgramming::QueryProcessCycleTime(c.as_raw_handle() as HANDLE, &mut n); (n, core::arch::x86_64::_rdtsc()) } }; let share = |s: u64| { let a = cycles(&h.0); nap(s * 1000); let b = cycles(&h.0); (b.0 - a.0) as f64 / (b.1 - a.1) as f64 * 100.0 };
        nap(6000); let awake = share(8); nap(28000); let asleep = share(8); println!("COST {what}: {awake:.2}% of one core sitting awake, {asleep:.2}% asleep");
    }
}

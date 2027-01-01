//! The free owl on a real desktop, with windows that this test puts up. Other programs' windows are only looked at.
//! cargo test --release --features long-tests --test free -- --nocapture --test-threads=1
#![cfg(windows)]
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
/// As a hand moves it, from where it is.
fn nudge(dx: i32) { unsafe { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); } }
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
    let h = CreateWindowExW(0, class.as_ptr(), wide(name).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, x, y, w, h, null_mut(), null_mut(), inst, null()); assert!(!h.is_null()); SetForegroundWindow(h); nap(300);
    // Windows does not always let a program come to the front by itself. A click on its title does it.
    if GetForegroundWindow() != h { go(x + 120, y + 14); nap(60); mouse(MOUSEEVENTF_LEFTDOWN, 0); nap(40); mouse(MOUSEEVENTF_LEFTUP, 0); nap(200); go(1000, 40); println!("clicked {name} to the front: {}", GetForegroundWindow() == h); } Win(h) } }
fn shoot(name: &str) { unsafe {
    let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let b = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b as _); BitBlt(dc, 0, 0, w, h, scr, 0, 0, SRCCOPY | CAPTUREBLT); GdiFlush(); let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
    for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } DeleteDC(dc); DeleteObject(b as _); ReleaseDC(null_mut(), scr);
    let dir = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&dir).unwrap(); let png = p.encode_png().unwrap(); std::fs::write(dir.join(format!("13-{name}.png")), &png).unwrap();
    if std::env::var_os("OWL_PRINT").is_some_and(|v| !v.is_empty()) { for (i, x) in png.chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
} }
struct Home(Child, PathBuf);
impl Home { fn new(settings: &str, hurry: &str) -> Home { Home::bad(settings, hurry, "1") }
  /// `often`: how much sooner than usual it has its next idea.
  fn bad(settings: &str, hurry: &str, often: &str) -> Home {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } let dir = std::env::temp_dir().join(format!("owl free {}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap();
    std::fs::write(dir.join("OwlCursor/settings.txt"), format!("free_owl=yes\ngreeted=yes\nlanguage=en\nholidays=no\ncheck_for_updates=no\nplain_settings=yes\nsettled=yes\nshown_home=yes\n{settings}")).unwrap(); go(1000, 40);
    let c = Command::new(env!("CARGO_BIN_EXE_owl-cursor")).env("APPDATA", &dir).env("OWL_HURRY", hurry).env("OWL_MISCHIEF", often).env("OWL_DEV", "1").env("OWL_CLOCK", "2026-07-01 12:00:00").spawn().unwrap(); let h = Home(c, dir); until("the owl", 15, || unsafe { IsWindowVisible(owl()) } != 0); h } }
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

// ---- up to no good ----
fn pointer() -> (i32, i32) { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p); } (p.x, p.y) }
fn apart(a: (i32, i32), b: (i32, i32)) -> i32 { ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32) as i32 }
/// The dev menu's pranks, in its order.
fn prank(n: usize) { unsafe { PostMessageW(FindWindowW(wide("OwlCursorHost").as_ptr(), null()), WM_COMMAND, 540 + n, 0); } }
/// Waits without touching the mouse.
fn wait(what: &str, s: f32, mut f: impl FnMut() -> bool) -> f32 { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs_f32() < s, "waited in vain: {what}; the owl is at {:?}, the pointer at {:?}", feet(), pointer()); nap(10); } let t = t.elapsed().as_secs_f32(); println!("{what}: after {t:.2} s"); t }
fn notes() -> Vec<HWND> { unsafe extern "system" fn each(h: HWND, all: LPARAM) -> i32 { let mut b = [0u16; 32]; let n = GetClassNameW(h, b.as_mut_ptr(), 32); if String::from_utf16_lossy(&b[..n as usize]) == "OwlCursorNote" { (*(all as *mut Vec<HWND>)).push(h); } 1 } let mut v: Vec<HWND> = vec![]; unsafe { EnumWindows(Some(each), &raw mut v as LPARAM); } v }
fn litter() -> usize { unsafe extern "system" fn each(h: HWND, all: LPARAM) -> i32 { let mut b = [0u16; 64]; let n = GetWindowTextW(h, b.as_mut_ptr(), 64); if String::from_utf16_lossy(&b[..n as usize]) == "Owl Cursor litter" && IsWindowVisible(h) != 0 { *(all as *mut usize) += 1; } 1 } let mut n = 0usize; unsafe { EnumWindows(Some(each), &raw mut n as LPARAM); } n }

#[test]
fn takes_the_pointer_and_gives_it_back() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let back = window("Work", 60, 60, 900, 600); let _h = Home::bad("mischief=menace\n", "0.01", "0.01"); nap(1500);
    // Left alone with it, the owl brings it back after a while.
    let grab = || { go(500, 400); nap(1500); go(502, 400); nap(60); let from = pointer(); prank(2); let t = wait("it has the pointer, and is off", 14.0, || apart(pointer(), from) > 130); println!("  from {from:?}, {t:.1} s"); };
    grab(); shoot("stolen"); let far = (0..40).map(|_| { nap(20); apart(pointer(), feet()) }).max().unwrap(); println!("the pointer was at most {far} px from its feet"); assert!(far < 90);
    let rests = |ms| { let a = pointer(); nap(ms); apart(a, pointer()) < 2 }; wait("it lets go by itself", 12.0, || rests(400));
    // A click meanwhile is not for the window behind, and it is enough.
    nap(2500); CLICKS.lock().unwrap().clear(); grab(); mouse(MOUSEEVENTF_LEFTDOWN, 0); nap(60); mouse(MOUSEEVENTF_LEFTUP, 0); nap(150); assert!(rests(500), "a click does not get it back"); println!("clicks that came through: {:?}", CLICKS.lock().unwrap()); assert!(CLICKS.lock().unwrap().is_empty());
    // After that, clicks work as ever.
    nap(600); go(500, 300); nap(200); if apart(feet(), (500, 300)) > 120 { mouse(MOUSEEVENTF_LEFTDOWN, 0); nap(60); mouse(MOUSEEVENTF_LEFTUP, 0); nap(150); assert!(!CLICKS.lock().unwrap().is_empty(), "the shield stays"); }
    // Or shake it.
    nap(3000); grab(); let t = Instant::now(); let mut n = 0; while { n += 1; nudge(if n / 5 % 2 == 0 { 45 } else { -45 }); nap(12); t.elapsed().as_secs_f32() < 1.6 } {} assert!(rests(500), "it holds on, shaken or not"); drop(back);
}
#[test]
fn makes_a_mess_and_goes_to_bed() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let back = window("Work", 60, 60, 900, 600); let front = unsafe { GetForegroundWindow() }; let h = Home::bad("mischief=menace\n", "0.01", "0.01"); nap(1200); let fidget = |n: usize| go(1000 + (n % 2) as i32 * 2, 40);
    let mut n = 0; let mut done = |p: usize, what: &str, s: f32, f: &dyn Fn() -> bool| { prank(p); wait(what, s, || { n += 1; if n % 20 == 0 { fidget(n / 20); } f() }); };
    done(4, "a note", 20.0, &|| !notes().is_empty()); let note = notes()[0]; let at = || { let mut r: RECT = unsafe { std::mem::zeroed() }; unsafe { GetWindowRect(note, &mut r); } r }; wait("the note lies still", 20.0, || { let a = at(); nap(500); let b = at(); a.left == b.left && b.left >= 0 && b.right <= unsafe { GetSystemMetrics(SM_CXSCREEN) } && a.top == b.top });
    let now = unsafe { GetForegroundWindow() }; println!("in front: {front:?} before, {now:?} now, the note is {note:?}"); assert!(now != note, "it took the keyboard"); shoot("note"); nap(2500);
    done(3, "mud", 20.0, &|| litter() > 12); nap(4500); shoot("mud"); nap(5000); done(0, "feathers", 20.0, &|| litter() > 40); nap(3500); shoot("menace");
    // A click on what lies around goes through to the window.
    let hit = unsafe { WindowFromPoint(POINT { x: 420, y: 420 }) }; println!("under the mess: {}", hit == back.0); nap(3000); done(1, "yarn", 20.0, &|| litter() > 60); nap(2500); shoot("yarn");
    // Ctrl+Alt+B, and all of it is gone at once.
    let key = |v: u16, f| { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } nap(30); }; for v in [VK_CONTROL, VK_MENU, 0x42] { key(v, 0); } for v in [0x42, VK_MENU, VK_CONTROL] { key(v, KEYEVENTF_KEYUP); }
    wait("everything is gone", 1.0, || notes().is_empty() && litter() == 0); nap(3500); let (_, y) = feet(); let tall = unsafe { GetSystemMetrics(SM_CYSCREEN) }; println!("in bed at {:?} of {tall}", feet()); shoot("in-bed"); assert!(y > tall - 70, "not in bed"); assert!(still()); drop(h); drop(back);
}
#[test]
fn a_menace_finds_something_to_do() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let back = window("Work", 60, 60, 900, 600); let _h = Home::bad("mischief=menace\n", "1", "20"); let t = Instant::now(); let (mut mess, mut paper) = (0, 0); let mut n = 0;
    while t.elapsed().as_secs() < 60 { n += 1; if n % 10 == 0 { go(980 + n / 10 % 2 * 2, 300); } nap(50); mess = mess.max(litter()); paper = paper.max(notes().len()); } println!("in a minute: up to {mess} things lying around and {paper} notes"); assert!(mess > 10 || paper > 0); shoot("a-minute-later");
    // A film gets a clean screen, and keeps it.
    prank(4); wait("one more note", 40.0, || { n += 1; if n % 100 == 0 { go(980 + n / 100 % 2 * 2, 300); } if notes().is_empty() && n % 400 == 0 { prank(4); } !notes().is_empty() });
    let film = unsafe { let class = wide("OwlTestWindow"); let h = CreateWindowExW(0, class.as_ptr(), wide("A film").as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), null_mut(), null_mut(), GetModuleHandleW(null()), null()); SetForegroundWindow(h); Win(h) };
    wait("nothing over the film", 4.0, || notes().is_empty() && litter() == 0); for i in 0..120 { go(600 + i % 2 * 2, 400); nap(100); assert!(notes().is_empty() && litter() == 0, "something lies on the film"); } assert!(apart(pointer(), (601, 400)) < 4); drop(film); drop(back);
}

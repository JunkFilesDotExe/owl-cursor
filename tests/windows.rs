//! Drives the real program on a real desktop: moves the mouse, clicks, takes pictures, kills it.
//! Pictures go to target/shots. Run with: cargo test --release --test windows -- --nocapture
#![cfg(windows)]
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn find(class: &str) -> HWND { unsafe { FindWindowW(wide(class).as_ptr(), null()) } }
fn class_of(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 128) }; String::from_utf16_lossy(&b[..n as usize]) }
/// The program to test; OWL_EXE can point at an older build to compare with.
fn exe() -> PathBuf { std::env::var_os("OWL_EXE").map_or(env!("CARGO_BIN_EXE_owl-cursor").into(), Into::into) }
fn is_wine() -> bool { use windows_sys::Win32::System::LibraryLoader::*; unsafe { GetProcAddress(GetModuleHandleW(wide("ntdll.dll").as_ptr()), c"wine_get_version".as_ptr().cast()).is_some() } }
static DESK: std::sync::Mutex<()> = std::sync::Mutex::new(()); // there is only one mouse
fn wait_for(what: &str, ms: u64, f: impl Fn() -> bool) { for _ in 0..ms / 50 { if f() { return; } nap(50); } panic!("timed out waiting for: {what}"); }

fn mouse(flags: u32, dx: i32, dy: i32, data: i32) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } };
    assert_eq!(unsafe { SendInput(1, &i, size_of::<INPUT>() as i32) }, 1, "SendInput");
}
fn go(x: i32, y: i32) {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, (x * 65536 + 32768) / w, (y * 65536 + 32768) / h, 0);
}
fn glide(a: (i32, i32), b: (i32, i32), steps: i32, mut each: impl FnMut(i32)) { for n in 1..=steps { go(a.0 + (b.0 - a.0) * n / steps, a.1 + (b.1 - a.1) * n / steps); nap(15); each(n); } }

fn shoot(dir: &Path, name: &str) {
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut(); let bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(dc, bm); BitBlt(dc, 0, 0, w, h, scr, 0, 0, SRCCOPY | CAPTUREBLT);
        let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..std::mem::zeroed() };
        if GetCursorInfo(&mut ci) != 0 { let mut ii: ICONINFO = std::mem::zeroed(); GetIconInfo(ci.hCursor, &mut ii);
            DrawIconEx(dc, ci.ptScreenPos.x - ii.xHotspot as i32, ci.ptScreenPos.y - ii.yHotspot as i32, ci.hCursor, 0, 0, 0, null_mut(), DI_NORMAL); DeleteObject(ii.hbmMask); DeleteObject(ii.hbmColor); }
        GdiFlush();
        let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
        let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); }
        p.save_png(dir.join(format!("{name}.png"))).unwrap();
        SelectObject(dc, old); DeleteObject(bm); DeleteDC(dc); ReleaseDC(null_mut(), scr);
    }
}
/// Does the system arrow currently draw anything?
fn arrow_visible() -> bool {
    unsafe {
        let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let bm = CreateCompatibleBitmap(scr, 64, 64); let old = SelectObject(dc, bm);
        let r = RECT { left: 0, top: 0, right: 64, bottom: 64 }; FillRect(dc, &r, GetStockObject(GRAY_BRUSH));
        let bg = GetPixel(dc, 63, 63);
        DrawIconEx(dc, 0, 0, LoadCursorW(null_mut(), IDC_ARROW), 0, 0, 0, null_mut(), DI_NORMAL);
        let any = (0..48).any(|y| (0..48).any(|x| GetPixel(dc, x, y) != bg));
        SelectObject(dc, old); DeleteObject(bm); DeleteDC(dc); ReleaseDC(null_mut(), scr);
        any
    }
}
/// Stops the program even when a check fails, so nothing is left running.
struct Running(Child);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); } }
impl std::ops::Deref for Running { type Target = Child; fn deref(&self) -> &Child { &self.0 } }
impl std::ops::DerefMut for Running { fn deref_mut(&mut self) -> &mut Child { &mut self.0 } }
fn shown(class: &str) -> bool { let h = find(class); !h.is_null() && unsafe { IsWindowVisible(h) } != 0 }
fn start(appdata: &Path, settings: &str) -> Running { start_with(appdata, settings, "") }
fn start_with(appdata: &Path, settings: &str, card: &str) -> Running {
    let d = appdata.join("OwlCursor"); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("settings.txt"), format!("{settings}plain_settings=yes\nsettled=yes\nshown_home=yes\nholidays=no\n")).unwrap(); // or these tests would go differently around New Year
    let c = Running(Command::new(exe()).env("APPDATA", appdata).env("OWL_TEST_CARD", card).spawn().unwrap());
    wait_for("the owl's window", 8000, || shown("OwlCursorLayer") || shown("OwlCursorCard"));
    c
}
fn quit(c: &mut Child) { unsafe { PostMessageW(find("OwlCursorHost"), WM_CLOSE, 0, 0); } let mut c2 = false; for _ in 0..100 { if c.try_wait().unwrap().is_some() { c2 = true; break; } nap(50); } assert!(c2, "did not quit when asked"); }
/// Processor cycles used so far, and cycles gone by. Windows' own processor times are sampled 64 times a second,
/// and miss short work that keeps step with the screen.
fn cycles(c: &Child) -> (u64, u64) {
    use std::os::windows::io::AsRawHandle;
    let mut n = 0; unsafe { windows_sys::Win32::System::WindowsProgramming::QueryProcessCycleTime(c.as_raw_handle() as HANDLE, &mut n); (n, core::arch::x86_64::_rdtsc()) }
}
fn share(a: (u64, u64), b: (u64, u64)) -> f64 { (b.0 - a.0) as f64 / (b.1 - a.1) as f64 * 100.0 }
fn mem_mb(c: &Child) -> f32 {
    use std::os::windows::io::AsRawHandle;
    let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() }; let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe { K32GetProcessMemoryInfo(c.as_raw_handle() as HANDLE, (&raw mut m).cast(), n); } m.PrivateUsage as f32 / 1048576.0
}
fn layer_at() -> (i32, i32, i32, i32) { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(find(if shown("OwlCursorCard") { "OwlCursorCard" } else { "OwlCursorLayer" }), &mut r); } (r.left, r.top, r.right, r.bottom) }

/// Room around the pointer: set in the file, then changed in the settings, where its edge shows for a moment.
#[test]
fn leaves_room_around_the_pointer() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let shots = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&shots).unwrap(); let appdata = std::env::temp_dir().join(format!("owl-room-{}", std::process::id()));
    let rest = |x, y| { glide((400, 350), (x, y), 20, |_| {}); nap(1800); let r = layer_at(); ((r.0 + r.2) / 2, r.1, r.3) };
    go(400, 350); let mut owl = start(&appdata, "greeted=yes\nlanguage=en\ndistance=60\nside=270\n");
    let (x, top, bottom) = rest(600, 400); println!("60 pixels to the left of 600: the owl is at {x}"); assert!((600 - 60 - 45..600 - 60 - 20).contains(&x) && top < 400 && bottom > 400); shoot(&shots, "12-left");
    let (x, ..) = rest(3, 400); println!("at the left edge: {x}"); assert!(x > 20); shoot(&shots, "12-edge");
    // The other side, by hand.
    unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } wait_for("the settings", 5000, || shown("OwlCursorSettings")); let panel = find("OwlCursorSettings"); let zone = || unsafe { let h = FindWindowW(null(), wide("Owl Cursor zone").as_ptr()); !h.is_null() && IsWindowVisible(h) != 0 };
    go(600, 400); nap(500); assert!(!zone()); unsafe { for (bar, at) in [(40, 20), (41, 6)] { let b = GetDlgItem(panel, bar); SendMessageW(b, WM_USER + 5, 1, at); SendMessageW(panel, WM_HSCROLL, 8, b as isize); } }
    wait_for("the edge of the zone", 2000, zone); nap(500); shoot(&shots, "12-changing"); wait_for("it to go again", 4000, || !zone()); nap(500); let r = layer_at(); let x = (r.0 + r.2) / 2; println!("100 pixels to the right: {x}"); assert!((600 + 100 + 20..600 + 100 + 45).contains(&x));
    let text = std::fs::read_to_string(appdata.join("OwlCursor/settings.txt")).unwrap(); assert!(text.contains("distance=100") && text.contains("side=90"), "{text}"); quit(&mut owl); let _ = std::fs::remove_dir_all(&appdata);
}

#[test]
fn whole_program() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let shots = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&shots).unwrap();
    let appdata = std::env::temp_dir().join(format!("owl-test-{}", std::process::id()));
    assert!(arrow_visible(), "the arrow should be there to begin with");
    let front = unsafe { GetForegroundWindow() };

    // 1. It follows, and it never gets in the way.
    go(300, 400);
    let mut owl = start(&appdata, "greeted=yes\nyarn=yes\nlanguage=en\n");
    for (x, y) in [(700, 420), (420, 300)] {
        glide((300, 400), (x, y), 20, |n| if n == 14 { shoot(&shots, &format!("1-fly-{x}")); });
        nap(1500);
        let r = layer_at(); let mid = (r.0 + r.2) / 2;
        assert!((mid - x).abs() <= 3 && r.1 < y && r.3 > y, "owl window {r:?} is not at {x},{y}");
        for up in [0, 15, 35, 55] {
            let under = class_of(unsafe { WindowFromPoint(POINT { x, y: y - up }) });
            assert!(!under.starts_with("OwlCursor"), "the owl would catch a click {up}px above the pointer");
        }
        shoot(&shots, &format!("1-perch-{x}"));
    }
    let now_front = unsafe { GetForegroundWindow() };
    let mut pid = 0; unsafe { GetWindowThreadProcessId(now_front, &mut pid); }
    println!("front window: {} -> {}", class_of(front), class_of(now_front));
    assert_ne!(pid, owl.id(), "it took the focus");
    assert!(arrow_visible(), "the arrow must stay unless asked");

    // 2. Moves.
    mouse(MOUSEEVENTF_WHEEL, 0, 0, 120); nap(110); shoot(&shots, "2-tumble"); nap(900);
    mouse(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0); mouse(MOUSEEVENTF_MIDDLEUP, 0, 0, 0); nap(230); shoot(&shots, "2-flap"); nap(900);
    mouse(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0); mouse(MOUSEEVENTF_RIGHTUP, 0, 0, 0); nap(250); shoot(&shots, "2-rightclick"); nap(700);
    glide((420, 300), (470, 340), 10, |_| {}); nap(600); shoot(&shots, "2-over-menu");
    for up in [0, KEYEVENTF_KEYUP] { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } }
    nap(300);
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0); glide((470, 340), (640, 400), 30, |n| if n == 24 { shoot(&shots, "2-drag"); }); mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0);
    // Typing (a harmless key) and hiding behind the side of the screen.
    let tap = |up| { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_SHIFT, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } };
    for n in 0..14 { nap(70); tap(0); nap(70); tap(KEYEVENTF_KEYUP); if n == 12 { shoot(&shots, "2-typing"); } }
    go(0, 400); nap(3600); shoot(&shots, "2-peek");
    for n in 0..40 { go(600 + if n / 3 % 2 == 0 { 160 } else { -160 }, 300); nap(16); } go(600, 300); nap(900); shoot(&shots, "2-dizzy");
    go(600, 2); nap(1500); shoot(&shots, "2-top-edge");
    let r = layer_at(); assert!(r.3 > 60, "hidden above the screen: {r:?}");

    // The tray menu, in both languages. The trick list is opened with the keyboard.
    let key = |vk| { for up in [0, KEYEVENTF_KEYUP] { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } nap(60); } };
    let open_menu = |name: &str| {
        go(300, 200); nap(300); let host = find("OwlCursorHost"); let mut pid = 0;
        unsafe { GetWindowThreadProcessId(host, &mut pid); AllowSetForegroundWindow(pid); PostMessageW(host, WM_APP + 1, 0, WM_RBUTTONUP as LPARAM); }
        wait_for("the tray menu", 3000, || !find("#32768").is_null()); for _ in 0..4 { key(VK_DOWN); } key(VK_RIGHT); nap(400); shoot(&shots, name); for _ in 0..3 { key(VK_ESCAPE); } nap(200);
        // Windows may keep the keyboard away from a menu that no real click opened.
        if !find("#32768").is_null() { unsafe { PostMessageW(find("OwlCursorHost"), WM_CANCELMODE, 0, 0); } }
    };
    open_menu("3-menu-en");
    quit(&mut owl); go(420, 300); owl = start(&appdata, "greeted=no\nyarn=yes\nlanguage=ru\n"); nap(1200); shoot(&shots, "3-hello-ru"); open_menu("3-menu-ru");

    // 3. A second copy bows out.
    let mut second = Command::new(exe()).env("APPDATA", &appdata).spawn().unwrap();
    wait_for("the second copy to leave", 5000, || find("OwlCursorHost") != null_mut()); nap(1000);
    assert!(second.try_wait().unwrap().is_some() && owl.try_wait().unwrap().is_none());

    // That opens the settings window. Change things in it the way a person would.
    let panel = || find("OwlCursorSettings"); let kid = |i| unsafe { GetDlgItem(panel(), i) };
    let saved = |what: &str| std::fs::read_to_string(appdata.join("OwlCursor/settings.txt")).unwrap_or_default().contains(what);
    let click = |h: HWND, right: i32| { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(h, &mut r); } go(if right > 0 { r.right - right } else { r.left + 8 }, (r.top + r.bottom) / 2); nap(120); mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0); nap(40); mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0); nap(250); };
    assert!(!panel().is_null() && unsafe { IsWindowVisible(panel()) } != 0, "no settings window"); shoot(&shots, "4-settings-ru");
    click(kid(13), 0); wait_for("high performance to be saved", 2000, || saved("high_performance=yes"));
    assert!(saved("full_rate_at_rest=no")); click(kid(18), 0); wait_for("full rate at rest to be saved", 2000, || saved("full_rate_at_rest=yes"));
    click(kid(11), 20); wait_for("the size to be saved", 2000, || !saved("size=Medium"));
    let pick = |i: i32, n: usize| unsafe { SendMessageW(kid(i), CB_SETCURSEL, n, 0); PostMessageW(panel(), WM_COMMAND, (i as usize) | (CBN_SELCHANGE as usize) << 16, kid(i) as LPARAM); nap(400); };
    pick(10, 1); wait_for("the colour to be saved", 2000, || saved("colour=Tawny"));
    pick(12, 1); wait_for("the language to be saved", 2000, || saved("language=en"));
    click(kid(20), 20); let down = |vk: u16, up| { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } nap(50); };
    let combo = || { for (k, up) in [(VK_CONTROL, 0), (VK_MENU, 0), (0x4F, 0), (0x4F, KEYEVENTF_KEYUP), (VK_MENU, KEYEVENTF_KEYUP), (VK_CONTROL, KEYEVENTF_KEYUP)] { down(k, up); } nap(300); };
    combo(); shoot(&shots, "4-settings-en"); let typed = saved("pause_shortcut=1615"); println!("shortcut typed into its box: {typed}"); // Ctrl+Alt+O
    click(kid(21), 20); combo(); shoot(&shots, "4-settings-taken");
    let says = |t: &str| unsafe { let mut h = GetWindow(panel(), GW_CHILD); let mut any = false; while !h.is_null() { let mut b = [0u16; 200]; let n = GetWindowTextW(h, b.as_mut_ptr(), 200); any |= String::from_utf16_lossy(&b[..n as usize]).contains(t); h = GetWindow(h, GW_HWNDNEXT); } any };
    println!("told that the shortcut is taken: {}", says("already in use")); assert!(saved("trick_shortcut=0"), "two actions on one shortcut");
    click(kid(2), 0); wait_for("the settings window to close", 2000, || panel().is_null());
    if typed {
        let up = || unsafe { IsWindowVisible(find("OwlCursorLayer")) } != 0;
        let mut tries = 0; while up() && tries < 3 { combo(); nap(300); tries += 1; } // Wine loses the first one
        println!("the shortcut paused the owl on try {tries}"); assert!(!up(), "the shortcut does not pause the owl");
        combo(); wait_for("the shortcut to wake the owl", 2000, up);
    }

    quit(&mut owl);

    // Wine only pretends to change the system pointers, so the rest needs the real thing.
    if is_wine() { println!("SKIPPED under Wine: hiding and restoring the arrow"); let _ = std::fs::remove_dir_all(&appdata); return; }

    // 4. Being the pointer: the arrow goes, and comes back however the program ends.
    let hide = "greeted=yes\nhide_arrow=yes\ncolour=Tawny\n";
    go(400, 420); let mut owl = start(&appdata, hide); wait_for("the arrow to hide", 4000, || !arrow_visible()); nap(600); shoot(&shots, "5-owl-is-pointer");
    quit(&mut owl); wait_for("the arrow after quitting", 4000, arrow_visible);
    let mut owl = start(&appdata, hide); wait_for("the arrow to hide again", 4000, || !arrow_visible());
    owl.kill().unwrap(); owl.wait().unwrap(); // the same as End task
    wait_for("the arrow after being killed", 5000, arrow_visible);
    let _ = std::fs::remove_dir_all(&appdata);
}

/// Version 1.1 turned into a black box after a few seconds of typing with the mouse at rest: Windows took it
/// for a stuck program and put a stand-in window, class "Ghost", in its place.
#[test]
fn never_looks_stuck() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let shots = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&shots).unwrap();
    let appdata = std::env::temp_dir().join(format!("owl-stuck-{}", std::process::id()));
    go(500, 400); let mut owl = start(&appdata, "greeted=yes\nlanguage=en\n");
    let tap = |up| { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_SHIFT, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } };
    let mut stuck = 0;
    for n in 0..130 { // thirteen seconds of typing, hands off the mouse
        tap(if n % 2 == 0 { 0 } else { KEYEVENTF_KEYUP }); nap(100);
        let h = find("OwlCursorLayer"); stuck += (unsafe { IsHungAppWindow(h) } != 0 || !find("Ghost").is_null()) as i32;
    }
    tap(KEYEVENTF_KEYUP); shoot(&shots, "6-after-typing");
    println!("STUCK in {stuck} of 130 looks");
    quit(&mut owl); let _ = std::fs::remove_dir_all(&appdata);
    assert_eq!(stuck, 0);
}

/// Not a check, a measurement: how much of the computer the owl uses, as it comes and with high performance on.
#[test]
fn what_it_costs() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let appdata = std::env::temp_dir().join(format!("owl-cost-{}", std::process::id()));
    let hz = { let mut m: DEVMODEW = unsafe { std::mem::zeroed() }; m.dmSize = size_of::<DEVMODEW>() as u16; unsafe { EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut m); } m.dmDisplayFrequency };
    for (fast, card, size) in [("no", "", "Medium"), ("yes", "", "Medium"), ("yes", "software", "Medium"), ("yes", "", "Huge"), ("yes", "software", "Huge")] {
        if card != "" && is_wine() { continue; }
        go(500, 500); let t = std::time::Instant::now(); let mut owl = start_with(&appdata, &format!("greeted=yes\nhigh_performance={fast}\nsize={size}\ngraphics_card={}\n", if card == "" { "no" } else { "yes" }), card);
        if card != "" { wait_for("the card to draw", 5000, || shown("OwlCursorCard")); }
        let ready = t.elapsed().as_millis();
        nap(2500); let c = cycles(&owl); nap(3000); let idle = share(c, cycles(&owl));
        // Count how often it really moves, looking far more often than the screen refreshes.
        let c = cycles(&owl); let t = std::time::Instant::now(); let (mut n, mut seen, mut last) = (0, 0, (0, 0));
        while t.elapsed() < Duration::from_secs(3) {
            if t.elapsed().as_millis() / 8 >= n { n += 1; let a = t.elapsed().as_secs_f32() * 6.0; go(500 + (a.cos() * 250.0) as i32, 380 + (a.sin() * 200.0) as i32); }
            let r = layer_at(); if (r.0, r.1) != last { seen += 1; last = (r.0, r.1); } std::thread::sleep(Duration::from_micros(500));
        }
        let busy = share(c, cycles(&owl)); println!("the owl moved {} times a second", seen / 3); assert!(seen / 3 > if card == "" { 30 } else { 4 }, "the owl does not keep up");
        println!("COST, {size}, high performance {fast}, card {card:?}, {hz} Hz screen, ready in {ready} ms: {idle:.1}% of one core standing, {busy:.1}% flying, {:.1} MB memory", mem_mb(&owl));
        quit(&mut owl);
    }
    let _ = std::fs::remove_dir_all(&appdata);
}

/// Drawing on the card, with Windows' software renderer standing in for one: it shows, clicks still fall through, and
/// when it fails the processor takes over at once.
#[test]
fn graphics_card_and_back() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let shots = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&shots).unwrap();
    let appdata = std::env::temp_dir().join(format!("owl-card-{}", std::process::id()));
    // No card worth the name: the processor draws, and nothing else changes.
    go(400, 400); let mut owl = start(&appdata, "greeted=yes\ngraphics_card=yes\n"); nap(1500);
    println!("without a stand-in: card window {}, processor window {}", shown("OwlCursorCard"), shown("OwlCursorLayer")); assert!(shown("OwlCursorCard") != shown("OwlCursorLayer")); quit(&mut owl);
    if is_wine() { println!("SKIPPED under Wine: it has no DirectComposition"); let _ = std::fs::remove_dir_all(&appdata); return; }
    let mut owl = start_with(&appdata, "greeted=yes\ngraphics_card=yes\nhigh_performance=yes\ncolour=Tawny\nsize=Large\n", "software,lose=400");
    wait_for("the card to draw", 5000, || shown("OwlCursorCard") && !shown("OwlCursorLayer")); go(700, 420); nap(1200); shoot(&shots, "8-card");
    let r = layer_at(); assert!(((r.0 + r.2) / 2 - 700).abs() <= 4, "the card's window {r:?} is not at the pointer");
    for up in [0, 25, 60] { assert!(!class_of(unsafe { WindowFromPoint(POINT { x: 700, y: 420 - up }) }).starts_with("OwlCursor"), "the card's window catches clicks"); }
    // The settings window's own owl: drawn by the card too, and by the processor once the card is switched off.
    let host = find("OwlCursorHost"); unsafe { PostMessageW(host, WM_APP + 2, 0, 0); } wait_for("the settings", 5000, || shown("OwlCursorSettings")); let panel = find("OwlCursorSettings");
    let owl_there = |name: &str| { nap(900); shoot(&shots, name); let p = tiny_skia::Pixmap::load_png(shots.join(format!("{name}.png"))).unwrap(); let (mut r, mut o) = (unsafe { std::mem::zeroed::<RECT>() }, POINT { x: 0, y: 0 });
        unsafe { GetClientRect(panel, &mut r); ClientToScreen(panel, &mut o); } let (w, h) = (r.right * 190 / 560, r.bottom);
        let n = (0..w * h).filter(|i| p.pixel((o.x + i % w) as u32, (o.y + i / w) as u32).is_none_or(|c| (c.red(), c.green(), c.blue()) != (222, 228, 236))).count() as f32 / (w * h) as f32; println!("{name}: the owl covers {:.0}% of its strip", n * 100.0); n };
    let by_card = owl_there("8-settings-card"); assert!((0.1..0.6).contains(&by_card)); unsafe { SendMessageW(GetDlgItem(panel, 17), BM_CLICK, 0, 0); } wait_for("the processor", 3000, || shown("OwlCursorLayer") && !shown("OwlCursorCard"));
    let by_processor = owl_there("8-settings-processor"); assert!((by_card - by_processor).abs() < 0.03, "{by_card} {by_processor}");
    unsafe { SendMessageW(GetDlgItem(panel, 17), BM_CLICK, 0, 0); } wait_for("the card again", 5000, || shown("OwlCursorCard") && !shown("OwlCursorLayer")); unsafe { SendMessageW(panel, WM_CLOSE, 0, 0); }
    let (mut gap, mut both, mut back) = (0, false, false);
    for n in 0..12000 { go(700 + n / 4 % 60, 420); let (c, p) = (shown("OwlCursorCard"), shown("OwlCursorLayer")); if !c && !p { gap += 1; } both |= p; if both && c && !p { back = true; break; } nap(1); }
    println!("the card failed and the processor took over: {both}; looks with no owl at all: {gap}; the card came back: {back}");
    assert!(both && back && gap < 30); assert!(owl.try_wait().unwrap().is_none()); shoot(&shots, "8-card-again"); quit(&mut owl); let _ = std::fs::remove_dir_all(&appdata);
}

/// The tray menu has a message loop of its own. The owl must not slow down for it.
#[test]
fn as_quick_over_its_own_menu() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let appdata = std::env::temp_dir().join(format!("owl menu {}", std::process::id())); go(500, 300); let mut owl = start(&appdata, "greeted=yes\nlanguage=en\nhigh_performance=yes\n"); nap(1200); let host = find("OwlCursorHost"); let layer = find("OwlCursorLayer");
    let moves = || { let t = std::time::Instant::now(); let (mut last, mut n) = ((0, 0), 0); while t.elapsed().as_secs() < 3 { let s = t.elapsed().as_secs_f32(); go(500 + (s * 260.0) as i32 % 300, 300 + ((s * 2.0).sin() * 60.0) as i32); let mut r: RECT = unsafe { std::mem::zeroed() }; unsafe { GetWindowRect(layer, &mut r); } if (r.left, r.top) != last { last = (r.left, r.top); n += 1; } std::thread::sleep(Duration::from_micros(700)); } n / 3 };
    // Somebody else's work on the same machine can spoil one measurement. An owl that is slow there is slow every time.
    let good = (0..4).any(|_| {
        let free = moves(); go(500, 300); unsafe { PostMessageW(host, WM_APP + 1, 0, WM_RBUTTONUP as isize); } wait_for("the tray menu", 3000, || !find("#32768").is_null()); let menu = moves(); assert!(!find("#32768").is_null()); unsafe { PostMessageW(host, WM_CANCELMODE, 0, 0); } nap(300); let after = moves();
        println!("moves a second: {free} freely, {menu} with its own menu open, {after} afterwards"); menu * 10 > free * 7 && after * 10 > free * 7
    });
    quit(&mut owl); let _ = std::fs::remove_dir_all(&appdata); assert!(good, "slower over its own menu");
}

/// Dev mode plays what is asked for, and the settings file hears nothing of it. An ordinary owl knows no such thing.
#[test]
fn dev_mode_plays_and_forgets() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let appdata = std::env::temp_dir().join(format!("owl dev {}", std::process::id())); let d = appdata.join("OwlCursor"); std::fs::create_dir_all(&d).unwrap(); let file = d.join("settings.txt"); let shots = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); let _ = std::fs::create_dir_all(&shots); let facts = ["celebrated=2099", "settled=yes", "shown_home=yes", "update_found=", "update_shown=", "update_letter=0"];
    let width = || { let r = layer_at(); r.2 - r.0 }; let pick = |i: usize| unsafe { PostMessageW(find("OwlCursorHost"), WM_COMMAND, i, 0); }; let wait = |ms: u64| for n in 0..ms / 30 { go(500 + (n / 8 % 2) as i32 * 2, 400); nap(30); };
    for dev in [false, true] {
        std::fs::write(&file, format!("greeted=yes\nlanguage=en\nplain_settings=yes\ncheck_for_updates=no\n{}\n", facts.join("\n"))).unwrap(); go(500, 400);
        // Without dev mode this is a clock that nobody looks at, and with it, it is summer.
        let mut owl = Running(Command::new(exe()).env("APPDATA", &appdata).env("OWL_DEV", if dev { "1" } else { "0" }).env("OWL_CLOCK", if dev { "2026-06-21 12:00:00" } else { "2026-12-31 23:59:57" }).spawn().unwrap());
        wait_for("the owl's window", 8000, || shown("OwlCursorLayer")); wait(1500);
        if !dev { let usual = width(); pick(500); wait(6000); assert!(width() <= usual + 2 && !shown("OwlCursorSign"), "an ordinary owl plays along"); quit(&mut owl); continue; }
        let usual = width(); pick(500); wait(1500); let party = width(); println!("{usual} wide, {party} while it holds up the year"); shoot(&shots, "14-dev"); assert!(party > usual * 3 / 2); wait(9000); assert!(width() == party, "it does not hold on"); pick(500); wait(6000); assert!(width() == usual);
        pick(502); let mut n = 0; while !shown("OwlCursorSign") { wait(300); n += 1; assert!(n < 60, "no sign"); } wait(2500); pick(502); wait(300); assert!(!shown("OwlCursorSign"));
        pick(501); wait(3000); assert!(shown("OwlCursorSettings"), "no introduction"); pick(510); wait(12000); assert!(width() > usual * 3 / 2, "no midnight"); pick(202); wait(700);
        let text = std::fs::read_to_string(&file).unwrap(); quit(&mut owl); assert!(text.contains("size=Large"), "{text}"); for f in facts { assert!(text.lines().any(|l| l == f), "{f} is no longer there: {text}"); }
    }
    let _ = std::fs::remove_dir_all(&appdata);
}

//! Plays New Year on a real Windows desktop, with a clock that can be set. Pictures go to target/shots.
//! cargo test --release --features pretend-holidays --target-dir target/holidays --test holidays -- --nocapture --test-threads=1
#![cfg(all(windows, feature = "pretend-holidays"))]
use std::{path::PathBuf, process::{Child, Command}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static DESK: Mutex<()> = Mutex::new(()); // there is only one mouse
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn owl() -> RECT { unsafe { for c in ["OwlCursorCard", "OwlCursorLayer"] { let h = FindWindowW(wide(c).as_ptr(), null()); if !h.is_null() && IsWindowVisible(h) != 0 { let mut r = std::mem::zeroed(); GetWindowRect(h, &mut r); return r; } } std::mem::zeroed() } }
fn size() -> i32 { let r = owl(); r.right - r.left }
/// Small movements of a hand that is there.
fn fidget(n: i32) { let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }; let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: ((w / 2 + n / 8 % 2 * 2) * 65536 + 32768) / w, dy: (h / 2 * 65536 + 32768) / h, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } }
fn shoot(name: &str) { unsafe {
    let (w, h) = (640, 480); let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, GetSystemMetrics(SM_CYSCREEN) / 2 - 380); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let b = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b as _); BitBlt(dc, 0, 0, w, h, scr, x, y, SRCCOPY | CAPTUREBLT); GdiFlush(); let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
    for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } DeleteDC(dc); DeleteObject(b as _); ReleaseDC(null_mut(), scr);
    let dir = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&dir).unwrap(); p.save_png(dir.join(format!("8-{name}.png"))).unwrap();
    if std::env::var_os("OWL_PRINT").is_some() { for (i, x) in p.encode_png().unwrap().chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
} }
struct Running(Child, PathBuf);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); let _ = std::fs::remove_dir_all(&self.1); } }
fn start(clock: &str, card: &str, more: &str) -> Running {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } let dir = std::env::temp_dir().join(format!("owl holidays {}", std::process::id())); let d = dir.join("OwlCursor"); std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("settings.txt"), format!("greeted=yes\nplain_settings=yes\nsettled=yes\nshown_home=yes\nlanguage=en\ngraphics_card={}\n{more}", if card.is_empty() { "no" } else { "yes" })).unwrap();
    let c = Command::new(env!("CARGO_BIN_EXE_owl-cursor")).env("APPDATA", &dir).env("OWL_CLOCK", clock).env("OWL_TEST_CARD", card).spawn().unwrap(); let r = Running(c, dir); let t = Instant::now(); let mut n = 0; while size() == 0 { n += 1; fidget(n); nap(30); assert!(t.elapsed().as_secs() < 10, "no owl"); } r
}
/// Fidget for so long, taking pictures now and then. Gives back the widest and the last size of the owl's window.
fn watch(name: &str, seconds: u64, every: u64) -> (i32, i32) { let t = Instant::now(); let (mut n, mut shots, mut most) = (0, 0, 0); while t.elapsed().as_secs() < seconds { n += 1; fidget(n); most = most.max(size()); if t.elapsed().as_millis() as u64 >= shots * every { shoot(&format!("{name}-{shots:02}")); shots += 1; } nap(20); } (most, size()) }

#[test]
fn both_scenes() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    for (who, card) in [("processor", ""), ("card", "software")] {
        let run = start("2026-12-20 12:00:00", card, ""); let (plain, _) = watch(&format!("{who}-winter"), 2, 1500); drop(run);
        let run = start("2026-12-31 23:59:57", card, ""); let (most, after) = watch(&format!("{who}-midnight"), 14, 1000); println!("{who}: the window is {plain} wide, {most} at midnight, {after} afterwards"); assert!(most > plain * 3 / 2 && after == plain); drop(run);
        let run = start("2027-01-03 10:00:00", card, ""); let (most, after) = watch(&format!("{who}-back"), 18, 1000); assert!(most > plain * 3 / 2 && after == plain, "{plain} {most} {after}"); drop(run);
    }
}
#[test]
fn not_now() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let run = start("2026-12-31 23:59:57", "", "holidays=no\n"); let (most, last) = watch("off", 8, 4000); assert_eq!(most, last, "switched off, it celebrated anyway"); let plain = last; drop(run);
    // A full-screen video: nothing over it, and the rest once it is closed.
    let film = std::thread::spawn(|| unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let name = wide("OwlFilm"); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: name.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: GetStockObject(BLACK_BRUSH), ..std::mem::zeroed() });
        let f = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, w, h, null_mut(), null_mut(), null_mut(), null()); SetForegroundWindow(f); let t = Instant::now(); let mut m = std::mem::zeroed(); while t.elapsed().as_secs() < 16 { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } nap(10); } DestroyWindow(f);
    });
    nap(1500); let mut state = 0; unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut state); } println!("with a full-screen window, Windows says {state}");
    let run = start("2026-12-31 23:59:54", "", ""); let (most, _) = watch("film", 11, 3000); film.join().unwrap(); assert_eq!(most, plain, "it celebrated over a film"); let (most, last) = watch("after-the-film", 20, 2000); assert!(most > plain * 3 / 2 && last == plain, "{plain} {most} {last}"); drop(run);
}

/// Leave the mouse alone: snow settles on the owl. Shake it: the snow is gone.
#[test]
fn let_it_snow() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    for (who, card) in [("processor", ""), ("card", "software")] {
        let run = start("2026-12-20 12:00:00", card, ""); watch(&format!("{who}-before-the-snow"), 1, 1500);
        for n in 1..5 { nap(10_000); shoot(&format!("{who}-snow-{n}")); } let snowed = size(); assert!(snowed > 0);
        watch(&format!("{who}-shaken"), 2, 400); drop(run);
    }
}
/// Fly the owl into the string of lights. The lights are gone from the desktop while they are round the owl, and back once it is free.
#[test]
fn tangled_in_lights() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner());
    let ball = || unsafe { let h = FindWindowW(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor yarn").as_ptr()); let mut r: RECT = std::mem::zeroed(); (!h.is_null() && IsWindowVisible(h) != 0 && GetWindowRect(h, &mut r) != 0).then_some(((r.left + r.right) / 2, (r.top + r.bottom) / 2)) };
    for (who, card, more, caught) in [("processor", "", "yarn=yes\n", true), ("card", "software", "yarn=yes\n", true), ("plain-yarn", "", "yarn=yes\nholidays=no\n", false)] {
        let run = start("2026-12-20 12:00:00", card, more); watch(&format!("{who}-ball"), 5, 2500); let (x, y) = ball().expect("there is no ball");
        let (mut away, mut back, mut shots) = (None, None, 0); let t = Instant::now(); let from = unsafe { (GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN) / 2) };
        while t.elapsed().as_secs() < 13 && back.is_none() {
            let k = (t.elapsed().as_secs_f32() / 1.2).min(1.0); if away.is_none() { unsafe { SetCursorPos(from.0 + ((x - from.0) as f32 * k) as i32, from.1 + ((y - from.1) as f32 * k) as i32 + (t.elapsed().as_millis() / 60 % 2) as i32); } }
            if ball().is_none() { away.get_or_insert(t.elapsed()); } else if away.is_some() { back = Some(t.elapsed()); } if t.elapsed().as_millis() as u64 >= shots * 1000 { shoot(&format!("{who}-tangled-{shots:02}")); shots += 1; } nap(15);
        }
        nap(150); shoot(&format!("{who}-free")); println!("{who}: tangled from {away:?} to {back:?}"); assert_eq!((away.is_some(), back.is_some()), (caught, caught)); drop(run);
    }
}

//! Installs the owl on a real Windows, watches it introduce itself, and removes it again. The folders are made up for the
//! test; the entries in the registry are the real ones, and whatever was there comes back afterwards.
//! cargo test --release --features pretend-holidays --test install -- --nocapture --test-threads=1
#![cfg(all(windows, feature = "pretend-holidays"))]
use std::{path::{Path, PathBuf}, process::{Child, Command}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Registry::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static DESK: Mutex<()> = Mutex::new(());
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run"; const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OwlCursor";
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn find(c: &str) -> HWND { unsafe { FindWindowW(wide(c).as_ptr(), null()) } }
fn shown(c: &str) -> bool { let h = find(c); !h.is_null() && unsafe { IsWindowVisible(h) } != 0 }
fn pid() -> u32 { let mut p = 0; let h = find("OwlCursorHost"); if !h.is_null() { unsafe { GetWindowThreadProcessId(h, &mut p); } } p }
/// The program behind the owl that runs.
fn program() -> Option<PathBuf> { unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid()); if h.is_null() { return None; } let mut b = [0u16; 1024]; let mut n = 1024; let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; CloseHandle(h); ok.then(|| PathBuf::from(String::from_utf16_lossy(&b[..n as usize]))) } }
fn same(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }
fn until(what: &str, s: u64, mut f: impl FnMut() -> bool) { let t = Instant::now(); let mut n = 0; while !f() { assert!(t.elapsed().as_secs() < s, "waited in vain: {what}"); n += 1; fidget(n); nap(25); } println!("{what}: after {:.1?}", t.elapsed()); }
/// Somebody is there: the owl does not perform for an empty room.
fn fidget(n: i32) { unsafe { let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: ((w / 2 + n / 8 % 2 * 2) * 65536 + 32768) / w, dy: (h / 2 * 65536 + 32768) / h, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); } }
fn settings_open() -> bool { shown("OwlCursorPage") || shown("OwlCursorSettings") }
fn close_settings() { for c in ["OwlCursorPage", "OwlCursorSettings"] { if !find(c).is_null() { close(c); } } }
/// How wide the owl's own window is: it needs far more room for a party.
fn width() -> i32 { unsafe { let h = FindWindowW(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor").as_ptr()); let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); r.right - r.left } }
/// Every file below a folder.
fn files(d: &Path) -> Vec<String> { let mut v = vec![]; for f in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = f.path(); if p.is_dir() { v.push(format!("{}\\", f.file_name().display())); v.extend(files(&p).into_iter().map(|x| format!("{}\\{x}", f.file_name().display()))); } else { v.push(f.file_name().display().to_string()); } } v.sort(); v }
/// A press on the page, at a place on it.
fn click(x: i32, y: i32) { unsafe { let mut p = POINT { x, y }; ClientToScreen(find("OwlCursorPage"), &mut p); let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    for f in [MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: (p.x * 65536 + 32768) / w, dy: (p.y * 65536 + 32768) / h, mouseData: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); nap(120); } } }
fn work_elsewhere() { unsafe { let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); for f in [MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 65535 * 7 / 10, dy: 65535 / 2, mouseData: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); nap(60); } let mut b = [0u16; 64]; let n = GetClassNameW(GetForegroundWindow(), b.as_mut_ptr(), 64); println!("clicked on {} at {w}x{h}", String::from_utf16_lossy(&b[..n as usize])); } }
fn in_front() -> bool { unsafe { let h = [find("OwlCursorPage"), find("OwlCursorSettings")].into_iter().find(|h| !h.is_null()).unwrap(); let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); [(4, 2), (2, 4), (4, 6), (6, 4)].iter().all(|(x, y)| GetAncestor(WindowFromPoint(POINT { x: r.left + (r.right - r.left) * x / 8, y: r.top + (r.bottom - r.top) * y / 8 }), GA_ROOT) == h) } }
/// The whole desktop.
fn shoot(name: &str) { unsafe {
    let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let b = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b as _); BitBlt(dc, 0, 0, w, h, scr, 0, 0, SRCCOPY | CAPTUREBLT); GdiFlush(); let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
    for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } DeleteDC(dc); DeleteObject(b as _); ReleaseDC(null_mut(), scr);
    let dir = PathBuf::from("target/shots"); std::fs::create_dir_all(&dir).unwrap(); let png = p.encode_png().unwrap(); std::fs::write(dir.join(format!("11-{name}.png")), &png).unwrap();
    if std::env::var_os("OWL_PRINT").is_some_and(|v| !v.is_empty()) { for (i, x) in png.chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
} }
fn close(c: &str) { unsafe { PostMessageW(find(c), WM_CLOSE, 0, 0); } }
fn read(key: &str, name: &str) -> Option<String> { let mut b = [0u16; 1024]; let mut n = 2048; unsafe { (RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n) == 0).then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) } }
fn write(key: &str, name: &str, v: Option<&str>) { unsafe { match v { Some(v) => { let v = wide(v); RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2); } None => { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()); } } } }

struct Home { dir: PathBuf, first: Option<Child>, startup: Option<String>, clock: &'static str, web: bool }
impl Home {
    fn new(settings: &str) -> Home {
        assert!(read(LIST, "InstallLocation").is_none_or(|p| p.contains("owl install ")), "an owl is installed here: not touching that");
        let dir = std::env::temp_dir().join(format!("owl install {}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap(); if !settings.is_empty() { std::fs::write(dir.join("OwlCursor/settings.txt"), settings).unwrap(); }
        Home { dir, first: None, startup: read(RUN, "OwlCursor"), clock: "2026-07-01 12:00:00", web: true }
    }
    fn run(&self, exe: &Path, args: &[&str]) -> Child {
        let mut c = Command::new(exe); c.args(args).env("APPDATA", &self.dir).env("LOCALAPPDATA", &self.dir).env("OWL_CLOCK", self.clock); if !self.web { c.env("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", r"C:\nothing here"); } c.spawn().unwrap()
    }
    fn start(&mut self) { self.first = Some(self.run(Path::new(env!("CARGO_BIN_EXE_owl-cursor")), &[])); until("the owl", 10, || pid() != 0); }
    fn place(&self) -> PathBuf { self.dir.join(r"Programs\Owl Cursor\owl-cursor.exe") }
    fn link(&self) -> PathBuf { self.dir.join(r"Microsoft\Windows\Start Menu\Programs\Owl Cursor.lnk") }
    fn has(&self, l: &str) -> bool { std::fs::read_to_string(self.dir.join("OwlCursor/settings.txt")).unwrap_or_default().lines().any(|x| x == l) }
}
impl Drop for Home { fn drop(&mut self) { close("OwlCursorHost"); for _ in 0..60 { if pid() == 0 { break; } nap(50); } if let Some(c) = &mut self.first { let _ = c.kill(); let _ = c.wait(); } write(RUN, "OwlCursor", self.startup.as_deref()); unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LIST).as_ptr()); } nap(500); let _ = std::fs::remove_dir_all(&self.dir); } }

/// The real thing: released owls fetch the real new version from GitHub, checked by the key in them.
#[test]
fn released_owls_update_themselves() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let new = std::fs::read(std::env::var_os("OWL_NEWEST").unwrap()).unwrap();
    let mut all: Vec<_> = std::fs::read_dir(std::env::var_os("OWL_OLDER").unwrap()).unwrap().map(|f| std::path::absolute(f.unwrap().path()).unwrap()).collect(); all.sort();
    for old in all {
        println!("--- {}", old.file_name().unwrap().display()); let last = old.display().to_string().contains("1.8.") || old.display().to_string().contains("1.9."); let mut h = Home::new(if last { "greeted=yes\nlanguage=en\ncolour=snowy\nholidays=no\nplain_settings=yes\nsettled=yes\nshown_home=yes\n" } else { "greeted=yes\nlanguage=en\ncolour=snowy\nholidays=no\n" }); let exe = h.dir.join("my owl.exe"); std::fs::copy(&old, &exe).unwrap();
        let mut one = h.run(&exe, &[]); until("the old owl", 10, || pid() == one.id()); nap(1500); unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } until("its settings", 10, || shown("OwlCursorSettings")); nap(500);
        unsafe { PostMessageW(find("OwlCursorSettings"), WM_COMMAND, 34, GetDlgItem(find("OwlCursorSettings"), 34) as isize); } until("the sign", 40, || shown("OwlCursorSign")); for n in 0..160 { fidget(n); nap(25); } shoot("found"); close("OwlCursorSettings");
        let mut r: RECT = unsafe { std::mem::zeroed() }; unsafe { GetWindowRect(find("OwlCursorSign"), &mut r); PostMessageW(find("OwlCursorSign"), WM_LBUTTONUP, 0, 0); } nap(100); work_elsewhere(); until("the old one leaves", 40, || one.try_wait().unwrap().is_some()); until("the new one runs", 15, || pid() != 0);
        assert!(std::fs::read(&exe).unwrap() == new, "not the released program"); if last { nap(3000); shoot("from-1.8"); assert!(h.has("colour=Snowy") && !settings_open()); close("OwlCursorHost"); until("it leaves", 10, || pid() == 0); h.first = None; continue; } until("the new settings open by themselves", 40, || shown("OwlCursorPage")); nap(2500); shoot("introduced"); println!("in front: {}", in_front()); assert!(in_front(), "behind something"); assert!(h.has("colour=Snowy")); close("OwlCursorPage"); until("the sign", 30, || shown("OwlCursorSign")); nap(3500); shoot("home"); close("OwlCursorHost"); until("it leaves", 10, || pid() == 0); h.first = None;
    }
}

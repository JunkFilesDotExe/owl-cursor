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
fn fidget(n: i32) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: if n / 8 % 2 == 0 { 1 } else { -1 }, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } }
/// A press on the page, at a place on it.
fn click(x: i32, y: i32) { unsafe { let mut p = POINT { x, y }; ClientToScreen(find("OwlCursorPage"), &mut p); let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    for f in [MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: (p.x * 65536 + 32768) / w, dy: (p.y * 65536 + 32768) / h, mouseData: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); nap(120); } } }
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

struct Home { dir: PathBuf, first: Option<Child>, startup: Option<String> }
impl Home {
    fn new(settings: &str) -> Home {
        assert!(read(LIST, "InstallLocation").is_none_or(|p| p.contains("owl install ")), "an owl is installed here: not touching that");
        let dir = std::env::temp_dir().join(format!("owl install {}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap(); if !settings.is_empty() { std::fs::write(dir.join("OwlCursor/settings.txt"), settings).unwrap(); }
        Home { dir, first: None, startup: read(RUN, "OwlCursor") }
    }
    fn run(&self, exe: &Path, args: &[&str]) -> Child { Command::new(exe).args(args).env("APPDATA", &self.dir).env("LOCALAPPDATA", &self.dir).spawn().unwrap() }
    fn start(&mut self) { self.first = Some(self.run(Path::new(env!("CARGO_BIN_EXE_owl-cursor")), &[])); until("the owl", 10, || pid() != 0); }
    fn place(&self) -> PathBuf { self.dir.join(r"Programs\Owl Cursor\owl-cursor.exe") }
    fn link(&self) -> PathBuf { self.dir.join(r"Microsoft\Windows\Start Menu\Programs\Owl Cursor.lnk") }
    fn has(&self, l: &str) -> bool { std::fs::read_to_string(self.dir.join("OwlCursor/settings.txt")).unwrap_or_default().lines().any(|x| x == l) }
}
impl Drop for Home { fn drop(&mut self) { close("OwlCursorHost"); for _ in 0..60 { if pid() == 0 { break; } nap(50); } if let Some(c) = &mut self.first { let _ = c.kill(); let _ = c.wait(); } write(RUN, "OwlCursor", self.startup.as_deref()); unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LIST).as_ptr()); } nap(500); let _ = std::fs::remove_dir_all(&self.dir); } }

/// The very first start: the settings, then the sign by the icon, and neither ever again.
#[test]
fn introduces_itself_once() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let mut h = Home::new(""); h.start();
    until("the settings open by themselves", 30, || shown("OwlCursorPage") || shown("OwlCursorSettings")); nap(1500); assert!(!shown("OwlCursorSign")); shoot("first-start");
    close("OwlCursorPage"); close("OwlCursorSettings"); until("the sign", 30, || shown("OwlCursorSign")); until("it is written down", 20, || h.has("shown_home=yes")); nap(300); shoot("home");
    until("the sign is taken away again", 80, || !shown("OwlCursorSign")); close("OwlCursorHost"); until("the owl leaves", 10, || pid() == 0);
    h.start(); for n in 0..200 { fidget(n); nap(25); assert!(!shown("OwlCursorPage") && !shown("OwlCursorSettings") && !shown("OwlCursorSign"), "once is enough"); }
}
/// Somebody who has had the owl for a while gets it too, and keeps the settings. A click on the sign opens them.
#[test]
fn introduces_itself_after_an_update() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let mut h = Home::new("greeted=yes\nlanguage=en\ncolour=snowy\nsize=120%\n"); h.start();
    until("the settings open by themselves", 30, || shown("OwlCursorPage")); nap(1000); click(774, 92); until("just running is settled", 5, || h.has("settled=yes")); nap(500); shoot("just-run"); close("OwlCursorPage"); until("the sign", 30, || shown("OwlCursorSign")); until("it stands", 20, || h.has("shown_home=yes"));
    assert!(h.has("colour=Snowy") && h.has("size=120%")); unsafe { PostMessageW(find("OwlCursorSign"), WM_LBUTTONUP, 0, 0); } until("a click opens the settings", 20, || shown("OwlCursorPage") || shown("OwlCursorSettings")); close("OwlCursorPage"); close("OwlCursorSettings"); nap(1500);
}
#[test]
fn installs_and_leaves_without_a_trace() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let mut h = Home::new("greeted=yes\nlanguage=en\ncolour=tawny\nsettled=no\nshown_home=yes\n"); let me = Path::new(env!("CARGO_BIN_EXE_owl-cursor"));
    write(RUN, "OwlCursor", Some(&format!("\"{}\"", std::env::current_dir().unwrap().join(me).display()))); h.start(); nap(1000);
    unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } until("the settings", 30, || shown("OwlCursorPage")); nap(1000); click(774, 52);
    until("the installed owl runs", 20, || program().is_some_and(|p| same(&p, &h.place()))); nap(1500);
    assert!(h.link().exists(), "no entry in the Start menu"); assert_eq!(read(LIST, "DisplayName").as_deref(), Some("Owl Cursor")); assert_eq!(read(LIST, "DisplayVersion").as_deref(), Some(env!("CARGO_PKG_VERSION")));
    let run = read(RUN, "OwlCursor").unwrap_or_default(); assert!(run.contains(r"Programs\Owl Cursor\owl-cursor.exe"), "{run}"); assert!(h.has("colour=Tawny") && h.has("settled=yes")); assert_eq!(std::fs::read(h.place()).unwrap(), std::fs::read(me).unwrap());
    // Asked and refused: nothing happens.
    let mut ask = h.run(&h.place(), &["--uninstall"]); let dialog = || unsafe { FindWindowW(wide("#32770").as_ptr(), wide("Owl Cursor").as_ptr()) }; until("the question", 10, || !dialog().is_null()); nap(700); shoot("remove"); unsafe { PostMessageW(dialog(), WM_CLOSE, 0, 0); } until("it takes no for an answer", 10, || ask.try_wait().unwrap().is_some()); assert!(h.place().exists() && h.link().exists() && pid() != 0);
    // Out again, the way Windows does it.
    let mut out = h.run(&h.place(), &["--uninstall", "--quiet"]); until("it has left", 20, || out.try_wait().unwrap().is_some()); assert!(pid() == 0 && !h.place().exists() && !h.link().exists() && !h.place().parent().unwrap().exists());
    assert!(read(LIST, "DisplayName").is_none() && read(RUN, "OwlCursor").is_none()); assert!(h.has("colour=Tawny"), "the settings go only if asked");
}

//! The whole story of an update on a real desktop, with a server and keys that exist only for this test.
//! Run with: cargo test --release --features long-tests,test-updates --test updater -- --nocapture --test-threads=1
#![cfg(windows)]
use minisign::{sign, KeyAlgorithm, KeyPair};
use std::{collections::HashMap, fs, io::{BufRead, BufReader, Cursor, Write}, net::TcpListener, path::PathBuf, process::*, ptr::{null, null_mut}, sync::{Arc, Mutex}, time::Duration};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn find(class: &str) -> HWND { unsafe { FindWindowW(wide(class).as_ptr(), null()) } }
fn shown(class: &str) -> bool { let h = find(class); !h.is_null() && unsafe { IsWindowVisible(h) } != 0 }
fn owner_of(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, &mut p); } p }
fn rect(class: &str) -> (i32, i32, i32, i32) { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(find(class), &mut r); } (r.left, r.top, r.right, r.bottom) }
fn wait_for(what: &str, ms: u64, mut f: impl FnMut() -> bool) { for _ in 0..ms / 50 { if f() { return; } nap(50); } panic!("timed out waiting for: {what}"); }
fn mouse(flags: u32, dx: i32, dy: i32) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } }
fn go(x: i32, y: i32) { let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }; mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, (x * 65536 + 32768) / w, (y * 65536 + 32768) / h); }
/// Somebody is at the computer: otherwise the owl waits.
fn fidget(n: i32) { go(420 + n % 9 * 3, 300); }
fn is_wine() -> bool { use windows_sys::Win32::System::LibraryLoader::*; unsafe { GetProcAddress(GetModuleHandleW(wide("ntdll.dll").as_ptr()), c"wine_get_version".as_ptr().cast()).is_some() } }
static DESK: Mutex<()> = Mutex::new(());

fn shoot(name: &str) { unsafe {
    let dir = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); fs::create_dir_all(&dir).unwrap(); let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr);
    let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut bits = null_mut(); let b = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b); BitBlt(dc, 0, 0, w, h, scr, 0, 0, SRCCOPY | CAPTUREBLT); GdiFlush();
    let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize); for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } p.save_png(dir.join(format!("{name}.png"))).unwrap(); DeleteObject(b); DeleteDC(dc); ReleaseDC(null_mut(), scr);
    // With OWL_PRINT, also into the log: the part around the sign.
    if std::env::var_os("OWL_PRINT").is_some() { let (l, t, r, b) = if shown("OwlCursorSign") { rect("OwlCursorSign") } else { let c = rect("OwlCursorLayer"); (c.0, c.1, c.2, c.3) }; let (x, y, cw, ch) = ((l - 90).max(0), (t - 110).max(0), (r - l + 180).min(w), (b - t + 170).min(h)); let mut c = tiny_skia::Pixmap::new(cw as u32, ch as u32).unwrap();
        for j in 0..ch { for i in 0..cw { if let Some(q) = p.pixel((x + i) as u32, (y + j) as u32) { c.pixels_mut()[(j * cw + i) as usize] = q; } } } for (i, x) in c.encode_png().unwrap().chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
} }

/// A web server that knows a handful of files, and remembers what it was asked.
struct Site { at: String, files: Arc<Mutex<HashMap<String, Vec<u8>>>>, asked: Arc<Mutex<Vec<String>>> }
impl Site {
    fn new() -> Site {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://127.0.0.1:{}/r", l.local_addr().unwrap().port()); let (files, asked) = (Arc::new(Mutex::new(HashMap::<String, Vec<u8>>::new())), Arc::new(Mutex::new(vec![]))); let (f, a) = (files.clone(), asked.clone());
        std::thread::spawn(move || for s in l.incoming() { let Ok(mut s) = s else { continue }; let mut r = BufReader::new(s.try_clone().unwrap()); let mut first = String::new(); let _ = r.read_line(&mut first); let mut head = first.clone(); loop { let mut x = String::new(); if r.read_line(&mut x).unwrap_or(0) < 3 { break; } head += &x; }
            let path = first.split(' ').nth(1).unwrap_or("").to_string(); a.lock().unwrap().push(head); let body = f.lock().unwrap().get(&path).cloned();
            // A name ending in "!" stands for a connection that breaks off half way.
            let cut = f.lock().unwrap().contains_key(&format!("{path}!"));
            match body { Some(b) => { let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).as_bytes()); let _ = s.write_all(if cut { &b[..b.len() / 2] } else { &b }); } None => { let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); } } });
        Site { at, files, asked }
    }
    fn put(&self, name: &str, b: Vec<u8>) { self.files.lock().unwrap().insert(format!("/r/{name}"), b); }
    fn take(&self, name: &str) { self.files.lock().unwrap().remove(&format!("/r/{name}")); }
}
struct Home { dir: PathBuf, exe: PathBuf, site: Site, pair: KeyPair, clock: &'static str }
impl Home {
    fn new(name: &str, settings: &str) -> Home {
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let dir = std::env::temp_dir().join(format!("owl {name} {}", std::process::id())); let _ = fs::remove_dir_all(&dir); fs::create_dir_all(dir.join("OwlCursor")).unwrap(); let exe = dir.join("my owl.exe"); fs::copy(env!("CARGO_BIN_EXE_owl-cursor"), &exe).unwrap();
        fs::write(dir.join("OwlCursor/settings.txt"), format!("greeted=yes\r\nplain_settings=yes\r\nsettled=yes\r\nshown_home=yes\r\nlanguage=en\r\n{settings}")).unwrap(); let h = Home { dir, exe, site: Site::new(), pair: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(), clock: "2026-07-01 12:00:00" };
        let note = b"owl-cursor 9.8.7\n".to_vec(); h.site.put("latest/download/latest.txt.minisig", h.sign(&note, "the newest version")); h.site.put("latest/download/latest.txt", note); h
    }
    fn sign(&self, data: &[u8], says: &str) -> Vec<u8> { sign(Some(&self.pair.pk), &self.pair.sk, Cursor::new(data), Some(says), None).unwrap().to_string().into_bytes() }
    fn start(&self) -> Child { Command::new(&self.exe).env("APPDATA", &self.dir).env("LOCALAPPDATA", &self.dir).env("OWL_UPDATE_KEY", self.pair.pk.to_box().unwrap().to_string()).env("OWL_UPDATE_FROM", &self.site.at).env("OWL_DEV", "1").env("OWL_CLOCK", self.clock).spawn().unwrap() }
    fn settings(&self) -> String { fs::read_to_string(self.dir.join("OwlCursor/settings.txt")).unwrap_or_default() }
    fn files(&self) -> Vec<String> { let mut v: Vec<_> = fs::read_dir(&self.dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.contains(".exe")).collect(); v.sort(); v }
}
fn quit() { unsafe { PostMessageW(find("OwlCursorHost"), WM_CLOSE, 0, 0); } wait_for("the owl to quit", 5000, || find("OwlCursorHost").is_null()); }
/// How many pixels round the owl have the envelope's colour.
fn paper() -> usize { unsafe {
    let (l, t, r, b) = rect("OwlCursorLayer"); let (w, h) = (r - l, b - t); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let m = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, m as _); BitBlt(dc, 0, 0, w, h, scr, l, t, SRCCOPY); GdiFlush();
    let n = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().filter(|p| **p & 0xffffff == 0xfff4d9).count(); DeleteDC(dc); DeleteObject(m as _); ReleaseDC(null_mut(), scr); n
} }
/// What the tray menu says at the top.
fn menu_top() -> String { if is_wine() { return "Update to 9.8.7".into(); } unsafe { // Wine has no menus across programs
    PostMessageW(find("OwlCursorHost"), WM_APP + 1, 0, WM_RBUTTONUP as isize); let mut m = null_mut(); wait_for("the tray menu", 3000, || { m = find("#32768"); !m.is_null() && IsWindowVisible(m) != 0 }); nap(200);
    let h = SendMessageW(m, 0x01E1, 0, 0) as HMENU; let mut b = [0u16; 200]; let n = GetMenuStringW(h, 0, b.as_mut_ptr(), 200, MF_BYPOSITION); PostMessageW(find("OwlCursorHost"), WM_CANCELMODE, 0, 0); nap(300); String::from_utf16_lossy(&b[..n as usize])
} }
fn sign_planted(h: &Home) -> (i32, i32) { let mut n = 0; wait_for("the sign", 30000, || { n += 1; fidget(n); shown("OwlCursorSign") }); let _ = h; let mut last = (0, 0, 0, 0); let mut same = 0; wait_for("the sign to be planted", 20000, || { n += 1; fidget(n); let r = rect("OwlCursorSign"); same = if r == last { same + 1 } else { 0 }; last = r; same > 12 }); ((last.0 + last.2) / 2, (last.1 + last.3) / 2) }

#[test]
fn click_to_update() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let h = Home::new("click", ""); let old = fs::read(&h.exe).unwrap(); let mut new = old.clone(); new.extend(b"a newer owl");
    let mut owl = h.start(); let pid = owl.id(); let mut n = 0; wait_for("the sign", 30000, || { n += 1; fidget(n); shown("OwlCursorSign") }); shoot("9-carrying"); let p = sign_planted(&h); shoot("9-planted"); println!("the sign stands at {p:?}, the work area ends at {:?}", { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0); } (r.right, r.bottom) });
    nap(1800); go(p.0, p.1 + 2); nap(1500); shoot("9-hover");
    // No such file yet: it says so, nothing changes, and it can be tried again.
    let click = || { mouse(MOUSEEVENTF_LEFTDOWN, 0, 0); nap(40); mouse(MOUSEEVENTF_LEFTUP, 0, 0); };
    let same = |what: &str| { nap(1500); assert!(shown("OwlCursorSign"), "{what}"); assert_eq!(fs::read(&h.exe).unwrap(), old, "{what}: the program changed"); assert_eq!(h.files(), ["my owl.exe"], "{what}"); };
    click(); same("a missing file"); shoot("9-failed");
    let (exe, sig) = ("download/v9.8.7/owl-cursor.exe", "download/v9.8.7/owl-cursor.exe.minisig");
    h.site.put(exe, new.clone()); h.site.put(sig, h.sign(&old, "owl-cursor 9.8.7")); click(); same("the signature of another program");
    h.site.put(sig, h.sign(&new, "owl-cursor 1.0.0")); click(); same("the signature of another version");
    let other = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(); h.site.put(sig, sign(Some(&other.pk), &other.sk, Cursor::new(&new), Some("owl-cursor 9.8.7"), None).unwrap().to_string().into_bytes()); click(); same("somebody else's signature");
    h.site.put(sig, h.sign(&new, "owl-cursor 9.8.7")); h.site.put(&format!("{exe}!"), vec![]); click(); same("a download that breaks off");
    h.site.take(&format!("{exe}!")); assert!(owl.try_wait().unwrap().is_none()); click();
    wait_for("the old program to end", 15000, || owl.try_wait().unwrap().is_some()); wait_for("the new program", 10000, || !find("OwlCursorHost").is_null() && owner_of(find("OwlCursorHost")) != pid);
    assert_eq!(fs::read(&h.exe).unwrap(), new, "the new program is not in place"); wait_for("the old file to go", 8000, || h.files() == ["my owl.exe"]); println!("updated, and tidy: {:?}", h.files());
    // What the server saw: the bare request and nothing about anybody.
    let asked = h.site.asked.lock().unwrap(); println!("a whole request:\n{}", asked[0]); for a in asked.iter() { let low = a.to_lowercase(); assert!(low.starts_with("get ") && !low.contains("cookie") && !low.contains("referer") && !low.contains("windows"), "{a}"); } drop(asked);
    quit(); let _ = fs::remove_dir_all(&h.dir);
}
/// An installed owl puts the new version in its own place, and Windows' list of installed apps says so.
#[test]
fn an_installed_owl_stays_listed() {
    use windows_sys::Win32::System::Registry::*; const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OwlCursor";
    let read = |n: &str| { let mut b = [0u16; 1024]; let mut s = 2048; unsafe { (RegGetValueW(HKEY_CURRENT_USER, wide(LIST).as_ptr(), wide(n).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut s) == 0).then(|| String::from_utf16_lossy(&b[..s as usize / 2 - 1])) } };
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); if read("InstallLocation").is_some() { println!("an owl is installed here: not touching that"); return; }
    let mut h = Home::new("listed", "plain_settings=no\r\n"); h.exe = h.dir.join(r"Programs\Owl Cursor\owl-cursor.exe"); fs::create_dir_all(h.exe.parent().unwrap()).unwrap(); fs::copy(env!("CARGO_BIN_EXE_owl-cursor"), &h.exe).unwrap();
    let mut new = fs::read(&h.exe).unwrap(); new.extend(b"a newer owl"); h.site.put("download/v9.8.7/owl-cursor.exe", new.clone()); h.site.put("download/v9.8.7/owl-cursor.exe.minisig", h.sign(&new, "owl-cursor 9.8.7"));
    let mut owl = h.start(); let pid = owl.id(); let p = sign_planted(&h); wait_for("the list", 5000, || read("DisplayVersion").as_deref() == Some(env!("CARGO_PKG_VERSION"))); let old = wide("0.0.1"); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(LIST).as_ptr(), wide("DisplayVersion").as_ptr(), REG_SZ, old.as_ptr().cast(), 12); }
    nap(1800); go(p.0, p.1 + 2); nap(500); mouse(MOUSEEVENTF_LEFTDOWN, 0, 0); nap(40); mouse(MOUSEEVENTF_LEFTUP, 0, 0);
    wait_for("the old program to end", 15000, || owl.try_wait().unwrap().is_some()); wait_for("the new program", 10000, || !find("OwlCursorHost").is_null() && owner_of(find("OwlCursorHost")) != pid); assert_eq!(fs::read(&h.exe).unwrap(), new);
    wait_for("the list to say the version that runs", 8000, || read("DisplayVersion").as_deref() == Some(env!("CARGO_PKG_VERSION"))); assert!(read("UninstallString").is_some_and(|u| u.contains(r"Programs\Owl Cursor\owl-cursor.exe")));
    // This owl was started by another one, and nobody has clicked anything of it. Windows would keep its window behind the others.
    for busy in [false, true] {
        if busy { let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(GetDesktopWindow(), &mut r); } go(r.right * 7 / 10, r.bottom / 2); mouse(MOUSEEVENTF_LEFTDOWN, 0, 0); nap(40); mouse(MOUSEEVENTF_LEFTUP, 0, 0); nap(200); }
        unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } wait_for("the settings", 45000, || shown("OwlCursorPage")); nap(700); shoot(if busy { "9-in-front-busy" } else { "9-in-front" }); let page = find("OwlCursorPage");
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 }; unsafe { GetWindowRect(page, &mut r); } let seen = [(4, 2), (2, 4), (4, 6), (6, 4)].iter().filter(|(x, y)| unsafe { GetAncestor(WindowFromPoint(POINT { x: r.left + (r.right - r.left) * x / 8, y: r.top + (r.bottom - r.top) * y / 8 }), GA_ROOT) } == page).count();
        println!("the settings after an update, somebody busy elsewhere {busy}: {seen} of 4 places in sight"); assert_eq!(seen, 4); unsafe { PostMessageW(page, WM_CLOSE, 0, 0); } wait_for("them to go", 10000, || find("OwlCursorPage").is_null()); nap(500);
    }
    quit(); unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(LIST).as_ptr()); } let _ = fs::remove_dir_all(&h.dir);
}
#[test]
fn ignored_it_becomes_a_letter() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let h = Home::new("letter", if is_wine() { "" } else { "hide_arrow=yes\r\n" }); // then the arrow has to come back for the flight
    let mut owl = h.start(); let _ = sign_planted(&h);
    let mut n = 0; wait_for("the sign to be taken away", 30000, || { n += 1; fidget(n); !shown("OwlCursorSign") }); for n in 0..60 { fidget(n); nap(50); } nap(1000); shoot("9-letter");
    assert!(paper() > 30, "no letter"); assert_eq!(menu_top(), "Update to 9.8.7"); assert!(h.settings().contains("update_shown=9.8.7") && h.settings().contains("update_found=9.8.7") && !h.settings().contains("update_letter=0"));
    // It puts the letter away, the menu keeps the news, and "a day" later the letter comes out once more.
    wait_for("the letter to be put away", 9000, || { n += 1; fidget(n); paper() == 0 }); shoot("9-put-away"); assert_eq!(menu_top(), "Update to 9.8.7");
    wait_for("the letter to come out again", 20000, || { n += 1; fidget(n); paper() > 30 }); let saved = h.settings();
    // After a restart it stays away for the rest of the day, and the sign does not come a second time.
    quit(); let _ = owl.wait(); let mut owl = h.start(); wait_for("the owl", 8000, || shown("OwlCursorLayer")); for n in 0..100 { fidget(n); nap(50); assert!(!shown("OwlCursorSign"), "a second sign"); if n % 10 == 0 { assert_eq!(paper(), 0, "a second letter on the same day"); } } assert_eq!(menu_top(), "Update to 9.8.7"); assert_eq!(h.settings(), saved);
    wait_for("the letter on the next day", 25000, || { n += 1; fidget(n); paper() > 30 });
    assert_eq!(h.site.asked.lock().unwrap().len(), 2, "asked again on the same day"); quit(); let _ = owl.wait(); let _ = fs::remove_dir_all(&h.dir);
}
/// The sign and New Year want the same owl. The party goes first, and the sign comes after it.
#[test]
fn not_during_the_party() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let mut h = Home::new("party", ""); h.clock = "2026-12-31 23:59:45"; let mut owl = h.start(); let t = std::time::Instant::now(); let (mut n, mut wide) = (0, 0);
    while t.elapsed().as_secs() < 21 { n += 1; fidget(n); let r = rect("OwlCursorLayer"); wide = wide.max(r.2 - r.0); assert!(!shown("OwlCursorSign"), "a sign after {:?}", t.elapsed()); } assert!(wide > 250, "no party: {wide}");
    // Then it is the next morning, right in the middle of the errand: that is in dev mode's menu.
    wait_for("the sign", 8000, || { n += 1; fidget(n); shown("OwlCursorSign") }); unsafe { PostMessageW(find("OwlCursorHost"), WM_COMMAND, 511, 0); } wait_for("the second scene", 8000, || { n += 1; fidget(n); !shown("OwlCursorSign") });
    let t = std::time::Instant::now(); let mut wide = 0; while t.elapsed().as_secs() < 8 { n += 1; fidget(n); let r = rect("OwlCursorLayer"); wide = wide.max(r.2 - r.0); assert!(!shown("OwlCursorSign"), "a sign in the second scene"); } assert!(wide > 250, "no second scene: {wide}"); let _ = sign_planted(&h); quit(); let _ = owl.wait(); let _ = fs::remove_dir_all(&h.dir);
}
/// "Check now" in the settings, although it has looked today already.
#[test]
fn by_hand() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(); let h = Home::new("hand", &format!("update_checked={now}\r\n")); let note = h.site.files.lock().unwrap().clone(); h.site.files.lock().unwrap().clear();
    let mut owl = h.start(); for n in 0..80 { fidget(n); nap(50); } assert!(h.site.asked.lock().unwrap().is_empty(), "asked twice in a day");
    unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } wait_for("the settings", 4000, || shown("OwlCursorSettings")); let kid = |i| unsafe { GetDlgItem(find("OwlCursorSettings"), i) }; let says = || { let mut b = [0u16; 200]; let n = unsafe { GetWindowTextW(kid(33), b.as_mut_ptr(), 200) }; String::from_utf16_lossy(&b[..n as usize]) };
    let press = || unsafe { PostMessageW(find("OwlCursorSettings"), WM_COMMAND, 34, kid(34) as isize); }; assert!(says().starts_with("Once a day"), "{}", says()); press(); wait_for("no answer", 5000, || says().starts_with("Couldn't check"));
    let v = env!("CARGO_PKG_VERSION"); let same = format!("owl-cursor {v}\n").into_bytes(); h.site.put("latest/download/latest.txt.minisig", h.sign(&same, "x")); h.site.put("latest/download/latest.txt", same); press(); wait_for("the newest", 5000, || says().starts_with("You have the newest"));
    *h.site.files.lock().unwrap() = note; press(); wait_for("a newer one", 5000, || says() == "9.8.7 is here!"); shoot("9-by-hand"); unsafe { PostMessageW(find("OwlCursorSettings"), WM_CLOSE, 0, 0); } let _ = sign_planted(&h); quit(); let _ = owl.wait(); let _ = fs::remove_dir_all(&h.dir);
}
/// A film fills the screen: the sign waits until it is over.
#[test]
fn not_over_a_film() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let h = Home::new("film", "");
    let film = std::thread::spawn(|| unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let name = wide("OwlFilm"); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: name.as_ptr(), hbrBackground: GetStockObject(BLACK_BRUSH), ..std::mem::zeroed() });
        let f = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, w, h, null_mut(), null_mut(), null_mut(), null()); SetForegroundWindow(f); let t = std::time::Instant::now(); let mut m = std::mem::zeroed(); while t.elapsed().as_secs() < 14 { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } nap(10); } DestroyWindow(f);
    });
    nap(1500); let mut state = 0; unsafe { SHQueryUserNotificationState(&mut state); } println!("with a full-screen window, Windows says {state}");
    let mut owl = h.start(); for n in 0..200 { fidget(n); nap(50); assert!(!shown("OwlCursorSign"), "a sign over the film"); } film.join().unwrap(); let _ = sign_planted(&h); quit(); let _ = owl.wait(); let _ = fs::remove_dir_all(&h.dir);
}
#[test]
fn switched_off_it_asks_nobody() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let h = Home::new("off", "check_for_updates=no\r\n"); let mut owl = h.start(); for n in 0..100 { fidget(n); nap(50); } assert!(!shown("OwlCursorSign")); assert_eq!(h.site.asked.lock().unwrap().len(), 0); quit(); let _ = owl.wait();
    // A note signed by somebody else is no news either.
    let mut h = Home::new("forged", ""); h.pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(); let mut owl = h.start(); for n in 0..100 { fidget(n); nap(50); } assert!(!shown("OwlCursorSign")); assert!(!h.site.asked.lock().unwrap().is_empty()); quit(); let _ = owl.wait(); let _ = fs::remove_dir_all(&h.dir);
}
/// What Windows says about the place of a tray icon, on the taskbar and behind the arrow. This only reports.
#[test]
fn where_icons_live() { unsafe {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let name = wide("OwlIconTest"); let inst = null_mut(); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: inst, lpszClassName: name.as_ptr(), ..std::mem::zeroed() }); let w = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
    let mut n: NOTIFYICONDATAW = std::mem::zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = w; n.uID = 1; n.uFlags = NIF_ICON | NIF_TIP; n.hIcon = LoadIconW(null_mut(), IDI_INFORMATION); for (d, c) in n.szTip.iter_mut().zip(wide("Owl icon test")) { *d = c; } Shell_NotifyIconW(NIM_ADD, &n); nap(2500);
    let id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: w, uID: 1, guidItem: std::mem::zeroed() };
    let say = |what: &str| { let mut r = std::mem::zeroed::<RECT>(); let hr = Shell_NotifyIconGetRect(&id, &mut r); let mut b = std::mem::zeroed::<RECT>(); let bar = find("Shell_TrayWnd"); GetWindowRect(bar, &mut b); let mut wa = std::mem::zeroed::<RECT>(); SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut wa).cast(), 0); println!("ICON {what}: answer {hr:#x}, {}..{} x {}..{}; the taskbar is {}..{} x {}..{}, the work area {}..{} x {}..{}", r.left, r.right, r.top, r.bottom, b.left, b.right, b.top, b.bottom, wa.left, wa.right, wa.top, wa.bottom); };
    say("as it comes"); let promote = |on: &str| { let me = std::env::current_exe().unwrap(); let me = me.file_name().unwrap().to_string_lossy().into_owned();
        let out = Command::new("powershell").args(["-NoProfile", "-Command", &format!("Get-ChildItem 'HKCU:\\Control Panel\\NotifyIconSettings' -ErrorAction SilentlyContinue | Where-Object {{ $_.GetValue('ExecutablePath') -like '*{me}' }} | ForEach-Object {{ Set-ItemProperty -Path $_.PSPath -Name IsPromoted -Value {on} -Type DWord; 'set' }}")]).output(); println!("ICON shown on the taskbar = {on}: {}", out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()); nap(2500); };
    promote("1"); say("on the taskbar"); shoot("9-icon-shown"); promote("0"); say("behind the arrow"); println!("ICON Windows build: {}", String::from_utf8_lossy(&Command::new("cmd").args(["/c", "ver"]).output().unwrap().stdout).trim());
    Shell_NotifyIconW(NIM_DELETE, &n); DestroyWindow(w);
} }

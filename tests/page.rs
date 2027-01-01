//! The settings page: opened, clicked, typed into and closed on a real desktop. Pictures go to target/shots.
//! cargo test --release --test page -- --nocapture --test-threads=1

#[test]
fn both_languages_say_everything() {
    let text = include_str!("../page/words.js"); let half = text.find("\n  ru: {").unwrap(); let (en, ru) = text.split_at(half);
    let names = |s: &str| { let mut v: Vec<String> = vec![]; let mut quoted = false; let c: Vec<char> = s.chars().collect(); let mut i = 0; while i < c.len() { if c[i] == '"' { quoted = !quoted; } if !quoted && (c[i].is_ascii_lowercase()) { let j = i; while c[i].is_ascii_alphanumeric() || c[i] == '_' { i += 1; } if c[i] == ':' { v.push(c[j..i].iter().collect()); } continue; } i += 1; } v.retain(|n| n != "en" && n != "ru"); v };
    let (e, r) = (names(&en[en.find("en: {").unwrap()..]), names(ru)); assert!(e.len() > 30, "{e:?}"); assert_eq!(e, r);
    let page = include_str!("../page/page.js"); for n in &e { assert!(page.contains(&format!("W.{n}")), "nothing uses {n}"); }
}

#[cfg(windows)]
mod desktop {
    use std::{collections::HashMap, path::PathBuf, process::{Child, Command}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*}, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

    static DESK: Mutex<()> = Mutex::new(());
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
    fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
    fn find(c: &str) -> HWND { unsafe { FindWindowW(wide(c).as_ptr(), null()) } }
    fn page() -> Option<HWND> { let h = find("OwlCursorPage"); (!h.is_null() && unsafe { IsWindowVisible(h) } != 0).then_some(h) }
    fn until(what: &str, s: u64, mut f: impl FnMut() -> bool) -> Duration { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < s, "waited in vain: {what}"); nap(15); } t.elapsed() }
    fn open() -> Duration { unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } until("the page", 30, || page().is_some()) }
    fn close() { unsafe { PostMessageW(find("OwlCursorPage"), WM_CLOSE, 0, 0); } until("the page to go", 10, || find("OwlCursorPage").is_null()); }
    /// A place on the page, on the desktop.
    fn at(x: i32, y: i32) -> (i32, i32) { let mut p = POINT { x, y }; unsafe { ClientToScreen(page().unwrap(), &mut p); } (p.x, p.y) }
    /// As a hand would, because Windows shows no arrow to somebody who has no mouse.
    fn move_to(p: (i32, i32)) { unsafe { let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: (p.0 * 65536 + 32768) / w, dy: (p.1 * 65536 + 32768) / h, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); } }
    fn click(x: i32, y: i32) { let p = at(x, y); unsafe { move_to(p); nap(80); for f in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; SendInput(1, &i, size_of::<INPUT>() as i32); nap(40); } } nap(350); }
    /// A click on the page, once more if a slow machine showed it before it could be clicked.
    fn press(x: i32, y: i32, what: &str, mut done: impl FnMut() -> bool) { for _ in 0..5 { if page().is_some() { click(x, y); } for _ in 0..120 { if done() { println!("{what}"); return; } nap(25); } } panic!("clicked in vain: {what}"); }
    fn keys(k: &[u16]) { let one = |v: u16, f| { let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } }; unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); } nap(30); }; for v in k { one(*v, 0); } for v in k.iter().rev() { one(*v, KEYEVENTF_KEYUP); } nap(300); }
    /// Is the desktop's owl there, at the pointer, while the page is open?
    fn owl(when: &str) -> bool { unsafe { let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..std::mem::zeroed() }; GetCursorInfo(&mut c); let mut q = 0; windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut q); let h = FindWindowW(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor").as_ptr()); let there = IsWindowVisible(h) != 0; println!("{when}: owl there {there}, cursor flags {}, Windows says {q}", c.flags); there } }
    fn shoot(name: &str) { unsafe {
        owl(name);
        let mut r: RECT = std::mem::zeroed(); GetWindowRect(page().unwrap(), &mut r); let (w, h) = (r.right - r.left, r.bottom - r.top); let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut(); let b = CreateDIBSection(scr, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b as _); BitBlt(dc, 0, 0, w, h, scr, r.left, r.top, SRCCOPY | CAPTUREBLT); GdiFlush(); let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); } DeleteDC(dc); DeleteObject(b as _); ReleaseDC(null_mut(), scr);
        let dir = PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&dir).unwrap(); let png = p.encode_png().unwrap(); std::fs::write(dir.join(format!("10-{name}.png")), &png).unwrap();
        if std::env::var_os("OWL_PRINT").is_some_and(|v| !v.is_empty()) { for (i, x) in png.chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } }
    } }
    /// This process and all it started: name, private megabytes, and what Task Manager would call its memory.
    fn family(root: u32) -> Vec<(u32, String, f32, f32)> { unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() }; let mut all = HashMap::new(); let mut ok = Process32FirstW(s, &mut e);
        while ok != 0 { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0); all.insert(e.th32ProcessID, (e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]))); ok = Process32NextW(s, &mut e); } CloseHandle(s);
        let mut mine = vec![root]; let mut i = 0; while i < mine.len() { let p = mine[i]; mine.extend(all.iter().filter(|(k, v)| v.0 == p && **k != p).map(|(k, _)| *k)); i += 1; }
        mine.into_iter().filter_map(|p| { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p); if h.is_null() { return None; } let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed(); K32GetProcessMemoryInfo(h, (&raw mut m).cast(), size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32); CloseHandle(h); Some((p, all.get(&p)?.1.clone(), m.PrivateUsage as f32 / 1048576.0, m.PrivateWorkingSetSize as f32 / 1048576.0)) }).collect()
    } }
    struct Home(Child, PathBuf);
    impl Home {
        fn new(more: &str) -> Home {
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } let dir = std::env::temp_dir().join(format!("owl page {}", std::process::id())); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap();
            std::fs::write(dir.join("OwlCursor/settings.txt"), format!("greeted=yes\nlanguage=en\ncheck_for_updates=no\nholidays=no\nsettled=yes\nshown_home=yes\n{more}")).unwrap(); let c = Command::new(env!("CARGO_BIN_EXE_owl-cursor")).env("APPDATA", &dir).env("LOCALAPPDATA", &dir).spawn().unwrap(); let h = Home(c, dir); until("the owl", 10, || !find("OwlCursorHost").is_null()); nap(1500); h
        }
        fn has(&self, line: &str) -> bool { std::fs::read_to_string(self.1.join("OwlCursor/settings.txt")).unwrap_or_default().lines().any(|l| l == line) }
        fn soon(&self, line: &str) { until(line, 4, || self.has(line)); }
    }
    impl Drop for Home { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); nap(500); let _ = std::fs::remove_dir_all(&self.1); } }

    #[test]
    fn everything_on_it_works() {
        let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let h = Home::new("");
        println!("the page was there after {:?}", open()); nap(1500); shoot("owl"); nap(300);
        press(590, 150, "the owl is tawny", || h.has("colour=Tawny")); click(810, 262); let size = || std::fs::read_to_string(h.1.join("OwlCursor/settings.txt")).unwrap_or_default().lines().find_map(|l| l.strip_prefix("size=").and_then(|s| s.strip_suffix('%')?.parse::<i32>().ok())); until("the size", 4, || size().is_some_and(|s| (180..200).contains(&s))); 
        // The round control: a click on the ring, the arrow keys, and then the slider for the distance.
        click(524, 42); nap(300); shoot("behaviour"); click(438, 236); h.soon("side=90"); h.soon("distance=30"); keys(&[VK_RIGHT]); h.soon("side=95"); keys(&[VK_PRIOR]); h.soon("side=135"); click(700, 274); until("the distance", 4, || h.has("distance=100") || h.has("distance=95") || h.has("distance=105")); shoot("place");
        // No side in particular, and back.
        click(814, 205); h.soon("any_side=yes"); shoot("anywhere"); click(814, 205); h.soon("any_side=no"); h.soon("side=135");
        // The free owl has a slider for how bad it may be.
        click(816, 125); h.soon("free_owl=yes"); nap(300); click(590, 182); h.soon("mischief=cheeky"); shoot("cheeky"); click(828, 182); h.soon("mischief=menace"); shoot("menace"); click(350, 182); h.soon("mischief=good"); click(816, 125); h.soon("free_owl=no"); nap(300);
        click(816, 345); h.soon("yarn=yes"); nap(600); shoot("tawny");
        click(656, 42); nap(300); shoot("computer"); click(790, 152); h.soon("language=ru"); nap(300); shoot("russian"); click(718, 152); h.soon("language=en");
        // A shortcut: the letter alone gets Ctrl and Alt.
        click(735, 223); shoot("press"); keys(&[0x50]); h.soon(&format!("pause_shortcut={}", 0x50 | 6 << 8)); click(735, 281); keys(&[VK_CONTROL, VK_SHIFT, 0x54]); h.soon(&format!("trick_shortcut={}", 0x54 | 3 << 8)); shoot("keys");
        click(826, 223); h.soon("pause_shortcut=0");
        click(788, 42); nap(300); click(816, 112); h.soon("high_performance=yes"); nap(1500); shoot("drawing");
        // A second start brings it to the front instead of making another.
        let mut two = Command::new(env!("CARGO_BIN_EXE_owl-cursor")).env("APPDATA", &h.1).spawn().unwrap(); let _ = two.wait(); nap(800); assert!(page().is_some() && find("OwlCursorSettings").is_null()); close(); drop(h);
    }
    /// The colour of the owl on a window's icon, as the taskbar gets it.
    fn worn(h: HWND, which: u32) -> Option<&'static str> { unsafe {
        let icon = SendMessageW(h, WM_GETICON, which as usize, 0) as HICON; let mut i: ICONINFO = std::mem::zeroed(); if icon.is_null() || GetIconInfo(icon, &mut i) == 0 { return None; }
        let mut b: BITMAP = std::mem::zeroed(); GetObjectW(i.hbmColor as _, size_of::<BITMAP>() as i32, (&raw mut b).cast()); let s = b.bmWidth; let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: s, biHeight: -s, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut is = vec![0u8; (s * s * 4) as usize]; let dc = GetDC(null_mut()); GetDIBits(dc, i.hbmColor, 0, s as u32, is.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS); ReleaseDC(null_mut(), dc); DeleteObject(i.hbmColor as _); DeleteObject(i.hbmMask as _);
        use owl::draw::Theme::*; [("Midnight", Midnight), ("Tawny", Tawny), ("Snowy", Snowy)].into_iter().min_by_key(|(_, t)| { let p = owl::draw::icon(*t, s as u32).unwrap(); p.data().chunks_exact(4).zip(is.chunks_exact(4)).map(|(a, b)| a[0].abs_diff(b[2]) as u32 + a[1].abs_diff(b[1]) as u32 + a[2].abs_diff(b[0]) as u32).sum::<u32>() }).map(|x| x.0)
    } }
    #[test]
    fn its_icon_follows_the_colour() {
        let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let both = |h: HWND, c: &str| [ICON_SMALL, ICON_BIG].iter().all(|w| worn(h, *w) == Some(c));
        let h = Home::new("colour=Snowy\n"); open(); assert!(both(page().unwrap(), "Snowy"), "on opening"); nap(1500); press(590, 150, "the owl is tawny", || h.has("colour=Tawny")); until("tawny icons on the page", 4, || both(page().unwrap(), "Tawny")); close(); open(); assert!(both(page().unwrap(), "Tawny"), "on opening again"); close(); drop(h);
        // The plain window has them too.
        let h = Home::new("colour=Snowy\nplain_settings=yes\n"); unsafe { PostMessageW(find("OwlCursorHost"), WM_APP + 2, 0, 0); } let w = || find("OwlCursorSettings"); until("the plain window", 10, || !w().is_null() && unsafe { IsWindowVisible(w()) } != 0); assert!(both(w(), "Snowy"), "on opening");
        unsafe { let list = GetDlgItem(w(), 10); SendMessageW(list, CB_SETCURSEL, 1, 0); SendMessageW(w(), WM_COMMAND, 10 | (CBN_SELCHANGE as usize) << 16, list as LPARAM); } until("tawny icons on the plain window", 4, || both(w(), "Tawny")); drop(h);
    }
    #[test]
    fn it_leaves_nothing_behind() {
        let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let mut h = Home::new("high_performance=yes\n"); let owl = h.0.id();
        let list = |when: &str| { let f = family(owl); for (_, n, p, w) in &f { println!("  {when}: {n}: {p:.0} MB private, {w:.0} MB in Task Manager's column"); } println!("  {when}, together: {:.0} MB private, {:.0} MB in Task Manager's column", f.iter().map(|x| x.2).sum::<f32>(), f.iter().map(|x| x.3).sum::<f32>()); f };
        let before = list("before"); let count = before.len(); let mut own = vec![]; let mut last = vec![];
        for n in 0..8 { let t = open(); println!("open {n}: {t:?}"); nap(1200); last = if n == 0 || n == 7 { list("open") } else { family(owl) }; close(); until("its processes to go", 15, || family(owl).len() == count); own.push(family(owl)[0].2); }
        println!("the owl itself after each: {own:.1?}"); assert!(own[7] < own[1] + 2.0, "the owl grows: {own:?}"); let _ = last;
        // The page does not outlive the owl.
        open(); let ids: Vec<u32> = family(owl).iter().map(|f| f.0).filter(|p| *p != owl).collect(); let _ = h.0.kill(); for _ in 0..40 { nap(100); if page().is_none() && ids.iter().all(|p| family(*p).is_empty()) { break; } } let left: Vec<_> = ids.iter().flat_map(|p| family(*p)).map(|f| (f.0, f.1)).collect(); assert!(page().is_none() && left.is_empty(), "still there: page {}, {left:?} of {ids:?}", page().is_some()); println!("left with the owl: {} processes", ids.len());
    }
}

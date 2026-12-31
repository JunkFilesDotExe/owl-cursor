//! The released versions and the experiment on one machine, doing the same things. The released programs are named by
//! OWL_14 and OWL_15; without them there is nothing to compare.
#![cfg(windows)]
use std::{collections::BTreeMap, path::PathBuf, process::*, ptr::{null, null_mut}, time::*};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*, WindowsProgramming::*}, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[link(name = "ntdll")] extern "system" { fn NtQueryInformationThread(h: HANDLE, class: i32, out: *mut core::ffi::c_void, n: u32, got: *mut u32) -> i32; }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn go(x: i32, y: i32) {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: (x * 65536 + 32768) / w, dy: (y * 65536 + 32768) / h, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(1, &i, size_of::<INPUT>() as i32); }
}
struct Run(Child);
impl Drop for Run { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

/// The visible window of a process that has this class or title.
fn window(pid: u32, class: Option<&str>, title: Option<&str>) -> HWND {
    let (c, t) = (class.map(wide), title.map(wide)); let mut h = null_mut();
    loop { h = unsafe { FindWindowExW(null_mut(), h, c.as_ref().map_or(null(), |c| c.as_ptr()), t.as_ref().map_or(null(), |t| t.as_ptr())) }; if h.is_null() { return h; } let mut p = 0; unsafe { GetWindowThreadProcessId(h, &mut p); } if p == pid && unsafe { IsWindowVisible(h) } != 0 { return h; } }
}
fn tsc() -> u64 { unsafe { core::arch::x86_64::_rdtsc() } }
/// This process and everything it started, such as the browser behind a Tauri page.
fn family(pid: u32) -> Vec<u32> { unsafe {
    let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() }; let mut all = vec![]; let mut more = Process32FirstW(s, &mut e);
    while more != 0 { all.push((e.th32ProcessID, e.th32ParentProcessID)); more = Process32NextW(s, &mut e); } CloseHandle(s);
    let mut f = vec![pid]; let mut i = 0; while i < f.len() { let p = f[i]; f.extend(all.iter().filter(|a| a.1 == p && a.0 != p).map(|a| a.0)); f.dedup(); i += 1; } f
} }
/// Cycles used so far by each thread of the program itself, with the module that the thread belongs to.
fn threads(pid: u32) -> BTreeMap<u32, (String, u64)> { unsafe {
    let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid); let mut mods = [null_mut(); 512]; let mut n = 0; K32EnumProcessModules(p, mods.as_mut_ptr(), size_of_val(&mods) as u32, &mut n);
    let mods: Vec<_> = mods[..(n as usize / 8).min(512)].iter().map(|m| { let mut i = std::mem::zeroed::<MODULEINFO>(); K32GetModuleInformation(p, *m, &mut i, size_of::<MODULEINFO>() as u32); let mut b = [0u16; 260]; let n = K32GetModuleBaseNameW(p, *m, b.as_mut_ptr(), 260); (i.lpBaseOfDll as usize, i.SizeOfImage as usize, String::from_utf16_lossy(&b[..n as usize]).to_lowercase()) }).collect();
    let s = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0); let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..std::mem::zeroed() }; let mut out = BTreeMap::new(); let mut more = Thread32First(s, &mut e);
    while more != 0 { if e.th32OwnerProcessID == pid { let h = OpenThread(THREAD_QUERY_INFORMATION, 0, e.th32ThreadID); if !h.is_null() {
        let (mut at, mut c) = (0usize, 0u64); NtQueryInformationThread(h, 9, (&raw mut at).cast(), 8, null_mut()); QueryThreadCycleTime(h, &mut c); CloseHandle(h);
        out.insert(e.th32ThreadID, (mods.iter().find(|m| at >= m.0 && at < m.0 + m.1).map_or("?".into(), |m| m.2.clone()), c)); } } more = Thread32Next(s, &mut e); }
    CloseHandle(s); CloseHandle(p); out
} }
fn cycles(pid: u32) -> u64 { unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); let mut n = 0; QueryProcessCycleTime(h, &mut n); CloseHandle(h); n } }
fn memory(pids: &[u32]) -> f32 { pids.iter().map(|p| unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, *p); let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed(); K32GetProcessMemoryInfo(h, (&raw mut m).cast(), size_of_val(&m) as u32); CloseHandle(h); m.PrivateUsage as f32 / 1048576.0 }).sum() }

fn shot(name: &str, (x, y, w, h): (i32, i32, i32, i32)) { unsafe {
    let scr = GetDC(null_mut()); let dc = CreateCompatibleDC(scr); let mut bi: BITMAPINFO = std::mem::zeroed(); bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let mut bits = null_mut(); let b = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0); SelectObject(dc, b); BitBlt(dc, 0, 0, w, h, scr, x, y, SRCCOPY | CAPTUREBLT); GdiFlush();
    let mut p = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap(); let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize); for (d, s) in p.data_mut().chunks_exact_mut(4).zip(src.chunks_exact(4)) { d.copy_from_slice(&[s[2], s[1], s[0], 255]); }
    for (i, x) in p.encode_png().unwrap().chunks(1500).enumerate() { println!("PNG {name} {i:03} {}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()); } DeleteObject(b); DeleteDC(dc); ReleaseDC(null_mut(), scr);
} }

#[test]
fn compare() {
    let (Some(v14), Some(v15)) = (std::env::var_os("OWL_14"), std::env::var_os("OWL_15")) else { return }; unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let dir = std::env::temp_dir().join(format!("owl-compare-{}", std::process::id())); std::fs::create_dir_all(dir.join("OwlCursor")).unwrap();
    std::fs::write(dir.join("OwlCursor/settings.txt"), "greeted=yes\nhigh_performance=yes\nsize=40%\ngraphics_card=yes\n").unwrap();
    for round in 0..2 { for (name, exe, tauri) in [("1.4", PathBuf::from(&v14), false), ("1.5", PathBuf::from(&v15), false), ("wgpu and Tauri", env!("CARGO_BIN_EXE_owl-tauri").into(), true)] {
        go(500, 500); let born = Instant::now();
        let mut c = Command::new(&exe); c.env("APPDATA", &dir).env("LOCALAPPDATA", &dir).env("OWL_TEST_CARD", "software").env("OWL_SIZE", "0.4").env("OWL_FAST", "1"); let run = Run(c.spawn().unwrap()); let pid = run.0.id();
        let find = || if tauri { window(pid, None, Some("Owl Cursor")) } else { window(pid, Some("OwlCursorCard"), None) };
        let mut h: HWND = null_mut(); while h.is_null() && born.elapsed() < Duration::from_secs(20) { h = find(); nap(1); } let ready = born.elapsed().as_millis(); if h.is_null() { println!("CMP {round} {name}: no owl after 20 seconds"); continue; }
        nap(2500);
        // Where the time goes: threads of the drivers and of Windows' stand-in for a card are told apart by their module.
        let spent = |a: &BTreeMap<u32, (String, u64)>, all: u64, t: u64| { let b = threads(pid); let took = (tsc() - t) as f64 / 100.0; let mut by: BTreeMap<String, f64> = BTreeMap::new(); for (id, (m, c)) in &b { *by.entry(m.clone()).or_default() += (c - a.get(id).map_or(0, |x| x.1)) as f64 / took; }
            let own = by.iter().filter(|m| m.0.starts_with("owl") || m.0.ends_with(".exe")).map(|m| m.1).sum::<f64>(); format!("own threads {own:.2}%, everything {:.1}% ({})", (cycles(pid) - all) as f64 / took, by.iter().filter(|m| *m.1 >= 0.05).map(|m| format!("{} {:.2}", m.0, m.1)).collect::<Vec<_>>().join(", ")) };
        let (a, all, t) = (threads(pid), cycles(pid), tsc()); nap(7000); println!("CMP {round} {name}: still: {}", spent(&a, all, t));
        let (a, all, t0) = (threads(pid), cycles(pid), tsc()); let t = Instant::now(); let (mut n, mut moves, mut last) = (0u32, 0, (0, 0));
        while t.elapsed() < Duration::from_secs(5) { let due = t.elapsed().as_millis() as u32; while n < due { let a = n as f32 * 0.005; go(500 + (a.cos() * 250.0) as i32, 380 + (a.sin() * 200.0) as i32); n += 1; }
            let mut r = unsafe { std::mem::zeroed::<RECT>() }; unsafe { GetWindowRect(h, &mut r); } if (r.left, r.top) != last { last = (r.left, r.top); moves += 1; } std::thread::sleep(Duration::from_micros(500)); }
        println!("CMP {round} {name}: mouse moving: {}, {} moves a second", spent(&a, all, t0), moves / 5);
        go(600, 420); nap(1500); let hits = [0, 12, 30].iter().filter(|up| unsafe { let mut p = 0; GetWindowThreadProcessId(WindowFromPoint(POINT { x: 600, y: 420 - **up }), &mut p); p == pid }).count();
        println!("CMP {round} {name}: ready in {ready} ms, {} KB, catches clicks at {hits} of 3 places, {:.1} MB", std::fs::metadata(&exe).unwrap().len() / 1024, memory(&family(pid)));
        if round == 0 { shot(&format!("owl-{}", if tauri { "tauri" } else { name }), (520, 330, 160, 130)); }
        drop(run); nap(800);
    } }
    // With the settings open.
    for (name, exe, tauri) in [("1.4", PathBuf::from(&v14), false), ("1.5", PathBuf::from(&v15), false), ("wgpu and Tauri", env!("CARGO_BIN_EXE_owl-tauri").into(), true)] {
        go(300, 200); let mut c = Command::new(&exe); c.env("APPDATA", &dir).env("LOCALAPPDATA", &dir).env("OWL_TEST_CARD", "software").env("OWL_SIZE", "0.4").env("OWL_FAST", "1").env("OWL_SETTINGS", "1"); let run = Run(c.spawn().unwrap()); let pid = run.0.id(); nap(2000);
        if !tauri { unsafe { PostMessageW(FindWindowW(wide("OwlCursorHost").as_ptr(), null()), WM_APP + 2, 0, 0); } } nap(5000);
        let f = family(pid); let (a, t) = (f.iter().map(|p| cycles(*p)).collect::<Vec<_>>(), tsc()); nap(5000); let took = (tsc() - t) as f64 / 100.0; let b: Vec<f64> = f.iter().zip(&a).map(|(p, a)| cycles(*p).saturating_sub(*a) as f64 / took).collect();
        println!("CMP settings open, {name}: {} processes, {:.1} MB in all, {:.1} MB of it the program itself; others use {:.2}% of a core", f.len(), memory(&f), memory(&[pid]), b[1..].iter().sum::<f64>());
        let s = if tauri { window(pid, None, Some("Owl Cursor: settings (wgpu and Tauri)")) } else { window(pid, Some("OwlCursorSettings"), None) }; let mut r = unsafe { std::mem::zeroed::<RECT>() }; unsafe { GetWindowRect(s, &mut r); } if tauri { shot("settings-tauri", (r.left, r.top, r.right - r.left, r.bottom - r.top)); }
        drop(run); nap(800);
    }
}

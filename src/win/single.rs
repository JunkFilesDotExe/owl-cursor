//! Only one owl at a time. A newer one takes the place of an older one that is still running; otherwise the one that
//! runs stays, and opens its settings. One in dev mode always gets its way.
use super::{dev, settings, wide, HOST_CLASS};
use owl::update::Version;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub enum Start { Alone, /** An older owl made way. */ Replaced, /** Leave it to this window, if it has one yet. */ Another(HWND) }

/// `updated`: the updater started this owl. The old one makes way by itself then, so nobody is asked to leave.
pub fn start(updated: bool) -> Start {
    let began = Instant::now(); let mut old: Option<(u32, Option<String>)> = None;
    loop {
        if first() { let Some((_, exe)) = old else { return Start::Alone }; if let Some(e) = exe { settings::take_over_autostart(&e); } return Start::Replaced; }
        let other = unsafe { FindWindowW(wide(HOST_CLASS).as_ptr(), std::ptr::null()) };
        if began.elapsed() > Duration::from_secs(8) { return Start::Another(other); }
        if !other.is_null() {
            let mut pid = 0; unsafe { GetWindowThreadProcessId(other, &mut pid); }
            if old.as_ref().is_none_or(|o| o.0 != pid) {
                let exe = program(pid); let theirs = exe.as_deref().and_then(version); // cannot tell: from before versions mattered
                // The same way out as Quit in its menu: the arrow comes back and the settings are kept.
                if updated || theirs.is_some_and(|v| v >= Version::current()) && !dev::on() || unsafe { PostMessageW(other, WM_CLOSE, 0, 0) } == 0 { return Start::Another(other); }
                old = Some((pid, exe));
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
/// The name is taken for as long as a program holds on to it, so only the one owl that gets it keeps it.
fn first() -> bool { unsafe {
    let h = CreateMutexW(std::ptr::null(), 1, wide("Local\\OwlCursor.single").as_ptr()); if GetLastError() != ERROR_ALREADY_EXISTS { return true; }
    CloseHandle(h); false
} }
pub fn program(pid: u32) -> Option<String> { unsafe {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); if h.is_null() { return None; } let mut b = [0u16; 2048]; let mut n = b.len() as u32;
    let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; CloseHandle(h); ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
} }
/// The version a program carries, read from the file without running any of it.
pub fn version(exe: &str) -> Option<Version> { unsafe {
    let m = LoadLibraryExW(wide(exe).as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE); if m.is_null() { return None; }
    let r = FindResourceW(m, 1 as _, 16 as _); let (p, n) = (LockResource(LoadResource(m, r)).cast::<u8>(), SizeofResource(m, r) as usize);
    let v = (!r.is_null() && !p.is_null()).then(|| std::slice::from_raw_parts(p, n)).and_then(|b| {
        let at = b.windows(4).position(|w| w == 0xfeef04bdu32.to_le_bytes())?; let part = |i: usize| b.get(at + i..at + i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32); Some(Version(part(10)?, part(8)?, part(14)?))
    });
    FreeLibrary(m); v
} }

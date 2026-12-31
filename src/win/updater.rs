//! Asks GitHub about once a day whether there is a newer version, and puts it in when told to. It has a thread of its
//! own, because the answers can take a while.
use super::net;
use owl::update::*;
use std::sync::{mpsc::{Receiver, RecvTimeoutError}, Mutex};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_NEWS: u32 = WM_APP + 3;
pub const AFTER: &str = "--after";
const FROM: &str = "https://github.com/JunkFilesDotExe/owl-cursor/releases";
const DAY: u64 = 24 * 3600;
pub enum Tell { Check(bool), /** Look at once, because somebody asked. */ Now, Install(Version) }
pub enum Heard { Checked(u64), Found(Version), Silence, Installed, Failed }
#[derive(Clone, Copy, PartialEq)]
pub enum Answer { Asking, Newest, Newer(Version), Silence }
static NEWS: Mutex<Vec<Heard>> = Mutex::new(Vec::new());
pub fn news() -> Vec<Heard> { std::mem::take(&mut *NEWS.lock().unwrap_or_else(|e| e.into_inner())) }

// The tests bring a key and a server of their own. The program that people get cannot be talked into either.
fn key() -> String { #[cfg(feature = "test-updates")] if let Ok(k) = std::env::var("OWL_UPDATE_KEY") { return k; } KEY.into() }
fn from() -> String { #[cfg(feature = "test-updates")] if let Ok(k) = std::env::var("OWL_UPDATE_FROM") { return k; } FROM.into() }
/// Can this program be updated at all? Not without the owner's public key in it.
pub fn possible() -> bool { cfg!(feature = "pretend-update") || has_key(&key()) }

/// Started by the version before this one: wait until that one is gone. True if so.
pub fn wait_for_the_old_one() -> bool {
    let mut a = std::env::args().skip(1); if a.next().as_deref() != Some(AFTER) { return false; }
    if let Some(pid) = a.next().and_then(|p| p.parse::<u32>().ok()) { unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if !h.is_null() { WaitForSingleObject(h, 15000); CloseHandle(h); } } }
    true
}
pub fn now() -> u64 { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub fn run(host: isize, asks: Receiver<Tell>, mut wanted: bool, mut last: u64) {
    let say = |h: Heard| { NEWS.lock().unwrap_or_else(|e| e.into_inner()).push(h); unsafe { PostMessageW(host as HWND, WM_NEWS, 0, 0); } };
    let exe = std::env::current_exe().ok(); let mut clean = false; let mut first = true;
    if cfg!(feature = "pretend-update") { pretend(asks, say); return; }
    loop {
        if !clean { clean = exe.as_deref().is_none_or(tidy); }
        if last > now() { last = 0; } // the clock was set back
        let due = if wanted && possible() { (last + DAY).saturating_sub(now()).max(if first { FIRST } else { 60 }) } else { DAY };
        match asks.recv_timeout(Duration::from_secs(due.min(3600))) {
            Ok(Tell::Check(on)) => wanted = on,
            Ok(Tell::Now) => match newest_there().filter(|_| possible()) {
                Some(v) => { last = now(); say(Heard::Checked(last)); if v > Version::current() { say(Heard::Found(v)); } }
                None => say(Heard::Silence),
            },
            Ok(Tell::Install(v)) => say(if install(v).is_some() { Heard::Installed } else { Heard::Failed }),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => if wanted && possible() && now() >= last + DAY {
                first = false;
                match newest_there() {
                    Some(v) => { last = now(); say(Heard::Checked(last)); if v > Version::current() { say(Heard::Found(v)); } }
                    None => last = now() + 3600 - DAY, // no network, most likely: again in an hour
                }
            },
        }
    }
}
const FIRST: u64 = if cfg!(feature = "test-updates") { 1 } else { 30 }; // let the computer finish starting up
fn newest_there() -> Option<Version> {
    let at = format!("{}/latest/download/latest.txt", from());
    let sig = String::from_utf8(net::get(&format!("{at}.minisig"), 65536)?).ok()?; newest(&net::get(&at, 1024)?, &sig, &key())
}
fn install(v: Version) -> Option<()> {
    let exe = std::env::current_exe().ok()?; let at = format!("{}/download/v{v}/owl-cursor.exe", from());
    let sig = String::from_utf8(net::get(&format!("{at}.minisig"), 65536)?).ok()?; let program = net::get(&at, 64 << 20)?;
    if !genuine(&program, &sig, &key(), v) { return None; }
    replace(&exe, &program).ok()?;
    if start(&exe).is_none() { undo(&exe); return None; } Some(())
}
fn start(exe: &std::path::Path) -> Option<()> { std::process::Command::new(exe).args([AFTER, &std::process::id().to_string()]).spawn().ok().map(|_| ()) }

/// For trying out the sign and the envelope: there is always an update, the first attempt fails, and the second one
/// only starts this same program again.
fn pretend(asks: Receiver<Tell>, say: impl Fn(Heard)) {
    let c = Version::current(); let next = Version(c.0, c.1 + 1, 0); let mut tries = 0;
    let first = Duration::from_secs(if std::env::args().any(|a| a == AFTER) { 1 << 30 } else { 6 });
    match asks.recv_timeout(first) { Err(RecvTimeoutError::Timeout) => say(Heard::Found(next)), _ => {} }
    while let Ok(t) = asks.recv() { if let Tell::Install(_) = t {
        std::thread::sleep(Duration::from_millis(2500)); tries += 1;
        let ok = tries > 1 && std::env::current_exe().ok().and_then(|e| start(&e)).is_some(); say(if ok { Heard::Installed } else { Heard::Failed });
    } }
}

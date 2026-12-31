//! Starts an owl while another one runs. The older ones are this program with another version written on it, and any
//! real releases in the folder OWL_OLDER (named like 1.4.0.exe).
#![cfg(windows)]
use std::{path::{Path, PathBuf}, process::{Child, Command}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{System::Registry::*, UI::WindowsAndMessaging::*};

static DESK: Mutex<()> = Mutex::new(());
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
fn window(class: &str) -> u32 { unsafe { let h = FindWindowW(wide(class).as_ptr(), null()); let mut p = 0; if !h.is_null() { GetWindowThreadProcessId(h, &mut p); } p } }
fn until(what: &str, s: u64, mut f: impl FnMut() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < s, "waited in vain: {what}"); nap(20); } }
struct Owl(Child);
impl Owl {
    fn start(exe: &Path, dir: &Path) -> Owl { Owl(Command::new(exe).env("APPDATA", dir).spawn().unwrap()) }
    fn gone(&mut self) -> bool { self.0.try_wait().unwrap().is_some() }
    fn runs(&self) -> bool { window("OwlCursorHost") == self.0.id() }
}
impl Drop for Owl { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
/// This program, saying that it is another version.
fn labelled(dir: &Path, v: [u16; 3]) -> PathBuf {
    let mut b = std::fs::read(env!("CARGO_BIN_EXE_owl-cursor")).unwrap(); let at = b.windows(8).position(|w| w == [0xbd, 0x04, 0xef, 0xfe, 0, 0, 1, 0]).expect("the program carries a version");
    for (i, n) in [(10, v[0]), (8, v[1]), (14, v[2])] { b[at + i..at + i + 2].copy_from_slice(&n.to_le_bytes()); } let p = dir.join(format!("owl {}.{}.{}.exe", v[0], v[1], v[2])); std::fs::write(&p, b).unwrap(); p
}
fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("owl {name} {}", std::process::id())); std::fs::create_dir_all(d.join("OwlCursor")).unwrap(); std::fs::write(d.join("OwlCursor/settings.txt"), "greeted=yes\nplain_settings=yes\nsettled=yes\nshown_home=yes\nlanguage=en\ncolour=snowy\nhide_arrow=yes\nholidays=no\ncheck_for_updates=no\n").unwrap(); d }
/// What starts with Windows. Whatever was there comes back afterwards.
struct Startup(Option<Vec<u16>>);
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
impl Startup {
    fn get() -> Option<Vec<u16>> { let mut b = [0u16; 1024]; let mut n = 2048; unsafe { (RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("OwlCursor").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n) == 0).then(|| b[..n as usize / 2].to_vec()) } }
    fn set(v: Option<&[u16]>) { unsafe { match v { Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("OwlCursor").as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2), None => RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("OwlCursor").as_ptr()) }; } }
    fn is(exe: &Path) -> bool { let name = exe.file_name().unwrap().to_str().unwrap(); Startup::get().is_some_and(|v| String::from_utf16_lossy(&v).trim_end_matches('\0').ends_with(&format!("\\{name}\""))) }
}
impl Drop for Startup { fn drop(&mut self) { Startup::set(self.0.as_deref()); } }

#[test]
fn a_newer_one_takes_over() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let dir = folder("newer"); let new = PathBuf::from(env!("CARGO_BIN_EXE_owl-cursor")); let _keep = Startup(Startup::get());
    let mut older = vec![labelled(&dir, [1, 3, 9])];
    if let Some(d) = std::env::var_os("OWL_OLDER") { let mut real: Vec<_> = std::fs::read_dir(d).unwrap().map(|f| std::path::absolute(f.unwrap().path()).unwrap()).collect(); real.sort(); assert!(!real.is_empty()); older.extend(real); }
    for (n, exe) in older.iter().enumerate() {
        // Every other one was to start with Windows.
        Startup::set((n % 2 == 0).then(|| wide(&format!("\"{}\"", exe.display()))).as_deref());
        let mut old = Owl::start(exe, &dir); until("the old one runs", 10, || old.runs()); nap(1500); let t = Instant::now(); let mut one = Owl::start(&new, &dir); until("the old one leaves", 8, || old.gone()); let left = t.elapsed(); until("the new one runs", 8, || one.runs());
        println!("{} left after {left:?}, and the new one was there after {:?}", exe.file_name().unwrap().display(), t.elapsed()); nap(1200); assert!(!one.gone() && old.0.wait().unwrap().success()); assert_eq!(window("OwlCursorSettings"), 0, "no need for the settings");
        let s = std::fs::read_to_string(dir.join("OwlCursor/settings.txt")).unwrap(); assert!(s.contains("snowy") && s.contains("hide_arrow=yes"), "{s}"); assert_eq!(Startup::is(&new), n % 2 == 0); assert!(n % 2 == 0 || Startup::get().is_none());
    }
    let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn the_same_or_an_older_one_opens_the_settings() {
    let _desk = DESK.lock().unwrap_or_else(|e| e.into_inner()); let dir = folder("older"); let new = PathBuf::from(env!("CARGO_BIN_EXE_owl-cursor"));
    for other in [new.clone(), labelled(&dir, [9, 0, 0])] {
        let mut runs = Owl::start(&other, &dir); until("it runs", 10, || runs.runs()); nap(800); assert_eq!(window("OwlCursorSettings"), 0);
        let mut second = Owl::start(&new, &dir); until("the second one leaves", 5, || second.gone()); until("the settings open", 5, || window("OwlCursorSettings") == runs.0.id()); assert!(!runs.gone() && runs.runs());
    }
    let _ = std::fs::remove_dir_all(dir);
}

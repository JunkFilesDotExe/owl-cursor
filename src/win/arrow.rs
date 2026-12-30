//! Hiding the real arrow, and making very sure that it comes back.
//!
//! Windows has no "hide the pointer everywhere" switch, so the arrow, link hand and arrow-with-hourglass
//! are swapped for blank ones. That outlives a crash, so a second copy of this program (the guard) waits
//! for the first to end, for whatever reason, and then puts the user's own pointers back.
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static HIDDEN: AtomicBool = AtomicBool::new(false);
const GUARD_FLAG: &str = "--guard";

/// Reload the user's own pointers from their Windows settings.
pub fn restore() { unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0); } HIDDEN.store(false, Ordering::SeqCst); }
pub fn restore_if_hidden() { if HIDDEN.load(Ordering::SeqCst) { restore(); } }

fn blank_out() -> bool {
    let (and, xor) = ([0xFFu8; 128], [0u8; 128]);
    HIDDEN.store(true, Ordering::SeqCst);
    for id in [OCR_NORMAL, OCR_HAND, OCR_APPSTARTING] {
        unsafe {
            let c = CreateCursor(std::ptr::null_mut(), 0, 0, 32, 32, and.as_ptr().cast(), xor.as_ptr().cast());
            // SetSystemCursor takes ownership of the cursor.
            if c.is_null() || SetSystemCursor(c, id) == 0 { restore(); return false; }
        }
    }
    true
}

/// If this process was started as the guard, do that job and return true.
pub fn run_as_guard() -> bool {
    let mut a = std::env::args().skip(1);
    if a.next().as_deref() != Some(GUARD_FLAG) { return false; }
    if let Some(pid) = a.next().and_then(|p| p.parse::<u32>().ok()) {
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() { WaitForSingleObject(h, INFINITE); CloseHandle(h); }
        }
        restore();
    }
    true
}

pub fn hidden() -> bool { HIDDEN.load(Ordering::SeqCst) }

#[derive(Default)]
pub struct Hider { guard: Option<Child> }
impl Hider {
    fn guarded(&mut self) -> bool {
        if let Some(g) = &mut self.guard { if matches!(g.try_wait(), Ok(None)) { return true; } }
        self.guard = std::env::current_exe().ok().and_then(|exe| Command::new(exe).args([GUARD_FLAG, &std::process::id().to_string()]).spawn().ok());
        self.guard.is_some()
    }
    /// Call regularly. The arrow is only ever hidden while a guard is running.
    pub fn set(&mut self, hide: bool) -> bool {
        let hidden = HIDDEN.load(Ordering::SeqCst);
        if hide && self.guarded() { hidden || blank_out() } else { if hidden { restore(); } false }
    }
}

pub fn install_crash_handlers() {
    unsafe extern "system" fn on_crash(_: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 { restore_if_hidden(); 0 }
    unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(on_crash)); }
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { restore_if_hidden(); old(i); }));
}

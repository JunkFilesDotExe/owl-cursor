//! What the free owl can stand on: the other programs' windows, the taskbar and the screens. It only ever reads where
//! they are. Looked at on the scout's thread; the owl's own thread picks up the result.
use super::wide;
use owl::roam::*;
use std::{ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex}};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

/// Set by the main thread: somebody wants to know, and how big the owl is.
pub static WANTED: AtomicBool = AtomicBool::new(false); pub static SCALE: AtomicU32 = AtomicU32::new(0);
/// How long a look is good for, in milliseconds.
pub static LASTS: AtomicU32 = AtomicU32::new(300);
static SEEN: Mutex<Option<World>> = Mutex::new(None);
/// What is new since the last call.
pub fn news() -> Option<World> { SEEN.lock().unwrap_or_else(|e| e.into_inner()).take() }
pub fn look() { let w = unsafe { World::new(&windows(), &screens(f32::from_bits(SCALE.load(Relaxed)).clamp(0.3, 3.0))) }; *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(w); }

fn area(r: RECT) -> Area { Area { l: r.left as f32, t: r.top as f32, r: r.right as f32, b: r.bottom as f32 } }
fn class_of(h: HWND) -> String { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), 64) }.max(0) as usize; String::from_utf16_lossy(&b[..n]) }

/// The windows that somebody can see, the one in front first.
unsafe fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(h: HWND, all: LPARAM) -> i32 { (*(all as *mut Vec<HWND>)).push(h); 1 }
    let mut all: Vec<HWND> = vec![]; EnumWindows(Some(each), &raw mut all as LPARAM); let front = GetAncestor(GetForegroundWindow(), GA_ROOT);
    all.into_iter().filter_map(|h| {
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 { return None; }
        let (style, ex) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32); if ex & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 { return None; }
        let mut pid = 0; GetWindowThreadProcessId(h, &mut pid); if pid == GetCurrentProcessId() && class_of(h) != "OwlCursorSettings" { return None; }
        // Windows keeps some around that are only pretending to be visible, like those on another virtual desktop.
        let mut cloaked = 0u32; DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4); if cloaked != 0 { return None; }
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class_of(h).as_str()) { return None; }
        // As it looks, without the invisible rim for dragging.
        let mut r: RECT = std::mem::zeroed(); if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut r).cast(), size_of::<RECT>() as u32) != 0 && GetWindowRect(h, &mut r) == 0 { return None; }
        if r.right - r.left < 60 || r.bottom - r.top < 30 { return None; }
        Some(Window { id: h as isize, at: area(r), hosts: style & (WS_CAPTION | WS_THICKFRAME) != 0, active: h == front })
    }).collect()
}
unsafe fn screens(scale: f32) -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> i32 { (*(all as *mut Vec<HMONITOR>)).push(m); 1 }
    let mut all: Vec<HMONITOR> = vec![]; EnumDisplayMonitors(null_mut(), null(), Some(each), &raw mut all as LPARAM);
    // Where the icons by the clock begin.
    let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()); let icons = FindWindowExW(bar, null_mut(), wide("TrayNotifyWnd").as_ptr(), null()); let mut tray: RECT = std::mem::zeroed(); let known = !bar.is_null() && !icons.is_null() && GetWindowRect(icons, &mut tray) != 0 && tray.right > tray.left;
    all.into_iter().filter_map(|m| {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; if GetMonitorInfoW(m, &mut mi) == 0 { return None; }
        let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy); let (all, work) = (area(mi.rcMonitor), area(mi.rcWork));
        let here = known && tray.left as f32 > all.l && tray.right as f32 <= all.r + 1.0 && tray.top as f32 >= work.b - 1.0 && tray.bottom as f32 <= all.b + 1.0;
        Some(Screen { all, work, tray: here.then_some(tray.left as f32), unit: scale * dx as f32 / 96.0 })
    }).collect()
}

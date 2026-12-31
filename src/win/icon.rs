//! The icons drawn while the owl runs, because they follow the colour that somebody has picked.
use super::{layer, settings::THEMES};
use std::ptr::null_mut;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

/// For the caller to destroy.
pub unsafe fn from(px: &Pixmap) -> HICON {
    let (w, h) = (px.width() as i32, px.height() as i32); let (color, bits) = layer::dib(w, h);
    if color.is_null() { return null_mut(); }
    layer::copy_bgra(px, bits);
    let mask = CreateBitmap(w, h, 1, 1, std::ptr::null());
    let i = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
    DeleteObject(mask); DeleteObject(color);
    i
}
/// A window's icons: the small one is for its title bar, the large one for the taskbar and Alt+Tab.
pub unsafe fn wear(h: HWND, theme: usize) {
    let dpi = GetDpiForWindow(h).max(96);
    for (which, size) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
        let i = owl::draw::icon(THEMES[theme].1, GetSystemMetricsForDpi(size, dpi).max(16) as u32).map_or(null_mut(), |p| from(&p));
        if !i.is_null() { put(h, which, i); }
    }
}
pub unsafe fn take_off(h: HWND) { for which in [ICON_SMALL, ICON_BIG] { put(h, which, null_mut()); } }
unsafe fn put(h: HWND, which: u32, i: HICON) { let was = SendMessageW(h, WM_SETICON, which as usize, i as LPARAM) as HICON; if !was.is_null() { DestroyIcon(was); } }

//! The icons drawn while the owl runs, because they follow the colour that somebody has picked.
use super::{layer, settings::THEMES};
use std::ptr::null_mut;
use tiny_skia::Pixmap;
use windows::Win32::{Foundation::PROPERTYKEY, Storage::EnhancedStorage::*, System::Com::StructuredStorage::*, System::Variant::VT_LPWSTR, UI::Shell::{PropertiesSystem::*, SHStrDupW}};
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
/// The taskbar gives a window the icon of a program in the Start menu, unless the window goes by a name of its own. The
/// rest is for somebody who pins it: that starts the owl.
pub unsafe fn name(h: HWND) {
    let Ok(exe) = std::env::current_exe() else { return };
    for (what, is) in [(PKEY_AppUserModel_RelaunchCommand, format!("\"{}\"", exe.display())), (PKEY_AppUserModel_RelaunchDisplayNameResource, "Owl Cursor".into()), (PKEY_AppUserModel_ID, "OwlCursor.Settings".into())] { let _ = say(h, what, Some(&is)); }
}
unsafe fn say(h: HWND, what: PROPERTYKEY, is: Option<&str>) -> windows::core::Result<()> {
    let mut v = PROPVARIANT::default(); if let Some(s) = is { let p = SHStrDupW(&windows::core::HSTRING::from(s))?; let d = &mut *v.Anonymous.Anonymous; d.vt = VT_LPWSTR; d.Anonymous.pwszVal = p; }
    SHGetPropertyStoreForWindow::<IPropertyStore>(windows::Win32::Foundation::HWND(h))?.SetValue(&what, &v)
}
/// A window's icons: the small one is for its title bar, the large one for the taskbar and Alt+Tab.
pub unsafe fn wear(h: HWND, theme: usize) {
    let dpi = GetDpiForWindow(h).max(96);
    for (which, size) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
        let i = owl::draw::icon(THEMES[theme].1, GetSystemMetricsForDpi(size, dpi).max(16) as u32).map_or(null_mut(), |p| from(&p));
        if !i.is_null() { put(h, which, i); }
    }
}
/// Before it closes, or Windows keeps them.
pub unsafe fn take_off(h: HWND) {
    for what in [PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_ID] { let _ = say(h, what, None); }
    for which in [ICON_SMALL, ICON_BIG] { put(h, which, null_mut()); }
}
unsafe fn put(h: HWND, which: u32, i: HICON) { let was = SendMessageW(h, WM_SETICON, which as usize, i as LPARAM) as HICON; if !was.is_null() { DestroyIcon(was); } }

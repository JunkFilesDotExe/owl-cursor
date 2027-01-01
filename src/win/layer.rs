//! A borderless, see-through, always-on-top window that lets every click fall through it.
use std::ptr::null_mut;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct Layer { pub hwnd: HWND, dc: HDC, bmp: HBITMAP, bits: *mut u8, pub pix: Pixmap, shown: bool, at: (i32, i32) }

pub fn dib(w: i32, h: i32) -> (HBITMAP, *mut u8) {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let b = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (b, bits.cast())
    }
}
/// tiny-skia gives premultiplied RGBA, Windows wants premultiplied BGRA.
pub fn copy_bgra(pix: &Pixmap, bits: *mut u8) {
    let src = pix.data();
    let dst = unsafe { std::slice::from_raw_parts_mut(bits, src.len()) };
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) { d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = s[3]; }
}

impl Layer {
    pub fn new(class: *const u16, title: *const u16, inst: HINSTANCE) -> Option<Layer> { Layer::with(WS_EX_TRANSPARENT, class, title, inst) }
    /// One that takes the clicks on whatever is painted.
    pub fn clickable(class: *const u16, title: *const u16, inst: HINSTANCE) -> Option<Layer> { Layer::with(0, class, title, inst) }
    fn with(ex: u32, class: *const u16, title: *const u16, inst: HINSTANCE) -> Option<Layer> {
        unsafe {
            let ex = ex | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(ex, class, title, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null_mut());
            if hwnd.is_null() { return None; }
            Some(Layer { hwnd, dc: CreateCompatibleDC(null_mut()), bmp: null_mut(), bits: null_mut(), pix: Pixmap::new(1, 1)?, shown: false, at: (0, 0) })
        }
    }
    /// Get a clear canvas of the wanted size.
    pub fn begin(&mut self, w: u32, h: u32) -> bool {
        if self.pix.width() == w && self.pix.height() == h && !self.bits.is_null() { self.pix.data_mut().fill(0); return true; }
        let Some(p) = Pixmap::new(w, h) else { return false };
        let (b, bits) = dib(w as i32, h as i32);
        if b.is_null() || bits.is_null() { return false; }
        unsafe { SelectObject(self.dc, b); if !self.bmp.is_null() { DeleteObject(self.bmp); } }
        self.bmp = b; self.bits = bits; self.pix = p;
        true
    }
    /// Show the canvas. False if Windows would not take it.
    pub fn present(&mut self, x: i32, y: i32) -> bool { self.present_faintly(x, y, 255) }
    pub fn present_faintly(&mut self, x: i32, y: i32, solid: u8) -> bool {
        copy_bgra(&self.pix, self.bits); self.at = (x, y); self.fade(solid)
    }
    /// The same picture where it is, more or less solid.
    pub fn fade(&mut self, solid: u8) -> bool {
        let (x, y) = self.at;
        unsafe {
            let (dst, src) = (POINT { x, y }, POINT { x: 0, y: 0 });
            let size = SIZE { cx: self.pix.width() as i32, cy: self.pix.height() as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: solid, AlphaFormat: AC_SRC_ALPHA as u8 };
            if UpdateLayeredWindow(self.hwnd, null_mut(), &dst, &size, self.dc, &src, 0, &blend, ULW_ALPHA) == 0 { return false; }
            if !self.shown { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); self.shown = true; }
        }
        true
    }
    pub fn move_to(&self, x: i32, y: i32) { unsafe { SetWindowPos(self.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOCOPYBITS | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING); } }
    pub fn hide(&mut self) { if self.shown { unsafe { ShowWindow(self.hwnd, SW_HIDE); } self.shown = false; } }
    /// Menus and tooltips open above older windows, so ask for the top again now and then.
    pub fn raise(&self, after: HWND) {
        if self.shown { Layer::raise_window(self.hwnd, after); }
    }
    pub fn raise_window(h: HWND, after: HWND) { unsafe { SetWindowPos(h, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING); } }
}
impl Drop for Layer { fn drop(&mut self) { unsafe { DestroyWindow(self.hwnd); DeleteDC(self.dc); if !self.bmp.is_null() { DeleteObject(self.bmp); } } } }

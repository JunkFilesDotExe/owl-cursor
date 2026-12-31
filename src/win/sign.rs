//! The sign that the owl plants by its tray icon. Unlike the owl it is something to click on.
use super::{app, layer::{self, Layer}, wide};
use owl::draw::Canvas;
use std::ptr::null_mut;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

pub const CLASS: &str = "OwlCursorSign";
const TALL: f32 = 28.0; const AIR: f32 = 8.0; const STICK: f32 = 14.0;

/// Where Windows says the tray icon is. Asked for on the scout's thread, because Explorer has to answer.
#[derive(Clone, Copy)]
pub struct Whereabouts { pub icon: Option<RECT>, pub hides: bool }
pub unsafe fn look(host: HWND) -> Whereabouts {
    let id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: host, uID: 1, guidItem: std::mem::zeroed() };
    // For an icon behind the arrow, Windows 11 gives the arrow's place and S_OK, and Windows 10 the same place and S_FALSE.
    let mut r = std::mem::zeroed::<RECT>(); let ok = Shell_NotifyIconGetRect(&id, &mut r) >= 0 && r.right > r.left && r.bottom > r.top;
    let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..std::mem::zeroed() };
    Whereabouts { icon: ok.then_some(r), hides: SHAppBarMessage(ABM_GETSTATE, &mut bar) as u32 & ABS_AUTOHIDE != 0 }
}
/// The middle of the sign's upper side on the screen, the way its stick points, and how many pixels a unit has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub x: f32, pub y: f32, pub stick: (f32, f32), pub dpi: f32 }
/// Next to the icon, on the inner side of the taskbar, whichever side of the screen that is on. An icon that Windows
/// keeps behind the arrow has the arrow's place. Without a useful answer: the corner of the main screen.
/// `owl` is how tall the owl is, in pixels, because it lands on top.
pub fn place(at: Whereabouts, wide: f32, owl: f32) -> Place { unsafe {
    let icon = at.icon.filter(|_| !at.hides); let c = icon.map(|r| POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 });
    let mon = MonitorFromPoint(c.unwrap_or(POINT { x: 0, y: 0 }), MONITOR_DEFAULTTOPRIMARY); let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; GetMonitorInfoW(mon, &mut mi);
    let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    settle(c.map(|c| (c.x as f32, c.y as f32)), mi.rcMonitor, mi.rcWork, dx as f32 / 96.0, wide, owl)
} }
fn settle(icon: Option<(f32, f32)>, all: RECT, work: RECT, d: f32, wide: f32, owl: f32) -> Place {
    let (l, t, r, b) = (work.left as f32, work.top as f32, work.right as f32, work.bottom as f32); let (half, tall) = (wide * d * 0.5, TALL * d); let gap = 10.0 * d;
    let (cx, cy) = icon.unwrap_or((r, b)); let across = |x: f32| x.clamp(l + half + gap, (r - half - gap).max(l + half + gap)); let down = |y: f32| y.clamp((all.top as f32 + owl).max(t), (b - tall - gap).max(t));
    let put = |x: f32, y: f32, stick| Place { x: x.round(), y: y.round(), stick, dpi: d };
    if icon.is_some() && cy < t { let y = (all.top as f32 + owl).max(t + STICK * d); return put(across(cx), y, (0.0, (y - t) / d + TALL * 0.5)); }
    if icon.is_some() && cx < l { return put(l + STICK * d + half, down(cy - tall * 0.5), (-(wide * 0.5 + STICK), 0.0)); }
    if icon.is_some() && cx >= r { return put(r - STICK * d - half, down(cy - tall * 0.5), (wide * 0.5 + STICK, 0.0)); }
    put(across(cx), b - (STICK + TALL) * d, (0.0, -(STICK + TALL * 0.5)))
}

pub struct Sign { layer: Layer, pub place: Place, pub hot: bool, says: String, wide: f32, at: (i32, i32), lit: bool, font: HFONT, drawn: bool }
impl Drop for Sign { fn drop(&mut self) { unsafe { DeleteObject(self.font); } } }
unsafe fn font(d: f32) -> HFONT { CreateFontW(-(13.0 * d).round() as i32, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, wide("Segoe UI").as_ptr()) }
unsafe fn length(f: HFONT, s: &str) -> i32 { let dc = CreateCompatibleDC(null_mut()); let old = SelectObject(dc, f); let mut z = SIZE { cx: 0, cy: 0 }; let w: Vec<u16> = s.encode_utf16().collect(); GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut z); SelectObject(dc, old); DeleteDC(dc); z.cx }

pub unsafe fn register(inst: HINSTANCE) {
    let name = wide(CLASS); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: name.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_HAND), ..std::mem::zeroed() });
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => if let Some(s) = a.sign() { if !s.hot { s.hot = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } },
        WM_MOUSELEAVE => if let Some(s) = a.sign() { s.hot = false; },
        WM_LBUTTONUP => a.sign_clicked(),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
impl Sign {
    /// `texts` is everything it may ever say, so that it never has to change its size.
    pub unsafe fn new(inst: HINSTANCE, at: Whereabouts, texts: &[&str], owl: f32) -> Option<Sign> {
        // The size is worked out at 100% first, because the place decides which screen it is on.
        let f = font(4.0); let wide_ = texts.iter().map(|t| length(f, t)).max().unwrap_or(0) as f32 / 4.0 + 32.0; DeleteObject(f);
        let place = place(at, wide_, owl); let layer = Layer::clickable(wide(CLASS).as_ptr(), wide("Owl Cursor").as_ptr(), inst)?;
        Some(Sign { layer, place, hot: false, says: String::new(), wide: wide_, at: (i32::MIN, 0), lit: false, font: font(place.dpi), drawn: false })
    }
    /// Show it with the middle of its upper side at this spot, just behind the owl's window.
    pub unsafe fn show(&mut self, owl: HWND, x: f32, y: f32, says: &str, lit: bool) {
        let d = self.place.dpi; let (sx, sy) = self.place.stick; let half = (self.wide * 0.5).max(sx.abs()) + AIR; let (up, low) = ((sy - TALL * 0.5).max(0.0) + AIR, TALL.max(TALL * 0.5 - sy) + AIR);
        let (w, h) = ((half * 2.0 * d).ceil() as u32, ((up + low) * d).ceil() as u32); let at = ((x - half * d).round() as i32, (y - up * d).round() as i32);
        if !self.drawn || self.says != says || self.lit != lit {
            if !self.layer.begin(w, h) { return; }
            Canvas { px: &mut self.layer.pix, ox: half * d, oy: up * d, k: d, alpha: 1.0 }.sign(self.wide, TALL, (sx, sy), lit);
            text(&mut self.layer.pix, self.font, says, ((half - self.wide * 0.5) * d) as i32, (up * d) as i32, (self.wide * d) as i32, (TALL * d) as i32, if lit { 0xffffff } else { 0x4a2c18 });
            self.drawn = self.layer.present(at.0, at.1); self.says = says.into(); self.lit = lit; self.at = at; self.layer.raise(owl);
        } else if at != self.at { self.at = at; self.layer.move_to(at.0, at.1); }
    }
    pub fn hide(&mut self) { self.layer.hide(); self.drawn = false; self.hot = false; }
}
/// Windows writes text without saying how see-through it is. So write it in white on black, and take the brightness for that.
unsafe fn text(px: &mut Pixmap, f: HFONT, s: &str, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
    let (b, bits) = layer::dib(w, h); if b.is_null() { return; }
    let dc = CreateCompatibleDC(null_mut()); let (ob, of) = (SelectObject(dc, b), SelectObject(dc, f)); SetTextColor(dc, 0xffffff); SetBkMode(dc, TRANSPARENT as i32);
    let mut r = RECT { left: 0, top: 0, right: w, bottom: h }; let t: Vec<u16> = s.encode_utf16().collect(); DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX); GdiFlush();
    let ink = std::slice::from_raw_parts(bits, (w * h * 4) as usize); let (pw, ph) = (px.width() as i32, px.height() as i32); let d = px.data_mut(); let c = [rgb >> 16, rgb >> 8 & 255, rgb & 255, 255];
    for j in 0..h.min(ph - y) { for i in 0..w.min(pw - x) { let a = ink[((j * w + i) * 4 + 1) as usize] as u32; if a == 0 { continue; } let o = (((y + j) * pw + x + i) * 4) as usize; for n in 0..4 { d[o + n] = ((c[n] * a + d[o + n] as u32 * (255 - a) + 127) / 255) as u8; } } }
    SelectObject(dc, ob); SelectObject(dc, of); DeleteDC(dc); DeleteObject(b);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The sign stands inside the screen, clear of the taskbar, with room above it for the owl, wherever the taskbar is.
    #[test]
    fn stands_by_the_taskbar_on_any_side() {
        let all = RECT { left: -1920, top: 0, right: 0, bottom: 1080 }; let w = 110.0;
        for d in [1.0f32, 1.5, 2.0] { for owl in [50.0f32, 120.0, 300.0] { let bar = (48.0 * d) as i32;
            for (work, icon) in [(RECT { bottom: 1080 - bar, ..all }, Some((-200.0, 1060.0))), (RECT { bottom: 1080 - bar, ..all }, Some((-2.0, 1060.0))), (RECT { top: bar, ..all }, Some((-200.0, 20.0))), (RECT { left: -1920 + bar, ..all }, Some((-1900.0, 1000.0))), (RECT { right: -bar, ..all }, Some((-20.0, 1070.0))), (RECT { left: -1920 + bar, ..all }, Some((-1900.0, 5.0))), (all, None), (all, Some((-50.0, 1070.0)))] {
                let p = settle(icon, all, work, d, w, owl); let half = w * d * 0.5;
                assert!(p.x - half >= work.left as f32 && p.x + half <= work.right as f32 && p.y >= work.top as f32 && p.y + TALL * d <= work.bottom as f32, "{p:?} in {}..{} {}..{}", work.left, work.right, work.top, work.bottom);
                assert!(p.y - all.top as f32 >= owl - 1.0, "no room for the owl: {p:?}");
            }
        } }
    }
}

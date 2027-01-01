//! The settings window: ordinary Windows controls, next to an owl in the chosen colour that watches the pointer.
//!
//! Every change takes effect at once, so there is nothing to confirm. The window exists only while it is open.
use super::{app, card::State, id, lang, layer, settings::*, updater::Answer, wide, App};
use owl::{draw::*, rig::*};
use std::ptr::{null, null_mut};
use std::time::Instant;
use tiny_skia::{Color, Pixmap};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

pub const CLASS: &str = "OwlCursorSettings";
const REBUILD: u32 = WM_APP + 1;
const TBM_GETPOS: u32 = WM_USER; // missing from windows-sys
const COLOUR: i32 = 10; const SIZE_BAR: i32 = 11; const LANGUAGE: i32 = 12; const FAST: i32 = 13; const YARN: i32 = 14; const HIDE: i32 = 15; const AUTO: i32 = 16; const CARD: i32 = 17; const SMOOTH: i32 = 18; const CHECK: i32 = 19; const HOLIDAYS: i32 = 32; const CHECK_NOTE: i32 = 33; const CHECK_NOW: i32 = 34;
const KEY: i32 = 20; const FREE: i32 = 42; const MISCHIEF: i32 = 43; const DISTANCE: i32 = 40; const SIDE: i32 = 41; const NOTE: i32 = 30; const COST: i32 = 31;
/// Layout, in units of 1/96 inch.
const STRIP: i32 = 190; const WIDE: i32 = 560; const TALL: i32 = 692;

pub struct Panel { pub hwnd: HWND, dpi: i32, fonts: [HFONT; 2], look: (f32, f32), worn: Option<usize>, born: Instant, focus: HWND, pix: Pixmap, dc: HDC, bmp: HBITMAP, bits: *mut u8, pose: [f32; N], drawn: Option<Look>, on_card: bool, list: owl::shapes::Shapes }
impl Drop for Panel { fn drop(&mut self) { unsafe { for f in self.fonts { DeleteObject(f); } DeleteDC(self.dc); if !self.bmp.is_null() { DeleteObject(self.bmp); } } } }

pub unsafe fn register(inst: HINSTANCE) {
    let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES | ICC_HOTKEY_CLASS | ICC_STANDARD_CLASSES };
    InitCommonControlsEx(&icc);
    let name = wide(CLASS);
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: name.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(inst, 1 as _), hbrBackground: GetStockObject(WHITE_BRUSH), ..std::mem::zeroed() });
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, w, l) };
    if !a.panel.as_ref().is_some_and(|p| p.hwnd == h) { return DefWindowProcW(h, m, w, l); }
    match m {
        WM_COMMAND => a.panel_changed((w & 0xFFFF) as i32, (w >> 16) as u32),
        WM_HSCROLL => {
            let at = SendMessageW(l as HWND, TBM_GETPOS, 0, 0);
            match GetDlgCtrlID(l as HWND) { DISTANCE => { a.set.distance = at as u16 * 5; a.ring.show(); a.show_place(); } SIDE => { a.set.loose = at == 24; if !a.set.loose { a.set.side = at as u16 * 15 % 360; } a.ring.show(); a.show_place(); } _ => { a.set.scale = at as f32 * 0.05; a.show_scale(); } }
            if (w & 0xFFFF) as u32 == TB_ENDTRACK { a.save(); }
        }
        WM_TIMER => { a.show_preview(); if a.meter.look() { a.show_cost(); } }
        WM_PAINT => { let theme = THEMES[a.set.theme].1; a.panel.as_mut().unwrap().paint(theme); }
        WM_CTLCOLORSTATIC => { SetTextColor(w as HDC, if GetDlgCtrlID(l as HWND) == NOTE || GetDlgCtrlID(l as HWND) == CHECK_NOTE || GetDlgCtrlID(l as HWND) == COST { 0x6b5f56 } else { 0x2a211c }); SetBkMode(w as HDC, TRANSPARENT as i32); return GetStockObject(WHITE_BRUSH) as LRESULT; }
        // Dragging the window takes over the message loop; keep the owl alive meanwhile.
        WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => super::lend_loop(a.host, true),
        WM_EXITSIZEMOVE | WM_EXITMENULOOP => super::lend_loop(a.host, false),
        WM_ACTIVATE => { let p = a.panel.as_mut().unwrap(); if w & 0xFFFF == 0 { p.focus = GetFocus(); } else if !p.focus.is_null() { SetFocus(p.focus); } }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT); let p = a.panel.as_mut().unwrap(); p.dpi = (w & 0xFFFF) as i32; p.worn = None;
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); a.fill_panel();
        }
        REBUILD => a.fill_panel(),
        WM_CLOSE => { a.card.end_preview(); a.panel = None; super::icon::take_off(h); if a.asked != Some(Answer::Asking) { a.asked = None; } DestroyWindow(h); a.settings_closed(); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

impl Panel {
    fn px(&self, v: i32) -> i32 { (v * self.dpi + 48) / 96 }
    unsafe fn kid(&self, i: i32) -> HWND { GetDlgItem(self.hwnd, i) }

    /// The size of the strip that the owl is on, where on it the owl stands, and how big it is.
    fn strip(&self) -> (i32, i32, f32, f32, f32) { let (w, h) = (self.px(STRIP), self.px(TALL)); (w, h, w as f32 * 0.5, h as f32 * 0.66, self.dpi as f32 / 96.0 * 1.85) }
    /// Look at the pointer, breathe, and blink now and then.
    unsafe fn move_owl(&mut self) {
        let (_, _, ox, oy, k) = self.strip(); let mut at = POINT { x: 0, y: 0 }; GetCursorPos(&mut at); ScreenToClient(self.hwnd, &mut at);
        let aim = |v: f32| (v / (260.0 * k)).clamp(-1.0, 1.0); let (tx, ty) = (aim(at.x as f32 - ox), aim(oy - 62.0 * k - at.y as f32));
        self.look = (lerp(self.look.0, tx, 0.22), lerp(self.look.1, ty, 0.22));
        let mut x = REST; let (gx, gy) = self.look; let t = self.born.elapsed().as_secs_f32();
        x[YAW] = gx * 0.45; x[HYAW] = gx * 1.0; x[HPITCH] = -gy * 0.4; x[GX] = gx; x[GY] = gy; x[SQUASH] = (t * 2.2).sin() * 0.012;
        if t % 4.3 > 4.15 { x[LID] = 1.0; }
        self.pose = x;
    }
    /// The strip and, unless the graphics card draws it, the owl on it.
    unsafe fn paint(&mut self, theme: Theme) {
        let (w, h, ox, oy, k) = self.strip();
        let mut ps = std::mem::zeroed(); let dc = BeginPaint(self.hwnd, &mut ps);
        if self.pix.width() as i32 != w || self.bmp.is_null() {
            let (b, bits) = layer::dib(w, h);
            if let (false, Some(p)) = (b.is_null(), Pixmap::new(w as u32, h as u32)) { SelectObject(self.dc, b); if !self.bmp.is_null() { DeleteObject(self.bmp); } (self.bmp, self.bits, self.pix) = (b, bits, p); }
        }
        if !self.bmp.is_null() {
            self.pix.fill(Color::from_rgba8(222, 228, 236, 255));
            if !self.on_card { draw_owl(&mut Canvas { px: &mut self.pix, ox, oy, k, alpha: 1.0 }, &self.pose, theme, &[]); }
            layer::copy_bgra(&self.pix, self.bits);
            BitBlt(dc, 0, 0, w, h, self.dc, 0, 0, SRCCOPY);
        }
        EndPaint(self.hwnd, &ps);
    }
}

impl App {
    pub unsafe fn open_panel(&mut self) {
        if let Some(p) = &self.panel { SetForegroundWindow(p.hwnd); return; }
        if self.open_page() { return; }
        self.set.settled = true; // these controls have no such choice: it is in the icon's menu
        let mut at = POINT { x: 0, y: 0 }; GetCursorPos(&mut at);
        let mon = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96, 96); GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; GetMonitorInfoW(mon, &mut mi);
        let dpi = dx as i32; let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let mut r = RECT { left: 0, top: 0, right: (WIDE * dpi + 48) / 96, bottom: (TALL * dpi + 48) / 96 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dx);
        let (w, h, a) = (r.right - r.left, r.bottom - r.top, mi.rcWork);
        let hwnd = CreateWindowExW(0, wide(CLASS).as_ptr(), wide("Owl Cursor").as_ptr(), style, (a.left + a.right - w) / 2, ((a.top + a.bottom - h) / 2).max(a.top), w, h, null_mut(), null_mut(), self.inst, null());
        let Some(pix) = Pixmap::new(1, 1) else { return }; if hwnd.is_null() { return; }
        self.panel = Some(Panel { hwnd, dpi, fonts: [null_mut(); 2], look: (0.0, 0.0), worn: None, born: Instant::now(), focus: null_mut(), pix, dc: CreateCompatibleDC(null_mut()), bmp: null_mut(), bits: null_mut(), pose: REST, drawn: None, on_card: false, list: Default::default() });
        super::icon::name(hwnd); self.fill_panel(); self.show_preview();
        SetTimer(hwnd, 1, 33, None); ShowWindow(hwnd, SW_SHOW); SetForegroundWindow(hwnd);
        // After an update Windows does not let it come to the front. This puts it above the others all the same.
        if GetForegroundWindow() != hwnd { for z in [HWND_TOPMOST, HWND_NOTOPMOST] { SetWindowPos(hwnd, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    }

    /// Put the controls in: when it opens, and again when the language or the scaling changes.
    unsafe fn fill_panel(&mut self) {
        let words = lang::resolve(self.set.lang).words(); let inst = self.inst; let Some(p) = &mut self.panel else { return };
        loop { let k = GetWindow(p.hwnd, GW_CHILD); if k.is_null() { break; } DestroyWindow(k); }
        for (f, (size, weight)) in p.fonts.iter_mut().zip([(12, 400), (12, 600)]) {
            if !f.is_null() { DeleteObject(*f); }
            *f = CreateFontW(-(size * p.dpi + 48) / 96, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide("Segoe UI").as_ptr());
        }
        SetWindowTextW(p.hwnd, wide(&format!("Owl Cursor {}: {}", env!("CARGO_PKG_VERSION"), words.settings.trim_end_matches('…').to_lowercase())).as_ptr());
        let put = |class: *const u16, text: &str, style: u32, at: (i32, i32, i32, i32), i: i32, bold: bool| {
            let h = CreateWindowExW(0, class, wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, p.px(at.0), p.px(at.1), p.px(at.2), p.px(at.3), p.hwnd, i as isize as HMENU, inst, null());
            SendMessageW(h, WM_SETFONT, p.fonts[bold as usize] as usize, 1); h
        };
        let (label, button, combo) = (wide("STATIC"), wide("BUTTON"), wide("COMBOBOX"));
        let (x, x2, w, w2) = (STRIP + 24, STRIP + 142, WIDE - STRIP - 48, WIDE - STRIP - 142 - 24);
        let mut y = 16;
        for (i, name, choices) in [(COLOUR, words.colour, &words.themes[..]), (LANGUAGE, words.language, &[words.automatic, "English", "Русский"][..])] {
            put(label.as_ptr(), name, 0, (x, y + 4, 116, 20), -1, false);
            let c = put(combo.as_ptr(), name, WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, (x2, y, w2, 200), i, false);
            for s in choices { SendMessageW(c, CB_ADDSTRING, 0, wide(s).as_ptr() as LPARAM); }
            y += 29;
        }
        put(label.as_ptr(), words.size, 0, (x, y + 4, 90, 20), -1, false);
        put(label.as_ptr(), "", 0, (x2 + w2 - 40, y + 4, 40, 20), SIZE_BAR + 100, false);
        let bar = put(TRACKBAR_CLASSW, words.size, WS_TABSTOP | TBS_NOTICKS | TBS_HORZ, (x2 - 6, y, w2 - 40, 28), SIZE_BAR, false);
        SendMessageW(bar, TBM_SETRANGE, 0, (8 | 40 << 16) as LPARAM); // 40% to 200%, in steps of 5%
        SendMessageW(bar, TBM_SETPAGESIZE, 0, 4); SendMessageW(bar, WM_CHANGEUISTATE, 1 | 1 << 16, 0); // no dotted frame
        y += 27;
        for (i, name, most) in [(DISTANCE, words.distance, FARTHEST as i32 / 5), (SIDE, words.side, 24 /* one past the last: any */)] {
            put(label.as_ptr(), name, 0, (x, y + 4, 112, 20), -1, false); put(label.as_ptr(), "", 0, (x2 + w2 - 82, y + 4, 82, 20), i + 100, false);
            let bar = put(TRACKBAR_CLASSW, name, WS_TABSTOP | TBS_NOTICKS | TBS_HORZ, (x2 - 6, y, w2 - 82, 28), i, false);
            SendMessageW(bar, TBM_SETRANGE, 0, (most << 16) as LPARAM); SendMessageW(bar, TBM_SETPAGESIZE, 0, 3); SendMessageW(bar, WM_CHANGEUISTATE, 1 | 1 << 16, 0); y += 27;
        }
        y += 3;
        let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
        put(button.as_ptr(), words.fast, check, (x, y, w, 20), FAST, false);
        put(label.as_ptr(), words.fast_note, 0, (x + 17, y + 21, w - 17, 34), NOTE, false); y += 56;
        put(button.as_ptr(), words.smooth, check, (x, y, w, 20), SMOOTH, false);
        put(label.as_ptr(), words.smooth_note, 0, (x + 17, y + 21, w - 17, 34), NOTE, false); y += 56;
        put(button.as_ptr(), words.card, check, (x, y, w, 20), CARD, false);
        put(label.as_ptr(), "", 0x80 /* a card may have an & in its name */, (x + 17, y + 21, w - 17, 34), COST, false); y += 58;
        put(button.as_ptr(), words.yarn, check, (x, y, w / 2, 20), YARN, false); put(button.as_ptr(), words.holidays, check, (x + w / 2, y, w / 2, 20), HOLIDAYS, false); y += 23;
        for (i, name) in [(FREE, words.free), (HIDE, words.hide_arrow), (AUTO, words.autostart)] { put(button.as_ptr(), name, check, (x, y, w, 20), i, false); y += 23;
            if i == FREE { put(label.as_ptr(), words.mischief, 0, (x + 17, y + 3, 100, 20), -1, false); let c = put(combo.as_ptr(), words.mischief, WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, (x2, y, w2, 200), MISCHIEF, false); for s in &words.levels { SendMessageW(c, CB_ADDSTRING, 0, wide(s).as_ptr() as LPARAM); } y += 29; }
        }
        put(button.as_ptr(), words.check, check, (x, y, w - 96, 20), CHECK, false); put(label.as_ptr(), words.check_note, 0, (x + 17, y + 21, w - 17, 18), CHECK_NOTE, false); put(button.as_ptr(), words.check_now, WS_TABSTOP | BS_PUSHBUTTON as u32, (x + w - 88, y - 4, 88, 24), CHECK_NOW, false); y += 43;
        y += 3;
        put(label.as_ptr(), words.keys, 0, (x, y, w, 20), -1, true); y += 26;
        for (i, name) in words.key_names.iter().enumerate() {
            put(label.as_ptr(), name, 0, (x, y + 3, 116, 20), -1, false);
            let k = put(HOTKEY_CLASSW, name, WS_TABSTOP | WS_BORDER, (x2, y, w2, 22), KEY + i as i32, false);
            // A letter alone, or with Shift, would be taken away from ordinary typing: add Ctrl and Alt to those.
            SendMessageW(k, HKM_SETRULES, (HKCOMB_NONE | HKCOMB_S) as usize, (HOTKEYF_CONTROL | HOTKEYF_ALT) as LPARAM); y += 26;
        }
        put(label.as_ptr(), words.keys_note, 0, (x, y + 2, w - 92, 48), NOTE, false);
        put(button.as_ptr(), words.close, WS_TABSTOP | BS_PUSHBUTTON as u32, (x + w - 82, TALL - 44, 82, 26), IDCANCEL, false);
        p.focus = p.kid(COLOUR);
        self.show_panel(); self.show_answer(); self.tell_keys(false); self.show_cost();
        if let Some(p) = &self.panel { InvalidateRect(p.hwnd, null(), 1); }
    }

    /// The owl beside the controls. When the card draws the other one, it draws this one too.
    unsafe fn show_preview(&mut self) {
        let theme = THEMES[self.set.theme].1; let Some(p) = &mut self.panel else { return }; p.move_owl();
        if p.worn != Some(self.set.theme) { p.worn = Some(self.set.theme); super::icon::wear(p.hwnd, self.set.theme); }
        p.pose[HAT] = self.owl.hat as u8 as f32;
        let (w, h, ox, oy, k) = p.strip(); let look = Look { pose: p.pose, at: (ox, oy), k, theme, marker: None, bits: false };
        if p.on_card == (self.card.state == State::On) && p.drawn.as_ref().is_some_and(|d| d.same(&look)) { return; }
        let was = p.on_card; list_owl(&mut p.list, (w as u32, h as u32), (ox, oy, k), &p.pose, theme, &[], None);
        p.on_card = self.card.preview(p.hwnd, w as u32, h as u32, &p.list); p.drawn = Some(look);
        if !p.on_card || !was { let r = RECT { left: 0, top: 0, right: w, bottom: h }; InvalidateRect(p.hwnd, &r, 0); }
    }
    /// Make the controls say what the settings are.
    pub unsafe fn show_panel(&self) {
        let Some(p) = &self.panel else { return };
        SendMessageW(p.kid(COLOUR), CB_SETCURSEL, self.set.theme, 0); SendMessageW(p.kid(LANGUAGE), CB_SETCURSEL, self.set.lang, 0); SendMessageW(p.kid(MISCHIEF), CB_SETCURSEL, self.set.mischief, 0); EnableWindow(p.kid(MISCHIEF), self.set.free as i32);
        SendMessageW(p.kid(SIZE_BAR), TBM_SETPOS, 1, (self.set.scale * 20.0).round() as LPARAM); self.show_scale();
        SendMessageW(p.kid(DISTANCE), TBM_SETPOS, 1, (self.set.distance / 5) as LPARAM); SendMessageW(p.kid(SIDE), TBM_SETPOS, 1, if self.set.loose { 24 } else { self.set.side / 15 } as LPARAM); self.show_place();
        for (i, on) in [(FAST, self.set.fast), (SMOOTH, self.set.smooth), (CARD, self.set.card), (YARN, self.set.yarn), (HIDE, self.set.hide_arrow), (AUTO, autostart()), (CHECK, self.set.check_updates), (HOLIDAYS, self.set.holidays), (FREE, self.set.free)] { SendMessageW(p.kid(i), BM_SETCHECK, on as usize, 0); }
        for (i, k) in self.set.keys.iter().enumerate() { SendMessageW(p.kid(KEY + i as i32), HKM_SETHOTKEY, *k as usize, 0); }
    }
    /// What came of "Check now", in place of the note under it.
    pub unsafe fn show_answer(&self) {
        let (Some(p), Some(a)) = (&self.panel, self.asked) else { return }; let w = lang::resolve(self.set.lang).words();
        let text = match a { Answer::Asking => w.answers[0].into(), Answer::Newest => w.answers[1].into(), Answer::Silence => w.answers[2].into(), Answer::Newer(v) => (w.is_here)(&v.to_string()) };
        SetWindowTextW(p.kid(CHECK_NOTE), wide(&text).as_ptr()); EnableWindow(p.kid(CHECK_NOW), (a != Answer::Asking) as i32);
    }
    unsafe fn show_scale(&self) { if let Some(p) = &self.panel { SetWindowTextW(p.kid(SIZE_BAR + 100), wide(&format!("{:.0}%", self.set.scale * 100.0)).as_ptr()); } }

    unsafe fn show_place(&self) {
        let Some(p) = &self.panel else { return }; let w = lang::resolve(self.set.lang).words(); let (free, on) = (!self.set.hide_arrow, self.set.distance > 0 || self.set.loose);
        SetWindowTextW(p.kid(DISTANCE + 100), wide(&if on { self.set.distance.to_string() } else { w.on_arrow.into() }).as_ptr()); SetWindowTextW(p.kid(SIDE + 100), wide(if self.set.loose { w.any_side } else { w.sides[(self.set.side as usize + 22) / 45 % 8] }).as_ptr());
        EnableWindow(p.kid(DISTANCE), free as i32); EnableWindow(p.kid(SIDE), (free && on) as i32);
    }

    /// Who draws, and what it costs: the numbers to compare by switching the box above on and off.
    unsafe fn show_cost(&self) {
        if let Some(p) = &self.panel { SetWindowTextW(p.kid(COST), wide(&self.cost_text()).as_ptr()); }
    }
    pub unsafe fn cost_text(&self) -> String {
        let w = lang::resolve(self.set.lang).words(); let m = &self.meter;
        let why = match self.card.state { State::None => w.no_card, State::Lost => w.lost_card, _ => "" };
        let who = if self.card.state == State::On { self.card.name() } else { w.processor };
        let load = self.card.busy().filter(|_| self.card.state == State::On).map(|ms| format!(", {:.1}% {}", ms * m.fps * 0.1, w.of_card)).unwrap_or_default();
        if m.fps == 0.0 { format!("{why}{who}") } else { format!("{why}{who}: {:.0} {}, {:.1}% {}{load}, {:.0} {}", m.fps, w.fps, m.core, w.of_core, m.memory, w.mb) }
    }
    unsafe fn panel_changed(&mut self, i: i32, what: u32) {
        let Some(p) = &self.panel else { return }; let (kid, hwnd) = (p.kid(i), p.hwnd);
        let picked = || SendMessageW(kid, CB_GETCURSEL, 0, 0).max(0) as usize;
        match (i, what) {
            (IDCANCEL, _) => { PostMessageW(hwnd, WM_CLOSE, 0, 0); }
            (COLOUR, CBN_SELCHANGE) => self.chosen(id::THEME + picked()),
            (MISCHIEF, CBN_SELCHANGE) => self.chosen(id::MISCHIEF + picked()),
            (LANGUAGE, CBN_SELCHANGE) => { self.chosen(id::LANG + picked()); PostMessageW(hwnd, REBUILD, 0, 0); }
            (FAST, BN_CLICKED) => self.chosen(id::FAST), (SMOOTH, BN_CLICKED) => self.chosen(id::SMOOTH), (CARD, BN_CLICKED) => self.chosen(id::CARD), (YARN, BN_CLICKED) => self.chosen(id::YARN),
            (HIDE, BN_CLICKED) => self.chosen(id::HIDE_ARROW), (AUTO, BN_CLICKED) => self.chosen(id::AUTOSTART), (CHECK, BN_CLICKED) => self.chosen(id::CHECK), (CHECK_NOW, BN_CLICKED) => self.chosen(id::CHECK_NOW), (HOLIDAYS, BN_CLICKED) => self.chosen(id::HOLIDAYS), (FREE, BN_CLICKED) => self.chosen(id::FREE),
            (k, EN_CHANGE) if (KEY..KEY + self.set.keys.len() as i32).contains(&k) => {
                let v = SendMessageW(kid, HKM_GETHOTKEY, 0, 0) as u16;
                // Letting go of the keys counts as a change too; and Ctrl or Alt alone is only the beginning of one.
                if (v != 0 && v & 0xFF == 0) || v == self.set.keys[(k - KEY) as usize] { return; }
                self.set.keys[(k - KEY) as usize] = v; self.set_keys(); self.tell_keys(false); self.save();
            }
            _ => {}
        }
    }

    // --- shortcuts ---
    /// Ask Windows to tell us about these combinations and nothing else. The app never watches the keyboard.
    pub unsafe fn set_keys(&mut self) {
        for (i, k) in self.set.keys.iter().enumerate() {
            UnregisterHotKey(self.host, i as i32 + 1);
            let (vk, f) = ((k & 0xFF) as u32, (k >> 8) as u32);
            let mods = [(HOTKEYF_SHIFT, MOD_SHIFT), (HOTKEYF_CONTROL, MOD_CONTROL), (HOTKEYF_ALT, MOD_ALT)].iter().filter(|m| f & m.0 != 0).fold(MOD_NOREPEAT, |a, m| a | m.1);
            // Nothing to send to bed: then that one is left for others.
            let off = i == 3 && !(self.set.free && self.set.mischief > 0);
            self.keys_taken[i] = vk != 0 && !off && RegisterHotKey(self.host, i as i32 + 1, mods, vk) == 0;
        }
    }
    pub unsafe fn drop_keys(&self) { for i in 0..self.set.keys.len() { UnregisterHotKey(self.host, i as i32 + 1); } }
    unsafe fn tell_keys(&self, refused: bool) {
        let Some(p) = &self.panel else { return }; let w = lang::resolve(self.set.lang).words();
        // The note under the shortcuts is the last one with this number.
        let (mut last, mut h) = (null_mut(), GetWindow(p.hwnd, GW_CHILD));
        while !h.is_null() { if GetDlgCtrlID(h) == NOTE { last = h; } h = GetWindow(h, GW_HWNDNEXT); }
        SetWindowTextW(last, wide(if refused || self.keys_taken.contains(&true) { w.keys_taken } else { w.keys_note }).as_ptr());
    }
    pub unsafe fn key_pressed(&mut self, i: usize) {
        // While the keys go into one of the boxes they are not meant yet; and if they do something already, say so.
        if let Some(p) = &self.panel { let f = GetFocus(); if !f.is_null() && (0..self.set.keys.len()).any(|n| p.kid(KEY + n as i32) == f) { self.tell_keys(f != p.kid(KEY + i as i32 - 1)); return; } }
        match i {
            1 => self.chosen(id::PAUSE), 3 => self.call(), 4 => self.to_bed(),
            2 if !self.paused => { let n = self.last.elapsed().subsec_nanos() as usize / 100 + self.last_input as usize; self.owl.play(owl::TRICKS[n % owl::TRICKS.len()].1); if let Some(r) = &mut self.free.roam { r.stay(5.0); } }
            _ => {}
        }
    }
}
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

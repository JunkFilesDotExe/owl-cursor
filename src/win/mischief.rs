//! What the free owl's pranks do to a real desktop: pictures that lie around and go away by themselves, small windows
//! of its own, and the pointer, which it holds on to by putting it back where its feet are. Nobody else's window is
//! ever touched, and every click goes through to where it was meant, except while the pointer is being carried off:
//! then a click hits nothing, and the owl lets go.
use super::{app, dev, lang, layer::{self, Layer}, scout, settings::THEMES, wide, App, Yarn, BORROWED};
use owl::{draw::*, math::smooth, mischief::*, note, roam::World, Trick};
use std::{ptr::{null, null_mut}, sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
use tiny_skia::{Color, Pixmap};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

pub const NOTE: &str = "OwlCursorNote";
enum Kind { Feather { to: f32, vx: f32, sway: f32 }, Print, Thread(Vec<(f32, f32)>) }
/// Something that the owl left lying around.
struct Litter { layer: Layer, kind: Kind, at: (f32, f32), rot: f32, k: f32, age: f32, life: f32, theme: Theme, drawn: bool, lights: bool }
const MOST: usize = 150; const FADE: f32 = 1.6;
struct Note { hwnd: HWND, what: usize }

#[derive(Default)]
pub struct Pranks {
    pub mind: Option<Mischief>, litter: Vec<Litter>, notes: Vec<Note>, told: Vec<usize>, /** The window it is dragging, and from which side. */ pulls: Option<(HWND, f32)>,
    muddy: bool, planted: [bool; 2], last_print: (f32, f32), /** The ball, while the owl rolls it along. */ pub ball: Option<(f32, f32)>, rolls: bool, pub rolled: Option<Instant>, laid: Vec<(f32, f32)>, /** The end of the yarn, from there to the ball. */ tail: Option<Layer>, length: f32, left_foot: bool,
    /** Where the pointer was put last, while the owl has it. */ pinned: Option<(i32, i32)>, /** Catches the clicks meanwhile. */ shield: Option<Layer>, pub shielded: Option<Instant>, wanted: Option<Prank>,
}

impl Pranks { pub fn shield_down(&mut self) { self.shield = None; self.shielded = None; } }

impl App {
    /// Is it in the middle of something?
    pub fn at_mischief(&self) -> bool { self.free.pranks.mind.as_ref().is_some_and(|m| m.busy()) }
    /// Nothing that lies around is still moving.
    pub fn litter_still(&self) -> bool { !self.at_mischief() && self.free.pranks.litter.iter().all(|l| l.drawn && l.age < l.life - FADE) }
    /// Dev mode asks for one.
    pub fn wish(&mut self, p: Prank) { self.free.pranks.wanted = Some(p); }

    /// One frame of it. Gives back where the owl wants to be if it is up to something, and whether it has hold of the pointer.
    pub unsafe fn misbehave(&mut self, now: Instant, dt: f32, u: f32, (px, py): (i32, i32), world: &World, heard: &super::Heard, idle: f32) -> Option<((f32, f32), bool)> {
        let level = LEVELS[self.set.mischief].1; let asked = self.free.pranks.wanted.is_some(); if level == Level::Good && !asked && self.free.pranks.mind.is_none() { return None; }
        // A film or a game gets a clean screen.
        if scout::WATCHING.load(Relaxed) || world.film { self.end_mischief(); return None; }
        let in_reach = self.in_reach(now); let typing = now - self.last_key < Duration::from_secs(4); let met = self.news.as_ref().is_some_and(|n| !matches!(n.stage, super::errand::Stage::Resting | super::errand::Stage::Letter(_)));
        let busy = met || self.introducing(); let p = &mut self.free.pranks; let seed = std::process::id() ^ self.last_input ^ now.elapsed().subsec_nanos();
        let m = p.mind.get_or_insert_with(|| { let mut m = Mischief::new(seed); m.level = level; m }); m.hurry = dev::var("OWL_MISCHIEF").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        if m.level != level { let up = level > m.level; m.level = level; if !m.busy() { m.soon(up); } }
        let was = p.pinned.unwrap_or((px, py)); let pressed = heard.clicks.iter().any(|c| *c > 0);
        // What the mouse itself says counts too: at the edge of the screen the pointer cannot follow.
        let (moved, said) = (((px - was.0) as f32, (py - was.1) as f32), heard.moved); let pull = if !m.holds { (0.0, 0.0) } else if said.0.hypot(said.1) > moved.0.hypot(moved.1) { said } else { moved };
        let scale = world.yards.first().map_or(1.0, |_| self.dpi); let size = note_size(scale);
        let s = Scene { world, pointer: (px as f32, py as f32), pull, pressed, in_reach, idle, typing, busy, unit: u, notes: p.notes.len(), note: (size.0 as f32, size.1 as f32) };
        if let Some(w) = p.wanted { if !busy && !m.busy() && (w != Prank::Grab || in_reach) { p.wanted = None; m.begin(w, &s, &self.owl); } }
        let mut deeds = vec![]; let on = m.step(dt, &s, &self.owl, &mut deeds); let (at, holds, way) = (m.point(), m.holds, m.way);
        for a in deeds { self.act(a, u, way, scale); }
        if level == Level::Good && !on { self.free.pranks.mind = None; }
        let holds = holds && self.free.pranks.mind.as_ref().is_some_and(|m| m.holds); on.then_some((at, holds))
    }
    /// May the owl have the pointer now? Not while somebody is doing something with it, nor while a program has hidden it
    /// or keeps it in a place of its own, as games do.
    unsafe fn in_reach(&self, now: Instant) -> bool {
        let mut c: RECT = std::mem::zeroed(); let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)); let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let free = GetClipCursor(&mut c) == 0 || (c.right - c.left >= w && c.bottom - c.top >= h && c.left <= x && c.top <= y);
        free && self.cursor_gone.is_none() && !self.held.contains(&true) && now - self.last_raw_click > Duration::from_millis(1300) && !self.menu && !BORROWED.load(Relaxed) && self.panel.is_none() && self.page.is_none() && !self.free.under_hand
    }
    unsafe fn act(&mut self, a: Deed, u: f32, way: (f32, f32), scale: f32) {
        match a {
            Deed::Trick(t) => self.owl.play(t),
            Deed::Shed(n) => for i in 0..n {
                let mut r = || { self.free.pranks.length = (self.free.pranks.length * 7.13 + 0.377 + i as f32 * 0.19).fract(); self.free.pranks.length }; let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                let at = (self.owl.x + s * (22.0 + 26.0 * r()) * u, self.owl.y - (28.0 + 34.0 * r()) * u); let kind = Kind::Feather { to: self.owl.y + (26.0 + 74.0 * r()) * u, vx: s * (30.0 + 90.0 * r()) * u, sway: r() * 6.0 }; let rot = r() * 6.0; self.leave(kind, at, rot, u * 1.25, 42.0);
            },
            Deed::Mud(on) => { self.free.pranks.muddy = on; self.free.pranks.last_print = (-9e9, 0.0); }
            Deed::Yarn(on) => {
                if on { let old = self.yarn.take().filter(|y| y.placed); self.yarn = old.or_else(|| Yarn::new(self.inst)); self.free.pranks.laid.clear(); self.free.pranks.ball = Some((self.owl.x + 30.0 * u, self.owl.y)); }
                else if let (true, Some(y)) = (self.free.pranks.rolls, &mut self.yarn) { (y.vx, y.vy) = (way.0 * 420.0 * self.dpi, way.1 * 420.0 * self.dpi); self.free.pranks.rolled = Some(Instant::now()); self.free.pranks.ball = None; }
                if let (false, Some(l)) = (on, self.free.pranks.tail.take()) { drop(l); let p = &mut self.free.pranks; if p.laid.len() > 1 { let from = p.laid[0]; let pts = p.laid.iter().map(|q| ((q.0 - from.0) / u, (from.1 - q.1) / u)).collect(); p.laid.clear(); self.leave(Kind::Thread(pts), from, 0.0, u, 30.0); } }
                self.free.pranks.rolls = on;
            }
            Deed::Fetch(side) => self.fetch_note(side, scale),
            Deed::LetGo => { self.let_go(); self.free.pranks.pulls = None; }
        }
    }

    /// After the owl has moved: what it has hold of comes along, and what fell off it falls.
    pub unsafe fn follow_pranks(&mut self, dt: f32, u: f32) {
        if self.free.pranks.mind.is_none() && self.free.pranks.litter.is_empty() { return; }
        let (x, y) = (self.owl.x, self.owl.y); let (holds, way) = self.free.pranks.mind.as_ref().map_or((false, (0.0, 0.0)), |m| (m.holds, m.way));
        if holds { self.hold_pointer(x, y); }
        if let Some((h, side)) = self.free.pranks.pulls {
            let mut r: RECT = std::mem::zeroed(); if GetWindowRect(h, &mut r) != 0 { let (w, tall) = (r.right - r.left, r.bottom - r.top); let left = if side < 0.0 { x - GRASP * u - w as f32 } else { x + GRASP * u }; SetWindowPos(h, null_mut(), left as i32, (y + 12.0 * u) as i32 - tall, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
        }
        // Muddy feet leave a print wherever one of them comes down, though not at every little step.
        let down = self.owl.planted(); let feet = self.owl.feet_at();
        for i in 0..2 { let p = &mut self.free.pranks; let new = down[i] && !p.planted[i]; p.planted[i] = down[i]; if !p.muddy || !new { continue; } let f = feet[i]; if (f.0 - p.last_print.0).hypot(f.1 - p.last_print.1) < 21.0 * u { continue; } p.last_print = f; p.left_foot = !p.left_foot; let s = if p.left_foot { 6.5 } else { -6.5 } * u; self.leave(Kind::Print, (f.0 - way.1 * s, f.1 + way.0 * s), way.0.atan2(-way.1), u * 1.3, 34.0); }
        if self.free.pranks.rolls { self.unroll(u, way); }
        self.age_litter(dt);
    }
    /// It puts the pointer back to its feet, frame after frame. A hand on the mouse can still tug at it.
    unsafe fn hold_pointer(&mut self, x: f32, y: f32) {
        let p = &mut self.free.pranks; if p.shield.is_none() { p.shield = Layer::clickable(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor shield").as_ptr(), self.inst); }
        SetCursorPos(x.round() as i32, y.round() as i32); let mut at = POINT { x: 0, y: 0 }; if GetCursorPos(&mut at) != 0 { p.pinned = Some((at.x, at.y)); }
        if let Some(s) = &mut p.shield { const R: i32 = 24; if s.pix.width() != R as u32 * 2 { if !s.begin(R as u32 * 2, R as u32 * 2) { return; } s.pix.fill(Color::from_rgba8(0, 0, 0, 1)); s.present(at.x - R, at.y - R); } else { s.move_to(at.x - R, at.y - R); } }
        p.shielded = Some(Instant::now());
    }
    unsafe fn let_go(&mut self) { let p = &mut self.free.pranks; p.pinned = None; if let Some(m) = &mut p.mind { m.released(); } }
    /// The shield goes once the button is up that made the owl let go, so that no other program gets half a click.
    pub unsafe fn lower_shield(&mut self) { let p = &mut self.free.pranks; if p.pinned.is_none() && p.shield.is_some() && !self.held.contains(&true) && p.shielded.is_none_or(|t| t.elapsed() > Duration::from_millis(180)) { p.shield = None; p.shielded = None; } }

    // ---- what lies around ----
    unsafe fn leave(&mut self, kind: Kind, at: (f32, f32), rot: f32, k: f32, life: f32) {
        let Some(layer) = Layer::new(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor litter").as_ptr(), self.inst) else { return }; let theme = THEMES[self.set.theme].1; let lights = self.set.holidays && self.holiday.now().festive();
        let p = &mut self.free.pranks; if p.litter.len() >= MOST { p.litter.remove(0); } p.litter.push(Litter { layer, kind, at, rot, k, age: 0.0, life, theme, drawn: false, lights });
    }
    unsafe fn age_litter(&mut self, dt: f32) {
        let top = self.card.window().unwrap_or(self.layer.hwnd);
        for l in &mut self.free.pranks.litter {
            let fresh = l.age == 0.0; l.age += dt; let left = l.life - l.age;
            if let Kind::Feather { to, vx, sway } = &mut l.kind { if l.at.1 < *to && !fresh { let t = l.age * 2.6 + *sway; l.at.1 += (46.0 + 30.0 * t.cos().abs()) * l.k * dt; l.at.0 += (*vx * (-1.3 * l.age).exp() + t.sin() * 62.0 * l.k) * dt; l.rot += t.sin() * 1.7 * dt; l.drawn = false; } }
            let solid = (smooth(left / FADE) * 255.0) as u8;
            if !l.drawn {
                let (lo, w, h) = match &l.kind { Kind::Thread(pts) => frame_of(pts, l.k), _ => ((-17.0, -17.0), (34.0 * l.k).ceil() as u32 + 2, (34.0 * l.k).ceil() as u32 + 2) };
                let (wx, wy) = ((l.at.0 + lo.0 * l.k).floor(), (l.at.1 + lo.1 * l.k).floor()); if !l.layer.begin(w, h) { continue; }
                let mut cv = Canvas { px: &mut l.layer.pix, ox: l.at.0 - wx, oy: l.at.1 - wy, k: l.k, alpha: 1.0 };
                match &l.kind { Kind::Feather { .. } => cv.feather(l.rot, l.theme), Kind::Print => cv.footprint(l.rot), Kind::Thread(pts) => cv.thread(pts, l.lights) }
                l.layer.present_faintly(wx as i32, wy as i32, solid); l.drawn = true; if fresh { l.layer.raise(top); }
            } else if left < FADE && left > 0.0 { l.layer.fade(solid); }
        }
        self.free.pranks.litter.retain(|l| l.age < l.life);
    }
    /// The ball rolls in front of the owl, and the yarn stays behind in loose waves.
    unsafe fn unroll(&mut self, u: f32, way: (f32, f32)) {
        let to = (self.owl.x + way.0 * 33.0 * u, self.owl.y + way.1 * 26.0 * u); let p = &mut self.free.pranks; let was = p.ball.unwrap_or(to); p.ball = Some(to);
        let d = (to.0 - was.0).hypot(to.1 - was.1); if d < 0.01 { return; } p.length += d / u; let wave = (p.length * 0.052).sin() * 9.0 + (p.length * 0.021).sin() * 12.0; let at = (to.0 - way.1 * wave * u, to.1 + way.0 * wave * u + 7.0 * u);
        if p.laid.last().is_none_or(|l| (l.0 - at.0).hypot(l.1 - at.1) >= 7.0 * u) { p.laid.push(at); }
        let along = |l: &[(f32, f32)]| -> Vec<(f32, f32)> { l.iter().map(|q| ((q.0 - l[0].0) / u, (l[0].1 - q.1) / u)).collect() };
        if p.laid.len() > 8 { let (from, pts) = (p.laid[0], along(&p.laid)); p.laid.drain(..8); self.leave(Kind::Thread(pts), from, 0.0, u, 30.0); }
        // The last bit is still on its way down from the ball.
        let lights = self.set.holidays && self.holiday.now().festive(); let p = &mut self.free.pranks; let mut pts = p.laid.clone(); pts.push((to.0, to.1 + 6.0 * u)); let from = pts[0]; let pts = along(&pts);
        if p.tail.is_none() { p.tail = Layer::new(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor litter").as_ptr(), self.inst); } let Some(l) = &mut p.tail else { return };
        let (lo, w, h) = frame_of(&pts, u); let (wx, wy) = ((from.0 + lo.0 * u).floor(), (from.1 + lo.1 * u).floor()); if !l.begin(w, h) { return; }
        Canvas { px: &mut l.pix, ox: from.0 - wx, oy: from.1 - wy, k: u, alpha: 1.0 }.thread(&pts, lights); l.present(wx as i32, wy as i32); let top = self.card.window().unwrap_or(self.layer.hwnd); l.raise(top); if let Some(y) = &self.yarn { y.layer.raise(top); }
    }

    // ---- its own windows ----
    unsafe fn fetch_note(&mut self, side: f32, scale: f32) {
        let inst = self.inst; let class = wide(NOTE); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(note_proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() });
        // The first one is always the same. Then none comes twice before all of them have been.
        let p = &mut self.free.pranks; if p.told.len() >= note::NOTES.len() { p.told.clear(); } let left: Vec<usize> = (0..note::NOTES.len()).filter(|n| !p.told.contains(n) && !p.notes.iter().any(|o| o.what == *n)).collect(); if left.is_empty() { return; }
        let what = if left[0] == 0 { 0 } else { left[(Instant::now() - self.born).subsec_micros() as usize % left.len()] }; p.told.push(what);
        let (w, h) = note_size(scale); let x = if side < 0.0 { GetSystemMetrics(SM_XVIRTUALSCREEN).min(0) - w - 4000 } else { GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 4000 };
        let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), wide(lang::resolve(self.set.lang).words().notepad).as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU, x, self.owl.y as i32 - h, w, h, null_mut(), null_mut(), inst, null()); if hwnd.is_null() { return; }
        let round = DWMWCP_ROUND; DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), 4); self.free.pranks.notes.push(Note { hwnd, what }); self.free.pranks.pulls = Some((hwnd, side));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE); Layer::raise_window(hwnd, self.card.window().unwrap_or(self.layer.hwnd));
    }
    unsafe fn note_closed(&mut self, h: HWND) { let p = &mut self.free.pranks; p.notes.retain(|n| n.hwnd != h); if p.pulls.is_some_and(|q| q.0 == h) { p.pulls = None; } }

    /// Everything gone at once: the pointer free, nothing lying around, no windows.
    pub unsafe fn end_mischief(&mut self) {
        if self.free.pranks.mind.is_none() && self.free.pranks.litter.is_empty() && self.free.pranks.notes.is_empty() { return; }
        if let Some(m) = &mut self.free.pranks.mind { m.stop(); } self.let_go(); let p = std::mem::take(&mut self.free.pranks); for n in &p.notes { DestroyWindow(n.hwnd); } (self.free.pranks.told, self.free.pranks.shield, self.free.pranks.shielded) = (p.told, p.shield, p.shielded);
        if p.rolls { self.yarn = None; }
    }
    /// To bed, or out of it again.
    pub unsafe fn to_bed(&mut self) {
        if !self.set.free { return; } let to = !self.free.in_bed; self.free.in_bed = to; self.free.called = false;
        if to { self.end_mischief(); self.owl.stop_party(); } else { self.owl.play(Trick::Ruffle); }
    }
}

/// Where a picture of a piece of yarn begins, in its own units, and how many pixels it takes.
fn frame_of(pts: &[(f32, f32)], k: f32) -> ((f32, f32), u32, u32) {
    let (mut lo, mut hi) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32)); for q in pts { lo = (lo.0.min(q.0), lo.1.min(-q.1)); hi = (hi.0.max(q.0), hi.1.max(-q.1)); } let lo = (lo.0 - 4.0, lo.1 - 4.0);
    (lo, ((hi.0 + 4.0 - lo.0) * k).ceil() as u32 + 2, ((hi.1 + 4.0 - lo.1) * k).ceil() as u32 + 2)
}

// ---- the paper ----
unsafe fn note_size(scale: f32) -> (i32, i32) { let mut r = RECT { left: 0, top: 0, right: (note::SIZE.0 * scale) as i32, bottom: (note::SIZE.1 * scale) as i32 }; AdjustWindowRectExForDpi(&mut r, WS_POPUP | WS_CAPTION | WS_SYSMENU, 0, WS_EX_TOOLWINDOW, (96.0 * scale) as u32); (r.right - r.left, r.bottom - r.top) }
unsafe fn paint_note(h: HWND, what: usize, russian: bool) {
    let mut ps = std::mem::zeroed(); let to = BeginPaint(h, &mut ps); let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); let k = r.right as f32 / note::SIZE.0;
    if let Some(mut pix) = Pixmap::new(r.right.max(1) as u32, r.bottom.max(1) as u32) {
        pix.fill(Color::from_rgba8(255, 251, 232, 255)); note::draw(&mut pix, what, k); let (bmp, bits) = layer::dib(r.right.max(1), r.bottom.max(1));
        if !bmp.is_null() && !bits.is_null() {
            layer::copy_bgra(&pix, bits); let dc = CreateCompatibleDC(to); let old = SelectObject(dc, bmp); let text = if russian { note::NOTES[what].1 } else { note::NOTES[what].0 };
            let font = CreateFontW(-(18.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, wide("Segoe Print").as_ptr()); let of = SelectObject(dc, font); SetBkMode(dc, TRANSPARENT as i32); SetTextColor(dc, 0x50353a);
            for (i, line) in text.lines().enumerate() { let t = wide(line); let mut r = RECT { left: (18.0 * k) as i32, top: ((10.0 + 30.0 * i as f32) * k) as i32, right: r.right, bottom: r.bottom }; DrawTextW(dc, t.as_ptr(), -1, &mut r, DT_NOPREFIX | DT_SINGLELINE); }
            BitBlt(to, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY); SelectObject(dc, of); SelectObject(dc, old); DeleteObject(font); DeleteDC(dc); DeleteObject(bmp);
        }
    }
    EndPaint(h, &ps);
}
unsafe extern "system" fn note_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, w, l) };
    match m {
        WM_PAINT => { let Some(what) = a.free.pranks.notes.iter().find(|n| n.hwnd == h).map(|n| n.what) else { return DefWindowProcW(h, m, w, l) }; paint_note(h, what, lang::resolve(a.set.lang) == lang::Lang::Ru); }
        WM_ERASEBKGND => return 1, WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // Somebody takes it: then it is not the owl's to drag any more. Moving it borrows the message loop.
        WM_ENTERSIZEMOVE => { if a.free.pranks.pulls.is_some_and(|p| p.0 == h) { a.free.pranks.pulls = None; } super::lend_loop(a.host, true); } WM_EXITSIZEMOVE => super::lend_loop(a.host, false),
        WM_CLOSE => { a.note_closed(h); DestroyWindow(h); }
        WM_DPICHANGED => { let r = &*(l as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); InvalidateRect(h, null(), 0); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

//! The free owl on a real desktop: what it stands on, the hand that pokes or strokes it, and calling it over.
use super::{dev, world, App, Heard, Yarn};
use owl::{roam::*, Input, Trick, TRICKS};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Free {
    pub roam: Option<Roam>, world: Option<World>, perch: Option<(isize, [i32; 4])>,
    /** Called over, it is with the pointer as if it were not free. */ pub called: bool,
    /** The mouse is on the owl, so that clicks are for it. */ pub under_hand: bool, let_through: Option<Instant>,
    /** Sent to bed. */ pub in_bed: bool, pub pranks: super::mischief::Pranks, strayed: bool,
    hand: (i32, i32), moved: Option<Instant>, way: i32, strokes: u32, stroked: Option<Instant>, played: Option<Instant>,
}

impl App {
    /// Is the owl on its own right now? For the turn of the year it comes to whoever is there.
    pub fn is_free(&self) -> bool { self.set.free && !self.free.called && !self.party_is_on() }
    /// Keeps the picture of the desktop fresh. False if there is no place for an owl on it at all.
    pub unsafe fn look_around(&mut self) -> bool {
        world::SCALE.store(self.set.scale.to_bits(), Relaxed); world::WANTED.store(true, Relaxed);
        world::LASTS.store(if self.owl.asleep() { 900 } else if self.free.roam.as_ref().is_some_and(|r| r.resting()) { 600 } else { 300 }, Relaxed);
        if let Some(w) = world::news() { self.free.world = Some(w); }
        // The window under its feet is asked every time, so that the owl doesn't hang in the air.
        let perch = self.free.roam.as_ref().and_then(|r| r.perch());
        if let Some(id) = perch {
            let h = id as HWND; let mut r: RECT = std::mem::zeroed(); let ok = GetWindowRect(h, &mut r) != 0 && IsWindowVisible(h) != 0 && IsIconic(h) == 0; let now = [r.left, r.top, r.right, r.bottom];
            match self.free.perch { Some((was, at)) if was == id => if !ok || at != now { self.free.perch = None; if let Some(r) = &mut self.free.roam { r.disturb(); } }, _ => self.free.perch = Some((id, now)) }
        } else { self.free.perch = None; }
        self.free.world.as_ref().is_none_or(|w| w.ledges.len() + w.floors.len() + w.corners.len() > 0)
    }
    /// It is no longer free, or not for now.
    pub unsafe fn end_roaming(&mut self) { self.end_mischief(); if self.free.roam.take().is_some() { self.take_mouse(false); self.apply_toys(); } if !self.set.free { let pranks = std::mem::take(&mut self.free.pranks); self.free = Free { pranks, ..Default::default() }; world::WANTED.store(false, Relaxed); } }

    /// Where the owl wants to be, in place of the pointer.
    pub unsafe fn roam(&mut self, now: Instant, dt: Duration, i: Input, (px, py): (i32, i32), heard: &Heard) -> Input {
        let idle = self.idle_for(); let id = std::process::id() ^ now.elapsed().subsec_nanos() ^ self.last_input;
        // Is it up to something? Then that is where it goes, and its quiet life goes on afterwards.
        let world = self.free.world.take(); let prank = match &world { Some(w) if !self.free.in_bed => self.misbehave(now, dt.as_secs_f32().min(0.1), i.unit, (px, py), w, heard, idle), _ => None }; self.free.world = world;
        let roam = self.free.roam.get_or_insert_with(|| Roam::new((self.owl.x, self.owl.y), id.wrapping_mul(2654435761))); roam.bed = self.free.in_bed;
        if prank.is_some() { self.free.strayed = true; } else if std::mem::take(&mut self.free.strayed) { roam.resume((self.owl.x, self.owl.y)); }
        if let Some(h) = dev::var("OWL_HURRY").and_then(|s| s.parse().ok()) { roam.hurry = h; }
        if let (Some(w), None) = (&self.free.world, prank) {
            let ball = self.yarn.as_ref().filter(|y| y.placed).map(|y| Ball { x: y.x, y: y.y, speed: y.vx.hypot(y.vy) });
            if let Some(t) = roam.step(dt.as_secs_f32().min(0.1), &Around { world: w, pointer: (i.x, i.y), idle, ball }, &self.owl) { self.owl.play(t); }
        }
        let (x, y) = prank.map_or(roam.point(), |p| p.0); let (fit, carry) = (if prank.is_some() { 1.0 } else { roam.fit }, prank.is_some_and(|p| p.1)); let grabbing = self.free.pranks.mind.as_ref().is_some_and(|m| m.prank == Some(owl::mischief::Prank::Grab)); let floor = self.free.world.as_ref().is_some_and(|w| !w.floors.is_empty());
        self.fetch_yarn(floor, i.unit, now);
        // The hand: is it on the owl, and does it stroke it?
        if (px, py) != self.free.hand { self.free.moved = Some(now); }
        let on = touches(&self.owl, i.unit, (px as f32, py as f32)) && !grabbing && !self.menu && !self.held.contains(&true) && self.free.let_through.is_none_or(|t| now - t > Duration::from_secs(3)); let dx = px - self.free.hand.0; self.free.hand = (px, py);
        if on && heard.wheel != 0.0 { self.step_aside(now); } else { self.take_mouse(on); }
        if !on { self.free.strokes = 0; } else if dx != 0 && dx.signum() != self.free.way { self.free.way = dx.signum(); self.free.strokes += 1; }
        if self.free.strokes > 3 && self.free.stroked.is_none_or(|t| now - t > Duration::from_secs(4)) { self.free.stroked = Some(now); self.free.strokes = 0; self.owl.play(Trick::Petted); if let Some(r) = &mut self.free.roam { r.stay(8.0); } }
        let ball = self.yarn.as_ref().filter(|_| self.free.roam.as_ref().is_some_and(|r| r.plays())).map(|y| (y.x, y.y + 40.0 * i.unit));
        let near = (i.x - self.owl.x).hypot(i.y - self.owl.y) < 330.0 * i.unit && self.free.moved.is_some_and(|t| now - t < Duration::from_millis(1600));
        Input { x, y, unit: i.unit, hour: i.hour, second: i.second, free: true, fit, carry, eye: ball.or(near.then_some((i.x, i.y))), room_top: super::ROOMY, room_left: super::ROOMY, room_right: super::ROOMY, ..Default::default() }
    }
    /// Somebody scrolls, and the owl is in the way: that is meant for what is behind it.
    unsafe fn step_aside(&mut self, now: Instant) { self.free.let_through = Some(now); self.take_mouse(false); if let Some(r) = &mut self.free.roam { r.disturb(); } }

    /// Clicks go through the owl, except while the pointer is on it.
    unsafe fn take_mouse(&mut self, on: bool) {
        if self.free.under_hand == on { return; } self.free.under_hand = on;
        for h in [Some(self.layer.hwnd), self.card.window()].into_iter().flatten() { let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32; SetWindowLongW(h, GWL_EXSTYLE, (if on { ex & !WS_EX_TRANSPARENT } else { ex | WS_EX_TRANSPARENT }) as i32); }
    }
    pub unsafe fn poked(&mut self) {
        if self.free.in_bed { self.to_bed(); return; } if let Some(m) = self.free.pranks.mind.as_mut().filter(|m| m.busy()) { m.shoo(); return; }
        let Some(r) = &mut self.free.roam else { return }; r.stay(6.0);
        if self.owl.asleep() { self.owl.play(Trick::Ruffle); return; }
        let n = self.last.elapsed().subsec_nanos() as usize / 100 + self.last_input as usize; let t = TRICKS[n % TRICKS.len()].1; self.owl.play(if t == Trick::Nap { Trick::Hoot } else { t });
    }
    /// The shortcut, or the menu: come here, or off you go.
    pub unsafe fn call(&mut self) { if !self.set.free { return; } self.free.in_bed = false; self.free.called = !self.free.called; if self.free.called { self.end_roaming(); self.owl.play(Trick::Hoot); } }

    /// Its own ball: there while it plays, and always if the settings say so. Not between other people's windows.
    unsafe fn fetch_yarn(&mut self, floor: bool, k: f32, now: Instant) {
        let plays = self.free.roam.as_ref().is_some_and(|r| r.plays()); if plays { self.free.played = Some(now); }
        let p = &self.free.pranks; if p.ball.is_some() || p.rolled.is_some_and(|t| now - t < Duration::from_secs(4)) { return; }
        let want = floor && (self.set.yarn || self.free.played.is_some_and(|t| now - t < Duration::from_secs(4)));
        if !want { self.yarn = None; return; } if self.yarn.is_some() { return; }
        self.yarn = Yarn::new(self.inst);
        if let (Some(y), false) = (&mut self.yarn, self.set.yarn) { let s = if self.last_input & 8 == 0 { 1.0 } else { -1.0 }; (y.x, y.y, y.placed, y.vx) = (self.owl.x + s * 150.0 * k, self.owl.y - 20.0 * k, true, s * 120.0 * k); }
    }
}

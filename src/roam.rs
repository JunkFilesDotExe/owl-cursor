//! The free owl: it does not follow the pointer but lives on the desktop. This decides where it goes and what it does
//! there. The owl itself still follows a point, only that this moves the point. All sizes are in screen pixels.
//!
//! With nothing open the whole desktop is its floor. Otherwise it stays on upper edges, of windows and of the taskbar,
//! and only where it covers nothing that lies in front of them. If there is no such place, it sits small in the taskbar.
use crate::brain::{Owl, Trick};
use crate::math::smooth;
use crate::rig::SIZE;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area { pub l: f32, pub t: f32, pub r: f32, pub b: f32 }
impl Area {
    pub fn meets(&self, o: &Area) -> bool { self.l < o.r && self.r > o.l && self.t < o.b && self.b > o.t }
    fn holds(&self, o: &Area) -> bool { self.l <= o.l && self.t <= o.t && self.r >= o.r && self.b >= o.b }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.l && x <= self.r && y >= self.t && y <= self.b }
}
/// A window. `hosts`: an ordinary one with an upper edge to sit on, and not a panel or a pop-up.
#[derive(Clone, Copy, Debug)]
pub struct Window { pub id: isize, pub at: Area, pub hosts: bool, pub active: bool }
/// A screen, the part of it that windows leave to each other, where the icons by the clock begin, and how many pixels a unit of the owl has.
#[derive(Clone, Copy, Debug)]
pub struct Screen { pub all: Area, pub work: Area, pub tray: Option<f32>, pub unit: f32 }

/// Somewhere to stand: a line at height `y`. `fit`: how big the owl may be there, 1 being its usual size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge { pub id: isize, pub y: f32, pub from: f32, pub to: f32, pub unit: f32, pub fit: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor { pub id: isize, pub at: Area, pub unit: f32 }
/// A screen that nothing has to itself, and whether another one goes on to its left and right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yard { pub all: Area, pub work: Area, pub unit: f32, pub open: [bool; 2] }
impl Yard {
    /// The nearest place to this one where the owl is all there.
    pub fn keep(&self, (x, y): (f32, f32), tall: f32) -> (f32, f32) { let (w, u) = (&self.work, self.unit); (x.min(w.r - HALF * u).max(w.l + HALF * u), y.min(w.b - 4.0 * u).max(w.t + TALL * tall * u)) }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World { pub ledges: Vec<Ledge>, pub floors: Vec<Floor>, /** Places that are always there, for when there are no others. */ pub corners: Vec<Ledge>, pub yards: Vec<Yard>, /** A film or a game has a screen to itself. */ pub film: bool, /** The window that somebody works in. */ pub desk: Option<Area> }

const HALF: f32 = 34.0; const TALL: f32 = 104.0;
impl World {
    /// `windows`: the one in front first.
    pub fn new(windows: &[Window], screens: &[Screen]) -> World {
        let mut w = World::default(); let active = windows.iter().find(|w| w.active); w.desk = active.map(|a| a.at);
        for (n, s) in screens.iter().enumerate() {
            // A film or a game has the screen to itself.
            if windows.iter().any(|w| w.at.holds(&s.all)) { w.film = true; continue; }
            let (m, beside) = ((s.all.t + s.all.b) * 0.5, |x: f32, y: f32| screens.iter().any(|o| o.all.has(x, y))); w.yards.push(Yard { all: s.all, work: s.work, unit: s.unit, open: [beside(s.all.l - 8.0, m), beside(s.all.r + 8.0, m)] });
            let id = -(n as isize) * 3 - 3; let (half, tall) = (HALF * s.unit, TALL * s.unit);
            if !windows.iter().any(|w| w.at.meets(&s.work)) { w.floors.push(Floor { id, at: Area { l: s.work.l + half, t: s.work.t + tall, r: s.work.r - half, b: s.work.b - 6.0 * s.unit }, unit: s.unit }); }
            // What stays free of a line when the owl may not cover any of these windows.
            let mut line = |id: isize, y: f32, from: f32, to: f32, front: &[Window]| {
                if y - tall < s.all.t || y > s.all.b { return; }
                let mut free = vec![(from.max(s.work.l) + half, to.min(s.work.r) - half)];
                for o in front.iter().chain(active.filter(|a| a.id != id)) {
                    if o.id == id || o.at.t >= y || o.at.b <= y - tall { continue; }
                    free = free.iter().flat_map(|(a, b)| [(*a, b.min(o.at.l - half)), (a.max(o.at.r + half), *b)]).filter(|(a, b)| b >= a).collect();
                }
                w.ledges.extend(free.into_iter().filter(|(a, b)| b >= a).map(|(from, to)| Ledge { id, y, from, to, unit: s.unit, fit: 1.0 }));
            };
            for (i, o) in windows.iter().enumerate() {
                if !o.hosts || o.at.t > s.work.b - 40.0 * s.unit || o.at.t < s.all.t || o.at.r - o.at.l < 3.0 * half { continue; }
                // Not on the buttons for closing it.
                line(o.id, o.at.t, o.at.l + 6.0 * s.unit, o.at.r - (180.0 * s.unit).min((o.at.r - o.at.l) * 0.35), &windows[..i]);
            }
            line(id + 1, s.work.b, s.work.l, s.work.r, windows);
            let bar = s.all.b - s.work.b;
            w.corners.push(if bar >= 24.0 {
                let fit = (bar * 0.94 / (TALL * s.unit)).min(1.0); let x = s.tray.unwrap_or(s.all.r - 250.0 * s.unit) - (HALF * fit + 10.0) * s.unit;
                Ledge { id: id + 2, y: s.all.b - 2.0, from: x, to: x, unit: s.unit, fit }
            } else { let x = s.work.r - (HALF * 0.6 + 6.0) * s.unit; Ledge { id: id + 2, y: s.work.b, from: x, to: x, unit: s.unit, fit: 0.6 } });
        }
        w
    }
    fn stands(&self, id: isize, x: f32, y: f32) -> bool {
        self.floors.iter().any(|f| f.id == id && f.at.has(x, y)) || self.ledges.iter().chain(&self.corners).any(|l| l.id == id && (l.y - y).abs() < 1.5 && x >= l.from - 2.0 && x <= l.to + 2.0)
    }
    fn is_corner(&self, id: isize) -> bool { self.corners.iter().any(|l| l.id == id) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing { Rest(f32), Walk { x: f32, y: f32, pace: f32 }, Fly { from: (f32, f32), t: f32, long: f32, high: f32 }, Play(f32), Pounce(f32) }
/// The ball of yarn, as the owl sees it.
#[derive(Clone, Copy, Debug)]
pub struct Ball { pub x: f32, pub y: f32, pub speed: f32 }
/// What the free owl knows about the world this frame.
pub struct Around<'a> { pub world: &'a World, pub pointer: (f32, f32), /** Seconds since anybody touched the mouse or the keyboard. */ pub idle: f32, pub ball: Option<Ball> }

/// `at`: where the point is that the owl follows. `on`: what it stands on there.
pub struct Roam { pub at: (f32, f32), on: Option<isize>, pub fit: f32, unit: f32, doing: Doing, left: u32, leapt: f32, /** It lands on the ball with a leap: that sends it off. */ pub kick: bool, shun: Vec<(isize, f32)>, clock: f32, seed: u32, /** It has been sent to bed, and stays there. */ pub bed: bool, /** It has nowhere to be. */ pub gone: bool, /** For tests: rests go by this many times faster. */ pub hurry: f32 }
impl Roam {
    pub fn new(at: (f32, f32), seed: u32) -> Roam { Roam { at, on: None, fit: 1.0, unit: 1.0, doing: Doing::Rest(0.0), left: 3, leapt: -9.0, kick: false, shun: vec![], clock: 0.0, seed: seed | 1, bed: false, gone: false, hurry: 1.0 } }
    fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 16777216.0 }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.rnd() }
    /// The window that it stands on or flies to.
    pub fn perch(&self) -> Option<isize> { self.on.filter(|id| *id > 0) }
    pub fn plays(&self) -> bool { matches!(self.doing, Doing::Play(_) | Doing::Pounce(_)) }
    pub fn resting(&self) -> bool { matches!(self.doing, Doing::Rest(_)) }
    /// It has just been played with: no wandering off for a moment.
    pub fn stay(&mut self, s: f32) { if let Doing::Rest(t) = &mut self.doing { *t = t.max(s); } }
    /// What it stands on moves, is gone or is about to be covered.
    pub fn disturb(&mut self) { if let Some(id) = self.on.take() { let until = self.clock + 9.0; self.shun.push((id, until)); } }

    /// It comes back from somewhere that had nothing to do with this.
    pub fn resume(&mut self, at: (f32, f32)) { self.at = at; self.on = None; }

    /// A place to go to: mostly near, not under the pointer, and rather not where it has just been chased away.
    fn choose(&mut self, a: &Around, near: bool) -> Option<(isize, f32, f32, f32, f32)> {
        let mut best: Option<(f32, (isize, f32, f32, f32, f32))> = None; let shunned = |s: &Roam, id| s.shun.iter().any(|s| s.0 == id);
        for _ in 0..14 {
            let (lines, floors) = (a.world.ledges.len(), a.world.floors.len()); if lines + floors == 0 { break; }
            // An empty desktop is worth as much as three edges.
            let n = (self.rnd() * (lines + floors * 3) as f32) as usize; let (r, q) = (self.rnd(), self.rnd());
            let (id, x, y, unit) = if n < lines { let l = a.world.ledges[n]; (l.id, l.from + (l.to - l.from) * r, l.y, l.unit) } else { let f = a.world.floors[(n - lines) / 3]; (f.id, f.at.l + (f.at.r - f.at.l) * r, f.at.t + (f.at.b - f.at.t) * q, f.unit) };
            let far = (x - self.at.0).hypot(y - self.at.1) / unit; if !near && self.on == Some(id) && far < 140.0 { continue; } // that would be no change
            let hand = (x - a.pointer.0).hypot(y - TALL * 0.5 * unit - a.pointer.1) / unit;
            let score = self.rnd() * 600.0 - if near { far } else { far * 0.2 } - (260.0 - hand).max(0.0) * 4.0 - if shunned(self, id) { 5000.0 } else { 0.0 };
            if best.is_none_or(|b| score > b.0) { best = Some((score, (id, x, y, unit, 1.0))); }
        }
        // Chased away from the only place there is: then rather into the taskbar until that has calmed down.
        best.filter(|b| b.0 > -4000.0).map(|b| b.1).or_else(|| a.world.corners.iter().min_by(|p, q| (p.from - self.at.0).abs().total_cmp(&(q.from - self.at.0).abs())).map(|l| (l.id, l.from, l.y, l.unit, l.fit))).or(best.map(|b| b.1))
    }
    fn go(&mut self, (id, x, y, unit, fit): (isize, f32, f32, f32, f32)) {
        let from = self.at; let far = (x - from.0).hypot(y - from.1); let long = (far / unit / 620.0).clamp(0.55, 2.8); self.on = Some(id); (self.unit, self.fit) = (unit, fit);
        self.at = (x, y); self.doing = Doing::Fly { from, t: 0.0, long, high: (far * 0.2).min(130.0 * unit) };
    }
    /// The next thing to do. `left`: how many more before a long rest.
    fn next(&mut self, a: &Around) {
        let on = self.on.unwrap_or(0);
        // With nobody there it sleeps on, and costs next to nothing.
        if a.idle > 150.0 { self.doing = Doing::Rest(20.0); return; }
        let floor = a.world.floors.iter().find(|f| f.id == on).copied(); let ledge = a.world.ledges.iter().find(|l| l.id == on && self.at.0 >= l.from - 2.0 && self.at.0 <= l.to + 2.0).copied();
        // In the taskbar it waits for something better.
        if a.world.is_corner(on) { if a.world.ledges.len() + a.world.floors.len() > 0 { if let Some(to) = self.choose(a, false) { if to.0 != on { self.go(to); return; } } } self.doing = Doing::Rest(8.0); return; }
        if self.left == 0 {
            self.left = if floor.is_some() { 3 + (self.rnd() * 5.0) as u32 } else { 1 + (self.rnd() * 3.0) as u32 };
            // A long rest. On an empty desktop, in a corner.
            if let Some(f) = floor { if !near_corner(&f, self.at) { let x = if self.at.0 < (f.at.l + f.at.r) * 0.5 { f.at.l + 14.0 * f.unit } else { f.at.r - 14.0 * f.unit }; self.left = 0; self.head_for(x, f.at.b, f.unit); return; } }
            let s = if floor.is_some() { self.between(30.0, 80.0) } else { self.between(60.0, 170.0) }; self.doing = Doing::Rest(s); return;
        }
        self.left -= 1; let r = self.rnd();
        match (floor, ledge) {
            (Some(_), _) if r < 0.32 => { self.doing = Doing::Play(self.clock); }
            (Some(f), _) if r < 0.85 => { let (dx, dy) = (self.between(-460.0, 460.0) * f.unit, self.between(-230.0, 230.0) * f.unit); let pace = if self.rnd() < 0.3 { 165.0 } else { 62.0 }; self.doing = Doing::Walk { x: (self.at.0 + dx).clamp(f.at.l, f.at.r), y: (self.at.1 + dy).clamp(f.at.t, f.at.b), pace: pace * f.unit }; }
            (None, Some(l)) if r < 0.6 && l.to - l.from > 90.0 * l.unit => { let x = self.between(l.from, l.to); self.doing = Doing::Walk { x, y: l.y, pace: 58.0 * l.unit }; }
            _ => if let Some(to) = self.choose(a, false) { self.go(to); } else { self.doing = Doing::Rest(10.0); }
        }
    }
    /// On foot if it is near, otherwise through the air.
    fn head_for(&mut self, x: f32, y: f32, unit: f32) {
        if (x - self.at.0).hypot(y - self.at.1) < 420.0 * unit { self.doing = Doing::Walk { x, y, pace: 70.0 * unit }; } else { let on = self.on.unwrap_or(0); self.go((on, x, y, unit, 1.0)); }
    }

    /// One frame. Gives back a move for the owl to make, if there is one.
    pub fn step(&mut self, dt: f32, a: &Around, owl: &Owl) -> Option<Trick> {
        self.clock += dt; let now = self.clock; self.shun.retain(|s| s.1 > now);
        if self.bed { return self.in_bed(dt, a, owl); }
        // Is there still something under its feet, or where it is about to land?
        let to = self.at; if self.on.is_some_and(|id| !a.world.stands(id, to.0, to.1)) { self.disturb(); }
        if self.on.is_none() {
            // From where the owl is now, which in the middle of a flight is not where it wanted to go.
            self.at = (owl.x, owl.y); let near = self.shun.is_empty();
            match self.choose(a, near) { Some(to) => { self.gone = false; self.go(to); } None => { self.gone = true; self.doing = Doing::Rest(1.0); } }
            return None;
        }
        self.gone = false; if owl.is_tangled() { if !self.plays() { self.doing = Doing::Rest(4.0); } return None; }
        match self.doing {
            Doing::Rest(left) => if left > 0.0 { self.doing = Doing::Rest(left - dt * self.hurry); } else { self.next(a); },
            Doing::Walk { x, y, pace } => { if self.towards(x, y, pace * dt) { self.rest(); } }
            Doing::Fly { from, t, long, high } => { let t = t + dt; self.doing = if t >= long { Doing::Rest(self.between(5.0, 16.0)) } else { Doing::Fly { from, t, long, high } }; }
            Doing::Play(since) => {
                let Some(b) = a.ball else { return None }; let u = self.unit; let far = (b.x - self.at.0).hypot(b.y - self.at.1);
                let floor = a.world.floors.iter().find(|f| Some(f.id) == self.on).copied(); let Some(f) = floor else { self.rest(); return None };
                if now - since > 24.0 { self.rest(); return Some(Trick::Hoot); }
                // Run after it while it rolls, but not into it; and pounce once it lies still.
                let slow = b.speed < 25.0 * u; let on_floor = |x: f32, y: f32| (x.clamp(f.at.l, f.at.r), y.clamp(f.at.t, f.at.b));
                if slow && far < 78.0 * u && far > 40.0 * u && now - self.leapt > 2.6 { self.doing = Doing::Pounce(since); return Some(Trick::Pounce); }
                let short = if slow && far < 85.0 * u { 0.0 } else { 62.0 * u }; if far <= short { return None; }
                let k = (far - short) / far.max(1.0); let (x, y) = on_floor(self.at.0 + (b.x - self.at.0) * k, self.at.1 + (b.y - self.at.1) * k);
                // It lies where the owl cannot reach it.
                if self.towards(x, y, if slow { 110.0 } else { 235.0 } * u * dt) && slow && now - self.leapt > 5.0 { self.rest(); }
            }
            Doing::Pounce(since) => {
                // The move itself takes a moment of crouching. Then the owl goes where the ball is.
                let t = owl.pouncing(); self.doing = Doing::Pounce(since); if t.is_none_or(|t| t > 0.0) { if let Some(b) = a.ball { self.at = (b.x, b.y); } self.leapt = now; self.kick = true; self.doing = Doing::Play(since); if let Some(f) = a.world.floors.iter().find(|f| Some(f.id) == self.on) { self.at = (self.at.0.clamp(f.at.l, f.at.r), self.at.1.clamp(f.at.t, f.at.b)); } }
            }
        }
        None
    }
    pub fn sits_in_a_corner(&self, w: &World) -> bool { self.on.is_some_and(|id| w.is_corner(id)) }
    /// In the nearest corner, whatever goes on around it.
    fn in_bed(&mut self, dt: f32, a: &Around, owl: &Owl) -> Option<Trick> {
        if !self.on.is_some_and(|id| a.world.is_corner(id) && a.world.stands(id, self.at.0, self.at.1)) {
            self.at = (owl.x, owl.y); let at = self.at; let to = a.world.corners.iter().min_by(|p, q| (p.from - at.0).hypot(p.y - at.1).total_cmp(&(q.from - at.0).hypot(q.y - at.1))).copied();
            self.gone = to.is_none(); if let Some(l) = to { self.go((l.id, l.from, l.y, l.unit, l.fit)); } return None;
        }
        if let Doing::Fly { from, t, long, high } = self.doing { self.doing = if t >= long + 0.5 { Doing::Rest(0.0) } else { Doing::Fly { from, t: t + dt, long, high } }; return None; }
        self.doing = Doing::Rest(0.0); (!owl.asleep() && owl.calm()).then_some(Trick::Nap)
    }
    fn rest(&mut self) { self.doing = Doing::Rest(self.between(3.0, 12.0)); }
    /// True once it is there.
    fn towards(&mut self, x: f32, y: f32, step: f32) -> bool { let (dx, dy) = (x - self.at.0, y - self.at.1); let far = dx.hypot(dy); if far <= step { self.at = (x, y); return true; } self.at.0 += dx / far * step; self.at.1 += dy / far * step; false }
    /// The point that the owl follows right now: on a flight it goes along an arc.
    pub fn point(&self) -> (f32, f32) {
        let Doing::Fly { from, t, long, high } = self.doing else { return self.at }; let k = (t / long).clamp(0.0, 1.0); let e = smooth(k);
        (from.0 + (self.at.0 - from.0) * e, from.1 + (self.at.1 - from.1) * e - (k * std::f32::consts::PI).sin() * high)
    }
}
fn near_corner(f: &Floor, at: (f32, f32)) -> bool { f.at.b - at.1 < 30.0 * f.unit && (at.0 - f.at.l).min(f.at.r - at.0) < 60.0 * f.unit }
/// Is this place on the owl's body?
pub fn touches(owl: &Owl, unit: f32, (x, y): (f32, f32)) -> bool {
    let k = unit * owl.rig.x[SIZE]; let (dx, dy) = ((x - owl.x) / k, (owl.y - y) / k); let (cx, cy) = ((dx.abs() - 22.0).max(0.0), ((dy - 43.0).abs() - 40.0).max(0.0)); cx.hypot(cy) < 11.0
}

//! What the free owl gets up to when it is not on its best behaviour. This only decides where it goes and what should
//! happen there; `win/mischief.rs` does it to a real desktop. All sizes are in screen pixels.
//!
//! Every prank is a row of steps, done one after the other. None of them starts while nobody is there, over a film or a
//! game, or while the settings are open, and the pointer is given back at once to whoever shakes it or clicks.
use crate::brain::{Owl, Trick};
use crate::math::smooth;
use crate::roam::{World, Yard};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd)]
pub enum Level { /** Minds its own business. */ #[default] Good, Cheeky, Menace }
pub const LEVELS: [(&str, Level); 3] = [("good", Level::Good), ("cheeky", Level::Cheeky), ("menace", Level::Menace)];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prank { /** All over whatever is being worked on. */ Feathers, /** Unrolls its yarn across everything. */ Yarn, /** Takes the pointer. */ Grab, /** Walks across with dirty feet. */ Mud, /** Drags in a little window of its own. */ Note }
pub const PRANKS: [Prank; 5] = [Prank::Feathers, Prank::Yarn, Prank::Grab, Prank::Mud, Prank::Note];

/// What the owl knows about the desktop this frame.
pub struct Scene<'a> {
    pub world: &'a World, pub pointer: (f32, f32), /** How far the hand moved the mouse since the last frame. */ pub pull: (f32, f32),
    /** A button went down. */ pub pressed: bool, /** The pointer is there to be taken: nothing is being dragged, clicked or aimed with it. */ pub in_reach: bool,
    /** Seconds since anybody touched the mouse or the keyboard. */ pub idle: f32, pub typing: bool, /** Not now: a film, the settings, a letter to deliver. */ pub busy: bool,
    pub unit: f32, /** How many of its windows are open. */ pub notes: usize, /** How big the next one would be. */ pub note: (f32, f32),
}
/// Something to do to the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed { Trick(Trick), /** So many feathers, from up here. */ Shed(u32), Mud(bool), Yarn(bool), /** A window comes in from this side: -1 is the left one. */ Fetch(f32), LetGo }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step { Fly { from: Option<(f32, f32)>, to: (f32, f32), t: f32 }, Walk { to: (f32, f32), pace: f32 }, Wait(f32), Do(Deed), /** After the pointer, for so long at most. */ Chase(f32), /** Crouching in front of it. */ Crouch(f32), Carry { to: (f32, f32), pace: f32 } }

#[derive(Default)]
pub struct Mischief {
    pub level: Level, steps: VecDeque<Step>, pub prank: Option<Prank>, last: Option<Prank>, at: (f32, f32), yard: Option<Yard>,
    /** Seconds until it has the next idea. */ next: f32, seed: u32, /** Divides the waiting, to try things out. */ pub hurry: f32,
    /** It has the pointer. */ pub holds: bool, held: f32, shaken: f32, tug: (f32, f32), /** Which way it is going, for what it pushes. */ pub way: (f32, f32),
}

/// How long it keeps the pointer if nobody does anything about it, and how hard it has to be shaken: in pixels at the
/// usual size, of which the last second or so counts.
const LONGEST: f32 = 8.0; const SHAKEN: f32 = 620.0;

impl Mischief {
    pub fn new(seed: u32) -> Mischief { let mut m = Mischief { seed: seed.wrapping_mul(2654435761) | 1, hurry: 1.0, ..Default::default() }; m.next = 9.0 + 6.0 * m.rnd(); m }
    fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 16777216.0 }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.rnd() }
    pub fn busy(&self) -> bool { self.prank.is_some() }
    pub fn point(&self) -> (f32, f32) { (self.at.0 + self.tug.0, self.at.1 + self.tug.1) }
    /// Drops everything. What was already left lying around is somebody else's to clear up.
    pub fn stop(&mut self) { self.steps.clear(); self.prank = None; self.holds = false; self.tug = (0.0, 0.0); self.rest(); }
    /// It has just been told how bad it may be. Somebody is waiting to see that.
    pub fn soon(&mut self, worse: bool) { if worse { self.next = self.between(3.0, 5.0); } else { self.rest(); } }
    fn rest(&mut self) { self.next = if self.level == Level::Menace { self.between(11.0, 28.0) } else { self.between(45.0, 110.0) }; }
    /// Somebody clicked on it in the middle of it.
    pub fn shoo(&mut self) { if self.prank.is_some() && !self.holds { self.steps = [Step::Do(Deed::Yarn(false)), Step::Do(Deed::Mud(false)), Step::Do(Deed::LetGo), Step::Do(Deed::Trick(Trick::Flap)), Step::Wait(0.9)].into(); } }

    /// What it may do at its level, here and now.
    fn allowed(&self, p: Prank, s: &Scene) -> bool {
        match p {
            Prank::Feathers | Prank::Yarn => true,
            Prank::Grab => s.in_reach && s.world.yards.iter().any(|y| y.work.has(s.pointer.0, s.pointer.1)),
            Prank::Mud => self.level == Level::Menace, Prank::Note => self.level == Level::Menace && s.notes < 3,
        }
    }
    /// Begins with this one, if it can be done here at all.
    pub fn begin(&mut self, p: Prank, s: &Scene, owl: &Owl) -> bool {
        let here = if p == Prank::Grab { s.pointer } else { (owl.x, owl.y) };
        let Some(y) = s.world.yards.iter().find(|y| y.all.has(here.0, here.1)).or(s.world.yards.iter().find(|y| y.all.has(s.pointer.0, s.pointer.1))).or(s.world.yards.first()).copied() else { return false };
        self.yard = Some(y); self.at = (owl.x, owl.y); self.steps.clear(); let u = y.unit; let (w, h) = (y.work.r - y.work.l, y.work.b - y.work.t); let spot = |fx: f32, fy: f32| (y.work.l + w * fx, y.work.t + h * fy);
        use Step::*; let fly = |to| Fly { from: None, to, t: 0.0 };
        match p {
            Prank::Feathers => {
                // Right over what is being worked on, or else anywhere.
                let on = s.world.desk.filter(|d| d.meets(&y.work)).unwrap_or(y.work); let mut a = (on.l + (on.r - on.l) * self.between(0.3, 0.6), on.t + (on.b - on.t) * self.between(0.35, 0.6));
                for n in 0..3 {
                    self.steps.extend([fly(y.keep(a, 1.0)), Wait(0.3), Do(Deed::Trick(if n == 1 { Trick::Flap } else { Trick::Ruffle })), Wait(0.2), Do(Deed::Shed(3)), Wait(0.35), Do(Deed::Shed(2)), Wait(0.5)]);
                    a = (a.0 + self.between(110.0, 220.0) * u * if n == 0 { 1.0 } else { -1.6 }, a.1 + self.between(-90.0, 90.0) * u);
                }
                self.steps.extend([Do(Deed::Trick(Trick::Hoot)), Wait(1.7)]);
            }
            Prank::Yarn => {
                let s = if self.rnd() < 0.5 { 1.0 } else { -1.0 }; let mut f = 0.5 - 0.40 * s; let pace = 250.0 * u; self.steps.extend([fly(spot(f, self.seed as f32 % 7.0 / 20.0 + 0.3)), Do(Deed::Yarn(true)), Wait(0.25)]);
                while (0.08..0.92).contains(&f) { f += s * self.between(0.13, 0.2); let to = spot(f.clamp(0.05, 0.95), self.between(0.25, 0.85)); self.steps.push_back(Walk { to, pace }); }
                self.steps.extend([Do(Deed::Yarn(false)), Do(Deed::Trick(Trick::Flap)), Wait(0.9)]);
            }
            Prank::Grab => self.steps.push_back(Chase(if self.level == Level::Menace { 9.0 } else { 7.0 })),
            Prank::Mud => {
                let s = if self.rnd() < 0.5 { 1.0 } else { -1.0 }; let mut f = 0.5 - 0.42 * s; let mut g = self.between(0.3, 0.7); let pace = 150.0 * u; self.steps.extend([fly(spot(f, g)), Do(Deed::Mud(true)), Wait(0.2)]);
                while (0.08..0.92).contains(&f) { f += s * self.between(0.10, 0.17); g = (g + self.between(-0.22, 0.22)).clamp(0.2, 0.9); self.steps.push_back(Walk { to: spot(f.clamp(0.05, 0.95), g), pace }); }
                self.steps.extend([Do(Deed::Mud(false)), Do(Deed::Trick(Trick::LookBehind)), Wait(2.5), Do(Deed::Trick(Trick::Hoot)), Wait(1.6)]);
            }
            Prank::Note => {
                // From a side with no other screen behind it, if there is one: the nearer one.
                let near = if self.at.0 < (y.all.l + y.all.r) * 0.5 { 0 } else { 1 }; let side = if y.open[near] && !y.open[1 - near] { 1 - near } else { near }; let d = if side == 0 { -1.0 } else { 1.0 }; let edge = if side == 0 { y.all.l } else { y.all.r };
                let low = (y.work.b - 14.0 * u).max(y.work.t + 1.0); let high = (y.work.t + s.note.1 + 20.0 * u).min(low); let g = high + (low - high) * self.between(0.1, 0.75); let most = (w - s.note.0 - 150.0 * u).max(30.0 * u); let far = (self.between(0.06, 0.34) * w).min(most);
                self.steps.extend([fly((edge - d * 46.0 * u, g)), Walk { to: (edge + d * 60.0 * u, g), pace: 190.0 * u }, Wait(0.9), Do(Deed::Fetch(d)), Walk { to: (edge - d * (far + s.note.0 + GRASP * u), g), pace: 220.0 * u }, Do(Deed::LetGo), Wait(0.35), Do(Deed::Trick(Trick::Hoot)), Wait(1.9)]);
            }
        }
        self.prank = Some(p); self.last = Some(p); (self.held, self.shaken, self.tug) = (0.0, 0.0, (0.0, 0.0)); true
    }

    /// One frame. True while it has something going on, and then it goes where `point` says. `deeds` is what to do.
    pub fn step(&mut self, dt: f32, s: &Scene, owl: &Owl, deeds: &mut Vec<Deed>) -> bool {
        if self.prank.is_none() {
            if self.level == Level::Good { return false; }
            // Only for somebody: with nobody there to be annoyed it is no fun.
            let there = s.idle < if self.level == Level::Menace { 60.0 } else { 20.0 }; if there { self.next -= dt * self.hurry; }
            if self.next > 0.0 || !there || s.busy || s.world.yards.is_empty() || (self.level == Level::Cheeky && s.typing) || owl.is_tangled() { return false; }
            let can: Vec<Prank> = PRANKS.into_iter().filter(|p| self.allowed(*p, s)).collect(); let new: Vec<Prank> = can.iter().copied().filter(|p| Some(*p) != self.last).collect(); let from = if new.is_empty() { &can } else { &new };
            let n = (self.rnd() * from.len() as f32) as usize; let p = from[n.min(from.len() - 1)]; if !self.begin(p, s, owl) { self.next = 3.0; return false; }
        }
        if s.busy { deeds.extend([Deed::Yarn(false), Deed::Mud(false), Deed::LetGo]); self.stop(); return false; }
        let Some(y) = self.yard else { self.stop(); return false }; let u = y.unit; let was = self.at;
        if self.holds {
            self.held += dt; let d = (s.pull.0, s.pull.1); self.shaken = self.shaken * (-1.1 * dt).exp() + d.0.hypot(d.1);
            let e = (-7.0 * dt).exp(); let most = 46.0 * u; self.tug = (((self.tug.0 + d.0 * 0.45) * e).clamp(-most, most), ((self.tug.1 + d.1 * 0.45) * e).clamp(-most, most));
            let loose = self.shaken > SHAKEN * (u / 0.74).clamp(0.6, 2.0) * if self.level == Level::Menace { 1.0 } else { 0.35 };
            if s.pressed || loose || self.held > LONGEST { self.let_go(loose && !s.pressed); }
        } else { self.tug = (0.0, 0.0); }
        // Several steps can be over at once; each of them takes effect.
        for _ in 0..12 {
            let Some(step) = self.steps.front_mut() else { self.prank = None; self.holds = false; self.rest(); return false };
            let over = match step {
                Step::Do(a) => { deeds.push(*a); true }
                Step::Wait(left) => { *left -= dt; *left <= 0.0 }
                Step::Walk { to, pace } | Step::Carry { to, pace } => towards(&mut self.at, *to, *pace * dt),
                Step::Fly { from, to, t } => {
                    let f = *from.get_or_insert(self.at); let far = (to.0 - f.0).hypot(to.1 - f.1); let long = (far / u / 640.0).clamp(0.35, 2.4); *t += dt; let k = (*t / long).min(1.0); let e = smooth(k);
                    self.at = (f.0 + (to.0 - f.0) * e, f.1 + (to.1 - f.1) * e - (k * std::f32::consts::PI).sin() * (far * 0.2).min(110.0 * u)); k >= 1.0 && (owl.x - to.0).hypot(owl.y - to.1) < 8.0 * u
                }
                Step::Chase(left) => {
                    *left -= dt; let (gone, menace) = (*left <= 0.0 || !s.in_reach || !y.work.has(s.pointer.0, s.pointer.1), self.level == Level::Menace); let far = (owl.x - s.pointer.0).hypot(owl.y - s.pointer.1) / u;
                    if gone { self.steps = [Step::Do(Deed::Trick(Trick::TiltL)), Step::Wait(1.2)].into(); false }
                    else if menace { towards(&mut self.at, s.pointer, 600.0 * u * dt); if far < 17.0 { self.take(&y, s.pointer); } false }
                    // On foot, and not too fast. Then it crouches.
                    else if far > 92.0 { let k = ((far - 80.0) / far).clamp(0.0, 1.0); let to = y.keep((owl.x + (s.pointer.0 - owl.x) * k, owl.y + (s.pointer.1 - owl.y) * k), 0.0); towards(&mut self.at, to, if far > 420.0 { 620.0 } else { 190.0 } * u * dt); false }
                    else { let l = *left; self.at = (owl.x, owl.y); deeds.push(Deed::Trick(Trick::Pounce)); self.steps = [Step::Crouch(l.max(2.0))].into(); false }
                }
                Step::Crouch(left) => {
                    *left -= dt; let t = owl.pouncing(); let far = (owl.x - s.pointer.0).hypot(owl.y - s.pointer.1) / u;
                    if !s.in_reach || *left <= 0.0 || t.is_none() { let l = *left; self.at = (owl.x, owl.y); self.steps = if s.in_reach && l > 1.0 { [Step::Chase(l)].into() } else { [Step::Wait(0.8)].into() }; }
                    else if t.is_some_and(|t| t >= 0.0) { self.at = s.pointer; if far < 20.0 { self.take(&y, s.pointer); } }
                    false
                }
            };
            if !over { break; }
            self.steps.pop_front(); if matches!(self.steps.front(), None) { continue; }
        }
        let (dx, dy) = (self.at.0 - was.0, self.at.1 - was.1); let d = dx.hypot(dy); if d > 0.01 { let e = 1.0 - (-dt * 7.0).exp(); self.way = (self.way.0 + (dx / d - self.way.0) * e, self.way.1 + (dy / d - self.way.1) * e); }
        true
    }
    /// It has it! And off.
    fn take(&mut self, y: &Yard, at: (f32, f32)) {
        self.holds = true; self.at = at; (self.held, self.shaken) = (0.0, 0.0); self.steps.clear(); let u = y.unit; let (w, h) = (y.work.r - y.work.l, y.work.b - y.work.t);
        if self.level == Level::Menace {
            let mut p = at;
            for _ in 0..9 { // always somewhere else, so that it goes back and forth across the screen
                let to = (0..8).map(|_| (y.work.l + w * self.between(0.08, 0.92), y.work.t + h * self.between(0.16, 0.9))).max_by(|a, b| ((a.0 - p.0).hypot(a.1 - p.1)).min(700.0 * u).total_cmp(&(b.0 - p.0).hypot(b.1 - p.1).min(700.0 * u))).unwrap_or(at); let to = y.keep(to, 1.0); self.steps.push_back(Step::Carry { to, pace: 560.0 * u }); p = to;
            }
        } else {
            let a = self.between(-0.5, 0.5) + if at.0 > (y.work.l + y.work.r) * 0.5 { std::f32::consts::PI } else { 0.0 }; let to = y.keep((at.0 + a.cos() * 190.0 * u, at.1 + a.sin() * 190.0 * u), 1.0);
            self.steps.push_back(Step::Carry { to, pace: 210.0 * u }); self.after(false);
        }
    }
    fn let_go(&mut self, shaken: bool) { self.steps.clear(); self.after(shaken); }
    /// Without the pointer again. Shaken off, it takes a moment to get over that.
    fn after(&mut self, shaken: bool) { self.steps.push_back(Step::Do(Deed::LetGo)); if shaken { self.steps.extend([Step::Do(Deed::Trick(Trick::Tumble)), Step::Do(Deed::Trick(Trick::Dizzy)), Step::Wait(3.1)]); } else { self.steps.extend([Step::Wait(0.45), Step::Do(Deed::Trick(Trick::Hoot)), Step::Wait(1.7)]); } }
    /// The pointer is free again.
    pub fn released(&mut self) { self.holds = false; self.at = self.point(); self.tug = (0.0, 0.0); }
}
/// How far from the owl's feet the window hangs that it drags along, in its own units.
pub const GRASP: f32 = 20.0;
/// True once it is there.
fn towards(at: &mut (f32, f32), to: (f32, f32), step: f32) -> bool { let (dx, dy) = (to.0 - at.0, to.1 - at.1); let far = dx.hypot(dy); if far <= step { *at = to; return true; } at.0 += dx / far * step; at.1 += dy / far * step; false }

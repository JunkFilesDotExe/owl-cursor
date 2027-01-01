//! New Year: the countdown, midnight, and the owl that is found asleep in the confetti afterwards.
use crate::{brain::*, draw::*, math::*, rig::*};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hat { #[default] None, Winter, Party }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Holding up the seconds.
    Count,
    /// It is midnight.
    Midnight,
    /// Asleep in confetti, until somebody comes; then the rest in turn.
    Found, Startled, Toot, Show,
}
const COLOURS: [u32; 6] = [0xff4d6d, 0xff9f1c, 0x2ec4b6, 0x7b61ff, 0x3a86ff, 0xffd23c];
/// When each rocket starts, and where it bursts, seen from the feet.
const ROCKETS: [(f32, f32, f32); 9] = [(0.15, -96.0, 150.0), (0.55, 104.0, 172.0), (0.95, -50.0, 208.0), (1.45, 128.0, 108.0), (2.0, -132.0, 96.0), (2.5, 62.0, 212.0), (3.2, -108.0, 176.0), (3.7, 112.0, 150.0), (4.1, 0.0, 214.0)];
/// Paper with this much life left just lies there.
pub(crate) const RESTING: f32 = 500.0;
/// How long somebody has to be there before the sleeper notices.
const NOTICES: f32 = 2.8;

impl Owl {
    /// Hold up a number: the seconds that are left.
    pub fn count(&mut self, n: u32) { if self.act() != Some(Act::Count) { self.party = Some((Act::Count, 0.0)); self.trick = None; self.still = 0.0; } self.says = n as f32; }
    pub fn midnight(&mut self, year: u32) { self.party = Some((Act::Midnight, 0.0)); self.says = year as f32; self.trick = Some((Trick::Flap, 0.0)); self.stare = 0.5; self.still = 0.0; self.paper(26, 0.0); }
    /// The party is over and nobody saw it. `already`: the owl was not on the screen until now, so it need not lie down first.
    pub fn sleep_it_off(&mut self, year: u32, already: bool) {
        if already { self.rig = Default::default(); for (c, v) in [(LID, 1.0), (SQUASH, 0.22), (FLUFF, 1.25), (HDROP, 7.0), (HPITCH, 0.24), (HROLL, 0.16), (TUFT, -1.0), (SLIP, 1.0)] { self.rig.x[c] = v; } }
        self.party = Some((Act::Found, 0.0)); self.says = year as f32; self.trick = None; self.still = self.asleep_at() + 0.1; self.den = (self.x, self.y);
        for n in 0..46 {
            let (r, q, a) = (self.rnd(), self.rnd(), self.rnd()); let mut b = Particle { kind: Bit::Confetti(COLOURS[n % 6]), x: (r - 0.5) * 112.0, y: 0.0, vx: 0.0, vy: 0.0, rot: a * 9.0, age: 1.0, life: RESTING + q };
            b.y = b.floor(); if b.x.abs() < 14.0 { b.y -= 5.0; } self.bits.push(b);
        }
        // Some of it landed on the sleeper.
        for (n, (x, y)) in [(-17.0, 52.0), (-21.0, 30.0), (14.0, 24.0), (23.0, 41.0), (-6.0, 13.0), (-13.0, 66.0), (3.0, 34.0)].into_iter().enumerate() { let a = self.rnd(); self.bits.push(Particle { kind: Bit::Confetti(COLOURS[(n * 5) % 6]), x, y, vx: 0.0, vy: 0.0, rot: a * 9.0, age: 1.0, life: RESTING }); }
    }
    pub fn stop_party(&mut self) { self.party = None; self.bits.retain(|b| !matches!(b.kind, Bit::Rocket | Bit::Spark(_) | Bit::Confetti(_))); }
    pub fn act(&self) -> Option<Act> { self.party.map(|p| p.0) }
    pub(crate) fn found(&self) -> bool { self.act() == Some(Act::Found) }
    pub(crate) fn celebrating(&self) -> bool { self.party.is_some_and(|p| p.0 != Act::Found) }
    /// How much room the picture needs around the feet.
    pub fn reach(&self) -> (f32, f32, f32) { if self.celebrating() || self.bits.iter().any(|b| b.life < RESTING && matches!(b.kind, Bit::Rocket | Bit::Spark(_) | Bit::Confetti(_))) { WIDE_REACH } else { REACH } }
    /// How much taller than usual the owl is.
    pub(crate) fn wears_or_holds(&self) -> f32 { if self.rig.x[BOARD].abs() > 0.3 { 30.0 } else if self.hat != Hat::None { 14.0 } else { 0.0 } }

    fn paper(&mut self, n: usize, x: f32) {
        for i in 0..n { let (r, q, a) = (self.rnd() - 0.5, self.rnd(), self.rnd()); self.bits.push(Particle { kind: Bit::Confetti(COLOURS[i % 6]), x: x * 0.4 + r * 30.0, y: 62.0 + q * 20.0, vx: x * 2.0 + r * 250.0, vy: 70.0 + 130.0 * q, rot: a * 9.0, age: 0.0, life: 3.2 + 1.8 * a }); }
    }
    fn rocket(&mut self, n: usize, room: (f32, f32, f32)) {
        // Where there is no room for it, a bit closer.
        let (_, x, y) = ROCKETS[n % ROCKETS.len()]; let (x, y) = (x.clamp((40.0 - room.0).min(-20.0), (room.1 - 40.0).max(20.0)), y.min((room.2 - 36.0).max(88.0)));
        let from = (if x < 0.0 { -20.0 } else { 20.0 }, 34.0); let t = 0.55; let r = self.rnd();
        self.bits.push(Particle { kind: Bit::Rocket, x: from.0, y: from.1, vx: (x - from.0) / t, vy: (y - from.1) / t + 45.0 * t, rot: r * 6.0, age: 0.0, life: t });
    }
    /// A rocket at the end of its way becomes sparks.
    pub(crate) fn burst(&mut self) {
        for i in 0..self.bits.len() {
            let b = self.bits[i]; if !matches!(b.kind, Bit::Rocket) || b.age < b.life { continue; }
            let (c, d, turn) = (self.rnd(), self.rnd(), self.rnd()); let c = (c * 6.0) as usize; let c2 = (c + 1 + (d * 4.0) as usize) % 6;
            for (n, speed, rgb, life) in [(20, 118.0, COLOURS[c], 1.05), (13, 70.0, COLOURS[c2], 0.95)] { for j in 0..n {
                let a = (j as f32 + turn) / n as f32 * TAU; let r = self.rnd(); let v = speed * (0.92 + 0.16 * r);
                self.bits.push(Particle { kind: Bit::Spark(rgb), x: b.x, y: b.y, vx: a.sin() * v, vy: a.cos() * v, rot: 0.0, age: 0.0, life: life + 0.3 * r });
            } }
        }
    }

    /// Walked into the string of lights. False if this is no time for it.
    pub fn tangle(&mut self) -> bool { if self.tangled.is_some() || self.party.is_some() || self.rig.x[TANGLE] > 0.01 { return false; } self.tangled = Some(0.0); self.freed = false; self.still = 0.0; self.stare = 0.7; self.trick = None; true }
    pub fn is_tangled(&self) -> bool { self.tangled.is_some() }
    /// Has it got rid of the lights since the last time somebody asked?
    pub fn just_freed(&mut self) -> bool { std::mem::take(&mut self.freed) }
    pub(crate) fn struggle(&mut self, dt: f32) {
        let Some(t0) = self.tangled else { return }; let t = t0 + dt; self.still = 0.0; self.tangled = Some(t);
        if t0 < 5.2 && t >= 5.2 { self.trick = Some((Trick::Ruffle, 0.0)); } if t > 5.6 || self.party.is_some() { self.tangled = None; self.freed = true; }
    }
    /// Snow falls and settles while the owl keeps still. Every move costs some of it.
    pub(crate) fn let_it_snow(&mut self, dt: f32, i: &Input) {
        let quiet = self.snows && self.party.is_none() && !i.menu && self.still > 2.5 && self.gait == Gait::Stand;
        if quiet {
            self.snow = (self.snow + dt / 45.0).min(1.0); self.flake -= dt;
            if self.flake <= 0.0 {
                let (r, q, s) = (self.rnd(), self.rnd(), self.rnd()); self.flake = if self.asleep() { 1.1 } else { 0.55 } * (0.6 + 0.8 * r);
                // Down to the head, or past it to the ground.
                let x = (q - 0.5) * 150.0; let end = if x.abs() < 24.0 { 86.0 - x.abs() * 0.4 } else { -4.0 + 8.0 * r }; let fall = 19.0 + 9.0 * s;
                self.bits.push(Particle { kind: Bit::Flake, x, y: 140.0, vx: 0.0, vy: -fall, rot: 1.3 + 0.9 * s, age: 0.0, life: (140.0 - end) / fall });
            }
        } else {
            self.flake = 0.4;
            let loses = match self.gait { Gait::Fly => 1.3, Gait::Walk => 0.35, Gait::Stand => if self.snows { 0.0 } else { 0.5 } }; let was = self.snow; self.snow = (self.snow - loses * dt).max(0.0);
            // Now and then a bit of what falls off can be seen.
            if self.gait == Gait::Fly && (was * 9.0).floor() > (self.snow * 9.0).floor() { self.clumps(3, 40.0); }
        }
        if matches!(self.trick, Some((Trick::Ruffle | Trick::Flap | Trick::Pounce, t)) if t > 0.12) || self.turns != 0.0 || self.party.is_some() { self.shake_off(); }
    }
    fn clumps(&mut self, n: usize, speed: f32) { for i in 0..n { let (r, q, s) = (self.rnd() - 0.5, self.rnd(), self.rnd()); let a = (i as f32 + q) / n as f32 * TAU; self.bits.push(Particle { kind: Bit::Clump, x: r * 40.0, y: 74.0 + 14.0 * q, vx: a.sin() * speed, vy: a.cos() * speed * 0.6 + speed * 0.5, rot: 1.6 + 1.8 * s, age: 0.0, life: 0.55 + 0.4 * q }); } }
    /// All of it, at once.
    pub(crate) fn shake_off(&mut self) { if self.snow > 0.04 { let n = 6 + (self.snow * 20.0) as usize; self.clumps(n, 120.0); } self.snow = 0.0; }

    /// What happens next. `woken`: the pointer moved, or something else that would wake a sleeper.
    pub(crate) fn party_goes_on(&mut self, dt: f32, i: &Input, woken: bool, u: f32) {
        let Some((act, t0)) = self.party else { return }; let (t0, t) = if self.hold && act == Act::Midnight && t0 >= 4.6 { self.paper(16, 0.0); (0.1, 0.1 + dt) } else { (t0, t0 + dt) }; let mut next = Some((act, t)); let at = |s: f32| t0 < s && t >= s;
        let room = ((self.x - i.x + i.room_left) / u, (i.x + i.room_right - self.x) / u, (self.y - i.y + i.room_top) / u);
        if act != Act::Found { self.still = 0.0; }
        match act {
            Act::Count => {}
            Act::Midnight => {
                for (n, r) in ROCKETS.iter().enumerate() { if at(r.0) { self.rocket(n, room); } }
                if !self.hold && (at(0.9) || at(2.7)) { self.trick = Some((Trick::Hoot, 0.0)); } if at(4.4) && !self.hold { self.trick = Some((Trick::Flap, 0.0)); }
                if t > 7.5 { next = None; }
            }
            Act::Found => {
                // Nothing before somebody is there. Then it sleeps on for a moment, to be seen.
                if !woken && t0 == 0.0 { next = Some((act, 0.0)); }
                let far = ((i.x - self.den.0) / u).hypot((i.y - self.den.1) / u) > 260.0;
                if t > NOTICES || (far && t > 1.2) {
                    next = Some((Act::Startled, 0.0)); self.still = 0.0; self.trick = Some((Trick::Flap, 0.0)); self.stare = 1.1;
                    // All the paper goes up in the air.
                    for n in 0..self.bits.len() { let (r, q) = (self.rnd() - 0.5, self.rnd()); let b = &mut self.bits[n]; if matches!(b.kind, Bit::Confetti(_)) { b.vx = b.x * 1.6 + r * 150.0; b.vy = 90.0 + q * 150.0; b.life = 3.4 + q * 2.0; b.age = 0.2; } }
                } else { self.still = self.still.max(self.asleep_at() + 0.1); self.trick = None; }
            }
            Act::Startled => if t > 1.3 { next = Some((Act::Toot, 0.0)); },
            Act::Toot => { if at(0.55) { let side = self.rig.x[HYAW].sin(); self.paper(9, if side < 0.0 { -34.0 } else { 34.0 }); } if t > 1.9 { next = Some((Act::Show, 0.0)); } }
            Act::Show => { if at(0.9) { self.rocket(1, room); } if at(1.6) { self.trick = Some((Trick::Hoot, 0.0)); } if t > 5.0 { next = None; } }
        }
        self.party = next;
    }
    /// The hat, the sign and the horn.
    pub(crate) fn party_pose(&mut self, p: &mut [f32; N], look: &mut f32, turn: f32, vx: f32, i: &Input) {
        p[SLIP] = if self.asleep() { 1.0 } else { 0.0 }; p[FLOP] = (-vx * 0.0012 - self.rig.v[LIFT] * 0.006).clamp(-0.9, 0.9);
        if let Some(t) = self.tangled {
            p[TANGLE] = if t < 5.35 { 1.0 } else { 0.0 };
            if t > 0.7 && t < 5.2 && self.trick.is_none() {
                // It looks itself over, then pulls: first one way, then the other.
                let pull = smooth((t - 2.2) * 2.0); let s = (t * 7.5).sin(); p[ROLL] += 0.13 * s * pull; p[SQUASH] += 0.07 * (t * 15.0).sin() * pull; p[HROLL] += lerp(0.30, -0.16 * s, pull); p[HPITCH] += 0.30; p[TUFT] = -0.5; p[LID] = 0.22; p[GY] = -0.8;
                *look += (t * 2.1).sin() * 0.5 * (1.0 - pull);
                if self.gait == Gait::Stand { p[LOPEN] = 0.10 * pull * s.max(0.0); p[ROPEN] = 0.10 * pull * (-s).max(0.0); }
            }
        }
        let Some((act, t)) = self.party else { return }; let ahead = turn + (-turn + PI).rem_euclid(TAU) - PI; // the nearest way to face the viewer
        if (act == Act::Midnight && t < 6.6) || act == Act::Count || (act == Act::Show && t < 4.4) {
            // On the side where there is room for it.
            let s = if i.room_right < 105.0 * i.unit { -1.0 } else { 1.0 }; let (open, flap) = if s > 0.0 { (ROPEN, RFLAP) } else { (LOPEN, LFLAP) };
            p[BOARD] = s; p[open] = 0.82; p[flap] = 0.55 + (t * 5.0).sin() * 0.07; p[TUFT] += 0.5; if self.trick.is_none() { *look = ahead; }
        }
        match act {
            // Every second it stretches a little.
            Act::Count => { let beat = 1.0 - i.second.fract(); p[SQUASH] -= 0.12 * smooth(beat * 3.0 - 2.0); p[PUPIL] = 0.3; p[LID] = 0.0; }
            Act::Toot => { let blow = smooth(t * 5.0 - 1.6) * smooth((1.5 - t) * 6.0); p[HORN] = (if t < 1.7 { 1.0 } else { 0.0 }) + blow; p[SQUASH] += 0.10 * blow; p[LID] = 0.75 * blow; p[TUFT] = 0.6; p[FLUFF] = blow; p[HPITCH] = -0.12 * blow; *look = ahead + if turn.sin() < 0.0 { -0.95 } else { 0.95 }; }
            Act::Startled => { p[TUFT] = 1.0; p[LID] = 0.0; if t < 0.9 { p[LOPEN] = p[LOPEN].max(0.5); p[ROPEN] = p[ROPEN].max(0.5); } else { *look = ahead + (t * 9.0).sin() * 0.5; } }
            _ => {}
        }
    }
}

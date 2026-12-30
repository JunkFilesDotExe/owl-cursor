//! Decides what the owl is doing and turns that into a target pose for the skeleton.
use crate::draw::{Bit, Particle};
use crate::math::*;
use crate::rig::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CursorKind { #[default] Arrow, Hand, Text, Busy, Other }

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub x: f32, pub y: f32,            // pointer, in screen pixels
    pub unit: f32,                     // screen pixels per owl unit
    pub left: bool, pub right: bool, pub middle: bool, // held now
    pub clicks: [u8; 3],               // presses since the last frame: left, right, middle
    pub wheel: f32,                    // notches since the last frame, + = away from the user
    pub cursor: CursorKind,
    pub menu: bool,                    // pointer is over a menu
    pub glued: bool,                   // the arrow is hidden, so the owl must sit exactly on the spot
    pub room_top: f32,                 // pixels above the pointer before the desktop ends
    pub room_right: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick { TapLeft, TapRight, Flap, Hoot, Stretch, LookBehind, TiltL, TiltR, Preen, Ruffle, Tumble, Nap }
pub const TRICKS: [(&str, Trick); 8] = [
    ("Hoot", Trick::Hoot), ("Tilt head", Trick::TiltL), ("Look behind", Trick::LookBehind), ("Stretch a wing", Trick::Stretch),
    ("Preen", Trick::Preen), ("Flap", Trick::Flap), ("Tumble", Trick::Tumble), ("Nap", Trick::Nap),
];
impl Trick {
    fn len(self) -> f32 {
        match self {
            Trick::TapLeft => 0.34, Trick::TapRight => 0.42, Trick::Flap => 0.60, Trick::Hoot => 1.5, Trick::Stretch => 1.7,
            Trick::LookBehind => 2.4, Trick::TiltL | Trick::TiltR => 1.7, Trick::Preen => 2.2, Trick::Ruffle => 0.75,
            Trick::Tumble | Trick::Nap => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gait { Stand, Walk, Fly }

const DROWSY: f32 = 14.0;
const ASLEEP: f32 = 22.0;

pub struct Owl {
    pub rig: Rig,
    pub x: f32, pub y: f32,           // where the talons are, in screen pixels
    vx: f32, vy: f32,
    pub gait: Gait, gait_t: f32,
    step: f32, beat: f32,
    face: f32,                        // body heading we want
    trick: Option<(Trick, f32)>,
    still: f32,                       // seconds since anything happened
    next_fidget: f32, next_blink: f32, blink: f32,
    turns: f32, roll_dir: f32,
    held: f32, last: (f32, f32), drag: bool, press_at: (f32, f32),
    pspeed: f32, stare: f32,
    pub bits: Vec<Particle>, zed: f32,
    t: f32, seed: u32, started: bool,
}
impl Default for Owl { fn default() -> Self { Self::new(7) } }

/// Heading for a direction of travel, turned a little towards the viewer so the face stays in sight.
fn heading(vx: f32, vy: f32, cheat: f32) -> f32 { let a = vx.atan2(vy); a - cheat * a.sin() }
fn near_angle(from: f32, to: f32) -> f32 { from + (to - from + PI).rem_euclid(TAU) - PI }

impl Owl {
    pub fn new(seed: u32) -> Self {
        Owl { rig: Rig::default(), x: 0., y: 0., vx: 0., vy: 0., gait: Gait::Stand, gait_t: 0., step: 0., beat: 0., face: 0.0, trick: None,
            still: 0., next_fidget: 3.0, next_blink: 2.0, blink: 0., turns: 0., roll_dir: 1.0, held: 0., last: (0., 0.), drag: false,
            press_at: (0., 0.), pspeed: 0., stare: 0., bits: vec![], zed: 0., t: 0., seed: seed | 1, started: false }
    }
    fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 16777216.0 }
    pub fn asleep(&self) -> bool { self.still > ASLEEP }
    /// True when nothing is moving quickly, so the host can draw fewer frames.
    pub fn calm(&self) -> bool { self.gait == Gait::Stand && self.trick.is_none() && self.still > 1.5 && self.rig.v.iter().all(|v| v.abs() < 1.5) }
    pub fn play(&mut self, t: Trick) {
        self.still = 0.0; self.next_fidget = 5.0;
        match t {
            Trick::Tumble => self.tumble(1.0),
            Trick::Nap => { self.still = ASLEEP + 0.1; self.trick = None; }
            t => self.trick = Some((t, 0.0)),
        }
    }
    /// Appear at a spot without flying there.
    pub fn place(&mut self, x: f32, y: f32) { self.x = x; self.y = y; self.vx = 0.; self.vy = 0.; self.last = (x, y); self.started = true; self.still = 0.0; }
    fn tumble(&mut self, dir: f32) {
        // Allow at most one more turn than is already under way.
        let left = self.turns * TAU - self.rig.x[TUMBLE];
        if left.abs() < 2.2 || left.signum() != dir { self.turns += dir; self.roll_dir = dir; }
    }
    fn puff(&mut self, n: usize) {
        for _ in 0..n {
            let a = self.rnd() * PI; let (r, w) = (self.rnd(), self.rnd());
            self.bits.push(Particle { kind: Bit::Feather, x: a.cos() * 30.0, y: 34.0 + a.sin() * 22.0, vx: a.cos() * (30.0 + 40.0 * r), vy: 20.0 + 45.0 * r, rot: a + w, age: 0., life: 0.9 + 0.5 * w });
        }
    }

    pub fn update(&mut self, dt: f32, i: &Input) {
        let dt = dt.clamp(0.0005, 0.05);
        let u = i.unit.max(0.05);
        self.t += dt;
        if !self.started { self.started = true; self.x = i.x; self.y = i.y; self.last = (i.x, i.y); }

        // --- what the hand is doing ---
        let (pdx, pdy) = ((i.x - self.last.0) / u, (i.y - self.last.1) / u);
        self.last = (i.x, i.y);
        let moved = pdx.hypot(pdy) > 0.01;
        self.pspeed += (pdx.hypot(pdy) / dt - self.pspeed) * (1.0 - (-dt * 14.0).exp());
        let any_click = i.clicks.iter().any(|c| *c > 0);
        if moved || any_click || i.wheel != 0.0 || i.left || i.right || i.middle || i.cursor == CursorKind::Busy {
            if self.still > ASLEEP { self.trick = Some((Trick::Ruffle, 0.0)); self.stare = 0.8; for b in &mut self.bits { b.life = b.life.min(b.age + 0.25); } }
            self.still = 0.0; self.next_fidget = 2.5 + self.t.fract() * 2.0;
        } else { self.still += dt; }

        // --- follow ---
        let up = 98.0 * self.rig.x[SIZE];
        let tuck = smooth(1.0 - i.room_top / (up * u)); // 1 when there is no room above: step down beside the pointer
        let side = if i.room_right < 90.0 * u { -1.0 } else { 1.0 };
        let (tx, ty) = (i.x + tuck * side * 46.0 * u, i.y + ((up + 4.0) * u - i.room_top).max(0.0) * tuck.sqrt());
        if i.glued {
            // No lag allowed: sit exactly on the spot, and only smooth the speed the animation sees.
            let e = 1.0 - (-dt * 25.0).exp();
            self.vx += ((tx - self.x) / dt - self.vx) * e; self.vy += ((ty - self.y) / dt - self.vy) * e;
            self.x = tx; self.y = ty;
        } else {
            let w = if self.gait == Gait::Fly { 10.5 } else { 15.0 };
            let n = (dt * 240.0).ceil().max(1.0); let h = dt / n;
            for _ in 0..n as usize {
                self.vx += (w * w * (tx - self.x) - 1.85 * w * self.vx) * h; self.vy += (w * w * (ty - self.y) - 1.85 * w * self.vy) * h;
                self.x += self.vx * h; self.y += self.vy * h;
            }
        }
        let (vx, vy) = (self.vx / u, self.vy / u);
        let speed = vx.hypot(vy);
        let far = ((tx - self.x) / u).hypot((ty - self.y) / u).max(speed * 0.10);

        // --- dragging ---
        if i.clicks[0] > 0 { self.press_at = (i.x, i.y); }
        self.drag = i.left && i.cursor != CursorKind::Text && (self.drag || ((i.x - self.press_at.0) / u).hypot((i.y - self.press_at.1) / u) > 9.0);
        self.held = if i.left || i.right || i.middle { self.held + dt } else { 0.0 };

        // --- gait ---
        self.gait_t += dt;
        let was = self.gait;
        let wants_fly = far > 52.0 || (self.drag && far > 3.0);
        self.gait = match self.gait {
            Gait::Fly if self.gait_t > 0.30 && far < 13.0 && !self.drag => Gait::Stand,
            Gait::Fly => Gait::Fly,
            _ if wants_fly => Gait::Fly,
            Gait::Walk if far < 2.0 => Gait::Stand,
            Gait::Stand if far > 5.0 => Gait::Walk,
            g => g,
        };
        if was != self.gait {
            self.gait_t = 0.0;
            if self.gait == Gait::Fly { self.beat = 0.25; if far > 260.0 && self.rnd() < 0.45 { self.puff(2); } }
            if was == Gait::Fly { self.rig.v[SQUASH] += 7.0; self.rig.v[TUFT] -= 6.0; }
        }
        if self.gait != Gait::Stand && speed > 25.0 { self.face = heading(vx, vy, 0.50); }
        if self.gait == Gait::Stand && self.gait_t > 0.35 {
            // Settle to a three-quarter view towards the user, on the side it arrived from.
            let f = (self.face + PI).rem_euclid(TAU) - PI;
            self.face = f.clamp(-0.42, 0.42);
        }

        // --- clicks and wheel ---
        if i.clicks[1] > 0 { self.trick = Some((Trick::TapRight, 0.0)); }
        if i.clicks[2] > 0 { self.trick = Some((Trick::Flap, 0.0)); self.puff(4); }
        if i.clicks[0] > 0 { self.trick = Some((Trick::TapLeft, 0.0)); }
        if i.wheel.abs() > 0.01 { self.tumble(if i.wheel > 0.0 { -1.0 } else { 1.0 }); self.trick = None; }

        // --- target pose ---
        let mut p = REST;
        let turn = near_angle(self.rig.x[YAW], self.face);
        p[YAW] = turn;
        let mut look = turn; // head heading
        let breathe = (self.t * 2.2).sin();
        p[SQUASH] = breathe * 0.018; p[TUFT] = 0.0;
        let fwd = (vx * vx + vy * vy).sqrt();

        match self.gait {
            Gait::Stand => {}
            Gait::Walk => {
                let hop = fwd > 170.0;
                self.step += fwd * dt / if hop { 40.0 } else { 26.0 };
                let ph = self.step * PI;
                if hop {
                    let a = (ph).sin().abs();
                    p[LIFT] = a * 13.0; p[SQUASH] = 0.16 - a * 0.34; p[PITCH] = 0.26;
                    for (ix, s) in [(LFX, -1.0), (RFX, 1.0)] { p[ix] = s * 8.5; p[ix + 1] = a * 12.0; p[ix + 2] = 3.0 + a * 5.0; }
                    p[LOPEN] = 0.18 * a; p[ROPEN] = 0.18 * a; p[LFLAP] = -0.4; p[RFLAP] = -0.4; p[TUFT] = -0.4;
                } else {
                    let s = ph.sin();
                    p[ROLL] = s * 0.17; p[LIFT] = s.abs() * 2.0; p[PITCH] = 0.14; p[HROLL] = -s * 0.10;
                    p[LFY] = (s).max(0.0) * 8.0; p[RFY] = (-s).max(0.0) * 8.0;
                    p[LFZ] = 5.0 + ph.cos() * 6.0; p[RFZ] = 5.0 - ph.cos() * 6.0;
                }
            }
            Gait::Fly => {
                let quick = (fwd / 900.0).min(1.0);
                self.beat += dt * lerp(4.6, 6.0, quick);
                let ph = self.beat * TAU;
                let s = ph.sin();
                let landing = !self.drag && far < 70.0 && self.gait_t > 0.2;
                p[LIFT] = 9.0 - ph.cos() * 4.0;
                p[LFLAP] = 0.12 + s * 0.85; p[RFLAP] = p[LFLAP];
                let open = if ph.cos() > 0.0 { 0.86 } else { 1.04 }; // fold a little on the upstroke
                p[LOPEN] = open; p[ROPEN] = open;
                p[PITCH] = lerp(0.15, 0.62, quick); p[SQUASH] = -0.05;
                p[TAIL] = -0.1 + 0.25 * quick; p[TFAN] = 0.5; p[TUFT] = -0.9 * quick; p[LID] = 0.12; p[HDROP] = 3.0 * quick;
                for (ix, sd) in [(LFX, -1.0), (RFX, 1.0)] { p[ix] = sd * 7.5; p[ix + 1] = 12.0; p[ix + 2] = lerp(0.0, -16.0, quick); }
                p[GRIP] = 0.7;
                if landing {
                    p[PITCH] = -0.32; p[TFAN] = 1.0; p[TAIL] = -0.5; p[GRIP] = 0.0;
                    for ix in [LFX, RFX] { p[ix + 1] = 2.0; p[ix + 2] = 14.0; }
                }
                if self.drag {
                    // Both feet hold on to what is being carried, exactly at the pointer.
                    p[LIFT] = 15.0 - ph.cos() * 5.0; p[PITCH] = lerp(0.10, 0.38, quick); p[GRIP] = 1.0;
                    for (ix, sd) in [(LFX, -1.0), (RFX, 1.0)] { p[ix] = sd * 6.5; p[ix + 1] = 4.0; p[ix + 2] = 1.0; }
                    p[HPITCH] = 0.30; p[PUPIL] = 0.4;
                }
            }
        }
        // Loose parts trail behind the motion; the body banks into it.
        let bank = (self.vx / u * 0.0006).clamp(-0.4, 0.4);
        if self.gait == Gait::Fly { p[ROLL] += bank * turn.cos(); }
        p[TAIL] += (-vy * 0.0004).clamp(-0.3, 0.3);

        // Eyes and head lead the way.
        if speed > 40.0 { look = near_angle(turn, heading(vx, vy, 0.72)); p[GY] = (-vy / 700.0).clamp(-0.6, 0.6); }

        if self.gait == Gait::Stand {
            match i.cursor {
                CursorKind::Hand => { p[TUFT] = 1.0; p[PUPIL] = 0.95; p[HPITCH] = 0.26; p[PITCH] = 0.20; p[GY] = -0.7; p[LID] = 0.0; }
                CursorKind::Text => { p[HPITCH] = 0.28; p[GY] = -0.8; p[GX] = (self.t * 2.4).sin() * 0.7; p[LID] = 0.22; }
                _ => {}
            }
            if i.cursor == CursorKind::Busy { p[PUPIL] = -0.5; p[TUFT] = 0.4; }
        }
        p[SIZE] = if i.menu { 0.62 } else if i.cursor == CursorKind::Text { 0.72 } else { 1.0 };

        // --- fidgets, drowsiness, sleep ---
        if self.still > 0.0 && self.trick.is_none() && self.gait == Gait::Stand && self.still < DROWSY {
            self.next_fidget -= dt;
            if self.next_fidget <= 0.0 {
                let r = self.rnd();
                self.next_fidget = 2.2 + 2.5 * self.rnd();
                let t = match (r * 10.0) as u32 { 0 | 1 => Trick::TiltL, 2 | 3 => Trick::TiltR, 4 => Trick::LookBehind, 5 => Trick::Preen, 6 => Trick::Stretch, 7 => Trick::Hoot, 8 => Trick::Ruffle, _ => Trick::TiltL };
                self.trick = Some((t, 0.0));
            }
        }
        if self.still > DROWSY && self.trick.is_none() {
            let d = smooth((self.still - DROWSY) / (ASLEEP - DROWSY));
            let nod = (self.still * 1.3).sin().max(0.0).powi(3);
            p[LID] = lerp(0.3, 0.8, d) + nod * 0.2; p[HPITCH] = 0.12 + nod * 0.25 * (1.0 - d); p[TUFT] = -0.7 * d; p[FLUFF] = d; p[HDROP] = 4.0 * d;
            if self.asleep() {
                let b = (self.t * 1.5).sin();
                p[LID] = 1.0; p[SQUASH] = 0.22 + b * 0.05; p[FLUFF] = 1.25 + b * 0.12; p[HDROP] = 7.0; p[HPITCH] = 0.24 + b * 0.03; p[HROLL] = 0.16; p[TUFT] = -1.0; p[TAIL] = 0.1;
                self.zed -= dt;
                if self.zed <= 0.0 && self.rig.x[LID] > 0.9 {
                    self.zed = 1.5;
                    let y = 88.0 * self.rig.x[SIZE];
                    self.bits.push(Particle { kind: Bit::Zed, x: 22.0, y, vx: 9.0, vy: 16.0, rot: -0.15, age: 0., life: 2.4 });
                }
            }
        }

        // --- tricks ---
        if let Some((tr, t)) = self.trick {
            let len = tr.len(); let k = t / len; let env = smooth(k * 5.0) * smooth((1.0 - k) * 5.0);
            match tr {
                Trick::TapLeft => { // lift a foot, stamp on the spot, nod after it
                    if t < 0.07 { p[RFY] = 15.0; p[RFZ] = 13.0; p[ROLL] -= 0.13; } else { p[RFX] = 2.0; p[RFY] = 0.0; p[RFZ] = 9.0; p[SQUASH] += 0.20; p[HPITCH] += 0.42; p[PITCH] += 0.18; p[HDROP] += 3.0; }
                    p[GRIP] = if t < 0.07 { 0.6 } else { 0.0 }; p[TUFT] = 0.8; p[GY] = -0.8;
                }
                Trick::TapRight => { // swat with a wing
                    p[ROPEN] = 0.95; p[RFLAP] = if t < 0.13 { 0.95 } else { -0.75 };
                    p[ROLL] += if t < 0.13 { -0.12 } else { 0.22 }; look = turn + 0.45; p[HPITCH] += 0.2; p[TUFT] = 0.7;
                }
                Trick::Flap => { // jump with both wings up
                    let a = (k * PI).sin(); p[LIFT] = a * 24.0; p[LOPEN] = 1.05; p[ROPEN] = 1.05;
                    p[LFLAP] = if k < 0.45 { 0.95 } else { -0.55 }; p[RFLAP] = p[LFLAP]; p[TFAN] = 1.0; p[TUFT] = 1.0; p[LID] = 0.0; p[PUPIL] = -0.7;
                    p[SQUASH] = if k < 0.12 { 0.25 } else { -0.18 }; p[GRIP] = 0.5; for ix in [LFX, RFX] { p[ix + 1] = a * 20.0; }
                }
                Trick::Hoot => { // puff up, two hoots
                    let h = (t * TAU / 0.62).sin().max(0.0) * env;
                    p[FLUFF] = env * 1.6; p[HPITCH] = -0.16 * env + h * 0.22; p[SQUASH] = 0.05 + h * 0.13; p[LID] = 0.35 * env; p[TUFT] = 0.5 * env - h; p[HDROP] = h * 5.0; look = near_angle(turn, 0.0);
                }
                Trick::Stretch => { // one wing and the leg under it
                    p[LOPEN] = env * 1.08; p[LFLAP] = -0.30 * env; p[LFX] = -9.0 - 8.0 * env; p[LFZ] = 5.0 - 9.0 * env; p[ROLL] = 0.16 * env; look = turn + 0.4 * env; p[LID] = 0.45 * env; p[TFAN] = env;
                }
                Trick::LookBehind => { // the owl speciality: head right round, body still
                    let a = if k < 0.28 { smooth(k / 0.28) } else if k < 0.72 { 1.0 } else { 1.0 - smooth((k - 0.72) / 0.28) };
                    look = turn + a * 3.3 * if self.seed & 64 == 0 { 1.0 } else { -1.0 }; p[TUFT] = 0.3;
                }
                Trick::TiltL | Trick::TiltR => { let s = if tr == Trick::TiltL { 1.0 } else { -1.0 }; p[HROLL] = s * 0.85 * env; p[PUPIL] = 0.7 * env; p[TUFT] = 0.6 * env; look = near_angle(turn, 0.0); }
                Trick::Preen => {
                    look = turn + 1.25 * env; p[HPITCH] = env * (0.62 + 0.13 * (t * 17.0).sin()); p[HDROP] = 4.0 * env; p[LID] = 0.75 * env; p[ROPEN] = 0.28 * env; p[RFLAP] = 0.25 * env; p[HROLL] = -0.2 * env;
                }
                Trick::Ruffle => { let s = (t * 38.0).sin() * env; p[ROLL] = s * 0.15; p[HROLL] = -s * 0.34; p[FLUFF] = 1.7 * env; p[LID] = 0.5 * env; p[LOPEN] = 0.16 * env; p[ROPEN] = 0.16 * env; p[TUFT] = s; }
                Trick::Tumble | Trick::Nap => {}
            }
            // Keep leaning on the button for as long as it is held.
            let hold = self.held > 0.0 && t > 0.16 && matches!(tr, Trick::TapLeft | Trick::TapRight) && !self.drag;
            let t = if hold { t } else { t + dt };
            self.trick = if t >= len || (self.gait == Gait::Fly && !matches!(tr, Trick::TapLeft | Trick::TapRight | Trick::Flap)) { None } else { Some((tr, t)) };
        }
        if i.cursor == CursorKind::Busy && self.gait == Gait::Stand {
            // Waiting: the head goes round and round. (It snaps back the short way when done.)
            look = self.rig.x[HYAW] + 1.0; p[TUFT] = -0.3;
        }

        // --- tumble ---
        p[TUMBLE] = self.turns * TAU;
        let left = (p[TUMBLE] - self.rig.x[TUMBLE]).abs();
        if left > 0.25 {
            let m = smooth(left / 1.2);
            p[YAW] = near_angle(turn, 0.95 * if self.face < 0.0 { -1.0 } else { 1.0 }); look = p[YAW];
            p[SQUASH] = 0.16 * m; p[HDROP] = 9.0 * m; p[HPITCH] = 0.45 * m; p[LID] = 0.95 * m;
            for ix in [LFX, RFX] { p[ix + 1] = 12.0 * m; p[ix + 2] = 14.0 * m; } p[GRIP] = m; p[LOPEN] = 0.12; p[ROPEN] = 0.12;
        } else if self.turns != 0.0 && self.rig.v[TUMBLE].abs() < 0.3 && left < 0.01 { self.rig.x[TUMBLE] -= self.turns * TAU; self.turns = 0.0; p[TUMBLE] = 0.0; }

        // --- blinking ---
        self.next_blink -= dt;
        if self.next_blink <= 0.0 { self.blink = 0.13; self.next_blink = if self.rnd() < 0.2 { 0.3 } else { 1.8 + 3.5 * self.rnd() }; }
        if self.blink > 0.0 { self.blink -= dt; if !matches!(self.trick, Some((Trick::Flap, _))) { p[LID] = 1.0; } }
        if self.stare > 0.0 { self.stare -= dt; p[LID] = 0.0; p[PUPIL] = -0.9; p[TUFT] = 1.0; }

        // Keep the head within an owl's reach of the body (about 270 degrees; less while moving).
        p[HYAW] = if i.cursor == CursorKind::Busy { look } else { near_angle(self.rig.x[HYAW], look) };
        if matches!(self.trick, Some((Trick::LookBehind, _))) { p[HYAW] = look; }
        self.rig.step(&p, dt);
        // Unwind whole turns so the angles stay small.
        for ix in [YAW, HYAW] { if self.rig.x[ix].abs() > PI * 3.0 { let r = (self.rig.x[ix] / TAU).round() * TAU; self.rig.x[ix] -= r; } }

        for b in &mut self.bits {
            b.age += dt; b.x += b.vx * dt; b.y += b.vy * dt;
            match b.kind { Bit::Feather => { b.vy -= 95.0 * dt; b.vx *= 1.0 - 1.5 * dt; b.vy = b.vy.max(-26.0); b.rot += (b.age * 7.0).sin() * 3.0 * dt; } Bit::Zed => { b.rot = (b.age * 2.5).sin() * 0.25; } }
        }
        self.bits.retain(|b| b.age < b.life);
    }
}

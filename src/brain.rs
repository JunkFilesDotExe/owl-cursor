//! Decides what the owl is doing and turns that into a target pose for the skeleton.
use crate::draw::{mouth_on_screen, Bit, Particle, TILT};
use crate::math::*;
use crate::party::{Act, Hat, RESTING};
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
    pub room_left: f32,
    pub room_bottom: f32,              // only asked for by an owl that keeps out of the way
    pub quiet: bool,                   // keep out of the way: beside the pointer, see-through and calm
    pub keys: u8,                      // key presses since the last frame: how many, never which
    pub caret: Option<(f32, f32)>,     // where text is being typed, if the app says so
    pub hour: f32,                     // local time, 0..24
    pub second: f32,                   // the seconds of it, 0..60
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick { TapLeft, TapRight, Flap, Hoot, Stretch, LookBehind, TiltL, TiltR, Preen, Ruffle, Yawn, Pellet, Moult, Pounce, Dizzy, Petted, Tumble, Nap }
pub const TRICKS: [(&str, Trick); 14] = [
    ("Hoot", Trick::Hoot), ("Tilt head", Trick::TiltL), ("Look behind", Trick::LookBehind), ("Stretch a wing", Trick::Stretch),
    ("Preen", Trick::Preen), ("Flap", Trick::Flap), ("Tumble", Trick::Tumble), ("Pounce", Trick::Pounce), ("Get dizzy", Trick::Dizzy),
    ("Be petted", Trick::Petted), ("Drop a feather", Trick::Moult), ("Cough up a pellet", Trick::Pellet), ("Yawn", Trick::Yawn), ("Nap", Trick::Nap),
];
impl Trick {
    fn len(self) -> f32 {
        match self {
            Trick::TapLeft => 0.34, Trick::TapRight => 0.42, Trick::Flap => 0.60, Trick::Hoot => 1.5, Trick::Stretch => 1.7,
            Trick::LookBehind => 2.4, Trick::TiltL | Trick::TiltR => 1.7, Trick::Preen => 2.2, Trick::Ruffle => 0.75,
            Trick::Yawn => 2.1, Trick::Pellet => 2.6, Trick::Moult => 1.6, Trick::Pounce => LEAP + 0.55,
            Trick::Dizzy | Trick::Petted | Trick::Tumble | Trick::Nap => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gait { Stand, Walk, Fly }

/// Seconds of crouching and wiggling before a pounce.
const LEAP: f32 = 0.80;

/// Owls are night birds: 0 in the middle of the day, 1 at night, easing over dawn and dusk.
fn night(hour: f32) -> f32 { smooth((((hour - 1.0) / 24.0 * TAU).cos() + 0.45) / 0.7) }

/// One sweep of the pointer in one direction: when it ended, how far it went (owl units), how fast.
#[derive(Clone, Copy)]
struct Sweep { at: f32, len: f32, speed: f32 }

/// A foot is either planted, and then it does not move over the ground at all, or swinging to its next spot.
#[derive(Clone, Copy, Default)]
struct Foot { at: (f32, f32), from: (f32, f32), up: bool, t: f32, dur: f32, lift: f32 }

pub struct Owl {
    pub rig: Rig,
    pose: [f32; N],
    feet: [Foot; 2], grounded: bool, hopping: bool, hop: f32,
    pub x: f32, pub y: f32,           // where the talons are, in screen pixels
    vx: f32, vy: f32,
    pub gait: Gait, gait_t: f32,
    beat: f32,
    face: f32,                        // body heading we want
    pub(crate) trick: Option<(Trick, f32)>,
    pub(crate) still: f32,                       // seconds since anything happened
    next_fidget: f32, next_blink: f32, blink: f32,
    pub(crate) turns: f32, roll_dir: f32,
    held: f32, last: (f32, f32), drag: bool, press_at: (f32, f32),
    pspeed: f32, pub(crate) stare: f32,
    run: (f32, f32), run_t: f32, sweeps: Vec<Sweep>,
    dizzy: f32, spin: f32,
    pet: Option<(f32, f32)>, pet_t: f32, heart: f32,
    tease: Option<(f32, f32, f32, f32)>, pub(crate) den: (f32, f32), last_pounce: f32, // where the pointer started from, for how long, how far at most
    typing: f32, key_t: f32, foot: bool, key_run: f32,
    peek: f32, night: f32, last_mess: f32,
    /// How far it holds back, 0 to 1, for how long it need not, and which side of the pointer it is on: -1 is left, and above.
    pub(crate) shy: f32, fading: bool, bold: f32, beside: (f32, f32),
    pub bits: Vec<Particle>, zed: f32,
    /// There is a letter to carry.
    pub mail: bool,
    /// It is snowing, and this much of it has settled.
    pub snows: bool, pub(crate) snow: f32, pub(crate) flake: f32,
    /// How long the owl has been tangled in the string of lights.
    pub(crate) tangled: Option<f32>, pub(crate) freed: bool,
    pub hat: Hat, pub(crate) party: Option<(Act, f32)>, pub(crate) says: f32,
    t: f32, seed: u32, started: bool,
}
impl Default for Owl { fn default() -> Self { Self::new(7) } }

/// The part of a hop spent pushing off, with both feet on the ground.
const PUSH: f32 = 0.34;
/// Height over one hop, 0 to 1.
fn hop_arc(phase: f32) -> f32 { let k = ((phase - PUSH) / (1.0 - PUSH)).clamp(0.0, 1.0); 4.0 * k * (1.0 - k) }
/// Heading for a direction of travel, turned a little towards the viewer so the face stays in sight.
fn heading(vx: f32, vy: f32, cheat: f32) -> f32 { let a = vx.atan2(vy); a - cheat * a.sin() }
fn near_angle(from: f32, to: f32) -> f32 { from + (to - from + PI).rem_euclid(TAU) - PI }

impl Owl {
    pub fn new(seed: u32) -> Self {
        Owl { mail: false, rig: Rig::default(), pose: REST, feet: Default::default(), grounded: false, hopping: false, hop: 0.0, x: 0., y: 0., vx: 0., vy: 0., gait: Gait::Stand, gait_t: 0., beat: 0., face: 0.0, trick: None,
            still: 0., next_fidget: 3.0, next_blink: 2.0, blink: 0., turns: 0., roll_dir: 1.0, held: 0., last: (0., 0.), drag: false,
            press_at: (0., 0.), pspeed: 0., stare: 0., run: (0., 0.), run_t: 0., sweeps: vec![],
            dizzy: 0., spin: 0., pet: None, pet_t: 0., heart: 0., tease: None, den: (0., 0.), last_pounce: -20.0, typing: 0., key_t: 9., foot: false, key_run: 0.,
            peek: 0., night: 0.5, last_mess: -120.0, shy: 0., fading: false, bold: 0., beside: (-1.0, 1.0), bits: vec![], zed: 0., snows: false, snow: 0., flake: 1.0, tangled: None, freed: false, hat: Hat::None, party: None, says: 0., t: 0., seed: seed | 1, started: false }
    }
    pub(crate) fn rnd(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / 16777216.0 }
    pub fn asleep(&self) -> bool { self.still > self.asleep_at() }
    fn drowsy_at(&self) -> f32 { lerp(10.0, 26.0, self.night) }
    pub(crate) fn asleep_at(&self) -> f32 { lerp(17.0, 38.0, self.night) }
    fn crouching(&self) -> bool { matches!(self.trick, Some((Trick::Pounce, t)) if t < LEAP) }
    /// True when nothing is moving quickly, so the host can draw fewer frames.
    pub fn calm(&self) -> bool { !self.celebrating() && self.tangled.is_none() && self.gait == Gait::Stand && self.trick.is_none() && self.dizzy <= 0.0 && self.pet.is_none() && self.typing <= 0.0 && !self.fading && self.still > 1.5 && self.rig.v.iter().all(|v| v.abs() < 1.5) }
    /// How solid to paint it, 0 to 1. Keeping out of the way, it lets you see what is behind it.
    pub fn solid(&self) -> f32 { lerp(1.0, 0.42, self.shy) }
    /// Awake with nothing else to do, so it looks at whatever is shown to it.
    pub fn heeds(&self) -> bool { !self.asleep() && self.trick.is_none() && self.party.is_none() && self.tangled.is_none() && self.dizzy <= 0.0 && self.pet.is_none() }
    pub fn play(&mut self, t: Trick) {
        self.still = 0.0; self.next_fidget = 5.0; self.bold = t.len() + 1.5;
        match t {
            Trick::Tumble => self.tumble(1.0),
            Trick::Nap => { self.still = self.asleep_at() + 0.1; self.trick = None; }
            Trick::Dizzy => self.dizzy = 2.8,
            Trick::Petted => { self.pet = Some((self.x, self.y - 62.0)); self.pet_t = 0.0; self.trick = None; }
            Trick::Pounce => { self.den = (self.x, self.y); self.trick = Some((t, 0.0)); }
            t => self.trick = Some((t, 0.0)),
        }
    }
    /// What to draw: the skeleton, with the feet where they stand on the ground.
    pub fn pose(&self) -> &[f32; N] { &self.pose }
    /// Which feet (left, right) are standing still on the ground.
    pub fn planted(&self) -> [bool; 2] { self.feet.map(|f| self.grounded && !f.up) }

    /// Appear at a spot without flying there.
    pub fn place(&mut self, x: f32, y: f32) { self.x = x; self.y = y; self.vx = 0.; self.vy = 0.; self.last = (x, y); self.started = true; self.still = 0.0; self.grounded = false; }
    fn tumble(&mut self, dir: f32) {
        // Allow at most one more turn than is already under way.
        let left = self.turns * TAU - self.rig.x[TUMBLE];
        if left.abs() < 2.2 || left.signum() != dir { self.turns += dir; self.roll_dir = dir; }
    }
    fn puff(&mut self, n: usize) {
        for i in 0..n {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 }; let (r, w) = (self.rnd(), self.rnd()); let a = 0.5 + r;
            self.bits.push(Particle { kind: Bit::Feather, x: side * (36.0 + 10.0 * w), y: 14.0 + 24.0 * (i / 2) as f32 + 6.0 * r, vx: side * (30.0 + 40.0 * (i / 2) as f32 + 15.0 * r), vy: 15.0 + 35.0 * w, rot: a + w, age: 0., life: 0.9 + 0.5 * w });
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
        let rested = self.still;
        self.night += (night(i.hour) - self.night) * if self.t < 0.1 { 1.0 } else { dt * 0.5 };
        let hands_off = !(any_click || i.wheel != 0.0 || i.left || i.right || i.middle);
        let mut woken = moved || !hands_off || i.cursor == CursorKind::Busy;

        // Typing. Awake, it keeps the owl company; asleep, it only opens one eye unless it goes on.
        self.typing = if i.keys > 0 { 1.1 } else { self.typing - dt };
        self.key_t += dt;
        if i.keys > 0 { self.key_t = 0.0; self.foot = !self.foot; }
        if self.typing > 0.0 { self.key_run += dt; if !self.asleep() || self.key_run > 5.0 { woken = true; } } else { self.key_run = 0.0; }

        if woken {
            if self.asleep() && !self.found() {
                self.trick = Some((Trick::Ruffle, 0.0)); self.stare = 0.8; for b in &mut self.bits { b.life = b.life.min(b.age + 0.25); }
            }
            self.still = 0.0; self.next_fidget = 2.5 + self.t.fract() * 2.0;
        } else { self.still += dt; }
        self.party_goes_on(dt, i, woken, u); self.let_it_snow(dt, i); self.struggle(dt);

        // Sweeps: the pointer went one way for a while and then turned back.
        self.run_t += dt;
        if pdx * self.run.0 + pdy * self.run.1 < 0.0 && self.run.0.hypot(self.run.1) > 12.0 {
            let len = self.run.0.hypot(self.run.1);
            self.sweeps.push(Sweep { at: self.t, len, speed: len / self.run_t.max(0.01) });
            self.run = (pdx, pdy); self.run_t = 0.0;
        } else if moved { self.run.0 += pdx; self.run.1 += pdy; } else if self.still > 0.4 { self.run = (0., 0.); self.run_t = 0.0; }
        let now = self.t;
        self.sweeps.retain(|s| now - s.at < 3.2);

        // Shaken hard: dizzy.
        if self.sweeps.iter().filter(|s| now - s.at < 0.9 && s.len > 60.0 && s.speed > 1100.0).count() >= 4 { self.dizzy = 2.8; self.pet = None; self.shake_off(); }

        // Stroked slowly back and forth: petted. The owl shuffles down so that the strokes land on its head.
        let strokes = self.sweeps.iter().rev().take(3).filter(|s| (14.0..120.0).contains(&s.len) && (25.0..430.0).contains(&s.speed)).count();
        if self.pet.is_none() && hands_off && strokes == 3 && !i.quiet && self.dizzy <= 0.0 && !i.menu && i.cursor != CursorKind::Text {
            self.pet = Some((i.x, i.y)); self.pet_t = 0.0; self.trick = None;
        }
        if let Some((ax, ay)) = &mut self.pet {
            self.pet_t += dt;
            let e = (dt * 1.2).min(1.0);
            if self.pet_t > 1.6 || rested < 0.2 { *ax += (i.x - *ax) * e; *ay += (i.y - *ay) * e; }
            let gone = ((i.x - *ax) / u).hypot((i.y - *ay) / u) > 95.0;
            if !hands_off || gone || i.menu || (self.still > 1.1 && self.pet_t > 3.0) { self.pet = None; self.sweeps.clear(); }
        }

        // Teased: after a rest, a small quick movement close by. Now and then that calls for a pounce.
        if moved && rested > 2.0 && !self.asleep() { self.tease = Some((self.last.0 - pdx * u, self.last.1 - pdy * u, 0.0, 0.0)); }
        if let Some((sx, sy, t, most)) = self.tease {
            let most = most.max(((i.x - sx) / u).hypot((i.y - sy) / u)); let t = t + dt;
            self.tease = (t < 0.32 && most < 75.0 && hands_off).then_some((sx, sy, t, most));
            if t >= 0.32 && most > 9.0 && most < 75.0 && !i.glued && !i.quiet && !i.menu && i.cursor == CursorKind::Arrow && now - self.last_pounce > 25.0 && self.rnd() < lerp(0.5, 0.8, self.night) {
                self.trick = Some((Trick::Pounce, 0.0)); self.den = (self.x, self.y); self.last_pounce = now;
            }
        }
        if self.crouching() && ((i.x - self.den.0) / u).hypot((i.y - self.den.1) / u) > 100.0 { self.trick = None; }

        // Resting against the side of the screen: hide behind it and peek out.
        let wall = if i.room_left < 4.0 { -1.0 } else if i.room_right < 4.0 { 1.0 } else { 0.0 };
        self.peek = if wall != 0.0 && !i.glued && !i.quiet && !i.menu && self.pet.is_none() && self.still > 1.3 { self.peek + dt } else { 0.0 };

        // --- follow ---
        let up = (98.0 + self.wears_or_holds()) * self.rig.x[SIZE];
        let tuck = smooth(1.0 - i.room_top / (up * u)); // 1 when there is no room above: step down beside the pointer
        let side = if i.room_right < 90.0 * u { -1.0 } else { 1.0 };
        let (mut tx, mut ty) = (i.x + tuck * side * 46.0 * u, i.y + ((up + 4.0) * u - i.room_top).max(0.0) * tuck.sqrt());
        if i.quiet { (tx, ty) = self.stand_beside(i, up, u); }
        if !i.glued {
            if let Some((ax, ay)) = self.pet { tx = ax; ty = ay + 62.0 * u; }
            if self.crouching() || self.found() { (tx, ty) = self.den; }
            if self.peek > 0.0 { tx = i.x + wall * u * if self.peek < 0.75 { 62.0 } else { 15.0 }; }
        }
        if i.glued {
            // No lag allowed: sit exactly on the spot, and only smooth the speed the animation sees.
            let e = 1.0 - (-dt * 25.0).exp();
            self.vx += ((tx - self.x) / dt - self.vx) * e; self.vy += ((ty - self.y) / dt - self.vy) * e;
            self.x = tx; self.y = ty;
        } else {
            let w = if self.drag { 24.0 } else if self.gait == Gait::Fly { 10.5 } else { 15.0 }; // what it carries must not trail behind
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
        self.drag = i.left && !i.quiet && i.cursor != CursorKind::Text && (self.drag || ((i.x - self.press_at.0) / u).hypot((i.y - self.press_at.1) / u) > 9.0);
        self.held = if i.left || i.right || i.middle { self.held + dt } else { 0.0 };

        // --- gait ---
        self.gait_t += dt;
        let was = self.gait;
        let (up_at, down_at) = if i.quiet { (80.0, 42.0) } else { (52.0, 13.0) }; // spread wings cover a lot, so better on foot
        let wants_fly = far > up_at || (self.drag && far > 3.0);
        self.gait = match self.gait {
            Gait::Fly if self.gait_t > 0.30 && far < down_at && !self.drag => Gait::Stand,
            Gait::Fly => Gait::Fly,
            _ if wants_fly => Gait::Fly,
            Gait::Walk if far < 2.0 => Gait::Stand,
            Gait::Stand if far > 5.0 => Gait::Walk,
            g => g,
        };
        // Shuffling into place for these is done on foot.
        if (self.pet.is_some() || self.peek > 0.0) && far < 80.0 { self.gait = if far > 6.0 { Gait::Walk } else { Gait::Stand }; }
        if matches!(self.trick, Some((Trick::Pounce, _))) { self.gait = Gait::Stand; self.gait_t = 0.0; self.face = heading((i.x - self.x) / u + 0.01, ((i.y - self.y) / u).max(8.0), 0.5); }
        if self.pet.is_some() { self.face = 0.0; }
        if was != self.gait {
            self.gait_t = 0.0;
            if self.gait == Gait::Fly { self.beat = 0.25; if far > 260.0 && !i.quiet && self.rnd() < 0.45 { self.puff(2); } }
            if was == Gait::Fly { self.rig.v[SQUASH] += 7.0; self.rig.v[TUFT] -= 6.0; }
        }
        if self.gait != Gait::Stand && speed > 25.0 { self.face = heading(vx, vy, 0.50); }
        if self.gait == Gait::Stand && self.gait_t > 0.35 {
            // Settle to a three-quarter view towards the user, on the side it arrived from.
            let f = (self.face + PI).rem_euclid(TAU) - PI;
            self.face = f.clamp(-0.42, 0.42);
        }

        // --- clicks and wheel ---
        if i.quiet { if any_click { self.rig.v[HDROP] += 45.0; } } else {
        if i.clicks[1] > 0 { self.trick = Some((Trick::TapRight, 0.0)); }
        if i.clicks[2] > 0 { self.trick = Some((Trick::Flap, 0.0)); self.puff(4); }
        if i.clicks[0] > 0 { self.trick = Some((Trick::TapLeft, 0.0)); }
        if i.wheel.abs() > 0.01 { self.tumble(if i.wheel > 0.0 { -1.0 } else { 1.0 }); self.trick = None; }
        }
        self.hold_back(dt, i, moved);

        // --- target pose ---
        let mut p = REST; p[MAIL] = self.mail as u8 as f32;
        let turn = near_angle(self.rig.x[YAW], self.face);
        p[YAW] = turn;
        let mut look = turn; // head heading
        let breathe = (self.t * 2.2).sin();
        p[SQUASH] = breathe * 0.018; p[TUFT] = 0.0;
        let fwd = (vx * vx + vy * vy).sqrt();

        match self.gait {
            Gait::Stand => {}
            Gait::Walk if !self.hopping => {
                // The feet themselves are placed in `place_feet`; the body rocks over whichever one is standing.
                let s = if self.feet[0].up { 1.0 } else if self.feet[1].up { -1.0 } else { 0.0 };
                p[ROLL] = s * 0.17; p[LIFT] = s.abs() * 1.6; p[PITCH] = 0.15; p[HROLL] = -s * 0.10;
            }
            Gait::Walk => {}
            Gait::Fly => {
                let quick = (fwd / 900.0).min(1.0);
                self.beat += dt * lerp(4.6, 6.0, quick);
                let ph = self.beat * TAU;
                let s = ph.sin();
                let landing = !self.drag && far < 70.0 && self.gait_t > 0.2 && self.pspeed < 160.0; // brake only when there is something to stop for
                p[LIFT] = 9.0 - ph.cos() * 4.0;
                p[LFLAP] = 0.12 + s * 0.85; p[RFLAP] = p[LFLAP];
                let open = if ph.cos() > 0.0 { 0.86 } else { 1.04 }; // fold a little on the upstroke
                p[LOPEN] = open; p[ROPEN] = open;
                p[PITCH] = lerp(0.15, 0.62, quick); p[SQUASH] = -0.05;
                p[TAIL] = -0.1 + 0.25 * quick - 0.95 * quick * (-turn.cos()).max(0.0); p[TFAN] = 0.5; // flying away, drop the tail so it isn't seen end-on
                p[TUFT] = -0.45 * quick; p[LID] = 0.12; p[HDROP] = 3.0 * quick;
                for (ix, sd) in [(LFX, -1.0), (RFX, 1.0)] { p[ix] = sd * 7.5; p[ix + 1] = 12.0; p[ix + 2] = lerp(0.0, -16.0, quick); }
                p[GRIP] = 0.7;
                if landing {
                    p[PITCH] = -0.32; p[TFAN] = 0.9; p[TAIL] = 0.0; p[GRIP] = 0.0;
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
        if self.hopping && self.gait != Gait::Fly {
            let a = hop_arc(self.hop);
            p[SQUASH] = if a > 0.0 { -0.16 * a } else { 0.12 }; p[PITCH] = 0.24 + 0.08 * a;
            p[LOPEN] = 0.22 * a; p[ROPEN] = 0.22 * a; p[LFLAP] = -0.4; p[RFLAP] = -0.4; p[TUFT] = -0.4; p[GRIP] = 0.5 * a;
        }
        // Loose parts trail behind the motion; the body banks into it.
        let bank = (self.vx / u * 0.0006).clamp(-0.4, 0.4);
        if self.gait == Gait::Fly { p[ROLL] += bank * turn.cos(); }
        p[TAIL] += (-vy * 0.0004).clamp(-0.3, 0.3);

        // Eyes and head lead the way.
        if speed > 40.0 { look = near_angle(turn, heading(vx, vy, 0.72 + 0.9 * (-vx.atan2(vy).cos()).max(0.0))); p[GY] = (-vy / 700.0).clamp(-0.6, 0.6); }

        if self.gait == Gait::Stand {
            match i.cursor {
                CursorKind::Hand => { p[TUFT] = 1.0; p[PUPIL] = 0.95; p[HPITCH] = 0.26; p[PITCH] = 0.20; p[GY] = -0.7; p[LID] = 0.0; }
                CursorKind::Text => { p[HPITCH] = 0.28; p[GY] = -0.8; p[GX] = (self.t * 2.4).sin() * 0.7; p[LID] = 0.22; }
                _ => {}
            }
            if i.cursor == CursorKind::Busy { p[PUPIL] = -0.5; p[TUFT] = 0.4; }
        }
        p[SIZE] = if i.menu { 0.62 } else if i.cursor == CursorKind::Text { 0.72 } else { 1.0 };
        if self.shy > 0.0 { p[SIZE] = if i.menu { 0.55 } else { lerp(1.0, 0.70, smooth(self.shy * 2.0)) }; }

        // --- fidgets, drowsiness, sleep ---
        if self.still > 0.0 && self.trick.is_none() && self.gait == Gait::Stand && self.still < self.drowsy_at() {
            self.next_fidget -= dt;
            if self.next_fidget <= 0.0 {
                // Livelier at night; the longer nothing happens, the fewer the fidgets.
                let (r, pause) = (self.rnd() * 100.0, self.rnd());
                self.next_fidget = (2.4 + 2.6 * pause) * lerp(1.35, 0.9, self.night) + self.still * 0.12;
                let yawns = lerp(20.0, 4.0, self.night);
                let messy = self.t - self.last_mess > 200.0; // these two stay rare
                self.trick = if r < yawns { Some(Trick::Yawn) } else if r < yawns + 18.0 { Some(Trick::TiltL) } else if r < yawns + 36.0 { Some(Trick::TiltR) }
                    else if r < yawns + 44.0 { Some(Trick::LookBehind) } else if r < yawns + 52.0 { Some(Trick::Preen) } else if r < yawns + 59.0 { Some(Trick::Stretch) }
                    else if r < yawns + 66.0 { Some(Trick::Hoot) } else if r < yawns + 73.0 { Some(Trick::Ruffle) }
                    else if messy { self.last_mess = self.t; Some(if r > 91.0 { Trick::Pellet } else { Trick::Moult }) } else { None }.filter(|t| !i.quiet || matches!(t, Trick::Yawn | Trick::TiltL | Trick::TiltR | Trick::Preen)).map(|t| (t, 0.0));
            }
        }
        if self.still > self.drowsy_at() && self.trick.is_none() {
            let d = smooth((self.still - self.drowsy_at()) / (self.asleep_at() - self.drowsy_at()));
            let nod = (self.still * 1.3).sin().max(0.0).powi(3);
            p[LID] = lerp(0.3, 0.8, d) + nod * 0.2; p[HPITCH] = 0.12 + nod * 0.25 * (1.0 - d); p[TUFT] = -0.7 * d; p[FLUFF] = d; p[HDROP] = 4.0 * d;
            if self.asleep() {
                let b = (self.t * 1.5).sin();
                p[LID] = 1.0; p[SQUASH] = 0.22 + b * 0.05; p[FLUFF] = 1.25 + b * 0.12; p[HDROP] = 7.0; p[HPITCH] = 0.24 + b * 0.03; p[HROLL] = 0.16; p[TUFT] = -1.0; p[TAIL] = 0.1;
                if self.typing > 0.0 { p[LID] = 0.42; p[WINK] = 0.6; p[HROLL] = 0.24; } // one eye on you
                self.zed -= dt;
                if self.zed <= 0.0 && self.rig.x[LID] > 0.9 {
                    self.zed = 1.5;
                    let y = 88.0 * self.rig.x[SIZE];
                    self.bits.push(Particle { kind: Bit::Zed, x: 22.0, y, vx: 9.0, vy: 16.0, rot: -0.15, age: 0., life: 2.4 });
                }
            }
        }

        // --- beside the pointer: with its eyes on it ---
        if i.quiet && self.gait == Gait::Stand && self.trick.is_none() && self.still < self.drowsy_at() {
            look = near_angle(turn, -0.5 * self.beside.0); p[GX] = -0.75 * self.beside.0; p[GY] = 0.75 * self.beside.1; p[HPITCH] = -0.14 * self.beside.1;
        }

        // --- keeping time with the keys, watching where the text goes ---
        if self.typing > 0.0 && !self.asleep() && self.trick.is_none() && self.gait == Gait::Stand {
            let hit = (1.0 - self.key_t / 0.11).clamp(0.0, 1.0);
            p[if self.foot { LFY } else { RFY }] = hit * 7.0; p[ROLL] += hit * if self.foot { 0.045 } else { -0.045 };
            p[HDROP] += hit * 2.6; p[HPITCH] += 0.10 + hit * 0.10; p[TUFT] += 0.25; p[LID] = 0.0; p[GY] = -0.55;
            if let Some((cx, cy)) = i.caret {
                let (dx, dy) = ((cx - self.x) / u, (self.y - cy) / u - 62.0); let d = dx.hypot(dy).max(30.0);
                look = near_angle(turn, (dx / 260.0).clamp(-0.75, 0.75)); p[GX] = dx / d * 0.9; p[GY] = dy / d * 0.9; p[HPITCH] -= (dy / 500.0).clamp(-0.2, 0.3);
            }
        }
        // --- petted: eyes shut, leaning into the hand ---
        if self.pet.is_some() && self.gait != Gait::Fly {
            let m = smooth(self.pet_t * 3.0);
            let side = ((i.x - self.x) / u / 34.0).clamp(-1.0, 1.0) * if self.still > 0.5 { (self.t * 2.4).sin() } else { 1.0 };
            p[LID] = m; p[FLUFF] = 0.9 * m; p[TUFT] = -0.9 * m; p[HPITCH] = -0.16 * m; p[HROLL] = 0.30 * side * m; p[ROLL] = 0.13 * side * m; p[SQUASH] += 0.09 * m;
            p[TAIL] += 0.22 * (self.t * 7.0).sin() * m; look = 0.22 * side;
            self.heart -= dt;
            if self.pet_t > 0.7 && self.heart <= 0.0 {
                self.heart = 1.15; let r = self.rnd();
                self.bits.push(Particle { kind: Bit::Heart, x: if r < 0.5 { -26.0 } else { 26.0 }, y: 82.0, vx: (r - 0.5) * 14.0, vy: 17.0, rot: (r - 0.5) * 0.4, age: 0., life: 1.5 });
            }
        }
        // --- peeking round the side of the screen ---
        if self.peek > 0.75 {
            let m = smooth((self.peek - 0.75) * 3.0) * -wall;
            p[ROLL] += 0.34 * m; p[HROLL] += 0.22 * m; p[GX] = 0.7 * m; if !self.asleep() { p[TUFT] += 0.35; } look = 0.35 * m; p[YAW] = near_angle(turn, 0.25 * m);
        }
        // --- dizzy: sway until the room stops turning ---
        if self.dizzy > 0.0 {
            if self.gait != Gait::Fly { self.dizzy -= dt; }
            let m = smooth(self.dizzy / 0.9); let a = self.t * 7.5;
            p[DIZZY] = if self.dizzy > 0.35 { 1.0 } else { 0.0 };
            self.spin += dt * 10.0;
            if self.gait != Gait::Fly {
                p[ROLL] += a.sin() * 0.24 * m; p[PITCH] += a.cos() * 0.15 * m; p[HROLL] += (a - 0.9).sin() * 0.42 * m; p[HPITCH] += (a - 0.9).cos() * 0.18 * m;
                p[LOPEN] = 0.30 * m; p[ROPEN] = 0.30 * m; p[LFLAP] = 0.3 * a.sin(); p[RFLAP] = -0.3 * a.sin(); p[TUFT] = -0.6 * m;
                p[LFY] = (a.sin() * 5.0).max(0.0) * m; p[RFY] = (-a.sin() * 5.0).max(0.0) * m;
            }
            if self.dizzy <= 0.0 { self.trick = Some((Trick::Ruffle, 0.0)); }
        } else if self.rig.x[DIZZY] < 0.05 { self.spin = 0.0; self.rig.x[SPIN] = 0.0; }
        if self.spin > TAU * 4.0 { self.spin -= TAU * 4.0; self.rig.x[SPIN] -= TAU * 4.0; }
        p[SPIN] = self.spin;

        // --- tricks ---
        if let Some((tr, t)) = self.trick {
            let len = tr.len(); let k = t / len; let env = smooth(k * 5.0) * smooth((1.0 - k) * 5.0);
            match tr {
                Trick::TapLeft => { // lift a foot, stamp on the spot, nod after it
                    if t < 0.07 { p[RFY] = 10.0; p[RFZ] = 14.0; p[ROLL] -= 0.13; } else { p[RFX] = 6.0; p[RFY] = 0.0; p[RFZ] = 11.0; p[SQUASH] += 0.20; p[HPITCH] += 0.42; p[PITCH] += 0.18; p[HDROP] += 3.0; }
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
                    p[FLUFF] = env * 1.6; p[BEAK] = h * 0.85; p[HPITCH] = -0.16 * env + h * 0.22; p[SQUASH] = 0.05 + h * 0.13; p[LID] = 0.35 * env; p[TUFT] = 0.5 * env - h; p[HDROP] = h * 5.0; look = near_angle(turn, 0.0);
                }
                Trick::Stretch => { // one wing and the leg under it
                    p[LOPEN] = env * 1.08; p[LFLAP] = -0.30 * env; p[LFX] = -9.0 - 5.0 * env; p[LFZ] = 5.0 + 5.0 * env; p[ROLL] = 0.16 * env; look = turn + 0.4 * env; p[LID] = 0.45 * env; p[TFAN] = 0.35 * env;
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
                Trick::Yawn => {
                    let a = smooth(k * 3.2) * smooth((1.0 - k) * 3.6);
                    p[BEAK] = a; p[HPITCH] = -0.34 * a; p[LID] = 0.25 + 0.75 * a; p[TUFT] = -0.8 * a; p[SQUASH] = -0.12 * a; p[HROLL] = 0.12 * a; p[LOPEN] = 0.14 * a; p[ROPEN] = 0.14 * a;
                    if k > 0.75 { p[LID] = 0.45; p[SQUASH] = 0.06; }
                }
                Trick::Pellet => { // two gulps, one cough, one look at the result
                    let gulp = (t * TAU / 0.55).sin().max(0.0) * if t < 1.1 { 1.0 } else { 0.0 };
                    p[HDROP] = gulp * 6.0; p[SQUASH] = 0.06 + gulp * 0.10; p[HPITCH] = 0.12 + gulp * 0.12; p[LID] = 0.35; look = near_angle(turn, 0.3);
                    if (1.1..1.4).contains(&t) { p[HPITCH] = 0.55; p[PITCH] = 0.28; p[BEAK] = 1.0; p[LID] = 0.9; p[SQUASH] = -0.10; p[TUFT] = 1.0; }
                    if t >= 1.4 { p[HPITCH] = 0.48; p[GY] = -0.9; p[GX] = 0.4; p[LID] = 0.0; p[PUPIL] = 0.6; p[HROLL] = 0.32 * smooth((t - 1.6) * 3.0) * env; p[BEAK] = 0.0; p[TUFT] = 0.5; }
                    if t < 1.2 && t + dt >= 1.2 { let (x, y) = mouth_on_screen(&self.pose); self.bits.push(Particle { kind: Bit::Pellet, x, y: y - 3.0, vx: 34.0, vy: 22.0, rot: 0.4, age: 0., life: 3.2 }); }
                }
                Trick::Moult => { // a feather works loose and drifts off
                    if t < dt { self.bits.push(Particle { kind: Bit::Feather, x: 36.0, y: 36.0, vx: 20.0, vy: 26.0, rot: 0.5, age: 0., life: 3.0 }); }
                    look = near_angle(turn, 0.75 * env); p[HPITCH] = lerp(-0.1, 0.35, k) * env; p[GX] = 0.7 * env; p[GY] = 0.6 - 1.5 * k; p[PUPIL] = 0.6 * env; p[TUFT] = 0.6 * env;
                }
                Trick::Pounce => {
                    if t < LEAP { // low, tail up, weight going from foot to foot
                        let c = smooth(t * 6.0); let w = (t * 24.0).sin() * smooth((t - 0.25) * 5.0);
                        p[SQUASH] = 0.34 * c; p[PITCH] = 0.42 * c; p[HDROP] = 5.0 * c; p[HPITCH] = -0.05; p[ROLL] = w * 0.17; p[TAIL] = 0.75 * c; p[TFAN] = 0.5 * c; p[TUFT] = -0.5 * c;
                        p[PUPIL] = 1.25; p[LID] = 0.0; p[HROLL] = -w * 0.10; p[LOPEN] = 0.10; p[ROPEN] = 0.10;
                    } else {
                        let a = ((t - LEAP) / 0.36).min(1.0); let h = (a * PI).sin();
                        p[LIFT] = h * 30.0; p[SQUASH] = if a < 1.0 { -0.14 } else { 0.26 }; p[PITCH] = lerp(0.45, 0.05, a); p[LOPEN] = 0.95 * h; p[ROPEN] = 0.95 * h; p[LFLAP] = lerp(0.8, -0.3, a); p[RFLAP] = p[LFLAP];
                        for (ix, sd) in [(LFX, -1.0), (RFX, 1.0)] { p[ix] = sd * 8.0; p[ix + 1] = h * 17.0; p[ix + 2] = 6.0 + h * 16.0; }
                        p[TUFT] = 0.9; p[PUPIL] = 0.8; p[LID] = 0.0; p[TFAN] = 0.8 * h; if a >= 1.0 { p[HPITCH] = 0.4; p[GY] = -0.9; }
                    }
                }
                Trick::Dizzy | Trick::Petted | Trick::Tumble | Trick::Nap => {}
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

        self.party_pose(&mut p, &mut look, turn, vx, i);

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
        if self.blink > 0.0 { self.blink -= dt; if !matches!(self.trick, Some((Trick::Flap | Trick::Pounce, _))) && self.dizzy <= 0.0 { p[LID] = 1.0; } }
        if self.stare > 0.0 { self.stare -= dt; p[LID] = 0.0; p[PUPIL] = -0.9; p[TUFT] = 1.0; }

        // Keep the head within an owl's reach of the body (about 270 degrees; less while moving).
        p[HYAW] = if i.cursor == CursorKind::Busy { look } else { near_angle(self.rig.x[HYAW], look) };
        if matches!(self.trick, Some((Trick::LookBehind, _))) { p[HYAW] = look; }
        self.rig.step(&p, dt);
        // Unwind whole turns so the angles stay small.
        for ix in [YAW, HYAW] { if self.rig.x[ix].abs() > PI * 3.0 { let r = (self.rig.x[ix] / TAU).round() * TAU; self.rig.x[ix] -= r; } }

        self.place_feet(dt, u, (tx, ty));

        for b in &mut self.bits {
            if b.life >= RESTING { continue; }
            b.age += dt; b.x += b.vx * dt; b.y += b.vy * dt;
            match b.kind { Bit::Feather => { b.vy -= 95.0 * dt; b.vx *= 1.0 - 1.5 * dt; b.vy = b.vy.max(-26.0); b.rot += (b.age * 7.0).sin() * 3.0 * dt; } Bit::Zed => { b.rot = (b.age * 2.5).sin() * 0.25; }
                Bit::Flake => { b.x += (b.age * 1.7 + b.life * 9.0).sin() * 9.0 * dt; }
                Bit::Clump => { b.vy -= 330.0 * dt; b.vx *= (-1.2 * dt).exp(); }
                Bit::Rocket => { b.vy -= 90.0 * dt; }
                Bit::Spark(_) => { let drag = (-1.9 * dt).exp(); b.vx *= drag; b.vy = b.vy * drag - 46.0 * dt; }
                // Paper falls slowly, swinging, and then it lies there.
                Bit::Confetti(_) => if b.y > b.floor() || b.vy > 0.0 { b.vy = (b.vy - 190.0 * dt).max(-34.0); b.vx *= (-1.6 * dt).exp(); b.x += (b.age * 5.0 + b.rot).sin() * 10.0 * dt; b.rot += 5.0 * dt; } else { b.vx = 0.0; b.vy = 0.0; },
                Bit::Heart => { b.x += (b.age * 4.0).sin() * 9.0 * dt; }
                Bit::Pellet => { // falls, bounces once, rolls to a stop
                    b.vy -= 420.0 * dt; if b.y < 5.0 && b.vy < 0.0 { b.y = 5.0; b.vy = if b.vy < -40.0 { -b.vy * 0.35 } else { 0.0 }; b.vx *= 0.75; }
                    b.vx *= 1.0 - 1.2 * dt; b.rot -= b.vx * dt / 6.0;
                } }
        }
        self.burst(); self.bits.retain(|b| b.age < b.life);
    }

    /// Where to stand so that whatever the pointer is on stays in sight: to the lower left, because reading goes on to the
    /// right, and that is where notes pop up too. Where the screen ends, on the other side.
    fn stand_beside(&mut self, i: &Input, up: f32, u: f32) -> (f32, f32) {
        let flip = |now: f32, home: f32, room: f32, need: f32| if room < need { -home } else if room > need + 40.0 { home } else { now };
        self.beside.0 = flip(self.beside.0, -1.0, i.room_left / u, 112.0); self.beside.1 = flip(self.beside.1, 1.0, i.room_bottom / u, up + 26.0);
        let wide = 42.0 * self.rig.x[SIZE]; let (left, below) = (self.beside.0 < 0.0, self.beside.1 > 0.0);
        // On the right the arrow itself is in between.
        (i.x + if left { -14.0 - wide } else { 32.0 + wide } * u, i.y + if below { 14.0 + up } else { -14.0 } * u)
    }
    /// How much it holds back: most while somebody aims, reads or types, less on the way, and not at all once it is
    /// asked for something or the mouse has been left alone, unless that is on a text or a link.
    fn hold_back(&mut self, dt: f32, i: &Input, moved: bool) {
        self.bold = (self.bold - dt).max(0.0);
        let busy = self.bold > 0.0 || self.mail || self.celebrating() || self.tangled.is_some() || self.dizzy > 0.0 || self.pet.is_some();
        let on_something = i.menu || self.typing > 0.0 || matches!(i.cursor, CursorKind::Hand | CursorKind::Text);
        let want = if !i.quiet || busy || (self.still > 6.0 && !on_something) { 0.0 } else if moved && self.pspeed > 900.0 { 0.55 } else { 1.0 };
        self.shy += (want - self.shy) * (1.0 - (-dt * if want > self.shy { 9.0 } else { 3.5 }).exp());
        self.fading = (want - self.shy).abs() > 0.004; if !self.fading { self.shy = want; }
    }

    /// Feet belong to the ground, not to the body. A planted foot keeps its place on the screen while the body
    /// passes over it, then swings ahead of the body to the next spot. That is all walking is.
    fn place_feet(&mut self, dt: f32, u: f32, rest: (f32, f32)) {
        let (sz, yaw) = (u * self.rig.x[SIZE].max(0.3), self.rig.x[YAW]);
        let (sin, cos) = yaw.sin_cos(); let flat = TILT.sin();
        // Where a foot hangs when the owl stands at `root`, in screen pixels.
        let home = |ix: usize, root: (f32, f32)| {
            let (lx, lz) = (REST[[LFX, RFX][ix]], REST[LFZ]);
            (root.0 + (cos * lx + sin * lz) * sz, root.1 + (cos * lz - sin * lx) * flat * sz)
        };
        let root = (self.x, self.y);
        let v = (self.vx, self.vy); let speed = v.0.hypot(v.1) / sz;
        let ahead = |p: (f32, f32), t: f32| (p.0 + v.0 * t, p.1 + v.1 * t);
        // A foot left behind up the screen disappears under the body, so that way the leash is shorter.
        let stretch = |d: (f32, f32)| d.0.hypot(d.1 * if d.1 < 0.0 { 1.5 } else { 1.0 });
        let leaping = matches!(self.trick, Some((Trick::Pounce, t)) if (LEAP..LEAP + 0.34).contains(&t));

        if self.gait == Gait::Fly || leaping {
            // In the air the feet travel with the body and drift back under it.
            for ix in 0..2 {
                let (h, f) = (home(ix, root), &mut self.feet[ix]);
                if self.grounded { f.from = (f.at.0 - root.0, f.at.1 - root.1); f.from.0 -= h.0 - root.0; f.from.1 -= h.1 - root.1; }
                let e = (-dt * 16.0).exp(); f.from.0 *= e; f.from.1 *= e; f.lift *= e;
                f.at = (h.0 + f.from.0, h.1 + f.from.1); f.up = true;
            }
            self.grounded = false; self.hopping = false;
        } else {
            if !self.grounded {
                // Touch down where the body will come to rest, and let it settle over the feet.
                self.grounded = true;
                let goal = if speed > 1.0 { let d = (rest.0 - root.0, rest.1 - root.1); let k = (22.0 * sz / d.0.hypot(d.1).max(1.0)).min(1.0); (root.0 + d.0 * k, root.1 + d.1 * k) } else { root };
                for ix in 0..2 { self.feet[ix] = Foot { at: home(ix, goal), ..Default::default() }; }
            }
            let hop_now = self.gait == Gait::Walk && speed > if self.hopping { 145.0 } else { 180.0 };
            if hop_now && !self.hopping { self.hopping = true; self.hop = 0.0; for f in &mut self.feet { f.up = false; f.lift = 0.0; } }
            if self.hopping {
                let len = (speed * 0.22).clamp(36.0, 84.0);
                let rate = (speed / len).max(3.4); // hops per second; a hop once begun is finished
                let was = self.hop; self.hop += rate * dt;
                if self.hop >= 1.0 { // landed
                    self.hop -= 1.0; for f in &mut self.feet { f.up = false; f.lift = 0.0; }
                    self.rig.v[SQUASH] += 2.5; self.hopping = hop_now;
                } else if self.hop > PUSH {
                    let k = (self.hop - PUSH) / (1.0 - PUSH); let to_land = (1.0 - self.hop) / rate;
                    for ix in 0..2 {
                        let goal = ahead(home(ix, root), to_land + PUSH / rate * 0.5); let f = &mut self.feet[ix];
                        if was <= PUSH { f.from = f.at; } f.up = true;
                        f.at = (lerp(f.from.0, goal.0, k), lerp(f.from.1, goal.1, k)); f.lift = hop_arc(self.hop) * (len * 0.26).clamp(9.0, 19.0) + 4.0 * hop_arc(self.hop);
                    }
                }
                let lift = hop_arc(self.hop) * (len * 0.26).clamp(9.0, 19.0);
                self.rig.x[LIFT] = if self.hopping { lift } else { 0.0 }; self.rig.v[LIFT] = 0.0;
            } else {
                // One foot at a time. A quicker walk takes quicker steps, not longer ones.
                // Steps up and down the screen are shorter, since we see them from above.
                let stride = lerp(17.0, 9.0, (v.1.abs() / sz / speed.max(1.0)).min(1.0));
                let dur = (stride / speed.max(1.0)).clamp(0.065, 0.21);
                for ix in 0..2 {
                    let h = home(ix, root); let f = &mut self.feet[ix];
                    if !f.up { continue; }
                    f.t += dt; let k = (f.t / f.dur).min(1.0);
                    let goal = ahead(h, (f.dur - f.t).max(0.0) + f.dur * 0.55);
                    let e = lerp(k, smooth(k), 0.5); f.at = (lerp(f.from.0, goal.0, e), lerp(f.from.1, goal.1, e)); f.lift = (k * PI).sin() * 6.0;
                    if k >= 1.0 { f.up = false; f.lift = 0.0; }
                }
                if !self.feet.iter().any(|f| f.up) {
                    let off = |ix: usize| { let h = home(ix, root); let a = self.feet[ix].at; (a.0 - h.0).hypot(a.1 - h.1) / sz };
                    // On the move the foot that is furthest behind goes next, so they take turns.
                    let behind = |ix: usize| { let h = home(ix, root); let a = self.feet[ix].at; if speed > 12.0 { (h.0 - a.0) * v.0 + (h.1 - a.1) * v.1 } else { off(ix) } };
                    let (l, r) = (off(0), off(1)); let ix = if behind(0) > behind(1) { 0 } else { 1 };
                    if l.max(r) > if speed > 12.0 { 4.0 } else { 2.0 } { let f = &mut self.feet[ix]; f.up = true; f.t = 0.0; f.dur = dur; f.from = f.at; }
                }
                // A leg is only so long: a foot left too far behind is pulled along.
                for ix in 0..2 {
                    let h = home(ix, root); let f = &mut self.feet[ix]; let d = (f.at.0 - h.0, f.at.1 - h.1); let far = stretch(d) / sz;
                    if far > 24.0 { let k = 24.0 / far; f.at = (h.0 + d.0 * k, h.1 + d.1 * k); if !f.up { f.up = true; f.t = 0.0; f.dur = dur; f.from = f.at; } }
                }
            }
        }

        // Whatever happened, a leg cannot stretch further than this.
        for ix in 0..2 {
            let h = home(ix, root); let f = &mut self.feet[ix]; let d = (f.at.0 - h.0, f.at.1 - h.1); let far = stretch(d) / sz;
            if far > 26.0 { let k = 26.0 / far; f.at = (h.0 + d.0 * k, h.1 + d.1 * k); if !self.grounded { f.from = (d.0 * k, d.1 * k); } }
        }

        // Back into the owl's own frame, which is what the skeleton is drawn in. Moves such as tapping add to it.
        self.pose = self.rig.x; self.pose[HAT] = self.hat as u8 as f32; self.pose[SAYS] = self.says; self.pose[SNOW] = self.snow; self.pose[GLOW] = if self.rig.x[TANGLE] > 0.01 { (self.t * 1.7).floor() % 1000.0 } else { 0.0 };
        for (ix, c) in [LFX, RFX].into_iter().enumerate() {
            let f = self.feet[ix];
            let (gx, gz) = ((f.at.0 - root.0) / sz, (f.at.1 - root.1) / sz / flat);
            self.pose[c] += cos * gx - sin * gz - REST[c]; self.pose[c + 1] += f.lift; self.pose[c + 2] += sin * gx + cos * gz - REST[c + 2];
        }
    }
}

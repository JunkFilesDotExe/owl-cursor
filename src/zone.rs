//! The empty zone: the owl leaves a circle around the pointer free, stands on the side of it that was asked for, and
//! goes around it rather than through it. Or it is asked for no side at all, and then any place outside the circle will
//! do: it stays where it is until the pointer comes too close or goes too far. Angles are in radians, clockwise, and 0 is straight up.
use crate::brain::{Gait, Input, Owl};
use crate::rig::*;
use std::f32::consts::{PI, TAU};

fn apart(from: f32, to: f32) -> f32 { (to - from + PI).rem_euclid(TAU) - PI }
fn towards(a: f32) -> (f32, f32) { (a.sin(), -a.cos()) }

/// Where the owl is around the pointer: the angle it keeps, which way it last went round to find room, and with no side
/// asked for, the spot on the screen where it has settled.
#[derive(Clone, Copy)]
pub(crate) struct Around { angle: f32, turned: f32, spot: Option<(f32, f32)> }
impl Default for Around { fn default() -> Self { Around { angle: -PI / 4.0, turned: 1.0, spot: None } } }

struct Body { a: f32, b: f32, round: f32, up: f32 }
impl Body {
    /// How far from the pointer the middle has to be, that way, for the zone to stay empty.
    fn clear(&self, zone: f32, d: (f32, f32)) -> f32 {
        let (x, y, q) = (d.0.abs().max(1e-4), d.1.abs().max(1e-4), zone + self.round); let (side, top) = ((self.a + q) / x, (self.b + q) / y);
        if side * y <= self.b { return side; } if top * x <= self.a { return top; }
        let m = self.a * x + self.b * y; m + (m * m - self.a * self.a - self.b * self.b + q * q).max(0.0).sqrt() // a corner is nearest
    }
    /// How much of the owl would be off the screen with its middle there, seen from the pointer.
    fn lost(&self, i: &Input, (x, y): (f32, f32)) -> f32 {
        let (w, h) = (self.a + self.round, self.b + self.round); (w - x - i.room_left).max(0.0) + (x + w - i.room_right).max(0.0) + (h - y - i.room_top).max(0.0) + (y + h - i.room_bottom).max(0.0)
    }
}

impl Owl {
    /// The owl as a box with round corners: half its width and height, the size of the corners, and how far above the
    /// ground its middle is. Spread wings count while it flies.
    fn body(&self, u: f32) -> Body {
        let s = self.rig.x[SIZE] * u; let wings = if self.gait == Gait::Fly { self.rig.x[LOPEN].clamp(0.0, 1.0) * 42.0 } else { 0.0 }; let hat = self.wears_or_holds() * 0.5;
        Body { a: (26.0 + wings) * s, b: (42.0 + hat) * s, round: 11.0 * s, up: (43.0 + hat) * s }
    }

    /// Where to stand. The side is a wish: where the screen ends, the owl goes as far round as it has to.
    pub(crate) fn stand_around(&mut self, dt: f32, i: &Input, u: f32) -> (f32, f32) {
        let body = self.standing(u); let lost = |a: f32| { let d = towards(a); let r = body.clear(i.zone, d); body.lost(i, (d.0 * r, d.1 * r)) }; self.around.spot = None;
        const STEP: f32 = PI / 90.0;
        let way = |turned: f32| (0..=90).map(|n| n as f32 * STEP).find(|a| lost(i.side + a * turned) < 0.5);
        // It keeps going round the same way, unless the other one has become much shorter.
        let (same, other) = (way(self.around.turned), way(-self.around.turned));
        let turn = match (same, other) {
            (Some(a), Some(b)) if b + 0.6 < a => { self.around.turned = -self.around.turned; b * self.around.turned }
            (Some(a), _) => a * self.around.turned, (None, Some(b)) => { self.around.turned = -self.around.turned; b * self.around.turned }
            (None, None) => (0..180).map(|n| n as f32 * STEP * 2.0).min_by(|a, b| lost(i.side + a).total_cmp(&lost(i.side + b))).unwrap_or(0.0),
        };
        self.around.angle += apart(self.around.angle, i.side + turn) * (1.0 - (-dt * 12.0).exp());
        self.around.angle = self.around.angle.rem_euclid(TAU);
        let a = self.around.angle; if let Some(p) = self.the_long_way(i, u, a) { return p; }
        let d = towards(a); let r = body.clear(i.zone, d);
        (i.x + d.0 * r, i.y + d.1 * r + body.up)
    }
    /// The straight way to that side may lead through the zone. Then it goes along the edge, a part of the circle at a time.
    fn the_long_way(&self, i: &Input, u: f32, a: f32) -> Option<(f32, f32)> {
        let body = self.standing(u); let now = (self.x - i.x, self.y - body.up - i.y); let far = now.0.hypot(now.1);
        if far <= 1.0 || far >= body.clear(i.zone, (now.0 / far, now.1 / far)) * 1.8 { return None; }
        let here = now.0.atan2(-now.1); let left = apart(here, a); if left.abs() <= 1.0 { return None; }
        let d = towards(here + left.clamp(-1.0, 1.0)); let r = self.body(u).clear(i.zone, d) * 1.08; Some((i.x + d.0 * r, i.y + d.1 * r + body.up))
    }
    fn standing(&self, u: f32) -> Body { Body { a: 26.0 * u * self.rig.x[SIZE], ..self.body(u) } }

    /// Where to stand when any side will do: where it is. Only if the pointer comes too close does it step aside, the
    /// shortest way, and only if the pointer is a good way off does it come after it. In between lies room enough for a
    /// hand that trembles.
    pub(crate) fn stand_anywhere(&mut self, i: &Input, u: f32) -> (f32, f32) {
        let body = self.standing(u); let old = self.around.angle; let from = |p: (f32, f32)| { let v = (p.0 - i.x, p.1 - body.up - i.y); let far = v.0.hypot(v.1); (if far > 1.0 { (v.0 / far, v.1 / far) } else { towards(old) }, far) };
        let (here, _) = from((self.x, self.y)); let (d, far) = from(self.around.spot.unwrap_or((self.x, self.y))); let edge = body.clear(i.zone, d);
        let close = far < edge; let away = far > edge + 190.0 * u + i.zone * 0.5;
        if close || away || self.around.spot.is_none() || body.lost(i, (d.0 * far, d.1 * far)) > 4.0 * u {
            let (r, q) = (self.rnd(), self.rnd()); let gap = if away { 30.0 + 40.0 * r } else { 16.0 + 14.0 * r } * u; let here = here.0.atan2(-here.1) + if away { (q - 0.5) * 0.7 } else { 0.0 };
            let at = |a: f32| { let d = towards(a); let r = body.clear(i.zone, d) + gap; (d.0 * r, d.1 * r) };
            // Backed against the side of the screen it slips past, to whichever side is nearer.
            let turn = (0..=90).flat_map(|n| [n as f32, -(n as f32)]).map(|n| n * PI / 90.0).find(|t| body.lost(i, at(here + t)) < 0.5).unwrap_or(0.0);
            let p = at(here + turn); self.around.spot = Some((i.x + p.0, i.y + p.1 + body.up));
        }
        let spot = self.around.spot.unwrap(); let (to, _) = from(spot); self.around.angle = here.0.atan2(-here.1).rem_euclid(TAU);
        self.the_long_way(i, u, to.0.atan2(-to.1)).unwrap_or(spot)
    }
    /// The pointer came closer than the owl got out of the way: make way at once, short of jumping.
    pub(crate) fn make_way(&mut self, dt: f32, i: &Input, u: f32) {
        let body = self.body(u); let (x, y) = (self.x - i.x, self.y - body.up - i.y); let far = x.hypot(y);
        // From the pointer to the nearest part of the box. With the pointer inside it, straight out through the middle.
        let near = ((x.abs() - body.a).max(0.0) * x.signum(), (y.abs() - body.b).max(0.0) * y.signum()); let gap = near.0.hypot(near.1);
        let (d, short) = if gap > 0.5 { ((near.0 / gap, near.1 / gap), i.zone + body.round - gap) } else { let d = if far > 0.5 { (x / far, y / far) } else { towards(self.around.angle) }; (d, body.clear(i.zone, d) - far) };
        if short <= 0.0 { return; }
        let step = short.min((short * (1.0 - (-dt * 30.0).exp())).max(2200.0 * u * dt));
        self.x += d.0 * step; self.y += d.1 * step;
        let (out, want) = (self.vx * d.0 + self.vy * d.1, (step / dt).min(1200.0 * u)); if out < want { self.vx += (want - out) * d.0; self.vy += (want - out) * d.1; }
    }
    /// The way to look at the pointer: right and up, each from -1 to 1.
    pub(crate) fn at_the_pointer(&self) -> (f32, f32) { let d = towards(self.around.angle); (-d.0, d.1) }
}

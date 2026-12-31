//! What the owl wears, holds and lets off around New Year.
use super::*;
use std::f32::consts::{PI, TAU};

const FUR: u32 = 0xfffaf2; const RED: u32 = 0xd62f3c; const TEAL: u32 = 0x18a999; const YELLOW: u32 = 0xffd23c; const PINK: u32 = 0xff5d8f;

/// The hat sits on top of the head, between the tufts. Asleep, it slips over one eye.
pub(super) fn hat(x: &[f32; N], head: &Ellipsoid, z: f32, near_tuft: Option<(f32, [(V3, f32); 2])>, p: &Paints, parts: &mut Vec<Part>) {
    if x[HAT] < 0.5 { return; }
    let slip = x[SLIP].clamp(-0.1, 1.15); let hm = head.m;
    // Where it sits: the spot on the head in this direction, and which way it points.
    let d = v3(0., 1.0, -0.03).lerp(v3(0.47, 0.40, 0.78), slip).unit(); let q = d.div(head.r);
    let seat = d * (0.88 / q.len()); let up = v3(0., 1.0, -0.08).lerp(v3(0.66, 0.74, 0.42), slip).unit();
    let right = (v3(1., 0., 0.) - up * up.x).unit(); let front = right.cross(up);
    let at = |a: f32, b: f32, c: f32| head.c + hm * (seat + right * a + up * b + front * c);
    // Points round the hat, counted from the side that faces us.
    let (rx, fz) = ((hm * right).z, (hm * front).z); let toward = rx.atan2(fz); let axis = (hm * up).z;
    let ring = |r: f32, b: f32, a: f32| { let (s, c) = (toward + a).sin_cos(); at(r * s, b, r * c) };
    let flat = |p: V3| (p.x, p.y);
    // It hides behind the head only once we look at the head from below.
    let z = if axis > -0.35 { z + 0.2 } else { z - 0.3 };
    if x[HAT] < 1.5 {
        let (r, rim) = (9.6, Some(0x7d1a26)); let f = 1.15 + x[FLOP].clamp(-1.0, 1.0) * 0.9; let side = -1.0;
        let along = |from: (f32, f32), a: f32, l: f32| (from.0 + side * a.sin() * l, from.1 + a.cos() * l);
        let mid = (0.0, 13.0); let bend = along(mid, f, 10.5); let end = along(bend, f + 0.75, 9.0);
        let mut cone: Vec<(V3, f32)> = (0..14).map(|i| (ring(r - 1.0, 1.0, i as f32 / 14.0 * TAU), 0.9)).collect(); cone.push((at(mid.0, mid.1, 0.), 5.6));
        // The fur goes all the way round: its far side behind the hat, its near side in front.
        let mut fur = [vec![], vec![]];
        for i in 0..16 { let (a, b) = ((i as f32 - 0.0) / 16.0 * TAU, (i as f32 + 1.0) / 16.0 * TAU); fur[((a + PI / 16.0).cos() > -0.05) as usize].push((Solid::Skin(vec![(ring(r, 0.6, a), 3.1), (ring(r, 0.6, b), 3.1)]), FUR)); }
        let [far, near] = fur; let edge = Some(0xb7a9b0);
        parts.push(Part { z, solids: far, marks: vec![], rim: edge, over: None });
        let tail = Solid::Skin(vec![(at(mid.0, mid.1, 0.), 5.6), (at(bend.0, bend.1, 0.), 3.6)]); let tip = Solid::Skin(vec![(at(bend.0, bend.1, 0.), 3.6), (at(end.0, end.1, 0.), 2.0)]);
        parts.push(Part { z: z + 0.02, solids: vec![(Solid::hull(&cone), RED), (tail, RED), (tip, RED)], marks: vec![], rim, over: None });
        parts.push(Part { z: z + 0.04, solids: near, marks: vec![], rim: edge, over: None });
        let ball = at(end.0 + side * (f + 0.75).sin() * 2.0, end.1 + (f + 0.75).cos() * 2.0, 0.); parts.push(Part { z: z + 0.05, solids: vec![(Solid::Skin(vec![(ball, 4.2), (ball, 4.2)]), FUR)], marks: vec![], rim: edge, over: None });
    } else {
        let (r, tall) = (9.0, 27.0);
        let mut cone: Vec<(V3, f32)> = (0..16).map(|i| (ring(r, 0.0, i as f32 / 16.0 * TAU), 0.6)).collect(); cone.push((at(0., tall, 0.), 1.2));
        // A stripe runs from one edge of what we see of the cone to the other. The true curve of a cone that leans
        // towards us looks like a hook, so it is drawn flatter, until the cone all but points at us.
        let turn = (-0.31 * axis / (1.0 - axis * axis).max(1e-4).sqrt()).clamp(-1.0, 1.0).acos(); let truly = smooth((axis - 0.88) * 14.0);
        let stripe = |(b, c): (f32, u32)| {
            let r = 9.6 - 0.31 * b; let (from, to, mid) = (flat(ring(r, b, -turn)), flat(ring(r, b, turn)), flat(ring(r, b, 0.0)));
            let sag = (mid.0 - (from.0 + to.0) * 0.5, mid.1 - (from.1 + to.1) * 0.5); let wide = (to.0 - from.0).hypot(to.1 - from.1); let ends = lerp(1.0 - 2.0 / wide.max(4.0), 1.0, truly); // round ends, up to the edge
            let flatter = (0.2 * wide / sag.0.hypot(sag.1).max(0.01)).min(1.0);
            Mark::Line((0..=14).map(|i| { let t = (i as f32 / 7.0 - 1.0) * ends; let bow = (1.0 - t * t) * flatter; let real = flat(ring(r, b, t * turn));
                (lerp((from.0 + to.0) * 0.5 + (to.0 - from.0) * 0.5 * t + sag.0 * bow, real.0, truly), lerp((from.1 + to.1) * 0.5 + (to.1 - from.1) * 0.5 * t + sag.1 * bow, real.1, truly)) }).collect(), 2.6, c)
        };
        let marks = if turn > 0.3 { [(6.0, YELLOW), (12.5, PINK), (19.0, YELLOW)].map(stripe).into() } else { vec![] };
        parts.push(Part { z, solids: vec![(Solid::hull(&cone), TEAL)], marks, rim: Some(0x0d5f58), over: None });
        let top = at(0., tall + 1.0, 0.); let tuftlet = |a: f32| { let (s, c) = a.sin_cos(); (v3(top.x + s * 3.4, top.y + c * 3.4, top.z), 1.5) };
        parts.push(Part { z: z + 0.03, solids: (0..6).map(|i| (Solid::Skin(vec![(top, 1.8), tuftlet(i as f32 / 6.0 * TAU)]), PINK)).collect(), marks: vec![], rim: Some(0xa82f58), over: None });
    }
    // The tuft on our side of the hat stands in front of it. Its foot is part of the head, so only the rest gets an edge.
    if let Some((s, [b, t])) = near_tuft { if s < 0.0 || slip < 0.25 {
        // In deep snow, only what sticks out of it.
        let snow = smooth(x[SNOW] * 2.5 - 0.6); let cut = lerp(0.3, 0.42, snow); let upper = (b.0.lerp(t.0, cut), lerp(b.1, t.1, cut));
        parts.push(Part { z: z + 0.08, solids: vec![(Solid::Skin(vec![upper, t]), p.head)], marks: vec![], rim: Some(p.rim), over: None });
        if snow < 0.5 { parts.push(Part { z: z + 0.09, solids: vec![(Solid::Skin(vec![b, t]), p.head)], marks: vec![], rim: None, over: None }); }
        else { let (o, i) = (b.0.lerp(t.0, 0.30), upper.1 * 0.72 * snow); let across = head.m * v3(4.2, 0., 0.); parts.push(Part { z: z + 0.09, solids: vec![(Solid::Skin(vec![(o - across, i), (o + across, i)]), SNOW_WHITE)], marks: vec![], rim: Some(SHADE), over: None }); }
    } }
}

/// A digit as one stroke, in a box one wide and 1.6 high.
fn digit(n: u32) -> Vec<P2> {
    let oval = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, turn: f32| (0..=14).map(move |i| { let (s, c) = (from + turn * i as f32 / 14.0 * TAU).sin_cos(); (cx + rx * s, cy + ry * c) });
    let six = || [(0.80f32, 1.58f32), (0.36, 1.22), (0.10, 0.82)].into_iter().chain(oval(0.5, 0.47, 0.47, 0.47, -1.35, -1.0));
    match n {
        0 => oval(0.5, 0.8, 0.48, 0.8, 0.0, 1.0).collect(),
        1 => vec![(0.18, 1.22), (0.58, 1.6), (0.58, 0.0)],
        2 => vec![(0.05, 1.18), (0.16, 1.44), (0.48, 1.6), (0.82, 1.46), (0.94, 1.14), (0.80, 0.80), (0.02, 0.0), (1.0, 0.0)],
        3 => vec![(0.06, 1.42), (0.45, 1.6), (0.84, 1.42), (0.86, 1.08), (0.42, 0.87), (0.84, 0.70), (0.97, 0.38), (0.78, 0.09), (0.44, 0.0), (0.02, 0.20)],
        4 => vec![(0.76, 0.0), (0.76, 1.6), (0.0, 0.48), (1.02, 0.48)],
        5 => vec![(0.92, 1.6), (0.18, 1.6), (0.08, 0.88), (0.50, 1.02), (0.86, 0.84), (0.97, 0.48), (0.80, 0.12), (0.44, 0.0), (0.02, 0.18)],
        6 => six().collect(),
        7 => vec![(0.0, 1.6), (1.0, 1.6), (0.38, 0.0)],
        8 => oval(0.5, 1.21, 0.38, 0.39, PI, 1.0).chain(oval(0.5, 0.41, 0.48, 0.41, 0.0, 1.0)).collect(),
        _ => six().map(|(x, y)| (1.0 - x, 1.6 - y)).collect(),
    }
}

/// The sign with the countdown or the new year on it, on a stick in the owl's wing.
pub(super) fn board(x: &[f32; N], s: f32, hand: V3, z: f32, parts: &mut Vec<Part>) {
    let up = (x[BOARD] * s).min(1.25); let says = x[SAYS].max(0.0) as u32; let digits: Vec<u32> = says.to_string().bytes().map(|b| (b - b'0') as u32).collect(); let n = digits.len() as f32;
    let big = lerp(13.0, 19.0, smooth(3.0 - n)); let gap = big * 0.42; let (w, h) = ((n * big + (n - 1.0) * gap) * 0.5 + 9.0, big * 0.8 + 7.5);
    // It comes up from the wing, and leans with the body.
    let (sn, cs) = (s * 0.07 - x[ROLL] * 0.6).sin_cos(); let foot = (hand.x, hand.y - 5.0); let tall = 17.0 + h; let k = up.max(0.05);
    let at = |a: f32, b: f32| { let (a, b) = (a * k + s * w * 0.35 * k, 5.0 + (tall + b) * k); (foot.0 + a * cs + b * sn, foot.1 + b * cs - a * sn) };
    let ball = |p: P2, r: f32| (v3(p.0, p.1, z), r); let (rim, wood, stick) = (Some(0x5b3a1e), 0xf6dfae, 0xb07a45); let c = 6.0;
    parts.push(Part { z, solids: vec![(Solid::Skin(vec![ball(foot, 2.3), ball(at(-s * w * 0.35, 0.0), 2.3)]), stick)], marks: vec![], rim, over: None });
    let plank = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| ball(at(a * (w - c), b * (h - c)), c * k)).to_vec();
    let ink = if n < 2.5 && says < 4 { 0xe8590c } else { 0x5b3a1e };
    let marks = digits.iter().enumerate().map(|(i, d)| { let left = -w + 9.0 + i as f32 * (big + gap); Mark::Line(digit(*d).iter().map(|(a, b)| at(left + a * big, (b - 0.8) * big)).collect(), big * 0.26 * k, ink) }).collect();
    parts.push(Part { z: z + 0.1, solids: vec![(Solid::hull(&plank), wood)], marks, rim, over: None });
}

/// A paper horn that rolls out when it is blown.
pub(super) fn horn(x: &[f32; N], mouth: V3, hm: M3, z: f32, parts: &mut Vec<Part>) {
    let (k, out) = (x[HORN].clamp(0.0, 1.0), (x[HORN] - 1.0).clamp(0.0, 1.15)); let along = (hm * v3(0., 0.10, 1.0)).unit();
    let from = mouth - along * 2.0; let stem = from + along * (9.0 * k); let end = stem + along * (34.0 * out); let z = if along.z > -0.1 { z + 1.0 } else { z - 40.0 };
    let flat = |p: V3| (p.x, p.y); let (dx, dy) = (along.x, along.y); let l = dx.hypot(dy).max(0.05); let across = (-dy / l, dx / l);
    let mut marks = vec![];
    for i in 0..6 { let t = (i as f32 + 0.5) / 6.0; if out > 0.15 { let c = flat(stem.lerp(end, t)); marks.push(Mark::Line(vec![(c.0 - across.0 * 1.6, c.1 - across.1 * 1.6), (c.0 + across.0 * 1.6, c.1 + across.1 * 1.6)], 2.6 * out.min(1.0), if i % 2 == 0 { YELLOW } else { TEAL })); } }
    // What has not rolled out yet is a curl at the end.
    let r = 5.2 * (1.0 - out * 0.72).max(0.0) * k; let side = if dx < 0.0 { -1.0 } else { 1.0 }; let mid = (end.x + across.0 * r * side, end.y + across.1 * r * side);
    parts.push(Part { z, solids: vec![(Solid::Skin(vec![(from, 1.6 * k), (stem, 2.0 * k)]), YELLOW)], marks: vec![], rim: Some(0x8a5a10), over: None });
    let curl: Vec<P2> = (0..18).map(|i| { let t = i as f32 / 17.0; let a = t * 10.0; let q = r * (0.80 - 0.62 * t); (mid.0 + q * a.cos(), mid.1 + q * a.sin()) }).collect();
    let mut solids = vec![(Solid::Skin(vec![(stem, 2.0 * k), (end, 3.0 * k)]), PINK)]; if r > 1.8 { solids.push((Solid::Skin(vec![(v3(mid.0, mid.1, z), r), (v3(mid.0, mid.1, z), r)]), PINK)); marks.push(Mark::Line(curl, 1.0, 0xfff0f4)); }
    parts.push(Part { z: z + 0.1, solids, marks, rim: Some(0xa82f58), over: None });
}

/// Rockets, sparks and confetti. False if it is something else.
pub(super) fn bit(cv: &mut Pen, b: &Particle, outline: u32) -> bool {
    match b.kind {
        Bit::Rocket => {
            let l = b.vx.hypot(b.vy).max(1.0); let (dx, dy) = (b.vx / l, b.vy / l); let back = |d: f32| (b.x - dx * d, b.y - dy * d); let on = smooth(b.age * 14.0);
            cv.line(&[back(7.0), back(7.0 + 17.0 * on)], 2.2, 0xffb42e); cv.line(&[back(7.0), back(7.0 + 8.0 * on)], 3.4, 0xff7a1a);
            cv.line(&[(b.x, b.y), back(7.0)], 6.4, outline); cv.line(&[(b.x, b.y), back(7.0)], 3.8, RED);
        }
        Bit::Spark(rgb) => {
            let k = ((b.life - b.age) * 2.8).clamp(0.0, 1.0); if k < 0.05 { return true; } let tail = 0.10 * smooth(b.age * 5.0 + 0.2);
            cv.line(&[(b.x, b.y), (b.x - b.vx * tail, b.y - b.vy * tail)], 4.6 * k, rgb);
        }
        Bit::Confetti(rgb) => {
            // A piece of paper turning over: its width comes and goes.
            let k = ((b.life - b.age) * 4.0).clamp(0.0, 1.0) * smooth(b.age * 9.0 + 0.2); if k < 0.05 { return true; } let (s, c) = b.rot.sin_cos(); let (w, h) = (3.2 * k, 2.1 * k * (0.35 + 0.65 * (b.rot * 1.7).cos().abs()));
            cv.fill(&[(-w, -h), (w, -h), (w, h), (-w, h)].map(|(x, y)| (b.x + x * c - y * s, b.y + x * s + y * c)), rgb);
        }
        Bit::Flake | Bit::Clump => { let g = smooth(b.age * 3.0) * smooth((b.life - b.age) * 5.0); if g > 0.05 { cv.dot((b.x, b.y), (b.rot + 0.9) * g, SHADE); cv.dot((b.x, b.y), b.rot * g, SNOW_WHITE); } }
        _ => return false,
    }
    true
}

const SNOW_WHITE: u32 = 0xfbfdff; const SHADE: u32 = 0x9dbbd8;
/// Snow on top of the head: a cap that hangs down a little unevenly.
pub(super) fn snow_on_head(x: &[f32; N], head: &Ellipsoid, z: f32, parts: &mut Vec<Part>) {
    let k = x[SNOW].clamp(0.0, 1.0); if k < 0.04 { return; }
    // It lies where up is, however the head is held, and slides off a head that hangs upside down.
    let up = head.m.t() * v3(0., 1.0, 0.12); if up.y < 0.35 { return; }
    let side = up.cross(v3(0., 0., 1.)).unit(); let ahead = side.cross(up); let wide = lerp(0.30, 0.86, smooth(k * 1.3)); let deep = lerp(0.6, 2.4, k);
    let on = |a: f32, w: f32| { let d = up * w.cos() + (side * a.cos() + ahead * a.sin()) * w.sin(); let q = d.div(head.r); head.c + head.m * (d * (1.0 / q.len())) };
    let mut cap: Vec<(V3, f32)> = (0..14).map(|i| (on(i as f32 / 14.0 * TAU, wide), deep * 0.6)).collect(); cap.extend((0..8).map(|i| (on(i as f32 / 8.0 * TAU, wide * 0.55), deep * 1.05))); cap.push((on(0.0, 0.0), deep * 1.15));
    let mut solids = vec![(Solid::hull(&cap), SNOW_WHITE)];
    for (i, l) in [0.16f32, 0.05, 0.20, 0.10, 0.02, 0.18, 0.07, 0.14, 0.03].into_iter().enumerate() { let a = (i as f32 + 0.3) / 9.0 * TAU; if (on(a, wide) - head.c).z > -4.0 { solids.push((Solid::Skin(vec![(on(a, wide * 0.9), deep * 0.9), (on(a, wide + l * k), deep * 0.72)]), SNOW_WHITE)); } }
    parts.push(Part { z: z + 0.1, solids, marks: vec![], rim: Some(SHADE), over: None });
}
/// And on the shoulder of a folded wing, if that is on our side.
pub(super) fn snow_on_wing(x: &[f32; N], [a, b]: [V3; 2], side: f32, z: f32, parts: &mut Vec<Part>) {
    let k = smooth(x[SNOW] * 1.4 - 0.3); if k < 0.05 || side < -0.35 { return; }
    let mid = a.lerp(b, 0.75); parts.push(Part { z, solids: vec![(Solid::Skin(vec![(a, 3.0 * k), (mid, 2.3 * k)]), SNOW_WHITE)], marks: vec![], rim: Some(SHADE), over: None });
}

const BULBS: [(u32, u32); 5] = [(0xff3b4e, 0x9c2733), (0xffc928, 0x9a7a1c), (0x3f9bff, 0x27609e), (0xff6fb0, 0x9c446c), (0x3ddc84, 0x23824f)];
const WIRE: u32 = 0x3fa866; const WIRE_EDGE: u32 = 0x123d28;
/// One bulb: its edge, its glass and, if it is lit, a glint.
fn bulb(at: P2, r: f32, i: usize, beat: u32, marks: &mut Vec<Mark>) {
    let on = (i as u32 + beat) % 2 == 0; let round = |q: f32, dx: f32, dy: f32| Mark::Fill(disc(q).iter().map(|p| (p.0 + at.0 + dx, p.1 + at.1 + dy)).collect(), 0); let (lit, dim) = BULBS[i % BULBS.len()];
    for (q, dx, dy, rgb) in [(r + 0.9, 0., 0., WIRE_EDGE), (r, 0., 0., if on { lit } else { dim }), (if on { r * 0.36 } else { 0.0 }, -r * 0.3, r * 0.34, 0xffffff)] { if q > 0.0 { if let Mark::Fill(p, _) = round(q, dx, dy) { marks.push(Mark::Fill(p, rgb)); } } }
}
/// A string of lights round the owl: three times round the body, and once across the forehead.
pub(super) fn tangle(x: &[f32; N], body: &Ellipsoid, head: &Ellipsoid, z: f32, parts: &mut Vec<Part>) {
    let k = x[TANGLE].clamp(0.0, 1.0); let beat = x[GLOW].max(0.0) as u32;
    let mut wind = |on: &Ellipsoid, grow: f32, z: f32, from: f32, to: f32, first: usize, path: &dyn Fn(f32) -> V3| {
        let much = ((k - from) / (to - from)).clamp(0.0, 1.0); if much <= 0.0 { return; }
        // Only what is on our side can be seen.
        let n = 96; let mut runs: Vec<Vec<P2>> = vec![vec![]]; let mut bulbs = vec![]; let mut last = None;
        for i in 0..=(n as f32 * much) as usize {
            let d = path(i as f32 / n as f32).unit(); let p = on.c + on.m * (on.r.had(d) * grow); let near = (on.m * d.div(on.r).unit()).z;
            if near > 0.0 { runs.last_mut().unwrap().push((p.x, p.y)); if i % 7 == 3 && near > 0.18 { bulbs.push(((p.x, p.y), first + i / 7)); } } else if !runs.last().unwrap().is_empty() { runs.push(vec![]); }
            last = Some(p);
        }
        let mut marks = vec![];
        // The end hangs down, with the plug on it.
        if first == 0 { if let Some(p) = last { let a = (p.x, p.y); let s = if a.0 < on.c.x { -1.0 } else { 1.0 }; let end = (a.0 + s * 9.0, a.1 - 15.0 * much); runs.push(vec![a, (a.0 + s * 6.0, a.1 - 4.0 * much), (a.0 + s * 6.5, a.1 - 10.0 * much), end]); let t = [(end.0, end.1), (end.0 + s * 2.6, end.1 - 3.0)].to_vec(); marks.push(Mark::Line(t, 4.6, 0x24262e)); } }
        for (w, rgb) in [(3.1, WIRE_EDGE), (1.5, WIRE)] { for r in &runs { if r.len() > 1 { marks.push(Mark::Line(r.clone(), w, rgb)); } } }
        for (p, i) in bulbs { bulb(p, 2.5, i, beat, &mut marks); }
        parts.push(Part { z, solids: vec![], marks, rim: None, over: None });
    };
    wind(body, 1.12, body.c.z.max(z - 8.0), 0.0, 0.8, 0, &|t| { let (sa, ca) = (0.6 + t * 3.1 * TAU).sin_cos(); let (sp, cp) = (0.50 - 1.20 * t + 0.14 * (t * 23.0).sin()).sin_cos(); v3(cp * sa, sp, cp * ca) });
    wind(head, 1.03, z + 0.15, 0.7, 1.0, 40, &|t| { let (sa, ca) = (-1.2 - t * 0.95 * TAU).sin_cos(); v3(sa, 0.62 + 0.30 * sa, ca) });
}
/// The same string as a ball to push around.
pub(super) fn ball_of_lights(cv: &mut Pen, r: f32, rot: f32, beat: u32) {
    let (s, c) = rot.sin_cos(); let at = |x: f32, y: f32| ((x * c - y * s) * r, (x * s + y * c) * r);
    let loops: Vec<Vec<P2>> = [(0.0f32, 0.95f32, 0.40f32, 0.05f32), (1.1, 0.92, 0.55, -0.08), (2.2, 0.96, 0.36, 0.10), (0.6, 0.80, 0.74, 0.0), (2.9, 0.90, 0.62, 0.06)].into_iter().map(|(a, w, h, off)| { let (sa, ca) = a.sin_cos(); (0..=22).map(|i| { let (st, ct) = (i as f32 / 22.0 * TAU).sin_cos(); let (x, y) = (w * ct + off, h * st - off); at(x * ca - y * sa, x * sa + y * ca) }).collect() }).collect();
    for (w, rgb) in [(6.6, 0xffffff), (3.0, WIRE_EDGE), (1.5, WIRE)] { for l in &loops { cv.line(l, w, rgb); } }
    let mut marks = vec![]; for i in 0..9 { let a = i as f32 * 2.4; let q = 0.30 + 0.62 * ((i as f32 * 0.37).fract()); let (sa, ca) = a.sin_cos(); bulb(at(q * ca, q * sa), 2.9, i, beat, &mut marks); }
    for m in &marks { if let Mark::Fill(p, rgb) = m { cv.fill(p, *rgb); } }
}

//! What the owl wears around New Year.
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
    // As much of a band round it as can be seen: half from the side, all of it from the top.
    let sees = lerp(1.35, PI, smooth((axis - 0.45) * 4.0));
    let band = |r: f32, b: f32, w: f32, rgb: u32| Mark::Line((0..=12).map(|i| flat(ring(r, b, (i as f32 / 6.0 - 1.0) * sees))).collect(), w, rgb);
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
        parts.push(Part { z: z + 0.02, solids: vec![(Solid::Hull(cone), RED), (tail, RED), (tip, RED)], marks: vec![], rim, over: None });
        parts.push(Part { z: z + 0.04, solids: near, marks: vec![], rim: edge, over: None });
        let ball = at(end.0 + side * (f + 0.75).sin() * 2.0, end.1 + (f + 0.75).cos() * 2.0, 0.); parts.push(Part { z: z + 0.05, solids: vec![(Solid::Skin(vec![(ball, 4.2), (ball, 4.2)]), FUR)], marks: vec![], rim: edge, over: None });
    } else {
        let (r, tall) = (9.0, 27.0); let wide = |b: f32| r * (1.0 - b / (tall + 2.0));
        let mut cone: Vec<(V3, f32)> = (0..16).map(|i| (ring(r, 0.0, i as f32 / 16.0 * TAU), 0.6)).collect(); cone.push((at(0., tall, 0.), 1.2));
        let marks = [(6.0, YELLOW), (12.5, PINK), (19.0, YELLOW)].map(|(b, c)| band(wide(b) - 1.0, b, 2.6, c)).into();
        parts.push(Part { z, solids: vec![(Solid::Hull(cone), TEAL)], marks, rim: Some(0x0d5f58), over: None });
        let top = at(0., tall + 1.0, 0.); let tuftlet = |a: f32| { let (s, c) = a.sin_cos(); (v3(top.x + s * 3.4, top.y + c * 3.4, top.z), 1.5) };
        parts.push(Part { z: z + 0.03, solids: (0..6).map(|i| (Solid::Skin(vec![(top, 1.8), tuftlet(i as f32 / 6.0 * TAU)]), PINK)).collect(), marks: vec![], rim: Some(0xa82f58), over: None });
    }
    // The tuft on our side of the hat stands in front of it. Its foot is part of the head, so only the rest gets an edge.
    if let Some((s, [b, t])) = near_tuft { if s < 0.0 || slip < 0.25 {
        let cut = 0.3; let upper = (b.0.lerp(t.0, cut), lerp(b.1, t.1, cut));
        parts.push(Part { z: z + 0.08, solids: vec![(Solid::Skin(vec![upper, t]), p.head)], marks: vec![], rim: Some(p.rim), over: None });
        parts.push(Part { z: z + 0.09, solids: vec![(Solid::Skin(vec![b, t]), p.head)], marks: vec![], rim: None, over: None });
    } }
}

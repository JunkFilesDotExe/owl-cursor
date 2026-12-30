//! Draws the skeleton. Parts are 3D ellipsoids and "balls joined by a skin"; both have simple exact
//! outlines when seen from any angle, so the owl can face any way without a single drawn sprite.
use crate::math::*;
use crate::rig::*;
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme { Midnight, Tawny, Snowy }
struct Paints {
    outline: u32, body: u32, belly: u32, marks: u32, head: u32, disc: u32, wing: u32, wing2: u32, arm: u32,
    iris: u32, pupil: u32, lid: u32, lash: u32, beak: u32, feet: u32,
}
impl Theme {
    fn paints(self) -> Paints {
        match self {
            Theme::Midnight => Paints { outline: 0xffffff, body: 0x1f1d29, belly: 0x353145, marks: 0x5d5776, head: 0x24212f,
                disc: 0x3f3a52, wing: 0x2d2a3b, wing2: 0x393548, arm: 0x2a2737, iris: 0xffc62e, pupil: 0x0f0d14, lid: 0x4b4561,
                lash: 0xd9d3ee, beak: 0xf2a23a, feet: 0xf2a23a },
            Theme::Tawny => Paints { outline: 0xffffff, body: 0x8a5a34, belly: 0xe9cda2, marks: 0x9b6a3f, head: 0x94623a,
                disc: 0xf0d9b5, wing: 0x6b4327, wing2: 0x7d5232, arm: 0x744a2c, iris: 0xffb52b, pupil: 0x23150c, lid: 0xc79a66,
                lash: 0x4b2d18, beak: 0x4a4038, feet: 0xe9b45a },
            Theme::Snowy => Paints { outline: 0x3d4356, body: 0xf3f5fa, belly: 0xffffff, marks: 0x8d95a8, head: 0xfafbfe,
                disc: 0xffffff, wing: 0xd9dfea, wing2: 0xe8ecf4, arm: 0xe3e8f1, iris: 0xffd23c, pupil: 0x1b1d26, lid: 0xdfe4ee,
                lash: 0x555d72, beak: 0x474c5c, feet: 0x6a7184 },
        }
    }
}

/// How far the owl can stretch from its feet in any pose, in owl units: sideways, up, down.
pub const REACH: (f32, f32, f32) = (112.0, 150.0, 58.0);

const TILT: f32 = 0.30; // we look slightly down on the owl
fn cam(p: V3) -> V3 { let (s, c) = TILT.sin_cos(); v3(p.x, p.y * c - p.z * s, p.z * c + p.y * s) }
fn cam_m(m: M3) -> M3 { M3::rx(TILT) * m }

type P2 = (f32, f32);

#[derive(Clone, Copy)]
struct Ellipsoid { c: V3, r: V3, m: M3 } // already in camera space
impl Ellipsoid {
    fn outline(&self, grow: f32) -> Vec<P2> {
        // The silhouette of an ellipsoid is the ellipse given by the top-left 2x2 of M diag(r^2) M^T.
        let a = self.m.0[0].had(self.r); let b = self.m.0[1].had(self.r);
        let (sxx, sxy, syy) = (a.dot(a), a.dot(b), b.dot(b));
        let mid = (sxx + syy) * 0.5; let d = (((sxx - syy) * 0.5).powi(2) + sxy * sxy).sqrt();
        let (l1, l2) = ((mid + d).sqrt() + grow, (mid - d).max(0.0).sqrt() + grow);
        let (s, c) = (0.5 * (2.0 * sxy).atan2(sxx - syy)).sin_cos();
        (0..40).map(|i| {
            let (st, ct) = (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos();
            (self.c.x + l1 * ct * c - l2 * st * s, self.c.y + l1 * ct * s + l2 * st * c)
        }).collect()
    }
    /// Point on the surface in local direction `d`, slid back to the rim if it is round the far side.
    fn on(&self, d: V3) -> (P2, bool) {
        let w = self.m.t() * v3(0., 0., 1.); let w = w.div(self.r);
        let k = d.dot(w);
        let vis = k > 0.0;
        let d = if vis { d } else { (d - w * (k / w.dot(w))).unit() };
        let p = self.c + self.m * self.r.had(d);
        ((p.x, p.y), vis)
    }
    /// Local surface direction of a point `off` away (in owl units) from the spot at `dir`.
    fn near(&self, dir: V3, off: P2) -> V3 {
        let d = dir.unit(); let p = self.r.had(d); let n = d.div(self.r).unit();
        let u = v3(0., 1., 0.).cross(n).unit(); let v = n.cross(u);
        (p + u * off.0 + v * off.1).div(self.r).unit()
    }
    /// A decal on the surface: `shape` is in owl units around the spot at `dir`.
    fn decal(&self, dir: V3, shape: &[P2]) -> Option<Vec<P2>> {
        let mut any = false;
        let pts = shape.iter().map(|&o| { let (p, vis) = self.on(self.near(dir, o)); any |= vis; p }).collect();
        any.then_some(pts)
    }
    fn faces(&self, dir: V3) -> f32 { (self.m * dir.unit().div(self.r).unit()).z }
}

fn hull(mut p: Vec<P2>) -> Vec<P2> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let cr = |o: P2, a: P2, b: P2| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut h: Vec<P2> = Vec::with_capacity(p.len());
    for pass in 0..2 {
        let base = h.len();
        let it: Box<dyn Iterator<Item = &P2>> = if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in it {
            while h.len() >= base + 2 && cr(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); }
            h.push(q);
        }
        h.pop();
    }
    h
}
/// Skin stretched over a few balls (camera-space centre, radius).
fn skin(balls: &[(V3, f32)], grow: f32) -> Vec<P2> {
    let mut p = Vec::with_capacity(balls.len() * 18);
    for (c, r) in balls {
        for i in 0..18 {
            let (s, k) = (i as f32 / 18.0 * std::f32::consts::TAU).sin_cos();
            p.push((c.x + (r + grow) * k, c.y + (r + grow) * s));
        }
    }
    hull(p)
}
fn disc(r: f32) -> Vec<P2> { ellipse(r, r) }
fn ellipse(a: f32, b: f32) -> Vec<P2> {
    (0..28).map(|i| { let (s, c) = (i as f32 / 28.0 * std::f32::consts::TAU).sin_cos(); (a * c, b * s) }).collect()
}

enum Solid { Egg(Ellipsoid), Skin(Vec<(V3, f32)>) }
impl Solid { fn outline(&self, g: f32) -> Vec<P2> { match self { Solid::Egg(e) => e.outline(g), Solid::Skin(b) => skin(b, g) } } }
enum Mark { Fill(Vec<P2>, u32), Line(Vec<P2>, f32, u32), Dot(P2, f32, u32) }
struct Part { z: f32, solids: Vec<(Solid, u32)>, marks: Vec<Mark> }

/// Things that float around the owl. Position is in owl units, y up, from the feet.
#[derive(Clone, Copy)]
pub enum Bit { Zed, Feather, Heart, Pellet }
#[derive(Clone, Copy)]
pub struct Particle { pub kind: Bit, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub rot: f32, pub age: f32, pub life: f32 }

pub struct Canvas<'a> { pub px: &'a mut Pixmap, pub ox: f32, pub oy: f32, pub k: f32, pub alpha: f32 }
impl Canvas<'_> {
    fn paint(&self, rgb: u32, a: f32) -> Paint<'static> {
        let mut p = Paint { anti_alias: true, ..Default::default() };
        p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (a * self.alpha * 255.0) as u8);
        p
    }
    fn tf(&self) -> Transform { Transform::from_row(self.k, 0.0, 0.0, -self.k, self.ox, self.oy) }
    fn add(b: &mut PathBuilder, pts: &[P2]) {
        if pts.len() < 3 { return; }
        // One winding direction for all, so overlapping shapes merge.
        let area: f32 = (0..pts.len()).map(|i| { let (a, c) = (pts[i], pts[(i + 1) % pts.len()]); a.0 * c.1 - c.0 * a.1 }).sum();
        let mut it: Vec<P2> = pts.to_vec(); if area < 0.0 { it.reverse(); }
        b.move_to(it[0].0, it[0].1);
        for q in &it[1..] { b.line_to(q.0, q.1); }
        b.close();
    }
    fn fill(&mut self, pts: &[P2], rgb: u32) {
        let mut b = PathBuilder::new(); Self::add(&mut b, pts);
        if let Some(p) = b.finish() { let (pa, t) = (self.paint(rgb, 1.0), self.tf()); self.px.fill_path(&p, &pa, FillRule::Winding, t, None); }
    }
    fn line(&mut self, pts: &[P2], w: f32, rgb: u32, a: f32) {
        if pts.len() < 2 { return; }
        let mut b = PathBuilder::new(); b.move_to(pts[0].0, pts[0].1);
        for q in &pts[1..] { b.line_to(q.0, q.1); }
        let st = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        if let Some(p) = b.finish() { let (pa, t) = (self.paint(rgb, a), self.tf()); self.px.stroke_path(&p, &pa, &st, t, None); }
    }
    fn dot(&mut self, c: P2, r: f32, rgb: u32) {
        let pts: Vec<P2> = disc(r).iter().map(|p| (p.0 + c.0, p.1 + c.1)).collect();
        self.fill(&pts, rgb);
    }
    /// The small spot that marks the exact click point when the system arrow is hidden.
    pub fn marker(&mut self, x: f32, y: f32, px: f32) {
        let k = px / self.k; self.dot((x, y), 4.2 * k, 0xffffff); self.dot((x, y), 2.7 * k, 0xe8590c);
    }
    pub fn yarn(&mut self, r: f32, rot: f32) {
        self.dot((0., 0.), r + 2.2, 0xffffff); self.dot((0., 0.), r, 0xf4b62c);
        let (s, c) = rot.sin_cos();
        for (o, b) in [(-0.55f32, 0.35f32), (-0.1, 0.45), (0.4, 0.4)] {
            let pts: Vec<P2> = (0..9).map(|i| {
                let t = i as f32 / 4.0 - 1.0; let lim = (1.0 - o * o).sqrt() * 0.86;
                let (x, y) = (t * lim * r, (o + b * (1.0 - t * t) * 0.5) * r); (x * c - y * s, x * s + y * c)
            }).collect();
            self.line(&pts, r * 0.11, 0xc98512, 1.0);
        }
    }
}

const BODY: V3 = v3(0., 33., 0.);

pub fn draw_owl(cv: &mut Canvas, x: &[f32; N], theme: Theme, bits: &[Particle]) {
    let p = theme.paints();
    let mut parts: Vec<Part> = Vec::with_capacity(8);

    // --- skeleton ---
    let ry = M3::ry(x[YAW]);
    let tum = M3::rx(x[TUMBLE]);
    let pivot = v3(0., 40., 0.);
    let world = |q: V3| ry * (pivot + tum * (q - pivot)); // whole-owl placement
    let mb = M3::rx(x[PITCH]) * M3::rz(-x[ROLL]);
    let hip = v3(0., 16., 0.);
    let body_at = |q: V3| world(hip + mb * (q - hip) + v3(0., x[LIFT], 0.)); // body-local -> world
    let bm = cam_m(ry * tum * mb);
    let (sq, fl) = (x[SQUASH], x[FLUFF]);
    let body = Ellipsoid {
        c: cam(body_at(BODY + v3(0., -sq * 14.0, 0.))),
        r: v3(24.5 * (1. + sq * 0.35) + fl * 4.0, 28.5 * (1. - sq * 0.45) + fl * 1.0, 22.5 * (1. + sq * 0.3) + fl * 3.0), m: bm,
    };
    let neck = body_at(BODY + v3(0., 23.0 - sq * 27.0 - x[HDROP], 3.0));
    let hm_w = ry * tum * ry.t() * M3::ry(x[HYAW]) * M3::rz(-x[HROLL]) * M3::rx(x[HPITCH]);
    let hm = cam_m(hm_w);
    let head = Ellipsoid { c: cam(neck + hm_w * v3(0., 10.0, 1.0)), r: v3(27.0 + fl * 1.5, 21.0, 22.5 + fl), m: hm };

    // --- tail ---
    {
        let root = v3(0., 14., -15.);
        let mut solids = vec![];
        for i in [-1.0f32, 1.0, 0.0] {
            let a = i * (0.14 + 0.38 * x[TFAN]);
            let pitch = -0.75 + x[TAIL];
            let dir = v3(a.sin(), a.cos() * pitch.sin(), -a.cos() * pitch.cos());
            let tip = root + dir * (21.0 + 6.0 * x[TFAN]);
            solids.push((Solid::Skin(vec![(cam(body_at(root)), 6.0), (cam(body_at(tip)), 4.6)]), if i == 0.0 { p.wing } else { p.wing2 }));
        }
        parts.push(Part { z: cam(body_at(root + v3(0., -6., -12.))).z, solids, marks: vec![] });
    }

    // --- legs ---
    for (s, ix) in [(-1.0f32, LFX), (1.0, RFX)] {
        let foot = v3(x[ix], x[ix + 1], x[ix + 2]);
        let grip = x[GRIP];
        let hipj = body_at(v3(s * 9.5, 15.0, 2.0));
        let ankle_l = foot + v3(0., 5.0, -1.5);
        let ankle = world(ankle_l);
        let mut solids = vec![(Solid::Skin(vec![(cam(hipj), 8.0), (cam(ankle.lerp(hipj, 0.25)), 4.6)]), p.body)];
        solids.push((Solid::Skin(vec![(cam(ankle.lerp(hipj, 0.3)), 2.7), (cam(ankle), 2.9)]), p.feet));
        for a in [-0.62f32, 0.62, 0.0] {
            let (sa, ca) = a.sin_cos();
            let mid = ankle_l + v3(sa * 5.0, -2.6 - grip * 1.0, ca * 5.0);
            let tip = ankle_l + v3(sa * lerp(9.0, 5.5, grip), lerp(-4.0, -8.5, grip), ca * lerp(10.5, 5.0, grip));
            solids.push((Solid::Skin(vec![(cam(ankle), 2.7), (cam(world(mid)), 2.9)]), p.feet));
            solids.push((Solid::Skin(vec![(cam(world(mid)), 2.9), (cam(world(tip)), 2.1)]), p.feet));
        }
        parts.push(Part { z: cam(world(foot + v3(0., 4., 0.))).z - 5.0, solids, marks: vec![] });
    }

    // --- body ---
    {
        let mut marks = vec![];
        let front = v3(0., -0.22, 1.0);
        let shape: Vec<P2> = ellipse(17.0, 21.0);
        if let Some(d) = body.decal(front, &shape) { marks.push(Mark::Fill(d, p.belly)); }
        for (mx, my) in [(-7.5f32, 6.5f32), (0., 6.5), (7.5, 6.5), (-3.8, -1.0), (3.8, -1.0), (0., -8.5)] {
            if body.faces(body.near(front, (mx, my))) < 0.12 { continue; }
            if let Some(d) = body.decal(front, &[(mx - 2.4, my + 1.3), (mx, my - 1.5), (mx + 2.4, my + 1.3)]) { marks.push(Mark::Line(d, 2.0, p.marks)); }
        }
        parts.push(Part { z: body.c.z, solids: vec![(Solid::Egg(body), p.body)], marks });
    }

    // --- wings ---
    for (s, op, fp) in [(-1.0f32, LOPEN, LFLAP), (1.0, ROPEN, RFLAP)] {
        let o = x[op].clamp(-0.1, 1.15); let f = x[fp];
        let sh = BODY + v3(s * (20.0 + fl * 3.0), 10.0, -1.0);
        let (sf, cf) = f.sin_cos();
        let e1 = v3(s * cf, sf, -0.12).unit();            // along the spread wing
        let back = v3(s * sf * 0.80, -cf * 0.80, -0.60).unit(); // towards the trailing edge
        // joints: folded -> spread
        let elbow = (sh + v3(s * 5.0, -9.0, 0.0)).lerp(sh + e1 * 17.0 + back * -1.0, o);
        let wrist = (sh + v3(s * 5.5, -8.0, 3.0)).lerp(sh + e1 * 33.0 + back * -4.0, o);
        let down = v3(s * -0.10, -1.0, -0.22);
        let mut solids = vec![];
        let mut feather = |root: V3, dir: V3, len: f32, w: f32, i: usize| {
            let d = dir.unit();
            let (a, b, c) = (root, root + d * (len * 0.55), root + d * len);
            solids.push((Solid::Skin(vec![(cam(body_at(a)), w * 0.8), (cam(body_at(b)), w), (cam(body_at(c)), w * 0.55)]), if i % 2 == 0 { p.wing } else { p.wing2 }));
        };
        let sec = [(0.15f32, 22.0f32), (0.45, 24.0), (0.78, 25.0)];
        for (i, (t, len)) in sec.iter().enumerate() {
            let root = sh.lerp(elbow, *t);
            feather(root, down.lerp(back + e1 * (0.05 + 0.12 * i as f32), o), lerp(24.0 - i as f32 * 1.5, *len, o), lerp(6.0, 6.4, o), i);
        }
        for i in 0..5 {
            let t = i as f32 / 4.0;
            let a = lerp(1.30, 0.12, t);
            let dir = e1 * a.cos() + back * a.sin();
            let fold = down + v3(s * 0.05, 0., -0.32 + 0.16 * i as f32);
            let root = elbow.lerp(wrist, 0.35 + 0.65 * t);
            feather(root, fold.lerp(dir, o), lerp(29.0 - 3.6 * i as f32, 27.0 + 8.0 * (t * 2.2).sin().max(0.0), o), lerp(5.4, 5.6, o), i + 1);
        }
        solids.push((Solid::Skin(vec![(cam(body_at(sh)), 7.5), (cam(body_at(elbow)), 7.4)]), p.arm));
        solids.push((Solid::Skin(vec![(cam(body_at(elbow)), 7.4), (cam(body_at(wrist)), 6.0)]), p.arm));
        let side = (bm * v3(s, 0., 0.)).z;
        let folded_z = if side > -0.45 { body.c.z + 6.0 } else { body.c.z - 12.0 };
        let mid = cam(body_at(sh.lerp(wrist, 0.6) + back * 10.0)).z;
        parts.push(Part { z: lerp(folded_z, mid, smooth(o * 1.6)), solids, marks: vec![] });
    }

    // --- head ---
    {
        let mut marks = vec![];
        let mut solids = vec![];
        let front = hm.0[2].z;
        let gape = x[BEAK].clamp(0.0, 1.2);
        let beak_base = head.c + hm * v3(0., -4.0, 20.0);
        let beak_tip = head.c + hm * v3(0., -12.5 + gape * 4.5, 26.5);
        let beak = vec![(beak_base, 4.0), (beak_tip, 1.0)];
        let hinge = |x: f32, y: f32, z: f32| head.c + hm * v3(x, y, z);
        let mouth = vec![(hinge(-4.6, -8.0, 20.0), 2.2), (hinge(4.6, -8.0, 20.0), 2.2), (hinge(0., -11.0 - gape * 7.0, 21.0), 1.5 + gape * 2.6)];
        let jaw = vec![(hinge(-2.2, -12.5 - gape * 8.5, 21.0), 1.7), (hinge(2.2, -12.5 - gape * 8.5, 21.0), 1.7), (hinge(0., -14.0 - gape * 9.0, 22.0), 1.6)];
        if front < 0.15 { solids.push((Solid::Skin(beak.clone()), p.beak)); }
        for s in [-1.0f32, 1.0] {
            let perk = x[TUFT];
            let base = v3(s * 15.0, 12.5, 1.0);
            let a = 0.62 - perk * 0.35;
            let tip = base + v3(s * a.sin(), a.cos(), -0.10 - perk * 0.05) * (19.0 + perk * 3.0);
            solids.push((Solid::Skin(vec![(head.c + hm * base, 7.0), (head.c + hm * tip, 1.6)]), p.head));
        }
        solids.push((Solid::Egg(head), p.head));
        let eye_dir = |s: f32| v3(s * 0.47, 0.02, 0.88);
        for s in [-1.0f32, 1.0] { if let Some(d) = head.decal(eye_dir(s), &ellipse(12.8, 13.6)) { marks.push(Mark::Fill(d, p.disc)); } }
        if let Some(d) = head.decal(v3(0., -0.36, 1.), &ellipse(7.0, 6.5)) { marks.push(Mark::Fill(d, p.disc)); }
        for s in [-1.0f32, 1.0] {
            let e = eye_dir(s);
            if head.faces(e) < 0.02 { continue; }
            let r = 9.3;
            let lid = (x[LID] + if s > 0.0 { x[WINK] } else { 0.0 }).clamp(0.0, 1.0);
            if lid < 0.93 {
                if let Some(d) = head.decal(e, &disc(r)) { marks.push(Mark::Fill(d, p.iris)); }
                if x[DIZZY] > 0.35 {
                    let coil: Vec<P2> = (0..30).map(|i| { let t = i as f32 / 29.0; let a = s * (x[SPIN] + t * 13.5); let q = 0.6 + t * 7.0; (a.cos() * q, a.sin() * q) }).collect();
                    if let Some(d) = head.decal(e, &coil) { marks.push(Mark::Line(d, 1.9, p.pupil)); }
                }
                let pr = 5.6 + 1.7 * x[PUPIL].clamp(-1.4, 1.3);
                let room = r - pr - 0.4;
                let (gx, gy) = (x[GX].clamp(-1., 1.) * room - s * 0.5, x[GY].clamp(-1., 1.) * room);
                let shape: Vec<P2> = disc(pr).iter().map(|q| (q.0 + gx, q.1 + gy)).collect();
                let clear = x[DIZZY] <= 0.35;
                if let Some(d) = head.decal(e, &shape) { if clear { marks.push(Mark::Fill(d, p.pupil)); } }
                let (hp, vis) = head.on(head.near(e, (gx, gy)));
                if vis && clear { marks.push(Mark::Dot((hp.0 - pr * 0.33, hp.1 + pr * 0.38), pr * 0.30, 0xffffff)); }
            }
            if lid > 0.02 {
                // Upper lid: the part of the eye above a falling line.
                let l = 1.0 - 2.0 * lid; let w = (1.0 - l * l).max(0.0).sqrt();
                let shape: Vec<P2> = disc(1.0).iter().map(|q| if q.1 >= l { *q } else { (q.0.clamp(-w, w), l - (1.0 - (q.0 / w.max(0.01)).powi(2)).max(0.0) * 0.12 * w) })
                    .map(|q| (q.0 * (r + 0.4), q.1 * (r + 0.4))).collect();
                if let Some(d) = head.decal(e, &shape) { marks.push(Mark::Fill(d, p.lid)); }
            }
            if lid > 0.8 {
                let arc: Vec<P2> = (0..9).map(|i| { let t = i as f32 / 4.0 - 1.0; (t * 6.6, -4.2 + 3.6 * t * t) }).collect();
                if let Some(d) = head.decal(e, &arc) { marks.push(Mark::Line(d, 2.5, p.lash)); }
            }
        }
        if front >= 0.15 {
            if gape > 0.12 {
                marks.push(Mark::Fill(skin(&jaw, 0.0), p.beak)); marks.push(Mark::Fill(skin(&mouth, 0.0), 0xa8323f));
                marks.push(Mark::Fill(skin(&[(hinge(0., -11.5 - gape * 7.0, 22.0), 0.8 + gape * 1.7)], 0.0), 0xf08a92));
            }
            marks.push(Mark::Fill(skin(&beak, 0.0), p.beak));
        }
        parts.push(Part { z: head.c.z + 3.0, solids, marks });
    }

    parts.sort_by(|a, b| a.z.total_cmp(&b.z));

    // --- paint: soft shadow, sticker edge, then the parts back to front ---
    let edge = (2.9 / x[SIZE].max(0.5)).min(3.8);
    let merged = |grow: f32| {
        let mut b = PathBuilder::new();
        for part in &parts { for (s, _) in &part.solids { Canvas::add(&mut b, &s.outline(grow)); } }
        b.finish()
    };
    if let Some(path) = merged(edge + 1.3) {
        let (pa, t) = (cv.paint(0x000000, 0.16), cv.tf().post_translate(0.0, 1.2 * cv.k));
        cv.px.fill_path(&path, &pa, FillRule::Winding, t, None);
    }
    if let Some(path) = merged(edge) { let (pa, t) = (cv.paint(p.outline, 1.0), cv.tf()); cv.px.fill_path(&path, &pa, FillRule::Winding, t, None); }
    for part in &parts {
        for (s, c) in &part.solids {
            let o = s.outline(0.0);
            cv.fill(&o, *c);
        }
        for m in &part.marks {
            match m { Mark::Fill(d, c) => cv.fill(d, *c), Mark::Line(d, w, c) => cv.line(d, *w, *c, 1.0), Mark::Dot(q, r, c) => cv.dot(*q, *r, *c) }
        }
    }

    for b in bits {
        // Pop in, and shrink away at the end (fading would show the outline through the fill).
        let g = smooth(b.age * 7.0) * smooth((b.life - b.age) * 4.0);
        if g < 0.05 { continue; }
        let (s, c) = b.rot.sin_cos();
        let tr = |q: P2, k: f32| (b.x + (q.0 * c - q.1 * s) * k, b.y + (q.0 * s + q.1 * c) * k);
        match b.kind {
            Bit::Zed => {
                let k = (0.7 + 0.6 * b.age / b.life) * g;
                let z: Vec<P2> = [(-5., 5.), (5., 5.), (-5., -5.), (5., -5.)].iter().map(|q| tr(*q, k)).collect();
                cv.line(&z, 6.6 * k, p.outline, 1.0);
                cv.line(&z, 2.9 * k, if theme == Theme::Snowy { 0xffffff } else { p.arm }, 1.0);
            }
            Bit::Heart => {
                let h: Vec<P2> = (0..32).map(|i| { let a = i as f32 / 32.0 * std::f32::consts::TAU; let (s, c) = a.sin_cos();
                    tr((s * s * s * 6.4, (13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) * 0.4), g) }).collect();
                let mut ring = h.clone(); ring.push(h[0]); ring.push(h[1]);
                cv.line(&ring, 4.4 * g, p.outline, 1.0); cv.fill(&h, 0xe8506e);
            }
            Bit::Pellet => {
                let blob = |r: f32| -> Vec<P2> { ellipse(6.0 + r, 4.0 + r).iter().map(|q| tr(*q, g)).collect() };
                cv.fill(&blob(2.4), p.outline); cv.fill(&blob(0.0), 0x6e6258);
                cv.line(&[tr((-3.0, 0.6), g), tr((0.4, 1.6), g)], 1.5 * g, 0xe9e2d6, 1.0); cv.line(&[tr((0.8, -1.4), g), tr((3.4, -0.4), g)], 1.5 * g, 0xe9e2d6, 1.0);
            }
            Bit::Feather => {
                let vane: Vec<P2> = (0..24).map(|i| {
                    let a = i as f32 / 24.0 * std::f32::consts::TAU; let t = a.cos();
                    tr((t * 9.0, a.sin() * (3.4 - 1.4 * t) + 1.6 * t * t), g)
                }).collect();
                let quill = [tr((-12.5, 2.6), g), tr((5.0, 0.6), g)];
                cv.line(&quill, 5.0 * g, p.outline, 1.0);
                let mut ring = vane.clone(); ring.push(vane[0]); ring.push(vane[1]);
                cv.line(&ring, 4.6 * g, p.outline, 1.0);
                cv.fill(&vane, p.wing2);
                cv.line(&quill, 1.1 * g, p.marks, 1.0);
            }
        }
    }
}

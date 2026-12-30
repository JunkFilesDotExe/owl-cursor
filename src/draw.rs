//! Draws the skeleton. Parts are 3D ellipsoids and "balls joined by a skin"; both have simple exact
//! outlines when seen from any angle, so the owl can face any way without a single drawn sprite.
use crate::math::*;
use crate::rig::*;
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme { Midnight, Tawny, Snowy }
struct Paints {
    outline: u32, body: u32, belly: u32, marks: u32, head: u32, disc: u32, wing: u32, wing2: u32, arm: u32, rim: u32,
    iris: u32, pupil: u32, lid: u32, lash: u32, nape: u32, beak: u32, feet: u32, toes: u32,
}
impl Theme {
    fn paints(self) -> Paints {
        match self {
            Theme::Midnight => Paints { outline: 0xffffff, body: 0x1f1d29, belly: 0x4a4463, marks: 0x7a7299, head: 0x24212f,
                disc: 0x3f3a52, wing: 0x343046, wing2: 0x3f3a55, arm: 0x343046, rim: 0x100e15, iris: 0xffc62e, pupil: 0x0f0d14, lid: 0x4b4561,
                lash: 0xd9d3ee, nape: 0x3d3950, beak: 0xf2a23a, feet: 0xf2a23a, toes: 0xb06a17 },
            Theme::Tawny => Paints { outline: 0xffffff, body: 0x8a5a34, belly: 0xe9cda2, marks: 0x9b6a3f, head: 0x94623a,
                disc: 0xf0d9b5, wing: 0x6b4327, wing2: 0x7d5232, arm: 0x744a2c, rim: 0x4a2c18, iris: 0xffb52b, pupil: 0x23150c, lid: 0xc79a66,
                lash: 0x4b2d18, nape: 0x6d4526, beak: 0x64574b, feet: 0xe9b45a, toes: 0xa87428 },
            Theme::Snowy => Paints { outline: 0x3d4356, body: 0xf3f5fa, belly: 0xffffff, marks: 0x8d95a8, head: 0xfafbfe,
                disc: 0xffffff, wing: 0xd9dfea, wing2: 0xe8ecf4, arm: 0xe3e8f1, rim: 0x9aa4b8, iris: 0xffd23c, pupil: 0x1b1d26, lid: 0xdfe4ee,
                lash: 0x555d72, nape: 0xaab2c3, beak: 0x7b8296, feet: 0xd8b06a, toes: 0x94702f },
        }
    }
}

/// How far the owl can stretch from its feet in any pose, in owl units: sideways, up, down.
pub const REACH: (f32, f32, f32) = (112.0, 150.0, 58.0);

pub const TILT: f32 = 0.30; // we look slightly down on the owl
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

#[derive(Clone)]
enum Solid { Egg(Ellipsoid), Skin(Vec<(V3, f32)>) }
impl Solid { fn outline(&self, g: f32) -> Vec<P2> { match self { Solid::Egg(e) => e.outline(g), Solid::Skin(b) => skin(b, g) } } }
enum Mark { Fill(Vec<P2>, u32), Line(Vec<P2>, f32, u32) }
struct Part { z: f32, solids: Vec<(Solid, u32)>, marks: Vec<Mark>, rim: Option<u32>, over: Option<Over> }
/// The part of the body's surface that may be painted over: `a . point > a_from` and `b . point > b_from`.
#[derive(Clone, Copy)]
struct Over { a: V3, a_from: f32, b: V3, b_from: f32 }

impl Ellipsoid {
    /// Where something resting on this surface may be painted over it. Seen straight on, a folded wing is hidden by
    /// the body it hangs beside; as that side turns towards us it comes round the edge. So for every pixel, look at
    /// the point of the surface that is visible there: the wing covers it only if that point is in the wing's own
    /// territory. Pixels beyond the edge are always free.
    ///
    /// Also gives the seam: a line's width just inside that territory, to draw the edge where the cut falls.
    fn mask(&self, cv: &Canvas, over: Over) -> Option<(Mask, Mask)> {
        let (w, h) = (cv.px.width(), cv.px.height());
        let (mut m, mut seam) = (Mask::new(w, h)?, Mask::new(w, h)?); m.data_mut().fill(255);
        let r = self.r + v3(RIM + 0.35, RIM + 0.35, RIM + 0.35); let t = self.m.t(); let a = (t * v3(0., 0., 1.)).div(r); let aa = a.dot(a);
        let reach = r.x.max(r.y).max(r.z) + 2.0;
        let (cx, cy) = (cv.ox + self.c.x * cv.k, cv.oy - self.c.y * cv.k);
        let span = |c: f32, lim: u32| ((c - reach * cv.k).max(0.0) as usize, ((c + reach * cv.k).max(0.0) as usize + 1).min(lim as usize));
        let ((x0, x1), (y0, y1)) = (span(cx, w), span(cy, h));
        let look = |x: usize, y: usize| {
            let q = v3((x as f32 + 0.5 - cx) / cv.k, (cy - y as f32 - 0.5) / cv.k, 0.0);
            let b = (t * q).div(r); let ab = a.dot(b);
            let near2 = b.dot(b) - ab * ab / aa; // squared distance from the axis we look along: 1 is the edge
            let d = b + a * (-ab / aa + ((1.0 - near2).max(0.0) / aa).sqrt());
            (near2.max(0.0).sqrt() - 1.0, (d.dot(over.a) - over.a_from).min(d.dot(over.b) - over.b_from))
        };
        for y in y0..y1 { for x in x0..x1 {
            let ((edge, f), (ex, fx), (ey, fy)) = (look(x, y), look(x + 1, y), look(x, y + 1));
            // Dividing by how fast a value changes from pixel to pixel turns it into a distance in pixels.
            let px = |v: f32, vx: f32, vy: f32| v / (vx - v).hypot(vy - v).max(0.002);
            let outside = (px(edge, ex, ey) + 0.5).clamp(0.0, 1.0);
            let inside = px(f, fx, fy); let free = (inside + 0.5).clamp(0.0, 1.0);
            let i = y * w as usize + x;
            m.data_mut()[i] = (outside.max(free) * 255.0) as u8;
            seam.data_mut()[i] = (free * (RIM * cv.k + 0.5 - inside).clamp(0.0, 1.0) * (1.0 - outside) * 255.0) as u8;
        } }
        Some((m, seam))
    }
}
/// Width of the drawn edge round a part, in owl units.
const RIM: f32 = 1.25;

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
    fn fill(&mut self, pts: &[P2], rgb: u32) { self.fill_in(pts, rgb, None) }
    fn fill_in(&mut self, pts: &[P2], rgb: u32, mask: Option<&Mask>) {
        let mut b = PathBuilder::new(); Self::add(&mut b, pts);
        if let Some(p) = b.finish() { let (pa, t) = (self.paint(rgb, 1.0), self.tf()); self.px.fill_path(&p, &pa, FillRule::Winding, t, mask); }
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

/// Where a foot is drawn, in owl units from the click point, y up (while the owl is not somersaulting).
pub fn foot_on_screen(x: &[f32; N], right: bool) -> (f32, f32) {
    let ix = if right { RFX } else { LFX };
    let p = cam(M3::ry(x[YAW]) * v3(x[ix], x[ix + 1], x[ix + 2])); (p.x, p.y)
}

/// The head in camera space: where its middle is, and which way it is turned.
fn head_frame(x: &[f32; N], neck: V3) -> (V3, M3) {
    let turn = M3::ry(x[YAW]) * M3::rx(x[TUMBLE]) * M3::ry(-x[YAW]) * M3::ry(x[HYAW]) * M3::rz(-x[HROLL]) * M3::rx(x[HPITCH]);
    (cam(neck + turn * v3(0., 10.0, 1.0)), cam_m(turn))
}
fn body_point(x: &[f32; N], q: V3) -> V3 {
    let pivot = v3(0., 40., 0.); let hip = v3(0., 16., 0.);
    let q = hip + M3::rx(x[PITCH]) * M3::rz(-x[ROLL]) * (q - hip) + v3(0., x[LIFT], 0.);
    M3::ry(x[YAW]) * (pivot + M3::rx(x[TUMBLE]) * (q - pivot))
}
fn neck_point(x: &[f32; N]) -> V3 { body_point(x, BODY + v3(0., 23.0 - x[SQUASH] * 27.0 - x[HDROP], 3.0)) }
/// Where the open beak is on the screen, in owl units from the feet, y up.
pub fn mouth_on_screen(x: &[f32; N]) -> (f32, f32) { let (c, m) = head_frame(x, neck_point(x)); let p = c + m * v3(0., -13.0, 24.0); (p.x, p.y) }

const BODY: V3 = v3(0., 33., 0.);

fn chevron(on: &Ellipsoid, spot: V3, x: f32, y: f32, k: f32, rgb: u32, marks: &mut Vec<Mark>) {
    if on.faces(on.near(spot, (x, y))) < 0.12 { return; }
    if let Some(d) = on.decal(spot, &[(x - 2.4 * k, y + 1.3 * k), (x, y - 1.5 * k), (x + 2.4 * k, y + 1.3 * k)]) { marks.push(Mark::Line(d, 2.0, rgb)); }
}

pub fn draw_owl(cv: &mut Canvas, x: &[f32; N], theme: Theme, bits: &[Particle]) {
    let p = theme.paints();
    let mut parts: Vec<Part> = Vec::with_capacity(8);

    // --- skeleton ---
    let ry = M3::ry(x[YAW]);
    let tum = M3::rx(x[TUMBLE]);
    let pivot = v3(0., 40., 0.);
    let world = |q: V3| ry * (pivot + tum * (q - pivot)); // whole-owl placement
    let rolling = 1.0 - x[TUMBLE].cos() > 0.25; // well into a somersault: a ball of feathers
    let mb = M3::rx(x[PITCH]) * M3::rz(-x[ROLL]);
    let body_at = |q: V3| body_point(x, q); // body-local -> world
    let bm = cam_m(ry * tum * mb);
    let (sq, fl) = (x[SQUASH], x[FLUFF]);
    let body = Ellipsoid {
        c: cam(body_at(BODY + v3(0., -sq * 14.0, 0.))),
        r: v3(24.5 * (1. + sq * 0.35) + fl * 4.0, 28.5 * (1. - sq * 0.45) + fl * 1.0, 22.5 * (1. + sq * 0.3) + fl * 3.0), m: bm,
    };
    let (hc, hm) = head_frame(x, neck_point(x));
    let head = Ellipsoid { c: hc, r: v3(27.0 + fl * 1.5, 21.0, 22.5 + fl), m: hm };
    let front = hm.0[2].z; // 1 when the face looks straight at us

    // --- tail ---
    {
        let root = v3(0., 14., -15.);
        let mut solids = vec![];
        for i in [-1.0f32, 1.0, 0.0] {
            let a = i * (0.24 + 0.36 * x[TFAN]);
            let pitch = -0.75 + x[TAIL];
            let dir = v3(a.sin(), a.cos() * pitch.sin(), -a.cos() * pitch.cos());
            let tip = root + dir * (21.0 + 6.0 * x[TFAN]);
            solids.push((Solid::Skin(vec![(cam(body_at(root)), 6.0), (cam(body_at(tip)), if i == 0.0 { 4.8 } else { 4.2 })]), if i == 0.0 { p.wing2 } else { p.wing }));
        }
        // Rooted low on the back: hidden from the front, wholly on top once the owl has turned round.
        let (under, from) = (v3(0., -0.25, -1.0).unit(), lerp(0.45, -1.1, smooth(-(bm * v3(0., 0., 1.)).z * 2.2)));
        parts.push(Part { z: body.c.z - 14.0, solids: solids.clone(), marks: vec![], rim: Some(p.rim), over: None });
        parts.push(Part { z: body.c.z + 5.0, solids, marks: vec![], rim: Some(p.rim), over: Some(Over { a: under, a_from: from, b: under, b_from: from }) });
    }

    // --- legs ---
    let front_of_body = (bm * v3(0., 0., 1.)).z;
    for (s, ix) in [(-1.0f32, LFX), (1.0, RFX)] {
        if rolling { break; } // tucked in
        let foot = v3(x[ix], x[ix + 1], x[ix + 2]);
        let grip = x[GRIP];
        let hipj = body_at(v3(s * 9.5, 15.0, 2.0));
        let ankle_l = foot + v3(0., 5.0, -1.5);
        let ankle = world(ankle_l);
        // The feathered thigh stays behind the belly; the foot goes in front of it whenever it is on our side.
        parts.push(Part { z: body.c.z - 9.0, solids: vec![(Solid::Skin(vec![(cam(hipj), 8.0), (cam(ankle.lerp(hipj, 0.25)), 4.6)]), p.body)], marks: vec![], rim: None, over: None });
        let mut solids = vec![(Solid::Skin(vec![(cam(ankle.lerp(hipj, 0.22)), 2.7), (cam(ankle), 2.9)]), p.feet)];
        for a in [-0.62f32, 0.62, 0.0] {
            let (sa, ca) = a.sin_cos();
            let mid = ankle_l + v3(sa * 5.0, -2.6 - grip * 1.0, ca * 5.0);
            let tip = ankle_l + v3(sa * lerp(9.0, 5.5, grip), lerp(-4.0, -8.5, grip), ca * lerp(10.5, 5.0, grip));
            solids.push((Solid::Skin(vec![(cam(ankle), 2.7), (cam(world(mid)), 2.9)]), p.feet));
            solids.push((Solid::Skin(vec![(cam(world(mid)), 2.9), (cam(world(tip)), 2.1)]), p.feet));
        }
        let near = (ry * v3(s * 9.0, 0.0, foot.z.clamp(-10.0, 10.0))).z;
        parts.push(Part { z: body.c.z + if near > if front_of_body < 0.0 { 7.0 } else { -1.0 } { 1.0 + near * 0.01 } else { -8.0 + near * 0.01 }, solids, marks: vec![], rim: Some(p.toes), over: None });
    }

    // --- body ---
    {
        let mut marks = vec![];
        let front = v3(0., -0.22, 1.0);
        let shape: Vec<P2> = ellipse(17.0, 21.0);
        if let Some(d) = body.decal(front, &shape) { marks.push(Mark::Fill(d, p.belly)); }
        for (mx, my) in [(-7.5f32, 6.5f32), (0., 6.5), (7.5, 6.5), (-3.8, -1.0), (3.8, -1.0), (0., -8.5)] {
            chevron(&body, front, mx, my, 1.0, p.marks, &mut marks);
        }
        let back = v3(0., 0.15, -1.0);
        for (mx, my) in [(-5.0f32, 3.0f32), (5.0, 3.0), (0., -4.0)] { chevron(&body, back, mx, my, 1.0, p.nape, &mut marks); }
        parts.push(Part { z: body.c.z, solids: vec![(Solid::Egg(body), p.body)], marks, rim: Some(p.rim), over: None });
    }

    // --- wings ---
    for (s, op, fp) in [(-1.0f32, LOPEN, LFLAP), (1.0, ROPEN, RFLAP)] {
        let o = x[op].clamp(-0.1, 1.15); let f = x[fp];
        // Folded, a wing is a flat thing lying on the flank: broad from the side, thin from the front.
        let flat = lerp(lerp(0.66, 1.0, smooth((bm * v3(s, 0., 0.)).z.abs() * 1.5)), 1.0, smooth(o * 1.5));
        let sh = BODY + v3(s * (lerp(21.5, 20.0, o) + fl * 3.0), 10.0, lerp(-3.0, -1.0, o));
        let (sf, cf) = f.sin_cos();
        let e1 = v3(s * cf, sf, -0.12).unit();            // along the spread wing
        let lean = (0.64 - 0.75 * x[PITCH]).clamp(-0.1, 1.0); // keep the flat of the wing in view as the body tips forward
        let back = v3(s * sf * lean.cos(), -cf * lean.cos(), -lean.sin()).unit(); // towards the trailing edge
        // joints: folded -> spread
        let elbow = (sh + v3(s * 5.0, -9.0, 0.0)).lerp(sh + e1 * 17.0 + back * -1.0, o);
        let wrist = (sh + v3(s * 5.5, -8.0, 3.0)).lerp(sh + e1 * 33.0 + back * -4.0, o);
        let down = v3(s * -0.10, -1.0, -0.22);
        let mut solids = vec![];
        let mut feather = |root: V3, dir: V3, len: f32, w: f32, i: usize| {
            let d = dir.unit();
            let (a, b, c) = (root, root + d * (len * 0.55), root + d * len);
            let w = w * flat;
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
        solids.push((Solid::Skin(vec![(cam(body_at(sh)), 7.5 * flat), (cam(body_at(elbow)), 7.4 * flat)]), p.arm));
        solids.push((Solid::Skin(vec![(cam(body_at(elbow)), 7.4 * flat), (cam(body_at(wrist)), 6.0 * flat)]), p.arm));
        // Painted twice: whole and behind the body, then again on top, but only within its own territory. From the
        // front that starts just past the widest line of the flank, so the body's edge stays whole. As the flank
        // turns to us, or the owl turns its back, the line moves forward until the wing lies fully on top.
        let (side, ahead) = ((bm * v3(s, 0., 0.)).z, (bm * v3(0., 0., 1.)).z);
        let shown = smooth(side / 0.42).max(smooth(-ahead * 2.0));
        let (sl, cl) = lerp(1.62, 0.45, shown).sin_cos(); // angle round the body, from the breastbone
        parts.push(Part { z: body.c.z - 12.0, solids: solids.clone(), marks: vec![], rim: Some(p.rim), over: None });
        parts.push(Part { z: body.c.z + 6.0, solids, marks: vec![], rim: Some(p.rim), over: Some(Over { a: v3(s * cl, 0., -sl), a_from: lerp(0.0, -0.5, smooth(-ahead * 2.0)), b: v3(s, 0., 0.), b_from: lerp(0.10, -1.1, smooth(-ahead * 2.2)) }) });
    }

    // --- head ---
    {
        let mut marks = vec![];
        let mut solids = vec![];
        let gape = smooth((x[BEAK] - 0.2) / 0.7); // it parts all at once, not by a hair
        let beak_base = head.c + hm * v3(0., -4.0, 20.0);
        let beak_tip = head.c + hm * v3(0., -12.5 + gape * 4.5, 26.5);
        let beak = vec![(beak_base, 4.0), (beak_tip, 1.0)];
        // Open beak: the lower half drops, and the mouth is only ever seen inside the gap between the halves.
        let at = |y: f32, z: f32| head.c + hm * v3(0., y, z);
        let jaw = vec![(at(-6.5 - gape * 1.0, 19.0), 4.2 + gape * 0.7), (at(-9.0 - gape * 9.0, 21.0), 2.4 + gape * 0.5)];
        let mouth = vec![(at(-6.5 - gape * 1.0, 20.0), 3.0 + gape * 0.5), (at(-8.0 - gape * 7.4, 22.0), 0.9 + gape * 1.3)];
        let tongue = vec![(at(-9.0 - gape * 5.6, 22.5), 0.5 + gape * 1.3)];
        if (-0.25..0.15).contains(&front) { parts.push(Part { z: head.c.z.max(body.c.z) + 11.9, solids: vec![(Solid::Skin(beak.clone()), p.beak)], marks: vec![], rim: None, over: None }); }
        let head_edge = head.outline(0.0);
        for s in [-1.0f32, 1.0] {
            let perk = x[TUFT];
            let base = v3(s * 15.0, 12.5, 1.0);
            let a = 0.62 - perk * 0.35;
            let tip = base + v3(s * a.sin(), a.cos(), -0.10 - perk * 0.05) * (19.0 + perk * 3.0);
            // On the far side only a nub would show over the top of the head; let it sink out of sight instead.
            let (b, t) = (head.c + hm * base, head.c + hm * tip);
            let sticks_out = head_edge.iter().map(|e| (e.0 - t.x).hypot(e.1 - t.y)).fold(f32::MAX, f32::min);
            let k = if (hm * v3(s, 0., 0.)).z < -0.3 { smooth((sticks_out - 5.0) / 6.0) } else { 1.0 };
            if k > 0.02 { solids.push((Solid::Skin(vec![(b, 7.0 * k), (b.lerp(t, k), 1.6)]), p.head)); }
        }
        solids.push((Solid::Egg(head), p.head));
        let eye_dir = |s: f32| v3(s * 0.47, 0.02, 0.88);
        for s in [-1.0f32, 1.0] { if head.faces(eye_dir(s)) > 0.06 { if let Some(d) = head.decal(eye_dir(s), &ellipse(12.8, 13.6)) { marks.push(Mark::Fill(d, p.disc)); } } }
        for (mx, my) in [(-5.5f32, 5.0f32), (5.5, 5.0), (0., 1.0), (-5.5, -5.0), (5.5, -5.0)] { chevron(&head, v3(0., 0.1, -1.), mx, my, 1.1, p.nape, &mut marks); }
        if front > 0.0 { if let Some(d) = head.decal(v3(0., -0.36, 1.), &ellipse(7.0, 6.5)) { marks.push(Mark::Fill(d, p.disc)); } }
        for s in [-1.0f32, 1.0] {
            let e = eye_dir(s);
            if head.faces(e) < 0.17 { continue; }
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
                if clear {
                    let glint: Vec<P2> = disc(pr * 0.31).iter().map(|q| (q.0 + gx - pr * 0.33, q.1 + gy + pr * 0.38)).collect();
                    if head.faces(e) > 0.25 { if let Some(d) = head.decal(e, &glint) { marks.push(Mark::Fill(d, 0xffffff)); } }
                }
            }
            if lid > 0.02 {
                // Upper lid: the part of the eye above a falling line.
                let l = 1.0 - 2.0 * lid; let w = (1.0 - l * l).max(0.0).sqrt();
                let shape: Vec<P2> = disc(1.0).iter().map(|q| if q.1 >= l { *q } else { (q.0.clamp(-w, w), l - (1.0 - (q.0 / w.max(0.01)).powi(2)).max(0.0) * 0.12 * w) })
                    .map(|q| (q.0 * (r + 0.4), q.1 * (r + 0.4))).collect();
                if let Some(d) = head.decal(e, &shape) { marks.push(Mark::Fill(d, p.lid)); }
            }
            if lid > 0.8 && head.faces(e) > 0.3 {
                let arc: Vec<P2> = (0..9).map(|i| { let t = i as f32 / 4.0 - 1.0; (t * 6.6, -4.2 + 3.6 * t * t) }).collect();
                if let Some(d) = head.decal(e, &arc) { marks.push(Mark::Line(d, 2.5, p.lash)); }
            }
        }
        if front >= 0.15 {
            if gape > 0.30 {
                marks.push(Mark::Fill(skin(&jaw, 0.0), p.beak));
                { marks.push(Mark::Fill(skin(&mouth, 0.0), 0x6d2132)); marks.push(Mark::Fill(skin(&tongue, 0.0), 0xd9707c)); }
            }
            marks.push(Mark::Fill(skin(&beak, 0.0), p.beak));
        }
        parts.push(Part { z: head.c.z.max(body.c.z) + 12.0, solids, marks, rim: Some(p.rim), over: None });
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
        let mask = part.over.and_then(|o| body.mask(cv, o));
        if let Some(c) = part.rim { // a drawn edge, so the part reads as lying on top of what is under it
            let mut b = PathBuilder::new(); for (s, _) in &part.solids { Canvas::add(&mut b, &s.outline(RIM)); }
            if let Some(path) = b.finish() { let (pa, t) = (cv.paint(c, 1.0), cv.tf()); cv.px.fill_path(&path, &pa, FillRule::Winding, t, mask.as_ref().map(|m| &m.0)); }
        }
        for (s, c) in &part.solids {
            let o = s.outline(0.0);
            cv.fill_in(&o, *c, mask.as_ref().map(|m| &m.0));
        }
        if let (Some((_, seam)), Some(c)) = (&mask, part.rim) {
            let mut b = PathBuilder::new(); for (s, _) in &part.solids { Canvas::add(&mut b, &s.outline(RIM)); }
            if let Some(path) = b.finish() { let (pa, t) = (cv.paint(c, 1.0), cv.tf()); cv.px.fill_path(&path, &pa, FillRule::Winding, t, Some(seam)); }
        }
        for m in &part.marks {
            match m { Mark::Fill(d, c) => cv.fill(d, *c), Mark::Line(d, w, c) => cv.line(d, *w, *c, 1.0) }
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

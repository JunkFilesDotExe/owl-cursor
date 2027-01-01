//! Draws the skeleton. Parts are 3D ellipsoids and "balls joined by a skin"; both have simple exact
//! outlines when seen from any angle, so the owl can face any way without a single drawn sprite.
mod festive;
use crate::math::*;
use crate::rig::*;
use crate::ink::Ink;
use crate::shapes::{Hide, Shapes, BEAK as BEAK_RULE, FOOT, LAND};
use tiny_skia::Pixmap;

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

/// And while there is something to celebrate: room for the fireworks.
pub const WIDE_REACH: (f32, f32, f32) = (200.0, 270.0, 58.0);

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
    p.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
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
/// A convex outline moved out by `grow` all round. Far cheaper than stretching the skin again.
fn wider(p: &[P2], grow: f32) -> Vec<P2> {
    let n = p.len(); let mut out = Vec::with_capacity(n * 2);
    // Which way the edge after a corner faces. Edges too short to tell are left out.
    let mut edges: Vec<(usize, f32)> = (0..n).filter_map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); let d = (b.0 - a.0, b.1 - a.1); (d.0.hypot(d.1) > 1e-3).then(|| (i, (-d.0).atan2(d.1))) }).collect();
    if edges.is_empty() { return p.to_vec(); } let last = *edges.last().unwrap(); edges.insert(0, last);
    for w in edges.windows(2) {
        let ((_, from), (i, to)) = (w[0], w[1]); let turn = (to - from).rem_euclid(std::f32::consts::TAU); let steps = (turn / 0.35).ceil().clamp(1.0, 18.0);
        for s in 0..=steps as i32 { let a = from + turn * s as f32 / steps; let (s, c) = a.sin_cos(); out.push((p[i].0 + c * grow, p[i].1 + s * grow)); }
    }
    out
}
/// Skin stretched over a few balls (camera-space centre, radius).
fn skin(balls: &[(V3, f32)], grow: f32) -> Vec<P2> {
    static ROUND: std::sync::LazyLock<[P2; 18]> = std::sync::LazyLock::new(|| std::array::from_fn(|i| (i as f32 / 18.0 * std::f32::consts::TAU).sin_cos()));
    let mut p = Vec::with_capacity(balls.len() * 18);
    for (c, r) in balls {
        for &(s, k) in ROUND.iter() {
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
enum Solid { Egg(Ellipsoid), Skin(Vec<(V3, f32)>), /** The outline of a skin over any number of balls, worked out once: see `Solid::hull`. */ Hull(Vec<P2>) }
impl Solid { fn hull(balls: &[(V3, f32)]) -> Solid { Solid::Hull(skin(balls, 0.0)) } }
enum Mark { Fill(Vec<P2>, u32), Line(Vec<P2>, f32, u32) }
struct Part { z: f32, solids: Vec<(Solid, u32)>, marks: Vec<Mark>, rim: Option<u32>, over: Option<Over> }
/// Where a part may be painted over the body.
#[derive(Clone, Copy)]
enum Over {
    /// Something that lies on the body, like a folded wing, covers its own territory of the surface:
    /// `a . point > a_from` and `b . point > b_from`.
    Land { a: V3, a_from: f32, b: V3, b_from: f32 },
    /// A foot covers the body where it is nearer to us. It counts as one flat thing at a single depth, so that the
    /// line where it comes out of the feathers is always smooth.
    Foot { z: f32 },
    /// The beak covers the head where it stands out from it.
    Beak,
}

/// The box round some limbs, in pixels: left, right, top, bottom.
fn extent(solids: &[(Solid, u32)], (ox, oy, k): (f32, f32, f32), (w, h): (usize, usize)) -> (usize, usize, usize, usize) {
    let (mut l, mut r, mut t, mut b) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for (s, _) in solids { if let Solid::Skin(balls) = s { for (c, q) in balls {
        let q = (q + RIM) * k + 2.0; let (x, y) = (ox + c.x * k, oy - c.y * k);
        l = l.min(x - q); r = r.max(x + q); t = t.min(y - q); b = b.max(y + q);
    } } }
    (l.max(0.0) as usize, (r.max(0.0) as usize + 1).min(w), t.max(0.0) as usize, (b.max(0.0) as usize + 1).min(h))
}
impl Over {
    /// The same rule as numbers for the graphics card. `on` is what the part may cover.
    fn hide(&self, (ox, oy, k): (f32, f32, f32), part: &Part, on: &Ellipsoid) -> Hide {
        let r = on.r + v3(RIM + 0.35, RIM + 0.35, RIM + 0.35); let t = on.m.t(); let a = (t * v3(0., 0., 1.)).div(r);
        let (cx, cy) = (ox + on.c.x * k, oy - on.c.y * k); let q = |v: V3, w: f32| [v.x, v.y, v.z, w];
        let mut h = Hide {
            at: q((t * v3(-cx / k, cy / k, 0.)).div(r), 0.0), right: q((t * v3(1.0 / k, 0., 0.)).div(r), 0.0), down: q((t * v3(0., -1.0 / k, 0.)).div(r), 0.0),
            along: q(a, a.dot(a)), toward: q((t * v3(0., 0., 1.)).had(on.r), on.c.z), rule: [LAND, 0.0, k, RIM * k], origin: [ox, oy, 0.0, 0.0], ..Default::default()
        };
        match *self {
            Over::Land { a, a_from, b, b_from } => { h.a = q(a, a_from); h.b = q(b, b_from); }
            Over::Foot { z } => { h.rule[0] = FOOT; h.rule[1] = z; }
            Over::Beak => { h.rule[0] = BEAK_RULE; if let Solid::Skin(s) = &part.solids[0].0 { h.a = q(s[0].0, s[0].1); h.b = q(s[1].0, s[1].1); } }
        }
        h
    }
}
impl Part {
    fn extent(&self, cv: &Pen) -> (usize, usize, usize, usize) { extent(&self.solids, (cv.ox, cv.oy, cv.k), (cv.w, cv.h)) }
    /// How near to us the closest limb of this part is, around a spot on the screen.
    fn depth(&self, p: P2) -> f32 {
        let mut best = (f32::MAX, f32::MIN);
        for (s, _) in &self.solids { if let Solid::Skin(balls) = s { for w in balls.windows(2) {
            let ((a, ra), (b, rb)) = (w[0], w[1]); let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = (((p.0 - a.x) * dx + (p.1 - a.y) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
            let (ox, oy) = (p.0 - a.x - dx * t, p.1 - a.y - dy * t); let off = (ox * ox + oy * oy).sqrt() - lerp(ra, rb, t);
            let q = lerp(ra, rb, t);
            if off < best.0 { best = (off, lerp(a.z, b.z, t) + (q * q - ox * ox - oy * oy).max(0.0).sqrt()); }
        } } }
        best.1
    }
}
/// Working memory, kept from one frame to the next: asking the system for it afresh costs more than the drawing.
#[derive(Default)]
struct Scratch { ink: Ink, room: Room }
#[derive(Default)]
struct Room { relief: Relief, face: Relief, f: Vec<f32>, dist: Vec<f32>, free: Vec<u8>, seam: Vec<u8> }
thread_local! { static SCRATCH: std::cell::RefCell<Scratch> = Default::default(); }

/// For every pixel of the body: which point of its surface is visible there, and how far inside the edge it is.
#[derive(Default)]
struct Relief { x0: usize, y0: usize, w: usize, h: usize, at: Vec<(f32, V3)> }
impl Relief {
    fn of(&mut self, body: &Ellipsoid, cv: &Pen, only: Option<(usize, usize, usize, usize)>) {
        let r = body.r + v3(RIM + 0.35, RIM + 0.35, RIM + 0.35); let t = body.m.t(); let a = (t * v3(0., 0., 1.)).div(r); let aa = a.dot(a);
        let reach = r.x.max(r.y).max(r.z) + 2.0;
        let (cx, cy) = (cv.ox + body.c.x * cv.k, cv.oy - body.c.y * cv.k);
        let span = |c: f32, lim: u32| ((c - reach * cv.k).max(0.0) as usize, ((c + reach * cv.k).max(0.0) as usize + 1).min(lim as usize));
        let ((mut x0, mut x1), (mut y0, mut y1)) = (span(cx, cv.w as u32), span(cy, cv.h as u32));
        if let Some((l, r, t, b)) = only { (x0, x1, y0, y1) = (x0.max(l), x1.min(r), y0.max(t), y1.min(b)); }
        // One extra row and column, so that differences between neighbours can be taken everywhere.
        (self.x0, self.y0, self.w, self.h) = (x0, y0, x1.saturating_sub(x0) + 1, y1.saturating_sub(y0) + 1);
        let (dx, dy) = ((t * v3(1.0 / cv.k, 0., 0.)).div(r), (t * v3(0., -1.0 / cv.k, 0.)).div(r));
        let first = (t * v3((x0 as f32 + 0.5 - cx) / cv.k, (cy - y0 as f32 - 0.5) / cv.k, 0.)).div(r);
        self.at.clear(); self.at.reserve(self.w * self.h);
        for y in 0..self.h { let b0 = first + dy * y as f32; self.at.extend((0..self.w).map(|x| {
            let b = b0 + dx * x as f32;
            let ab = a.dot(b); let near2 = b.dot(b) - ab * ab / aa; // squared distance from the axis we look along: 1 is the edge
            (near2.max(0.0).sqrt() - 1.0, b + a * (-ab / aa + ((1.0 - near2).max(0.0) / aa).sqrt()))
        })); }
    }
    /// Where a part may be painted over this surface. Seen straight on, a folded wing is hidden by the body it hangs
    /// beside; as that side turns towards us it comes round the edge. So for every pixel, look at the point of the
    /// surface that is visible there: the wing covers it only if that point is in the wing's own territory.
    /// Pixels beyond the edge are always free.
    ///
    /// Also gives the seam: a line's width just inside that territory, to draw the edge where the cut falls.
    /// Both are filled in only around the part. False if none of the visible body is behind the part.
    fn mask(&self, cv: &Pen, over: Over, part: &Part, body: &Ellipsoid, f: &mut Vec<f32>, dist: &mut Vec<f32>, free: &mut Vec<u8>, seam: &mut Vec<u8>) -> bool {
        let (cw, ch) = (cv.w, cv.h);
        free.resize(cw * ch, 0); seam.resize(cw * ch, 0);
        let (l, r, t, b) = part.extent(cv);
        let (x0, x1) = (l.max(self.x0), r.min(self.x0 + self.w - 1)); let (y0, y1) = (t.max(self.y0), b.min(self.y0 + self.h - 1));
        if x0 >= x1 || y0 >= y1 { return false; }
        let n = x1 - x0 + 1; let row = |y: usize| { let i = (y - self.y0) * self.w + x0 - self.x0; &self.at[i..i + n] };
        f.clear(); let mut any = false;
        let toward = (body.m.t() * v3(0., 0., 1.)).had(body.r);
        for y in y0..y1 + 1 {
            match over {
                // The two limits meet in a round corner.
                Over::Land { a, a_from, b, b_from } => f.extend(row(y).iter().map(|(_, d)| {
                    let (p, q) = (d.dot(a) - a_from, d.dot(b) - b_from); let h = (0.7 - (p - q).abs()).max(0.0); p.min(q) - h * h * 0.357
                })),
                Over::Foot { z } => f.extend(row(y).iter().map(|(_, d)| z - (body.c.z + toward.dot(*d)))),
                Over::Beak => { let v = (cv.oy - y as f32 - 0.5) / cv.k; f.extend(row(y).iter().enumerate().map(|(i, (_, d))| {
                    part.depth((((x0 + i) as f32 + 0.5 - cv.ox) / cv.k, v)) + 3.0 - (body.c.z + toward.dot(*d))
                })); }
            }
            any |= f[f.len() - n..].iter().zip(row(y)).any(|(f, (edge, _))| *f > 0.0 && *edge < 0.0);
        }
        if !any { return false; }
        for y in t..b { free[y * cw + l..y * cw + r].fill(255); seam[y * cw + l..y * cw + r].fill(0); }
        // Find where the cut crosses from one pixel to the next, and give the pixels around it their distance to it.
        let wide = RIM * cv.k; let far = wide + 1.5; let reach = far.ceil() as usize; let (bw, bh) = (x1 - x0, y1 - y0);
        dist.clear(); dist.resize(bw * bh, far);
        let foot = matches!(over, Over::Foot { .. }); // its depth goes on past the body's edge, so the cut may too
        let inside = |x: usize, y: usize| foot || self.at[(y0 + y - self.y0) * self.w + x0 - self.x0 + x].0 < 0.0;
        for y in 0..bh { for x in 0..bw {
            let v = f[y * n + x];
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                let o = f[ny * n + nx]; if (v > 0.0) == (o > 0.0) || !inside(x, y) || !inside(nx, ny) { continue; }
                let t = v / (v - o); let (px, py) = (x as f32 + if nx > x { t } else { 0.0 }, y as f32 + if ny > y { t } else { 0.0 });
                for qy in y.saturating_sub(reach)..(y + reach + 2).min(bh) { for qx in x.saturating_sub(reach)..(x + reach + 2).min(bw) {
                    let (dx, dy) = (qx as f32 - px, qy as f32 - py); let d = &mut dist[qy * bw + qx];
                    if dx * dx + dy * dy < *d * *d { *d = (dx * dx + dy * dy).sqrt(); }
                } }
            }
        } }
        let px = |v: f32, vx: f32, vy: f32| v / ((vx - v) * (vx - v) + (vy - v) * (vy - v)).sqrt().max(0.002);
        for y in 0..bh {
            let (at, below) = (row(y0 + y), row(y0 + y + 1)); let i = (y0 + y) * cw;
            let (free, seam) = (&mut free[i + x0..i + x1], &mut seam[i + x0..i + x1]);
            for x in 0..bw {
                // How far a value is from zero, in pixels: divide it by how fast it changes from pixel to pixel.
                let e = at[x].0; let outside = if e < -0.2 { 0.0 } else { (px(e, at[x + 1].0, below[x].0) + 0.5).clamp(0.0, 1.0) };
                let d = dist[y * bw + x]; let ok = (if f[y * n + x] > 0.0 { d + 0.5 } else { 0.5 - d }).clamp(0.0, 1.0);
                free[x] = (if foot { ok } else { outside.max(ok) } * 255.0) as u8;
                seam[x] = (ok * (wide + 0.5 - d).clamp(0.0, 1.0) * (1.0 - outside) * 255.0) as u8;
            }
        }
        true
    }
}
/// Width of the drawn edge round a part, in owl units.
const RIM: f32 = 1.25;

/// Things that float around the owl. Position is in owl units, y up, from the feet.
#[derive(Clone, Copy)]
pub enum Bit { Zed, Feather, Heart, Pellet, Rocket, Spark(u32), Confetti(u32), Flake, Clump }
#[derive(Clone, Copy)]
pub struct Particle { pub kind: Bit, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub rot: f32, pub age: f32, pub life: f32 }
impl Particle {
    /// How low this piece of confetti falls, round the owl's feet. It depends on nothing that changes while it falls.
    pub(crate) fn floor(&self) -> f32 { (self.life * 977.0).fract() * 17.0 - 11.0 }
}

pub struct Canvas<'a> { pub px: &'a mut Pixmap, pub ox: f32, pub oy: f32, pub k: f32, pub alpha: f32 }
impl Canvas<'_> {
    fn pen<'b>(&'b mut self, ink: &'b mut Ink) -> Pen<'b> {
        let (w, h) = (self.px.width() as usize, self.px.height() as usize); ink.fit(w, h);
        Pen { w, h, ox: self.ox, oy: self.oy, k: self.k, alpha: self.alpha, to: To::Pixels(self.px, ink) }
    }
    /// The small spot that marks the exact click point when the system arrow is hidden.
    pub fn marker(&mut self, x: f32, y: f32, px: f32) { SCRATCH.with(|s| self.pen(&mut s.borrow_mut().ink).marker(x, y, px)); }
    /// A small wooden sign, `w` by `h`, with a stick towards the edge of the screen it belongs to. The origin is the
    /// middle of its upper side.
    pub fn sign(&mut self, w: f32, h: f32, stick: (f32, f32), lit: bool) { SCRATCH.with(|s| self.pen(&mut s.borrow_mut().ink).sign(w, h, stick, lit)); }
    /// The string of lights as a ball; `beat` says which bulbs are lit.
    pub fn lights(&mut self, r: f32, rot: f32, beat: u32) { SCRATCH.with(|s| festive::ball_of_lights(&mut self.pen(&mut s.borrow_mut().ink), r, rot, beat)); }
    /// A feather that came off it, lying around the origin.
    pub fn feather(&mut self, rot: f32, theme: Theme) { SCRATCH.with(|s| self.pen(&mut s.borrow_mut().ink).feather((0.0, 0.0), rot, 1.0, &theme.paints())); }
    /// Where it stood with mud on its feet: two toes forward and two back. `rot`: which way it went, 0 being up.
    pub fn footprint(&mut self, rot: f32) { SCRATCH.with(|s| self.pen(&mut s.borrow_mut().ink).footprint(rot)); }
    /// A piece of yarn along these points.
    pub fn thread(&mut self, pts: &[(f32, f32)], lights: bool) { SCRATCH.with(|s| { let mut s = s.borrow_mut(); let mut p = self.pen(&mut s.ink); p.line(pts, 4.6, 0xffffff); p.line(pts, 2.5, if lights { 0x2f7d4f } else { 0xf4b62c }); }); }
    pub fn yarn(&mut self, r: f32, rot: f32) { SCRATCH.with(|s| self.pen(&mut s.borrow_mut().ink).yarn(r, rot)); }
}

/// What the drawing below draws with. The shapes either become pixels here and now, or go on a list for the
/// graphics card.
struct Pen<'a> { w: usize, h: usize, ox: f32, oy: f32, k: f32, alpha: f32, to: To<'a> }
enum To<'a> { Pixels(&'a mut Pixmap, &'a mut Ink), List(&'a mut Shapes) }
/// Where a shape may show: everywhere, or as the masks say (for pixels), which are also `hides[n]` on the list.
enum May<'m> { Everywhere, Inside(&'m [u8], usize), Seam(&'m [u8], usize) }
impl Pen<'_> {
    fn at(&self, p: P2) -> P2 { (self.ox + p.0 * self.k, self.oy - p.1 * self.k) }
    fn add(&mut self, pts: &[P2]) {
        let mut buf = [(0.0f32, 0.0f32); 96]; let n = pts.len().min(96);
        for (b, p) in buf.iter_mut().zip(pts) { *b = self.at(*p); }
        match &mut self.to { To::Pixels(_, ink) => ink.shape(&buf[..n]), To::List(l) => l.outline(&buf[..n]) }
    }
    fn balls(&mut self, b: &[(V3, f32)], grow: f32) {
        if let To::Pixels(..) = self.to { let pts = skin(b, grow); self.add(&pts); return; }
        let mut buf = [((0.0, 0.0), 0.0); 3];
        for (o, (c, r)) in buf.iter_mut().zip(b) { *o = (self.at((c.x, c.y)), (r + grow) * self.k); }
        if let To::List(l) = &mut self.to { l.balls(&buf[..b.len().min(3)]); }
    }
    fn solid(&mut self, s: &Solid, grow: f32) { match s { Solid::Egg(e) => self.add(&e.outline(grow)), Solid::Skin(b) => self.balls(b, grow), Solid::Hull(p) => if grow == 0.0 { self.add(p) } else { self.add(&wider(p, grow)) } } }
    fn paint(&mut self, rgb: u32, alpha: f32, may: &May) {
        let alpha = alpha * self.alpha;
        match &mut self.to {
            To::Pixels(px, ink) => ink.paint(px, rgb, alpha, match may { May::Everywhere => None, May::Inside(m, _) | May::Seam(m, _) => Some(m) }),
            To::List(l) => l.paint(rgb, alpha, match may { May::Everywhere => None, May::Inside(_, n) => Some((*n, false)), May::Seam(_, n) => Some((*n, true)) }),
        }
    }
    fn fill(&mut self, pts: &[P2], rgb: u32) { self.add(pts); self.paint(rgb, 1.0, &May::Everywhere); }
    fn line(&mut self, pts: &[P2], w: f32, rgb: u32) {
        // A thick line is a row of capsules.
        for s in pts.windows(2) { self.balls(&[(v3(s[0].0, s[0].1, 0.), w * 0.5), (v3(s[1].0, s[1].1, 0.), w * 0.5)], 0.0); }
        self.paint(rgb, 1.0, &May::Everywhere);
    }
    fn dot(&mut self, c: P2, r: f32, rgb: u32) {
        let pts: Vec<P2> = disc(r).iter().map(|p| (p.0 + c.0, p.1 + c.1)).collect();
        self.fill(&pts, rgb);
    }
    fn marker(&mut self, x: f32, y: f32, px: f32) { let k = px / self.k; self.dot((x, y), 4.2 * k, 0xffffff); self.dot((x, y), 2.7 * k, 0xe8590c); }
    fn sign(&mut self, w: f32, h: f32, stick: (f32, f32), lit: bool) {
        let board = |g: f32| -> Vec<P2> { let r = 6.0; (0..32).map(|i| { let (s, c) = (i as f32 * std::f32::consts::TAU / 32.0).sin_cos(); ((w * 0.5 - r) * if (8..24).contains(&i) { -1.0 } else { 1.0 } + (r + g) * c, -h * 0.5 + (h * 0.5 - r) * if i < 16 { 1.0 } else { -1.0 } + (r + g) * s) }).collect() };
        let mid = (0.0, -h * 0.5); let end = (mid.0 + stick.0, mid.1 + stick.1); let post = |p: &mut Self, r: f32| p.balls(&[(v3(mid.0, mid.1, 0.0), r), (v3(end.0, end.1, 0.0), r)], 0.0);
        let (rim, wood) = (0x5b3a1e, if lit { 0xe8590c } else { 0xf6dfae });
        for (g, rgb, a, drop) in [(4.4, 0x000000, 0.16, 1.2), (3.2, 0xffffff, 1.0, 0.0)] { self.oy += drop * self.k; self.add(&board(g)); post(self, 2.4 + g); self.oy -= drop * self.k; self.paint(rgb, a, &May::Everywhere); }
        post(self, 2.4 + RIM); self.paint(rim, 1.0, &May::Everywhere); post(self, 2.4); self.paint(0xb07a45, 1.0, &May::Everywhere);
        self.fill(&board(RIM), rim); self.fill(&board(0.0), wood);
        // Two nails.
        for s in [-1.0, 1.0] { self.dot((s * (w * 0.5 - 5.0), -5.0), 1.1, if lit { 0xffd9c2 } else { 0xb98d55 }); }
    }
    fn feather(&mut self, (x, y): P2, rot: f32, g: f32, p: &Paints) {
        let (s, c) = rot.sin_cos(); let tr = |q: P2| (x + (q.0 * c - q.1 * s) * g, y + (q.0 * s + q.1 * c) * g);
        let vane: Vec<P2> = (0..24).map(|i| { let a = i as f32 / 24.0 * std::f32::consts::TAU; let t = a.cos(); tr((t * 9.0, a.sin() * (3.4 - 1.4 * t) + 1.6 * t * t)) }).collect();
        let quill = [tr((-12.5, 2.6)), tr((5.0, 0.6))]; self.line(&quill, 5.0 * g, p.outline);
        let mut ring = vane.clone(); ring.push(vane[0]); ring.push(vane[1]);
        self.line(&ring, 4.6 * g, p.outline); self.fill(&vane, p.wing2); self.line(&quill, 1.1 * g, p.marks);
    }
    fn footprint(&mut self, rot: f32) {
        let (s, c) = rot.sin_cos(); let tr = |x: f32, y: f32| (x * c + y * s, y * c - x * s);
        for (x, y) in [(-4.6, 6.2), (1.6, 7.8), (5.4, -3.4), (-3.4, -5.6)] { self.line(&[tr(0.0, 0.0), tr(x, y)], 3.3, 0x6b4a2f); self.dot(tr(x, y), 2.1, 0x6b4a2f); }
        self.dot((0.0, 0.0), 3.1, 0x5a3d26); self.dot(tr(7.6, 5.4), 1.0, 0x6b4a2f);
    }
    fn yarn(&mut self, r: f32, rot: f32) {
        self.dot((0., 0.), r + 2.2, 0xffffff); self.dot((0., 0.), r, 0xf4b62c);
        let (s, c) = rot.sin_cos();
        for (o, b) in [(-0.55f32, 0.35f32), (-0.1, 0.45), (0.4, 0.4)] {
            let pts: Vec<P2> = (0..9).map(|i| {
                let t = i as f32 / 4.0 - 1.0; let lim = (1.0 - o * o).sqrt() * 0.86;
                let (x, y) = (t * lim * r, (o + b * (1.0 - t * t) * 0.5) * r); (x * c - y * s, x * s + y * c)
            }).collect();
            self.line(&pts, r * 0.11, 0xc98512);
        }
    }
}
/// The same owl, as shapes for a picture of `w` by `h` pixels. `marker` is where the click point goes, and its size.
pub fn list_owl(l: &mut Shapes, (w, h): (u32, u32), (ox, oy, k): (f32, f32, f32), x: &[f32; N], theme: Theme, bits: &[Particle], marker: Option<(f32, f32, f32)>) {
    l.clear();
    let mut pen = Pen { w: w as usize, h: h as usize, ox, oy, k, alpha: 1.0, to: To::List(l) };
    SCRATCH.with(|s| draw(&mut s.borrow_mut().room, &mut pen, x, theme, bits));
    if let Some((x, y, px)) = marker { pen.marker(x, y, px); }
}

/// Everything that decides what a frame looks like.
#[derive(Clone, PartialEq)]
pub struct Look { pub pose: [f32; N], pub at: (f32, f32), pub k: f32, pub theme: Theme, pub marker: Option<(f32, f32, f32)>, pub bits: bool }
impl Look {
    /// Would nobody be able to tell the two frames apart? Nothing may have moved by more than about a twentieth of a pixel.
    pub fn same(&self, o: &Look) -> bool {
        if self.theme != o.theme || self.bits || o.bits || self.marker.is_some() != o.marker.is_some() { return false; }
        let mut moved = (self.at.0 - o.at.0).abs().max((self.at.1 - o.at.1).abs()) + (self.k - o.k).abs() * 150.0;
        if let (Some(a), Some(b)) = (self.marker, o.marker) { moved += ((a.0 - b.0).abs() + (a.1 - b.1).abs()) * self.k + (a.2 - b.2).abs() * 5.0; }
        for i in 0..N { moved += (self.pose[i] - o.pose[i]).abs() * SWAY[i] * self.k; }
        moved < 0.05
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
    let seen = smooth((on.faces(on.near(spot, (x, y))) - 0.15) / 0.32); if seen < 0.2 { return; } // shrink away before the edge
    let k = k * seen;
    if let Some(d) = on.decal(spot, &[(x - 2.4 * k, y + 1.3 * k), (x, y - 1.5 * k), (x + 2.4 * k, y + 1.3 * k)]) { marks.push(Mark::Line(d, 2.0 * seen, rgb)); }
}

/// The owl as an icon. Small ones show only the head, so that the eyes stay readable.
pub fn icon(theme: Theme, s: u32) -> Option<Pixmap> {
    let big = s * 4; let mut px = Pixmap::new(big, big)?; let mut pose = REST; pose[LID] = 0.0;
    let (k, drop) = if s <= 32 { (big as f32 / 74.0, 26.0) } else { (big as f32 / 112.0, -8.0) };
    draw_owl(&mut Canvas { px: &mut px, ox: big as f32 * 0.5, oy: big as f32 + drop * k, k, alpha: 1.0 }, &pose, theme, &[]);
    let mut small = Pixmap::new(s, s)?;
    for (i, d) in small.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % s * 4, i as u32 / s * 4);
        for (c, v) in d.iter_mut().enumerate() { *v = ((0..16).map(|j| px.data()[(((y + j / 4) * big + x + j % 4) * 4) as usize + c] as u32).sum::<u32>() / 16) as u8; }
    }
    Some(small)
}
pub fn draw_owl(cv: &mut Canvas, x: &[f32; N], theme: Theme, bits: &[Particle]) {
    SCRATCH.with(|s| { let Scratch { ink, room } = &mut *s.borrow_mut(); draw(room, &mut cv.pen(ink), x, theme, bits) });
}
fn draw(room: &mut Room, cv: &mut Pen, x: &[f32; N], theme: Theme, bits: &[Particle]) {
    let Room { relief, face, f, dist, free, seam } = room; let listing = matches!(cv.to, To::List(_));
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
        // Rooted low on the back: hidden from the front, wholly on top once we see the owl from behind or below.
        let (under, from) = (v3(0., -0.25, -1.0).unit(), lerp(0.45, -1.1, smooth((bm * v3(0., -0.6, -0.8)).z * 2.4)));
        parts.push(Part { z: body.c.z - 14.0, solids: solids.clone(), marks: vec![], rim: Some(p.rim), over: None });
        parts.push(Part { z: body.c.z + 5.0, solids, marks: vec![], rim: Some(p.rim), over: Some(Over::Land { a: under, a_from: from, b: under, b_from: from }) });
    }

    // --- legs ---
    for (s, ix) in [(-1.0f32, LFX), (1.0, RFX)] {
        if rolling { break; } // tucked in
        let foot = v3(x[ix], x[ix + 1], x[ix + 2]);
        let grip = x[GRIP];
        let hipj = body_at(v3(s * 9.5, 15.0, 2.0));
        let ankle_l = foot + v3(0., 5.0, -1.5);
        let ankle = world(ankle_l);
        // The body hides the thigh and whatever else is under or behind it, and the shin comes out of the thigh.
        let hang = (hipj - ankle).dot(hipj - ankle).sqrt(); let t = smooth((hang - 12.0) / 6.0); // it only fills out as the leg hangs down
        parts.push(Part { z: body.c.z - 7.0, solids: vec![(Solid::Skin(vec![(cam(hipj), lerp(3.5, 6.6, t)), (cam(ankle.lerp(hipj, 0.52)), lerp(2.5, 4.2, t))]), p.body)], marks: vec![], rim: Some(p.rim), over: None });
        let mut solids = vec![(Solid::Skin(vec![(cam(ankle.lerp(hipj, 0.22)), 2.7), (cam(ankle), 2.9)]), p.feet)];
        for a in [-0.62f32, 0.62, 0.0] {
            let (sa, ca) = a.sin_cos();
            let mid = ankle_l + v3(sa * 5.0, -2.6 - grip * 1.0, ca * 5.0);
            let tip = ankle_l + v3(sa * lerp(9.0, 5.5, grip), lerp(-4.0, -8.5, grip), ca * lerp(10.5, 5.0, grip));
            solids.push((Solid::Skin(vec![(cam(ankle), 2.7), (cam(world(mid)), 2.9)]), p.feet));
            solids.push((Solid::Skin(vec![(cam(world(mid)), 2.9), (cam(world(tip)), 2.1)]), p.feet));
        }
        let near = (ry * v3(s * 9.0, 0.0, foot.z.clamp(-10.0, 10.0))).z;
        parts.push(Part { z: body.c.z - 8.0 + near * 0.01, solids: solids.clone(), marks: vec![], rim: Some(p.toes), over: None });
        // A foot lifted in front of the belly is painted over it, without its shin, which is behind it. On the ground
        // the feathers hang over it; as it reaches forward the line where they end draws back, until all of it shows.
        solids.remove(0);
        let z = cam(world(ankle_l + v3(0., -2.0, 4.0))).z - lerp(6.0, -14.0, smooth((foot.z - 5.0) / 8.0));
        parts.push(Part { z: body.c.z + 1.0 + near * 0.01, solids, marks: vec![], rim: Some(p.toes), over: Some(Over::Foot { z }) });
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
        if s * x[BOARD] > 0.05 { let hand = wrist + e1 * (9.0 * o); festive::board(x, s, cam(body_at(hand)), hc.z.max(body.c.z) + 14.0, &mut parts); }
        festive::snow_on_wing(x, [sh, elbow].map(|q| cam(body_at(q + v3(-s * 1.5, 5.6, 0.0)))), (bm * v3(s, 0., 0.)).z, body.c.z + 6.5, &mut parts);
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
        // Seen from behind, the wing on the far side stays behind the body until it has nearly come level.
        let back = smooth(-ahead * 2.0) * smooth((side + 0.87) / 0.45);
        let shown = smooth(side / 0.42).max(back);
        let (sl, cl) = lerp(1.62, 0.45, shown).sin_cos(); // angle round the body, from the breastbone
        parts.push(Part { z: body.c.z - 12.0, solids: solids.clone(), marks: vec![], rim: Some(p.rim), over: None });
        // The wing on the far side goes under the tail, the near one over it.
        parts.push(Part { z: body.c.z + if side < -0.05 { 4.0 } else { 6.0 }, solids, marks: vec![], rim: Some(p.rim), over: Some(Over::Land { a: v3(s * cl, 0., -sl), a_from: lerp(0.0, -0.5, back), b: v3(s, 0., 0.), b_from: lerp(0.10, -1.1, back) }) });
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
        // Like the wings, the beak is painted twice: behind the head, and on top of it where it stands out from the face.
        let beak = |z, over| Part { z, solids: vec![(Solid::Skin(beak.clone()), p.beak)], marks: vec![], rim: None, over };
        parts.push(beak(head.c.z.max(body.c.z) + 11.9, None)); parts.push(beak(head.c.z.max(body.c.z) + 12.1, Some(Over::Beak)));
        let head_edge = head.outline(0.0); let mut near_tuft = None;
        for s in [-1.0f32, 1.0] {
            let perk = x[TUFT];
            let base = v3(s * 15.0, 12.5, 1.0);
            let a = 0.62 - perk * 0.35;
            let tip = base + v3(s * a.sin(), a.cos(), -0.10 - perk * 0.05) * (19.0 + perk * 3.0);
            // On the far side only a nub would show over the top of the head; let it sink out of sight instead.
            let (b, t) = (head.c + hm * base, head.c + hm * tip);
            let sticks_out = head_edge.iter().map(|e| (e.0 - t.x).hypot(e.1 - t.y)).fold(f32::MAX, f32::min);
            let k = if (hm * v3(s, 0., 0.)).z < -0.3 { smooth((sticks_out - 5.0) / 6.0) } else { 1.0 };
            if k > 0.02 { let tuft = [(b, 7.0 * k), (b.lerp(t, k), 1.6)]; solids.push((Solid::Skin(tuft.to_vec()), p.head)); if (hm * v3(s, 0., 0.)).z > 0.0 { near_tuft = Some((s, tuft)); } }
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
        if front >= 0.15 && gape > 0.30 {
            marks.push(Mark::Fill(skin(&jaw, 0.0), p.beak));
            marks.push(Mark::Fill(skin(&mouth, 0.0), 0x6d2132)); marks.push(Mark::Fill(skin(&tongue, 0.0), 0xd9707c));
        }
        let z = head.c.z.max(body.c.z) + 12.0;
        parts.push(Part { z, solids, marks, rim: Some(p.rim), over: None });
        festive::snow_on_head(x, &head, z, &mut parts);
        if x[TANGLE] > 0.02 { festive::tangle(x, &body, &head, z, &mut parts); }
        festive::hat(x, &head, z, near_tuft, &p, &mut parts);
        if x[HORN] > 0.05 { festive::horn(x, beak_tip, hm, z, &mut parts); }
    }

    // --- a letter in the beak ---
    if x[MAIL] > 0.05 {
        let k = x[MAIL]; let at = |a: f32, b: f32| head.c + hm * v3(a * k, -13.5 + (b - 5.0) * k, 28.0);
        let (l, r, t, b) = (-9.0, 9.0, 4.5, -7.0); let c = [at(l, t), at(r, t), at(r, b), at(l, b)]; let flat = |p: V3| (p.x, p.y);
        // In front of everything, or behind it all when the owl looks away.
        let z = if at(0.0, 0.0).z > head.c.z { head.c.z.max(body.c.z) + 13.0 } else { head.c.z.min(body.c.z) - 30.0 };
        let paper = 0xfff4d9; let ball = |p: V3| (p, 1.0 * k); let mut marks = vec![Mark::Line(vec![flat(at(l, t)), flat(at(0.0, -2.2)), flat(at(r, t))], 1.5 * k, 0xc9a262)];
        if front.abs() > 0.3 { marks.push(Mark::Fill(disc(2.5 * k).iter().map(|q| { let m = at(0.0, -1.8); (q.0 * front.abs() + m.x, q.1 + m.y) }).collect(), 0xe8590c)); }
        parts.push(Part { z, solids: vec![(Solid::Skin(vec![ball(c[0]), ball(c[1]), ball(c[2])]), paper), (Solid::Skin(vec![ball(c[0]), ball(c[2]), ball(c[3])]), paper)], marks, rim: Some(0x8a6a3a), over: None });
    }

    parts.sort_by(|a, b| a.z.total_cmp(&b.z));

    // --- paint: soft shadow, sticker edge, then the parts back to front ---
    let edge = (2.9 / x[SIZE].max(0.5)).min(3.8);
    for (grow, rgb, a, drop) in [(edge + 1.3, 0x000000, 0.16, 1.2), (edge, p.outline, 1.0, 0.0)] {
        // Parts that are painted twice only need outlining once.
        cv.oy += drop * cv.k;
        for part in parts.iter().filter(|p| p.over.is_none()) { for (s, _) in &part.solids { cv.solid(s, grow); } }
        cv.oy -= drop * cv.k;
        cv.paint(rgb, a, &May::Everywhere);
        // The fireworks are behind the owl, though not behind its shadow, which has to come first.
        if a < 1.0 { for b in bits.iter().filter(|b| matches!(b.kind, Bit::Rocket | Bit::Spark(_))) { festive::bit(cv, b, p.outline); } }
    }
    if !listing { relief.of(&body, cv, None); }
    for part in &parts {
        let (mut inside, mut edge) = (May::Everywhere, May::Everywhere);
        if let Some(o) = part.over {
            let what = if let Over::Beak = o { &head } else { &body };
            if let To::List(l) = &mut cv.to {
                let hide = o.hide((cv.ox, cv.oy, cv.k), part, what); let (l0, r0, t0, b0) = extent(&part.solids, (cv.ox, cv.oy, cv.k), (cv.w, cv.h));
                // Is any of the visible body behind the part at all? A coarse look is enough.
                let step = (cv.k * 1.5).max(2.0) as usize; if !hide.any_shown((l0, r0), (t0, b0), step) { continue; }
                l.hides.push(hide); let n = l.hides.len() - 1; (inside, edge) = (May::Inside(&[], n), May::Seam(&[], n));
            } else {
                let at = if let Over::Beak = o { face.of(&head, cv, Some(part.extent(cv))); &*face } else { &*relief };
                if !at.mask(cv, o, part, what, f, dist, free, seam) { continue; }
                (inside, edge) = (May::Inside(free, 0), May::Seam(seam, 0));
            }
        }
        if let Some(c) = part.rim { // a drawn edge, so the part reads as lying on top of what is under it
            for (s, _) in &part.solids { cv.solid(s, RIM); }
            cv.paint(c, 1.0, &inside);
        }
        for (s, c) in &part.solids { cv.solid(s, 0.0); cv.paint(*c, 1.0, &inside); }
        if let (Some(_), Some(c)) = (part.over, part.rim) {
            for (s, _) in &part.solids { cv.solid(s, RIM); }
            cv.paint(c, 1.0, &edge);
        }
        for m in &part.marks { match m { Mark::Fill(d, c) => cv.fill(d, *c), Mark::Line(d, w, c) => cv.line(d, *w, *c) } }
    }

    for b in bits.iter().filter(|b| !matches!(b.kind, Bit::Rocket | Bit::Spark(_))) {
        // Pop in, and shrink away at the end (fading would show the outline through the fill).
        let g = smooth(b.age * 7.0) * smooth((b.life - b.age) * 4.0);
        if festive::bit(cv, b, p.outline) || g < 0.05 { continue; }
        let (s, c) = b.rot.sin_cos();
        let tr = |q: P2, k: f32| (b.x + (q.0 * c - q.1 * s) * k, b.y + (q.0 * s + q.1 * c) * k);
        match b.kind {
            Bit::Rocket | Bit::Spark(_) | Bit::Confetti(_) | Bit::Flake | Bit::Clump => {}
            Bit::Zed => {
                let k = (0.7 + 0.6 * b.age / b.life) * g;
                let z: Vec<P2> = [(-5., 5.), (5., 5.), (-5., -5.), (5., -5.)].iter().map(|q| tr(*q, k)).collect();
                cv.line(&z, 6.6 * k, p.outline);
                cv.line(&z, 2.9 * k, if theme == Theme::Snowy { 0xffffff } else { p.arm });
            }
            Bit::Heart => {
                let h: Vec<P2> = (0..32).map(|i| { let a = i as f32 / 32.0 * std::f32::consts::TAU; let (s, c) = a.sin_cos();
                    tr((s * s * s * 6.4, (13.0 * c - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) * 0.4), g) }).collect();
                let mut ring = h.clone(); ring.push(h[0]); ring.push(h[1]);
                cv.line(&ring, 4.4 * g, p.outline); cv.fill(&h, 0xe8506e);
            }
            Bit::Pellet => {
                let blob = |r: f32| -> Vec<P2> { ellipse(6.0 + r, 4.0 + r).iter().map(|q| tr(*q, g)).collect() };
                cv.fill(&blob(2.4), p.outline); cv.fill(&blob(0.0), 0x6e6258);
                cv.line(&[tr((-3.0, 0.6), g), tr((0.4, 1.6), g)], 1.5 * g, 0xe9e2d6); cv.line(&[tr((0.8, -1.4), g), tr((3.4, -0.4), g)], 1.5 * g, 0xe9e2d6);
            }
            Bit::Feather => cv.feather((b.x, b.y), b.rot, g, &p),
        }
    }
}

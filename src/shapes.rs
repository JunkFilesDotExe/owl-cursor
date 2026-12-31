//! The owl as a list of simple shapes, for a graphics card to fill. It holds no code for any particular system:
//! `owl.hlsl` is the Direct3D side of it, and another system would only need its own version of that.
use crate::math::*;

/// Either up to three balls with a skin pulled over them, or a triangle: a slice of a cake whose far side is the edge.
/// Everything is in pixels. `color` is 0xAABBGGRR; `kind` is TRIANGLE, plus where the shape may show.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape { pub p: [(f32, f32); 3], pub r: [f32; 3], pub color: u32, pub kind: u32, pub spare: u32 }
pub const TRIANGLE: u32 = 1;
const SEAM: u32 = 2;
const PIECE: u32 = 4; // a triangle that keeps its size; `r` says which sides are edges
const HIDE: u32 = 8; // from this bit on: which `Hide` applies, counted from one

/// Where a part may cover the round thing it belongs to. The same sums as `Relief::mask`, done per pixel by the card.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hide {
    /// Surface point under pixel (0, 0), and how it moves per pixel to the right and down, before `along` is applied.
    pub at: [f32; 4], pub right: [f32; 4], pub down: [f32; 4],
    /// The way we look, in the round thing's own terms; the last number is its length squared.
    pub along: [f32; 4],
    /// Nearness of a surface point: the last number is that of the middle.
    pub toward: [f32; 4],
    pub a: [f32; 4], pub b: [f32; 4],
    /// Which rule, a depth, pixels per owl unit, and the width of the drawn edge in pixels.
    pub rule: [f32; 4],
    /// Where the owl's origin is, in pixels.
    pub origin: [f32; 4],
}
pub const LAND: f32 = 0.0; pub const FOOT: f32 = 1.0; pub const BEAK: f32 = 2.0;
impl Hide {
    /// How far a pixel is inside the edge (below zero), and by how much the part is allowed to cover it (above zero).
    pub fn at_pixel(&self, x: f32, y: f32) -> (f32, f32) {
        let v = |q: &[f32; 4]| v3(q[0], q[1], q[2]);
        let (a, aa) = (v(&self.along), self.along[3]); let b = v(&self.at) + v(&self.right) * x + v(&self.down) * y;
        let ab = a.dot(b); let near2 = b.dot(b) - ab * ab / aa;
        let d = b + a * (-ab / aa + ((1.0 - near2).max(0.0) / aa).sqrt());
        let depth = self.toward[3] + v(&self.toward).dot(d);
        let f = if self.rule[0] == LAND {
            let (p, q) = (d.dot(v(&self.a)) - self.a[3], d.dot(v(&self.b)) - self.b[3]); let h = (0.7 - (p - q).abs()).max(0.0); p.min(q) - h * h * 0.357
        } else if self.rule[0] == FOOT { self.rule[1] - depth }
        else {
            let (x, y) = ((x - self.origin[0]) / self.rule[2], (self.origin[1] - y) / self.rule[2]);
            let (dx, dy) = (self.b[0] - self.a[0], self.b[1] - self.a[1]);
            let t = (((x - self.a[0]) * dx + (y - self.a[1]) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
            let (ox, oy) = (x - self.a[0] - dx * t, y - self.a[1] - dy * t); let q = lerp(self.a[3], self.b[3], t);
            lerp(self.a[2], self.b[2], t) + (q * q - ox * ox - oy * oy).max(0.0).sqrt() + 3.0 - depth
        };
        (near2.max(0.0).sqrt() - 1.0, f)
    }
    /// Does the part cover any of the round thing in this box? Looks at every `step`th pixel. The rules are those of
    /// `at_pixel`, worked out for eight pixels at once, because this is most of the work of listing an owl.
    pub fn any_shown(&self, (l, r): (usize, usize), (t, b): (usize, usize), step: usize) -> bool {
        if self.rule[0] == BEAK { return (t..b).step_by(step).any(|y| (l..r).step_by(step).any(|x| { let (e, f) = self.at_pixel(x as f32 + 0.5, y as f32 + 0.5); f > 0.0 && e < 0.0 })); }
        const EIGHT: usize = 8; type Row = [f32; EIGHT];
        let foot = self.rule[0] == FOOT; let (v, aa) = (self.along, self.along[3]);
        // A foot is one test, and a wing is two that are blended where they meet: in both cases a distance along a direction.
        let (p, q) = if foot { let w = self.toward; ([-w[0], -w[1], -w[2], w[3] - self.rule[1]], [0.0, 0.0, 0.0, -1.0e6]) } else { (self.a, self.b) };
        let on = |d: [f32; 4]| d[0] * v[0] + d[1] * v[1] + d[2] * v[2]; let (vp, vq) = (on(p), on(q));
        for y in (t..b).step_by(step) {
            let from: [f32; 3] = std::array::from_fn(|i| self.at[i] + self.down[i] * (y as f32 + 0.5));
            for first in (l..r).step_by(step * EIGHT) {
                let mut hit = false; let end = r as f32;
                let x: Row = std::array::from_fn(|i| (first + i * step) as f32 + 0.5);
                let c: [Row; 3] = std::array::from_fn(|n| std::array::from_fn(|i| from[n] + self.right[n] * x[i]));
                for i in 0..EIGHT {
                    let (bx, by, bz) = (c[0][i], c[1][i], c[2][i]); let ab = bx * v[0] + by * v[1] + bz * v[2];
                    let near2 = bx * bx + by * by + bz * bz - ab * ab / aa; let s = -ab / aa + ((1.0 - near2).max(0.0) / aa).sqrt();
                    let (f, g) = (bx * p[0] + by * p[1] + bz * p[2] + s * vp - p[3], bx * q[0] + by * q[1] + bz * q[2] + s * vq - q[3]);
                    let h = (0.7 - (f - g).abs()).max(0.0); let f = if f < g { f } else { g } - h * h * 0.357;
                    hit |= (f > 0.0) & (near2 < 1.0) & (x[i] < end);
                }
                if hit { return true; }
            }
        }
        false
    }
}

#[derive(Default)]
pub struct Shapes {
    pub list: Vec<Shape>, pub hides: Vec<Hide>,
    /// The first so many are the shadow. It is see-through, so where its shapes overlap only the strongest counts.
    pub shadow: usize,
    done: usize,
}
/// Eighteen-cornered circles are a little smaller than round ones; the picture is meant to match those.
const ROUND: f32 = 0.99;
impl Shapes {
    pub fn clear(&mut self) { self.list.clear(); self.hides.clear(); self.shadow = 0; self.done = 0; }
    pub(crate) fn balls(&mut self, b: &[((f32, f32), f32)]) {
        let last = b[b.len() - 1]; let g = |i: usize| b.get(i).copied().unwrap_or(last);
        self.list.push(Shape { p: [g(0).0, g(1).0, g(2).0], r: [g(0).1 * ROUND, g(1).1 * ROUND, g(2).1 * ROUND], color: 0, kind: 0, spare: 0 });
    }
    /// Any outline without holes. Most can be cut like a cake, from the middle; a crescent is cut into bands.
    pub(crate) fn outline(&mut self, pts: &[(f32, f32)]) {
        let n = pts.len(); if n < 3 { return; }
        let c = pts.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n as f32, s.1 + p.1 / n as f32));
        let twice = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        let area: f32 = (0..n).map(|i| twice(c, pts[i], pts[(i + 1) % n])).sum(); let sign = area.signum();
        let mut add = |p, r, kind| self.list.push(Shape { p, r, color: 0, kind, spare: 0 });
        if (0..n).all(|i| twice(c, pts[i], pts[(i + 1) % n]) * sign > -0.02 * area.abs() / n as f32) {
            // Every slice grows by the same factor, for its soft edge, so that neighbours still meet exactly.
            let away = (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); let l = (b.0 - a.0).hypot(b.1 - a.1); if l < 0.01 { f32::MAX } else { twice(c, a, b).abs() / l } }).fold(f32::MAX, f32::min);
            for i in 0..n { add([c, pts[i], pts[(i + 1) % n]], [1.0 + 2.0 / away.max(0.25), 0.0, 0.0], TRIANGLE); }
            return;
        }
        // In each band between two corners the sides are straight: go from left to right and keep what is inside.
        let mut ys: Vec<f32> = pts.iter().map(|p| p.1).collect(); ys.sort_by(f32::total_cmp);
        let mut sides: Vec<(f32, f32, f32)> = Vec::new(); // x at the top and bottom of the band, and which way the side runs
        for band in ys.windows(2) {
            let (t, b) = (band[0], band[1]); if b - t < 0.01 { continue; } let mid = (t + b) * 0.5; sides.clear();
            for i in 0..n {
                let (p, q) = (pts[i], pts[(i + 1) % n]); if (p.1 > mid) == (q.1 > mid) { continue; }
                let x = |y: f32| p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1); sides.push((x(t), x(b), if (q.1 > p.1) == (sign < 0.0) { 1.0 } else { -1.0 }));
            }
            sides.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
            let (mut inside, mut from) = (0.0, (0.0, 0.0));
            for &(xt, xb, way) in &sides {
                let was = inside; inside += way;
                if was <= 0.0 && inside > 0.0 { from = (xt, xb); }
                if was > 0.0 && inside <= 0.0 {
                    let (tl, bl, tr, br) = ((from.0, t), (from.1, b), (xt, t), (xb, b));
                    add([tl, tr, br], [0.0, 1.0, 0.0], TRIANGLE | PIECE); add([tl, br, bl], [0.0, 0.0, 1.0], TRIANGLE | PIECE);
                }
            }
        }
    }
    /// Give everything added since the last time its colour.
    pub(crate) fn paint(&mut self, rgb: u32, alpha: f32, hide: Option<(usize, bool)>) {
        let color = ((alpha * 255.0 + 0.5) as u32) << 24 | (rgb & 255) << 16 | rgb & 0xff00 | rgb >> 16;
        let kind = hide.map_or(0, |(n, seam)| (n as u32 + 1) << HIDE | if seam { SEAM } else { 0 });
        for s in &mut self.list[self.done..] { s.color = color; s.kind |= kind; }
        if alpha < 1.0 && self.done == 0 { self.shadow = self.list.len(); }
        self.done = self.list.len();
    }
}

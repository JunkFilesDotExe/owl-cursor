//! The tiny bit of 3D maths the owl needs.
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 { pub x: f32, pub y: f32, pub z: f32 }
pub const fn v3(x: f32, y: f32, z: f32) -> V3 { V3 { x, y, z } }
impl Add for V3 { type Output = V3; fn add(self, o: V3) -> V3 { v3(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl Sub for V3 { type Output = V3; fn sub(self, o: V3) -> V3 { v3(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Mul<f32> for V3 { type Output = V3; fn mul(self, k: f32) -> V3 { v3(self.x * k, self.y * k, self.z * k) } }
impl V3 {
    pub fn dot(self, o: V3) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 { self.dot(self).sqrt() }
    pub fn unit(self) -> V3 { let l = self.len(); if l > 1e-6 { self * (1.0 / l) } else { v3(0.0, 0.0, 1.0) } }
    pub fn had(self, o: V3) -> V3 { v3(self.x * o.x, self.y * o.y, self.z * o.z) }
    pub fn div(self, o: V3) -> V3 { v3(self.x / o.x, self.y / o.y, self.z / o.z) }
    pub fn lerp(self, o: V3, t: f32) -> V3 { self + (o - self) * t }
}

/// Row-major rotation matrix.
#[derive(Clone, Copy, Debug)]
pub struct M3(pub [V3; 3]);
impl M3 {
    pub fn rx(a: f32) -> M3 { let (s, c) = a.sin_cos(); M3([v3(1., 0., 0.), v3(0., c, -s), v3(0., s, c)]) }
    pub fn ry(a: f32) -> M3 { let (s, c) = a.sin_cos(); M3([v3(c, 0., s), v3(0., 1., 0.), v3(-s, 0., c)]) }
    pub fn rz(a: f32) -> M3 { let (s, c) = a.sin_cos(); M3([v3(c, -s, 0.), v3(s, c, 0.), v3(0., 0., 1.)]) }
    pub fn t(self) -> M3 {
        let [a, b, c] = self.0;
        M3([v3(a.x, b.x, c.x), v3(a.y, b.y, c.y), v3(a.z, b.z, c.z)])
    }
}
impl Mul<V3> for M3 { type Output = V3; fn mul(self, v: V3) -> V3 { v3(self.0[0].dot(v), self.0[1].dot(v), self.0[2].dot(v)) } }
impl Mul<M3> for M3 {
    type Output = M3;
    fn mul(self, o: M3) -> M3 {
        let t = o.t().0;
        let r = |a: V3| v3(a.dot(t[0]), a.dot(t[1]), a.dot(t[2]));
        M3([r(self.0[0]), r(self.0[1]), r(self.0[2])])
    }
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

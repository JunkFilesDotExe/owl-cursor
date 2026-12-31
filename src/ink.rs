//! Fills shapes with smooth edges. A general drawing library spends most of its time on things the owl never
//! asks for; this does one thing. Every edge adds the area it covers to a running sum along each row, and
//! where shapes overlap the sum is simply capped, so any number of shapes merge into one silhouette.
use tiny_skia::{Pixmap, PremultipliedColorU8};

#[derive(Default)]
/// `span` is the stretch of each row that has been touched.
pub struct Ink { sum: Vec<f32>, span: Vec<(usize, usize)>, w: usize, h: usize, y0: usize, y1: usize }
impl Ink {
    pub fn new(w: usize, h: usize) -> Ink { Ink { sum: vec![0.0; (w + 2) * h], span: vec![(w, 0); h], w, h, y0: h, y1: 0 } }
    /// Make room for a picture of this size. Nothing is left over from the last one, since painting wipes the sums.
    pub fn fit(&mut self, w: usize, h: usize) { if (w, h) != (self.w, self.h) { *self = Ink::new(w, h); } }
    /// Add a closed shape, given in pixels. Shapes may wind either way.
    pub fn shape(&mut self, pts: &[(f32, f32)]) {
        if pts.len() < 3 { return; }
        let mut area = 0.0; let mut q = pts[pts.len() - 1];
        for &p in pts { area += q.0 * p.1 - p.0 * q.1; q = p; }
        let dir = if area < 0.0 { 1.0 } else { -1.0 };
        for &p in pts { self.edge(q, p, dir); q = p; }
    }
    fn edge(&mut self, a: (f32, f32), b: (f32, f32), dir: f32) {
        if a.1 == b.1 { return; }
        let (dir, a, b) = if a.1 < b.1 { (dir, a, b) } else { (-dir, b, a) };
        let lim = self.w as f32; let slope = (b.0 - a.0) / (b.1 - a.1);
        let (top, bottom) = (a.1.max(0.0), b.1.min(self.h as f32));
        if top >= bottom { return; }
        let mut x = a.0 + (top - a.1) * slope;
        let (r0, r1) = (top as usize, (bottom.ceil() as usize).min(self.h));
        self.y0 = self.y0.min(r0); self.y1 = self.y1.max(r1);
        for y in r0..r1 {
            let row = y * (self.w + 2);
            let dy = ((y + 1) as f32).min(bottom) - (y as f32).max(top);
            let next = x + slope * dy; let d = dy * dir;
            let (l, r) = if x < next { (x, next) } else { (next, x) };
            let (l, r) = (l.clamp(0.0, lim), r.clamp(0.0, lim)); x = next;
            let li = l as usize; let ri = (r as usize + ((r as usize as f32) < r) as usize).max(li + 1);
            let sp = &mut self.span[y]; *sp = (sp.0.min(li), sp.1.max((ri + 1).min(self.w)));
            let cells = &mut self.sum[row + li..];
            if ri == li + 1 { // within one pixel
                let mid = 0.5 * (l + r) - li as f32; cells[0] += d - d * mid; cells[1] += d * mid;
            } else {
                let s = (r - l).recip(); let lf = l - li as f32; let a0 = 0.5 * s * (1.0 - lf) * (1.0 - lf);
                let rf = r - ri as f32 + 1.0; let am = 0.5 * s * rf * rf; let n = ri - li;
                cells[0] += d * a0;
                if n == 2 { cells[1] += d * (1.0 - a0 - am); }
                else {
                    let a1 = s * (1.5 - lf); cells[1] += d * (a1 - a0);
                    for c in &mut cells[2..n - 1] { *c += d * s; }
                    let a2 = a1 + (n as f32 - 3.0) * s; cells[n - 1] += d * (1.0 - a2 - am);
                }
                cells[n] += d * am;
            }
        }
    }
    /// Paint everything added so far in one colour, and start afresh. `mask` says how much may show, per pixel.
    pub fn paint(&mut self, px: &mut Pixmap, rgb: u32, alpha: f32, mask: Option<&[u8]>) {
        let c = [(rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255, 255];
        let solid = PremultipliedColorU8::from_rgba(c[0] as u8, c[1] as u8, c[2] as u8, 255).unwrap();
        let over = |d: &mut PremultipliedColorU8, a: u32| {
            let mix = |c: u32, d: u8| ((c * a + d as u32 * (256 - a) + 128) >> 8) as u8;
            let al = mix(c[3], d.alpha()); // rounding must never leave a colour brighter than its own opacity
            *d = PremultipliedColorU8::from_rgba(mix(c[0], d.red()).min(al), mix(c[1], d.green()).min(al), mix(c[2], d.blue()).min(al), al).unwrap();
        };
        let w = self.w;
        for y in self.y0..self.y1 {
            let (x0, x1) = std::mem::replace(&mut self.span[y], (w, 0)); if x0 >= x1 { continue; }
            let row = &mut self.sum[y * (w + 2) + x0..y * (w + 2) + (x1 + 2).min(w + 2)];
            let out = &mut px.pixels_mut()[y * w + x0..y * w + x1.min(w)];
            let mask = mask.map(|m| &m[y * w + x0..y * w + x1.min(w)]);
            let (mut acc, mut i) = (0.0f32, 0);
            while i < out.len() {
                acc += row[i];
                // Between two edges nothing changes, so the whole stretch can go in one stroke.
                let mut j = i + 1; while j < out.len() && row[j] == 0.0 { j += 1; }
                let cover = acc.min(1.0); let a = (cover * alpha * 256.0 + 0.5) as u32;
                if cover >= 0.003 && a > 0 { match mask {
                    None if a >= 256 => out[i..j].fill(solid),
                    None => for d in &mut out[i..j] { over(d, a); },
                    Some(m) => for (d, m) in out[i..j].iter_mut().zip(&m[i..j]) {
                        let m = *m as u32; let a = a * (m + (m >> 7)) >> 8;
                        if a >= 256 { *d = solid; } else if a > 0 { over(d, a); }
                    }
                } }
                i = j;
            }
            row.fill(0.0);
        }
        (self.y0, self.y1) = (self.h, 0);
    }
}

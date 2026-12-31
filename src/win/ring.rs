//! While somebody changes how much room the owl leaves around the pointer, the edge of that room shows, and then fades.
use super::{layer::Layer, wide, HINSTANCE};
use std::time::{Duration, Instant};
use tiny_skia::*;

const STAYS: Duration = Duration::from_millis(1100); const FADES: Duration = Duration::from_millis(450);
#[derive(Default)]
pub struct Ring { layer: Option<Layer>, since: Option<Instant>, drawn: u32 }
impl Ring {
    pub fn show(&mut self) { self.since = Some(Instant::now()); }
    pub fn hide(&mut self) { self.since = None; self.layer = None; self.drawn = 0; }
    /// Every frame. `r`: the radius in pixels, `dpi`: 1 on an ordinary screen.
    pub fn frame(&mut self, inst: HINSTANCE, (x, y): (i32, i32), r: f32, dpi: f32) {
        let Some(t) = self.since.map(|t| t.elapsed()) else { return }; if t > STAYS + FADES || r < 1.0 { self.hide(); return; }
        if self.layer.is_none() { self.layer = Layer::new(wide("OwlCursorLayer").as_ptr(), wide("Owl Cursor zone").as_ptr(), inst); self.drawn = 0; }
        let Some(l) = &mut self.layer else { return }; let c = (r + 3.0 * dpi).ceil(); let solid = 1.0 - t.saturating_sub(STAYS).as_secs_f32() / FADES.as_secs_f32();
        let what = r.to_bits();
        if self.drawn != what {
            if !l.begin(c as u32 * 2 + 1, c as u32 * 2 + 1) { return; }
            let Some(p) = PathBuilder::from_circle(c + 0.5, c + 0.5, r) else { return }; let paint = |r, g, b, a| { let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8(r, g, b, a); p };
            l.pix.fill_path(&p, &paint(124, 104, 224, 26), FillRule::Winding, Transform::identity(), None);
            // Light under dark, so that it shows on any window.
            for (w, p2) in [(3.4, paint(255, 255, 255, 150)), (1.5, paint(98, 78, 200, 210))] { l.pix.stroke_path(&p, &p2, &Stroke { width: w * dpi, ..Default::default() }, Transform::identity(), None); }
            self.drawn = what;
        }
        l.present_faintly(x - c as i32, y - c as i32, (solid * 255.0) as u8);
    }
}

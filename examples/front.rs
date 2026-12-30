//! The owl from the front and three-quarters in all three colours: cargo run --example front out.png
use owl::{draw::*, rig::*};
use tiny_skia::*;
fn main() {
    let k = 4.0f32; let (cw, ch) = (520u32, 480u32);
    let mut sheet = Pixmap::new(cw * 3, ch * 2).unwrap(); sheet.fill(Color::from_rgba8(222, 228, 236, 255));
    for (n, t) in [Theme::Midnight, Theme::Tawny, Theme::Snowy].into_iter().enumerate() { for (r, d) in [0.0f32, 58.0].iter().enumerate() {
        let mut x = REST; x[YAW] = d.to_radians(); x[HYAW] = x[YAW] * 0.8;
        let mut c = Pixmap::new(cw, ch).unwrap();
        draw_owl(&mut Canvas { px: &mut c, ox: cw as f32 / 2., oy: ch as f32 * 0.92, k, alpha: 1. }, &x, t, &[]);
        sheet.draw_pixmap((n as u32 * cw) as i32, (r as u32 * ch) as i32, c.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    } }
    sheet.save_png(std::env::args().nth(1).unwrap()).unwrap();
}

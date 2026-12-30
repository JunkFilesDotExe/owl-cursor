//! The standing and the spread-winged owl from every side: cargo run --example turntable <folder> [theme] [pixels per owl unit]
use owl::{draw::*, rig::*};
use tiny_skia::*;
fn main() {
    let arg = |n| std::env::args().nth(n);
    let (tn, theme) = match arg(2).as_deref() { Some("tawny") => ("tawny", Theme::Tawny), Some("snowy") => ("snowy", Theme::Snowy), _ => ("midnight", Theme::Midnight) };
    let k: f32 = arg(3).and_then(|v| v.parse().ok()).unwrap_or(2.0);
    for (name, open) in [("folded", 0.0f32), ("half", 0.35), ("spread", 1.0), ("mouth", 0.0)] {
        let (cw, ch) = (((if open > 0.5 { 230. } else { 120. }) * k) as u32, (150. * k) as u32); let (cols, n) = (6u32, 24u32);
        let mut sheet = Pixmap::new(cw * cols, ch * (n / cols)).unwrap(); sheet.fill(Color::from_rgba8(214, 220, 228, 255));
        for i in 0..n {
            let mut x = REST; let a = i as f32 / n as f32 * std::f32::consts::TAU; x[YAW] = a; x[HYAW] = a; x[LOPEN] = open; x[ROPEN] = open; x[LFLAP] = 0.25; x[RFLAP] = 0.25;
            if name == "mouth" { x[BEAK] = [0.15, 0.4, 0.7, 1.0][(i / cols) as usize]; let b = (i % cols) as f32 * 0.45 - 1.1; x[YAW] = b; x[HYAW] = b; x[HPITCH] = -0.2; }
            let mut c = Pixmap::new(cw, ch).unwrap();
            draw_owl(&mut Canvas { px: &mut c, ox: cw as f32 * 0.5, oy: ch as f32 * 0.82, k, alpha: 1.0 }, &x, theme, &[]);
            sheet.draw_pixmap((i % cols * cw) as i32, (i / cols * ch) as i32, c.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        sheet.save_png(format!("{}/turn-{name}-{tn}.png", arg(1).unwrap())).unwrap();
    }
}

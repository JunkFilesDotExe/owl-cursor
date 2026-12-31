//! Draws assets/owl.ico from the owl itself, and docs/icon.png for the readmes. Run after changing the art: cargo run --example icon
use owl::{draw::*, rig::*};
use tiny_skia::Pixmap;
fn main() {
    let mut imgs = vec![];
    for s in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        // Small sizes show only the head, so the eyes stay readable.
        let close = s <= 32; let big = s * 4;
        let mut px = Pixmap::new(big, big).unwrap();
        let mut pose = REST; pose[LID] = 0.0;
        let (k, drop) = if close { (big as f32 / 74.0, 26.0) } else { (big as f32 / 112.0, -8.0) };
        draw_owl(&mut Canvas { px: &mut px, ox: big as f32 * 0.5, oy: big as f32 + drop * k, k, alpha: 1.0 }, &pose, Theme::Midnight, &[]);
        let mut small = Pixmap::new(s, s).unwrap();
        for (i, d) in small.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % s * 4, i as u32 / s * 4);
            for (c, v) in d.iter_mut().enumerate() { *v = ((0..16).map(|j| px.data()[(((y + j / 4) * big + x + j % 4) * 4) as usize + c] as u32).sum::<u32>() / 16) as u8; }
        }
        imgs.push((s, small.encode_png().unwrap()));
    }
    let mut out = vec![0, 0, 1, 0, imgs.len() as u8, 0];
    let mut at = 6 + 16 * imgs.len() as u32;
    for (s, d) in &imgs { out.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]); out.extend((d.len() as u32).to_le_bytes()); out.extend(at.to_le_bytes()); at += d.len() as u32; }
    for (_, d) in imgs { out.extend(d); }
    std::fs::write("assets/owl.ico", out).unwrap();
    // The same owl with a little air below its feet.
    let mut px = Pixmap::new(256, 256).unwrap(); let mut pose = REST; pose[LID] = 0.0; let k = 256.0 / 120.0;
    draw_owl(&mut Canvas { px: &mut px, ox: 128.0, oy: 256.0 - 13.0 * k, k, alpha: 1.0 }, &pose, Theme::Midnight, &[]);
    px.save_png("docs/icon.png").unwrap();
}

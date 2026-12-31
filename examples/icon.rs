//! Draws assets/owl.ico from the owl itself, and docs/icon.png for the readmes. Run after changing the art: cargo run --example icon
use owl::{draw::*, rig::*};
use tiny_skia::Pixmap;
fn main() {
    let mut imgs = vec![];
    for s in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        imgs.push((s, icon(Theme::Midnight, s).unwrap().encode_png().unwrap()));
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

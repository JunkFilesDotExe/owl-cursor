//! Draws the same owls with the processor and with wgpu, and compares the pictures.
use owl::{draw::*, rig::*, shapes::Shapes};
use owl_wgpu::paint::Painter;
use tiny_skia::Pixmap;
type Case = (&'static str, f32, [f32; N], Theme, Vec<Particle>);
fn cases() -> Vec<Case> {
    let pose = |yaw: f32, more: &[(usize, f32)]| { let mut x = REST; x[YAW] = yaw.to_radians(); x[HYAW] = x[YAW]; for (i, v) in more { x[*i] = *v; } x };
    let bit = |kind, x, y| Particle { kind, x, y, vx: 0., vy: 0., rot: 0.4, age: 0.7, life: 2.0 };
    let wings = [(LOPEN, 1.0), (ROPEN, 1.0), (LFLAP, 0.4), (RFLAP, 0.4), (PITCH, 0.4)];
    let mut v = vec![];
    for (i, t) in [Theme::Midnight, Theme::Tawny, Theme::Snowy].into_iter().enumerate() { for a in 0..8 { v.push(("turning", 1.5, pose(a as f32 * 45.0 - 180.0 + i as f32 * 15.0, &[]), t, vec![])); } }
    for k in [0.55, 0.74, 1.5, 3.0] { v.push(("standing", k, pose(20., &[]), Theme::Tawny, vec![])); v.push(("flying", k, pose(60., &wings), Theme::Snowy, vec![])); }
    v.push(("foot up", 1.5, pose(0., &[(RFY, 10.), (RFZ, 14.)]), Theme::Tawny, vec![])); v.push(("yawning", 1.5, pose(15., &[(BEAK, 1.0), (LID, 0.6)]), Theme::Midnight, vec![]));
    v.push(("dizzy", 1.5, pose(10., &[(DIZZY, 1.0)]), Theme::Tawny, vec![])); v.push(("tumbling", 1.5, pose(35., &[(TUMBLE, 4.0)]), Theme::Snowy, vec![]));
    v.push(("everything about", 1.5, pose(-20., &[]), Theme::Midnight, vec![bit(Bit::Zed, 40., 80.), bit(Bit::Heart, -40., 90.), bit(Bit::Feather, 50., 30.), bit(Bit::Pellet, -50., 10.)]));
    v
}
#[test]
fn same_picture() {
    let (g, _) = Painter::new(&Painter::instance(), None).expect("any wgpu device"); println!("wgpu on {}", g.name);
    let mut l = Shapes::default(); let mut worst = (0.0f64, "");
    for (what, k, x, theme, bits) in cases() {
        let (left, top) = ((REACH.0 * k).ceil(), (REACH.1 * k).ceil()); let (w, h) = (left as u32 * 2, (top + REACH.2 * k).ceil() as u32); let (ox, oy) = (left + 0.37, top + 0.61); let mut p = Pixmap::new(w, h).unwrap();
        draw_owl(&mut Canvas { px: &mut p, ox, oy, k, alpha: 1.0 }, &x, theme, &bits); list_owl(&mut l, (w, h), (ox, oy, k), &x, theme, &bits, None); let q = g.picture((w, h), &l);
        let owl = p.data().chunks_exact(4).filter(|c| c[3] > 0).count(); let off = p.data().chunks_exact(4).zip(q.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 40)).count();
        let share = off as f64 / owl as f64 * 100.0; println!("{what:>16} at {k}: {share:.2}% of the owl's pixels differ clearly"); if share > worst.0 { worst = (share, what); }
        if let Some(d) = std::env::var_os("OWL_SHOTS") { p.data_mut().copy_from_slice(&q); p.save_png(std::path::Path::new(&d).join(format!("wgpu-{}-{k}.png", what.replace(' ', "-")))).unwrap(); }
    }
    println!("the worst picture is off by {:.2}% ({})", worst.0, worst.1); assert!(worst.0 < 1.0, "wgpu draws a different owl");
}

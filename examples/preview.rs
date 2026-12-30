//! Renders a labelled contact sheet of poses, or a demo clip, to PNG files.
use owl::{brain::*, draw::*, rig::*};
use tiny_skia::*;
fn arrow(px: &mut Pixmap, x: f32, y: f32, k: f32) {
    let pts = [(0., 0.), (0., 17.), (4., 13.2), (6.7, 19.4), (9.4, 18.2), (6.8, 12.2), (12.2, 12.)];
    let mut b = PathBuilder::new(); b.move_to(x, y); for p in &pts[1..] { b.line_to(x + p.0 * k, y + p.1 * k); } b.close();
    let p = b.finish().unwrap(); let mut w = Paint { anti_alias: true, ..Default::default() }; w.set_color_rgba8(255, 255, 255, 255);
    px.fill_path(&p, &w, FillRule::Winding, Transform::identity(), None); w.set_color_rgba8(20, 20, 20, 255);
    px.stroke_path(&p, &w, &Stroke { width: 1.2 * k, line_join: LineJoin::Round, ..Default::default() }, Transform::identity(), None);
}
fn main() {
    let out = std::env::args().nth(1).unwrap(); let theme = match std::env::args().nth(2).as_deref() { Some("tawny") => Theme::Tawny, Some("snowy") => Theme::Snowy, _ => Theme::Midnight };
    // scene: (script fn of t -> Input, times to capture)
    type F = fn(f32, &mut Input);
    let scenes: Vec<(F, Vec<f32>)> = vec![
        (|_, _| {}, vec![0.8]),
        (|t, i| { i.x += (t - 1.0).max(0.) * 60.; }, vec![1.5, 1.65, 1.8]),
        (|t, i| { i.x -= (t - 1.0).max(0.) * 160.; }, vec![1.5, 1.6, 1.7]),
        (|t, i| { i.x += (t - 1.0).max(0.) * 700.; }, vec![1.25, 1.45, 1.5, 1.55, 1.6, 1.65]),
        (|t, i| { i.y -= (t - 1.0).max(0.) * 900.; }, vec![1.5, 1.55, 1.6]),
        (|t, i| { i.y += (t - 1.0).max(0.) * 900.; }, vec![1.5, 1.55, 1.6]),
        (|t, i| { i.x -= ((t - 1.0).max(0.) * 900.).min(500.); }, vec![1.8, 1.95, 2.05, 2.2]),
        (|t, i| { if (t - 1.0).abs() < 0.004 { i.clicks[0] = 1; } }, vec![1.05, 1.15, 1.25]),
        (|t, i| { if (t - 1.0).abs() < 0.004 { i.clicks[1] = 1; } }, vec![1.10, 1.22, 1.35]),
        (|t, i| { if (t - 1.0).abs() < 0.004 { i.clicks[2] = 1; } }, vec![1.12, 1.25, 1.42]),
        (|t, i| { if (t - 1.0).abs() < 0.004 { i.wheel = -1.; } }, vec![1.08, 1.13, 1.18, 1.25]),
        (|t, i| { if (t - 1.0).abs() < 0.004 { i.clicks[0] = 1; } i.left = t > 1.0; i.x += (t - 1.0).max(0.) * 220.; }, vec![1.5, 1.6, 1.68]),
        (|_, i| i.cursor = CursorKind::Hand, vec![1.0]), (|_, i| i.cursor = CursorKind::Text, vec![1.0]),
        (|_, i| i.cursor = CursorKind::Busy, vec![1.0, 1.1, 1.25]), (|_, i| i.menu = true, vec![1.0]),
        (|_, i| i.room_top = 10.0, vec![1.0]),
    ];
    let tricks = [(Trick::Hoot, vec![0.45]), (Trick::TiltL, vec![0.8]), (Trick::LookBehind, vec![0.3, 0.5, 1.2]), (Trick::Stretch, vec![0.9]), (Trick::Preen, vec![1.0]), (Trick::Ruffle, vec![0.35]), (Trick::Nap, vec![1.5, 4.0])];
    let (cw, ch, k) = (210u32, 190u32, 1.25f32);
    let mut cells: Vec<Pixmap> = vec![];
    let mut shot = |o: &Owl, i: &Input| {
        let mut c = Pixmap::new(cw, ch).unwrap(); c.fill(Color::from_rgba8(214, 220, 228, 255));
        let (ox, oy) = (cw as f32 * 0.5, ch as f32 * 0.86);
        let size = o.rig.x[SIZE]; draw_owl(&mut Canvas { px: &mut c, ox, oy, k: k * size, alpha: 1.0 }, o.pose(), theme, &o.bits); arrow(&mut c, ox + (i.x - o.x), oy + (i.y - o.y), 1.2); cells.push(c);
    };
    let base = Input { x: 500., y: 500., unit: k, room_top: 999., room_right: 999., room_left: 999., hour: 0.0, ..Default::default() };
    for (f, times) in &scenes {
        let mut o = Owl::new(9); let mut n = 0; let dt = 1.0 / 120.0; let mut frame = 0;
        while n < times.len() { let t = frame as f32 * dt; let mut i = base; f(t, &mut i); o.update(dt, &i); if t >= times[n] { shot(&o, &i); n += 1; } frame += 1; }
    }
    for (tr, times) in &tricks {
        let mut o = Owl::new(9); let dt = 1.0 / 120.0; for _ in 0..60 { o.update(dt, &base); } o.play(*tr); let (mut n, mut t) = (0, 0.0);
        while n < times.len() { o.update(dt, &base); t += dt; if t >= times[n] { shot(&o, &base); n += 1; } }
    }
    let cols = 9; let rows = cells.len().div_ceil(cols) as u32; let mut sheet = Pixmap::new(cw * cols as u32, ch * rows).unwrap();
    for (n, c) in cells.iter().enumerate() { sheet.draw_pixmap((n % cols) as i32 * cw as i32, (n / cols) as i32 * ch as i32, c.as_ref(), &PixmapPaint::default(), Transform::identity(), None); }
    sheet.save_png(out).unwrap();
}

//! Renders one row of frames per state, for checking the animation by eye: cargo run --example strips out.png
use owl::{brain::*, draw::*, rig::SIZE};
use tiny_skia::*;
fn main() {
    let (cw, ch, k, cols) = (190u32, 165u32, 1.0f32, 12usize);
    type F = fn(f32, &mut Input);

    fn tr(t: f32, p: f32) -> f32 { let q = (t / p).fract(); if q < 0.5 { q * 4.0 - 1.0 } else { 3.0 - q * 4.0 } }
    // name, script, trick at 1 s, first frame, step
    let rows: Vec<(&str, F, Option<Trick>, f32, f32)> = vec![
        ("dizzy", |t, i| if (1.0..2.0).contains(&t) { i.x += tr(t, 0.16) * 130. }, None, 1.7, 0.29),
        ("pounce", |t, i| { let q = ((t - 1.0) / 0.25).clamp(0., 1.); i.x += q * 40.; i.y += q * 6.; }, Some(Trick::Pounce), 1.1, 0.11),
        ("petted", |t, i| if (1.0..6.0).contains(&t) { i.x += tr(t, 0.9) * 28. }, None, 1.5, 0.45),
        ("typing", |t, i| { i.cursor = CursorKind::Text; if t > 1.0 && (t * 7.0).fract() < 7.0 / 120.0 { i.keys = 1; i.caret = Some((i.x - 200. + 60. * t, i.y - 90.)); } }, None, 1.1, 0.13),
        ("asleep, typing", |t, i| { if t > 4.0 && (t * 7.0).fract() < 7.0 / 120.0 { i.keys = 1; } }, Some(Trick::Nap), 3.8, 0.55),
        ("left edge", |t, i| { i.room_left = 0.0; let _ = t; }, None, 1.0, 0.25),
        ("right edge", |t, i| { i.room_right = 1.0; let _ = t; }, None, 1.0, 0.25),
        ("yawn", |_, _| {}, Some(Trick::Yawn), 1.05, 0.18), ("pellet", |_, _| {}, Some(Trick::Pellet), 1.1, 0.23), ("moult", |_, _| {}, Some(Trick::Moult), 1.05, 0.25),
        ("hoot", |_, _| {}, Some(Trick::Hoot), 1.1, 0.12), ("pet trick", |_, _| {}, Some(Trick::Petted), 1.1, 0.35),
    ];
    let mut sheet = Pixmap::new(cw * cols as u32, ch * rows.len() as u32).unwrap();
    for (r, (_, f, trick, from, step)) in rows.iter().enumerate() {
        let mut o = Owl::new(9); let dt = 1.0 / 120.0; let (mut n, mut frame, mut played) = (0, 0, false);
        while n < cols {
            let t = frame as f32 * dt; frame += 1;
            let mut i = Input { x: 500., y: 500., unit: k, room_top: 1e6, room_left: 1e6, room_right: 1e6, hour: 0.0, ..Default::default() }; f(t, &mut i);
            if let (Some(tr), false) = (trick, played || t < 1.0) { o.play(*tr); played = true; }
            o.update(dt, &i);
            if t >= from + step * n as f32 {
                let mut c = Pixmap::new(cw, ch).unwrap(); c.fill(Color::from_rgba8(214, 220, 228, 255));
                let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8(90, 100, 120, 255);
                let at = |x: f32, y: f32| (cw as f32 * 0.5 + x - 500., ch as f32 * 0.84 + y - 500.);
                if i.room_left < 4. { c.fill_rect(Rect::from_xywh(0., 0., cw as f32 * 0.5, ch as f32).unwrap(), &p, Transform::identity(), None); }
                if i.room_right < 4. { c.fill_rect(Rect::from_xywh(cw as f32 * 0.5, 0., cw as f32 * 0.5, ch as f32).unwrap(), &p, Transform::identity(), None); }
                let (ox, oy) = at(o.x, o.y); draw_owl(&mut Canvas { px: &mut c, ox, oy, k: k * o.rig.x[SIZE], alpha: 1.0 }, &o.rig.x, Theme::Midnight, &o.bits);
                p.set_color_rgba8(230, 50, 50, 255); let (px, py) = at(i.x, i.y); c.fill_rect(Rect::from_xywh(px - 2., py - 2., 5., 5.).unwrap(), &p, Transform::identity(), None);
                sheet.draw_pixmap((n as u32 * cw) as i32, (r as u32 * ch) as i32, c.as_ref(), &PixmapPaint::default(), Transform::identity(), None); n += 1;
            }
        }
    }
    sheet.save_png(std::env::args().nth(1).unwrap()).unwrap();
}

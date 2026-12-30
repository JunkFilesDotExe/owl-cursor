//! Renders frames of every state for checking by eye.
//! cargo run --example strips <folder> [midnight|tawny|snowy] [pixels per owl unit]
use owl::{brain::*, draw::*, rig::SIZE};
use tiny_skia::*;
fn main() {
    let arg = |n| std::env::args().nth(n);
    let theme = match arg(2).as_deref() { Some("tawny") => Theme::Tawny, Some("snowy") => Theme::Snowy, _ => Theme::Midnight };
    let k: f32 = arg(3).and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let (cw, ch, cols) = ((190.0 * k) as u32, (225.0 * k) as u32, 8usize);
    type F = fn(f32, &mut Input);

    fn tr(t: f32, p: f32) -> f32 { let q = (t / p).fract(); if q < 0.5 { q * 4.0 - 1.0 } else { 3.0 - q * 4.0 } }
    // name, script, trick at 1 s, first frame, step
    let rows: Vec<(&str, F, Option<Trick>, f32, f32)> = vec![
        ("walk", |t, i| i.x += t * 90. - 150., None, 1.5, 0.045), ("walk left", |t, i| i.x -= t * 60. - 100., None, 1.5, 0.06), ("walk down", |t, i| i.y += t * 90. - 160., None, 1.5, 0.045), ("walk up", |t, i| i.y -= t * 90. - 160., None, 1.5, 0.045),
        ("hop", |t, i| i.x += t * 240. - 400., None, 1.5, 0.045), ("hop up", |t, i| i.y -= t * 240., None, 1.5, 0.045), ("hop down", |t, i| i.y += t * 240., None, 1.5, 0.045),
        ("fly right", |t, i| i.x += t * 900., None, 1.5, 0.027), ("fly left", |t, i| i.x -= t * 900., None, 1.5, 0.027), ("fly up", |t, i| i.y -= t * 900., None, 1.5, 0.027), ("fly down", |t, i| i.y += t * 900., None, 1.5, 0.027),
        ("fly up right", |t, i| { i.x += t * 700.; i.y -= t * 700. }, None, 1.5, 0.027), ("fly down left", |t, i| { i.x -= t * 700.; i.y += t * 700. }, None, 1.5, 0.027), ("fly slow", |t, i| i.x += t * 480., None, 1.5, 0.03),
        ("drag", |t, i| { if (t - 1.0).abs() < 0.004 { i.clicks[0] = 1; } i.left = t > 1.0; i.x += (t - 1.0).max(0.) * 220.; }, None, 1.6, 0.03),
        ("turn", |t, i| { let a = t * 2.2; i.x += a.sin() * 60.; i.y += a.cos() * 60.; }, None, 1.5, 0.35),
        ("left click", |t, i| if (t - 1.0).abs() < 0.004 { i.clicks[0] = 1 }, None, 1.03, 0.045), ("right click", |t, i| if (t - 1.0).abs() < 0.004 { i.clicks[1] = 1 }, None, 1.04, 0.05), ("middle click", |t, i| if (t - 1.0).abs() < 0.004 { i.clicks[2] = 1 }, None, 1.05, 0.08),
        ("scroll", |t, i| if (t - 1.0).abs() < 0.004 { i.wheel = -1. }, None, 1.04, 0.07), ("loading", |_, i| i.cursor = CursorKind::Busy, None, 1.0, 0.07), ("link", |_, i| i.cursor = CursorKind::Hand, None, 0.5, 0.3), ("over menu", |t, i| i.menu = t > 0.6, None, 0.55, 0.08),
        ("top edge", |_, i| i.room_top = 5., None, 0.1, 0.12), ("idle", |_, _| {}, None, 2.0, 0.6), ("tilt", |_, _| {}, Some(Trick::TiltR), 1.1, 0.2), ("look behind", |_, _| {}, Some(Trick::LookBehind), 1.1, 0.28), ("stretch", |_, _| {}, Some(Trick::Stretch), 1.1, 0.2), ("preen", |_, _| {}, Some(Trick::Preen), 1.1, 0.27), ("nap", |_, _| {}, Some(Trick::Nap), 1.2, 0.5), ("land", |t, i| i.x += (t * 900. - 900.).clamp(0., 400.) - 380., None, 1.75, 0.045),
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
    for (name, f, trick, from, step) in rows.iter() {
        let follow = &["walk", "hop", "fly", "drag", "land", "turn"].iter().any(|w| name.starts_with(w));
        let mut sheet = Pixmap::new(cw * cols as u32, ch).unwrap();
        let mut o = Owl::new(9); let dt = 1.0 / 120.0; let (mut n, mut frame, mut played) = (0, 0, false);
        while n < cols {
            let t = frame as f32 * dt; frame += 1;
            let mut i = Input { x: 500., y: 500., unit: 1.0, room_top: 1e6, room_left: 1e6, room_right: 1e6, hour: 0.0, ..Default::default() }; f(t, &mut i);
            if let (Some(tr), false) = (trick, played || t < 1.0) { o.play(*tr); played = true; }
            o.update(dt, &i);
            if t >= from + step * n as f32 {
                let mut c = Pixmap::new(cw, ch).unwrap(); c.fill(Color::from_rgba8(214, 220, 228, 255));
                let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8(90, 100, 120, 255);
                let at = |x: f32, y: f32| (cw as f32 * 0.5 + (x - 500.) * k, ch as f32 * 0.62 + (y - 500.) * k);
                if i.room_left < 4. { c.fill_rect(Rect::from_xywh(0., 0., cw as f32 * 0.5, ch as f32).unwrap(), &p, Transform::identity(), None); }
                if i.room_right < 4. { c.fill_rect(Rect::from_xywh(cw as f32 * 0.5, 0., cw as f32 * 0.5, ch as f32).unwrap(), &p, Transform::identity(), None); }
                let (ox, oy) = if *follow { at(500., 500.) } else { at(o.x, o.y) }; draw_owl(&mut Canvas { px: &mut c, ox, oy, k: k * o.rig.x[SIZE], alpha: 1.0 }, o.pose(), theme, &o.bits);
                p.set_color_rgba8(230, 50, 50, 255); let (px, py) = if *follow { at(500. + i.x - o.x, 500. + i.y - o.y) } else { at(i.x, i.y) }; c.fill_rect(Rect::from_xywh(px - 2., py - 2., 5., 5.).unwrap(), &p, Transform::identity(), None);
                sheet.draw_pixmap((n as u32 * cw) as i32, 0, c.as_ref(), &PixmapPaint::default(), Transform::identity(), None); n += 1;
            }
        }
        sheet.save_png(format!("{}/{}.png", arg(1).unwrap(), name.replace([' ', ','], "-"))).unwrap();
    }
}

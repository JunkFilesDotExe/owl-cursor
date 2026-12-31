//! Checks on the owl alone, on any system.
use owl::{draw::*, rig::*, CursorKind, Input, Owl, TRICKS};
use tiny_skia::Pixmap;

const DT: f32 = 1.0 / 60.0;
fn at(x: f32, y: f32) -> Input { Input { x, y, unit: 1.0, room_top: 1e6, room_right: 1e6, room_left: 1e6, hour: 0.0, ..Default::default() } }

#[test]
fn lands_on_the_pointer_and_faces_the_user() {
    for (dx, dy) in [(900., 0.), (-900., 30.), (0., -700.), (40., 700.), (12., 0.)] {
        let mut o = Owl::new(3); o.update(DT, &at(1000., 1000.));
        for _ in 0..150 { o.update(DT, &at(1000. + dx, 1000. + dy)); }
        assert!((o.x - 1000. - dx).abs() < 1.0 && (o.y - 1000. - dy).abs() < 1.0, "feet at {} {}", o.x, o.y);
        assert!(o.rig.x[YAW].sin().abs() < 0.6 && o.rig.x[YAW].cos() > 0.5, "facing {} after moving {dx},{dy}", o.rig.x[YAW]);
    }
}
#[test]
fn never_lags_when_it_is_the_pointer() {
    let mut o = Owl::new(3); let mut i = at(0., 0.); i.glued = true;
    for n in 0..200 { i.x = n as f32 * 37.0; i.y = (n * n % 91) as f32; o.update(DT, &i); assert_eq!((o.x, o.y), (i.x, i.y)); }
}
#[test]
fn falls_asleep_and_wakes() {
    let mut o = Owl::new(3); for _ in 0..60 * 45 { o.update(DT, &at(5., 5.)); }
    assert!(o.asleep() && o.rig.x[LID] > 0.95);
    for n in 0..90 { o.update(DT, &at(6. + (n / 45) as f32, 5.)); }
    assert!(!o.asleep() && o.rig.x[LID] < 0.9);
}
#[test]
fn stays_beside_the_pointer_at_the_top_edge() {
    let mut o = Owl::new(3); let mut i = at(500., 0.); i.room_top = 0.0;
    for _ in 0..180 { o.update(DT, &i); }
    assert!(o.y > 95.0 && (o.x - 500.).abs() > 40.0);
}
#[test]
fn night_owl() {
    let nods_off = |hour| { let mut o = Owl::new(3); let mut n = 0; while !o.asleep() { let mut i = at(5., 5.); i.hour = hour; o.update(DT, &i); n += 1; } n as f32 * DT };
    let (day, late) = (nods_off(13.0), nods_off(23.5)); assert!(day < 20.0 && late > 30.0, "{day} {late}");
}
#[test]
fn shaking_makes_it_dizzy_and_it_recovers() {
    let mut o = Owl::new(3); let mut most = 0.0f32;
    for n in 0..60 { o.update(DT, &at(500. + if n / 5 % 2 == 0 { 150. } else { -150. }, 500.)); most = most.max(o.rig.x[DIZZY]); }
    for _ in 0..60 { o.update(DT, &at(500., 500.)); most = most.max(o.rig.x[DIZZY]); }
    assert!(most > 0.9); for _ in 0..300 { o.update(DT, &at(500., 500.)); } assert!(o.rig.x[DIZZY] < 0.05);
}
#[test]
fn ordinary_mousing_is_neither_shaking_nor_stroking() {
    let mut s = 99u32; let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / 16777216.0 };
    let mut o = Owl::new(3); let (mut x, mut y) = (500.0f32, 500.0f32); let (mut dizzy, mut hearts) = (0, 0);
    for _ in 0..200 { // go somewhere, settle, pause: a working hour in brief
        let (tx, ty) = (rnd() * 1800., rnd() * 1000.);
        for _ in 0..25 + (rnd() * 60.0) as i32 { x += (tx - x) * 0.18; y += (ty - y) * 0.18; o.update(DT, &at(x, y)); }
        dizzy += (o.rig.x[DIZZY] > 0.3) as i32; hearts += (!o.bits.is_empty()) as i32;
    }
    assert_eq!(dizzy, 0); assert!(hearts < 60, "{hearts}");
}
#[test]
fn slow_strokes_please_it() {
    let mut o = Owl::new(3); for n in 0..60 * 6 { let t = n as f32 * DT; o.update(DT, &at(500. + (t * 5.0).sin() * 30.0, 500.)); }
    assert!(o.rig.x[LID] > 0.9 && o.y > 540.0, "lid {} y {}", o.rig.x[LID], o.y);
}
#[test]
fn typing_wakes_it_only_after_a_while() {
    let mut o = Owl::new(3); o.update(DT, &at(5., 5.)); o.play(owl::Trick::Nap);
    let type_for = |o: &mut Owl, s: f32| for n in 0..(s * 60.0) as i32 { let mut i = at(5., 5.); i.keys = (n % 9 == 0) as u8; o.update(DT, &i); };
    type_for(&mut o, 3.0); assert!(o.asleep()); type_for(&mut o, 3.0); assert!(!o.asleep());
}
/// Ten minutes of nonsense: nothing may blow up, and nothing may be cut off by the window's edge.
#[test]
fn survives_a_toddler() {
    let mut s = 12345u32; let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / 16777216.0 };
    let (k, l, t, d) = (0.5, (REACH.0 * 0.5f32).ceil(), (REACH.1 * 0.5f32).ceil(), (REACH.2 * 0.5f32).ceil());
    let mut px = Pixmap::new((l * 2.0) as u32, (t + d) as u32).unwrap();
    let (w, h) = (px.width() as usize, px.height() as usize);
    let mut o = Owl::new(77); let mut i = at(500., 500.); let (mut tx, mut ty, mut ease) = (500.0f32, 500.0f32, 0.1f32);
    let kinds = [CursorKind::Arrow, CursorKind::Hand, CursorKind::Text, CursorKind::Busy, CursorKind::Other];
    let mut worst = [0u8; 4];
    for n in 0..30000 {
        if rnd() < 0.02 { tx = rnd() * 3000.0; ty = rnd() * 2000.0; ease = 0.02 + rnd() * 0.6; }
        i.x += (tx - i.x) * ease; i.y += (ty - i.y) * ease;
        i.clicks = [(rnd() < 0.02) as u8, (rnd() < 0.02) as u8, (rnd() < 0.01) as u8]; i.wheel = if rnd() < 0.02 { rnd() * 4.0 - 2.0 } else { 0.0 };
        if rnd() < 0.03 { i.left = !i.left; } if rnd() < 0.02 { i.menu = !i.menu; } if rnd() < 0.005 { i.glued = !i.glued; }
        if rnd() < 0.01 { i.cursor = kinds[(rnd() * 5.0) as usize]; } if rnd() < 0.01 { o.play(TRICKS[(rnd() * TRICKS.len() as f32) as usize].1); }
        i.room_top = i.y; i.room_left = i.x; i.room_right = 3000.0 - i.x; i.keys = (rnd() < 0.05) as u8; i.caret = (rnd() < 0.5).then_some((tx, ty)); i.hour = n as f32 / 1250.0;
        o.update(if n % 50 == 0 { 0.05 } else { DT }, &i);
        assert!(o.rig.x.iter().all(|v| v.is_finite() && v.abs() < 200.0), "{:?}", o.rig.x);
        if n % 3 == 0 {
            px.data_mut().fill(0);
            draw_owl(&mut Canvas { px: &mut px, ox: l, oy: t, k: k * o.rig.x[SIZE], alpha: 1.0 }, o.pose(), Theme::Midnight, &[]);
            let a = |x: usize, y: usize| px.data()[(y * w + x) * 4 + 3];
            for y in 0..h { worst[0] = worst[0].max(a(0, y)); worst[1] = worst[1].max(a(w - 1, y)); }
            for x in 0..w { worst[2] = worst[2].max(a(x, 0)); worst[3] = worst[3].max(a(x, h - 1)); }
        }
    }
    assert_eq!(worst, [0; 4], "left/right/top/bottom edge touched");
}

/// The complaint was "it's like it's walking backwards". A standing foot must not slide over the ground,
/// and a lifted one must overtake the body.
#[test]
fn feet_grip_the_ground() {
    // 240 Hz screens draw every other refresh; some drivers hand out uneven frames; and 60 Hz.
    for dt in [1.0 / 120.0, 0.005, 1.0 / 60.0] { for speed in [30.0f32, 70.0, 130.0, 170.0, 230.0, 300.0] { for dir in 0..8 {
        let (s, c) = (dir as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let mut o = Owl::new(3);
        let mut was: [Option<(f32, f32)>; 2] = [None; 2]; let (mut steps, mut slid, mut body) = (0, 0.0f32, 0.0f32);
        let mut bx = (0.0, 0.0);
        for n in 0..(4.0 / dt) as i32 {
            let t = n as f32 * dt; o.update(dt, &at(1000. + c * speed * t, 1000. + s * speed * t));
            if t < 1.5 { bx = (o.x, o.y); continue; }
            let moved = ((o.x - bx.0) * c + (o.y - bx.1) * s, 0.0).0; bx = (o.x, o.y); body += moved;
            for ix in 0..2 {
                let f = foot_on_screen(o.pose(), ix == 1); let g = (o.x + f.0 * o.rig.x[SIZE], o.y - f.1 * o.rig.x[SIZE]);
                if o.planted()[ix] { if let Some(w) = was[ix] { slid = slid.max((g.0 - w.0).hypot(g.1 - w.1)); } was[ix] = Some(g); }
                else { if let Some(w) = was[ix] { let _ = w; steps += 1; } was[ix] = None; }
            }
        }
        assert!(slid < 0.35, "foot slides {slid} at speed {speed}, direction {dir}, frame {dt}");
        assert!(steps as f32 > 2.0 && body > speed, "{steps} steps at {speed}");
    } } }
}
#[test]
fn feet_swing_forwards() {
    for speed in [60.0f32, 140.0, 260.0] {
        let mut o = Owl::new(3); let dt = 1.0 / 120.0; let mut last = [0.0f32; 2]; let mut stood = [false; 2]; let (mut fwd, mut back, mut lifted) = (0, 0, 0);
        for n in 0..480 {
            o.update(dt, &at(1000. + speed * n as f32 * dt, 1000.));
            for ix in 0..2 { let r = foot_on_screen(o.pose(), ix == 1).0; if n > 200 { let d = r - last[ix]; if o.planted()[ix] { if stood[ix] && d > 0.05 { back += 1; } } else { lifted += 1; if d < -0.1 { fwd += 1; } } } last[ix] = r; stood[ix] = o.planted()[ix]; }
        }
        // Relative to the body: planted feet go back, lifted feet come forward.
        assert!(fwd * 4 < lifted && back == 0, "speed {speed}: {fwd} lifted frames moving back, {back} planted frames moving forward");
    }
}

#[test]
fn steps_alternate() {
    for speed in [45.0f32, 80.0, 120.0, 165.0] { for dir in 0..8 {
        let (s, c) = (dir as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let mut o = Owl::new(3); let dt = 1.0 / 120.0; let mut was = [true; 2]; let mut order = vec![];
        for n in 0..600 { let t = n as f32 * dt; o.update(dt, &at(1000. + c * speed * t, 1000. + s * speed * t)); let now = o.planted(); if n > 150 { for ix in 0..2 { if was[ix] && !now[ix] { order.push(ix); } } } was = now; }
        let twice = order.windows(2).filter(|w| w[0] == w[1]).count();
        assert!(order.len() > 8 && twice == 0, "speed {speed}, direction {dir}: {order:?}");
    } }
}

/// Standing, the belly hides the tops of the legs: no leg colour may show anywhere inside the body's edge.
#[test]
fn legs_come_out_from_under_the_belly() {
    use owl::{draw::*, rig::*};
    use tiny_skia::Pixmap;
    let (w, h, k) = (420u32, 420u32, 4.0);
    let shot = |x: &[f32; N]| { let mut p = Pixmap::new(w, h).unwrap(); draw_owl(&mut Canvas { px: &mut p, ox: 210., oy: 370., k, alpha: 1. }, x, Theme::Tawny, &[]); p };
    for step in 0..24 {
        let mut x = REST; x[YAW] = (step as f32 * 15.0 - 180.0).to_radians(); x[HYAW] = x[YAW];
        let standing = shot(&x);
        for f in [LFX, RFX] { x[f + 1] = 24.0; x[f + 2] = 0.0; } // the same owl with its feet pulled right up inside
        let legless = shot(&x);
        let over = standing.pixels().iter().zip(legless.pixels()).filter(|(a, b)| {
            let foot = a.red() > 0xd8 && (0x98..0xc8).contains(&a.green()) && a.blue() < 0x80;
            foot && b.alpha() == 255 && b.red() < 0xc0 && b.blue() < 0x80
        }).count();
        assert!(over == 0, "at {} degrees {over} pixels of leg lie on the body", step * 15 - 180);
    }
}
/// A frame may only be left out when every shape in it is where it was on the last frame that was drawn.
#[test]
fn leaves_out_only_frames_that_look_the_same() {
    use owl::shapes::Shapes;
    for k in [0.8f32, 1.5, 3.0] {
        let mut o = Owl::new(7); let mut i = at(500., 500.); i.unit = k; let (mut shown, mut now) = (Shapes::default(), Shapes::default());
        let mut last: Option<Look> = None; let (mut worst, mut tally) = (0.0f32, [(0, 0); 3]);
        for n in 0..240 * 45 {
            let t = n as f32 / 240.0; let part = if t < 12.0 { 0 } else if t < 20.0 { 1 } else { 2 };
            if part == 1 { i.x = 500. + ((t - 12.0) * 2.0).sin() * 200.; }
            if part == 2 && n % 360 == 0 { o.play(TRICKS[n / 360 % TRICKS.len()].1); }
            o.update(1.0 / 240.0, &i);
            let look = Look { pose: *o.pose(), at: (o.x, o.y), k: k * o.rig.x[SIZE], theme: Theme::Tawny, marker: None, solid: 255, bits: !o.bits.is_empty() };
            let same = last.as_ref().is_some_and(|l| l.same(&look)); tally[part].1 += 1;
            if !same { tally[part].0 += 1; }
            list_owl(&mut now, (900, 900), (400. + o.x - 500., 500. + o.y - 500., look.k), &look.pose, look.theme, &o.bits, None);
            assert!(now.hides.len() <= 8, "owl.hlsl has room for eight");
            if !same { std::mem::swap(&mut shown, &mut now); last = Some(look); continue; }
            // Specks that come and go at the very edge are allowed for; anything that is there must not have moved.
            if shown.list.len() != now.list.len() { continue; }
            for (a, b) in shown.list.iter().zip(&now.list) { if a.kind == b.kind { for (p, q) in a.p.iter().zip(&b.p) { worst = worst.max((p.0 - q.0).abs()).max((p.1 - q.1).abs()); } } }
        }
        println!("at {k}: frames drawn standing {:?}, walking {:?}, doing tricks {:?}; most that anything had moved: {worst:.3} px", tally[0], tally[1], tally[2]);
        assert!(worst < 0.1, "{worst}"); assert!(tally[0].0 * 10 < tally[0].1 * 6 && tally[1].0 * 10 > tally[1].1 * 6);
    }
}
/// The quick look at eight pixels at once must agree with the plain one.
#[test]
fn quick_look_agrees() {
    use owl::shapes::*; let mut r = 12345u32; let mut n = |a: f32, b: f32| { r = r.wrapping_mul(1664525).wrapping_add(1013904223); a + (b - a) * (r >> 8) as f32 / 16777216.0 };
    let (mut yes, mut no) = (0, 0);
    for i in 0..4000 {
        let mut v = |s: f32, w: f32| [n(-s, s), n(-s, s), n(-s, s), w]; let mut along = v(1.0, 0.0); along[3] = along[0] * along[0] + along[1] * along[1] + along[2] * along[2];
        let (a, b, t) = (v(1.0, 0.0), v(1.0, 0.0), v(20.0, 0.0)); let (mut at, right, down) = (v(1.0, 0.0), v(0.03, 0.0), v(0.03, 0.0)); for j in 0..3 { at[j] -= (right[j] + down[j]) * 30.0; }
        let h = Hide { at, right, down, along, toward: [t[0], t[1], t[2], n(-9.0, 9.0)], a: [a[0], a[1], a[2], n(-0.5, 1.6)], b: [b[0], b[1], b[2], n(-0.5, 1.6)], rule: [if i % 2 == 0 { LAND } else { FOOT }, n(-40.0, 10.0), 1.0, 1.0], origin: [0.0; 4] };
        let plain = (3..61).step_by(2).any(|y| (5..58).step_by(2).any(|x| { let (e, f) = h.at_pixel(x as f32 + 0.5, y as f32 + 0.5); f > 0.0 && e < 0.0 }));
        assert_eq!(h.any_shown((5, 58), (3, 61), 2), plain, "case {i}"); if plain { yes += 1 } else { no += 1 }
    }
    println!("{yes} shown, {no} hidden"); assert!(yes > 400 && no > 400);
}

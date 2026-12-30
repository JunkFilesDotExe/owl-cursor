//! Checks on the owl alone, on any system.
use owl::{draw::*, rig::*, CursorKind, Input, Owl, TRICKS};
use tiny_skia::Pixmap;

const DT: f32 = 1.0 / 60.0;
fn at(x: f32, y: f32) -> Input { Input { x, y, unit: 1.0, room_top: 1e6, room_right: 1e6, ..Default::default() } }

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
    let mut o = Owl::new(3); for _ in 0..60 * 30 { o.update(DT, &at(5., 5.)); }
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
    for n in 0..36000 {
        if rnd() < 0.02 { tx = rnd() * 3000.0; ty = rnd() * 2000.0; ease = 0.02 + rnd() * 0.6; }
        i.x += (tx - i.x) * ease; i.y += (ty - i.y) * ease;
        i.clicks = [(rnd() < 0.02) as u8, (rnd() < 0.02) as u8, (rnd() < 0.01) as u8]; i.wheel = if rnd() < 0.02 { rnd() * 4.0 - 2.0 } else { 0.0 };
        if rnd() < 0.03 { i.left = !i.left; } if rnd() < 0.02 { i.menu = !i.menu; } if rnd() < 0.005 { i.glued = !i.glued; }
        if rnd() < 0.01 { i.cursor = kinds[(rnd() * 5.0) as usize]; } if rnd() < 0.01 { o.play(TRICKS[(rnd() * 8.0) as usize].1); }
        i.room_top = i.y;
        o.update(if n % 50 == 0 { 0.05 } else { DT }, &i);
        assert!(o.rig.x.iter().all(|v| v.is_finite() && v.abs() < 200.0), "{:?}", o.rig.x);
        if n % 3 == 0 {
            px.data_mut().fill(0);
            draw_owl(&mut Canvas { px: &mut px, ox: l, oy: t, k: k * o.rig.x[SIZE], alpha: 1.0 }, &o.rig.x, Theme::Midnight, &[]);
            let a = |x: usize, y: usize| px.data()[(y * w + x) * 4 + 3];
            for y in 0..h { worst[0] = worst[0].max(a(0, y)); worst[1] = worst[1].max(a(w - 1, y)); }
            for x in 0..w { worst[2] = worst[2].max(a(x, 0)); worst[3] = worst[3].max(a(x, h - 1)); }
        }
    }
    assert_eq!(worst, [0; 4], "left/right/top/bottom edge touched");
}

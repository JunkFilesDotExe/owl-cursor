//! The empty zone around the pointer, checked on what is really painted.
use owl::{draw::*, rig::*, CursorKind, Input, Owl, Theme};
use std::f32::consts::{PI, TAU};
use tiny_skia::Pixmap;

const K: f32 = 0.74; const DT: f32 = 1.0 / 120.0;
fn at(x: f32, y: f32, zone: f32, side: f32) -> Input { Input { x, y, unit: K, room_top: 1e6, room_right: 1e6, room_left: 1e6, room_bottom: 1e6, zone, side, hour: 12.0, ..Default::default() } }
/// From the pointer to the nearest pixel of the owl.
fn nearest(o: &Owl, i: &Input) -> f32 {
    let mut p = Pixmap::new(300, 300).unwrap(); draw_owl(&mut Canvas { px: &mut p, ox: 150.0, oy: 200.0, k: K * o.rig.x[SIZE], alpha: 1.0 }, o.pose(), Theme::Snowy, &[]);
    let (px, py) = (i.x - o.x + 150.0, i.y - o.y + 200.0);
    p.pixels().iter().enumerate().filter(|(_, c)| c.alpha() > 100).map(|(n, _)| ((n % 300) as f32 + 0.5 - px).hypot((n / 300) as f32 + 0.5 - py)).fold(1e9, f32::min)
}
fn settle(o: &mut Owl, i: &Input, s: f32) { for _ in 0..(s / DT) as usize { o.update(DT, i); } }

#[test]
fn it_stands_where_it_is_told_and_leaves_the_zone_empty() {
    for zone in [10.0, 40.0, 90.0, 160.0] { for n in 0..16 {
        let side = n as f32 / 16.0 * TAU; let i = at(500.0, 500.0, zone, side); let mut o = Owl::new(3); o.place(500.0, 500.0); settle(&mut o, &i, 2.5);
        let near = nearest(&o, &i); print!("{:.0} ", near - zone); assert!(near > zone - 2.0 && near < zone + 20.0, "zone {zone}, side {n}: {near}");
        let (x, y) = (o.x - 500.0, o.y - 43.0 * K - 500.0); let a = (x.atan2(-y) - side + PI).rem_euclid(TAU) - PI; assert!(a.abs() < 0.25, "zone {zone}, side {n}: off by {a}");
    } }
}
#[test]
fn it_keeps_clear_while_the_pointer_moves() {
    // Round and round and to and fro, at the speeds of reading and aiming, with every kind of thing under the pointer.
    for (speed, most) in [(60.0, 3.0), (250.0, 6.0), (700.0, 14.0)] { for cursor in [CursorKind::Arrow, CursorKind::Text] {
        let (zone, mut o) = (40.0, Owl::new(5)); o.place(500.0, 500.0); let mut i = at(500.0, 500.0, zone, -PI / 4.0); i.cursor = cursor; settle(&mut o, &i, 2.0);
        let (mut worst, mut t) = (0.0f32, 0.0f32);
        for f in 0..3600 { t += DT; let a = t * speed / 160.0; i.x = 500.0 + 160.0 * a.sin(); i.y = 500.0 + 90.0 * (a * 1.7).sin(); o.update(DT, &i); if f % 6 == 0 { worst = worst.max(zone - nearest(&o, &i)); } }
        println!("{speed} px/s, {cursor:?}: {worst:.1} px into the zone at worst"); assert!(worst < most, "{speed}: {worst}");
    } }
}
#[test]
fn it_goes_round_where_the_screen_ends() {
    // Along all four edges of a screen and into its corners: the whole owl stays in sight.
    let (w, h, zone) = (900.0, 600.0, 50.0);
    for side in [-PI / 4.0, 0.0, PI / 2.0, PI, 4.0] {
        let mut o = Owl::new(5); o.place(450.0, 300.0); let corners = [(450.0, 300.0), (450.0, 1.0), (1.0, 1.0), (1.0, 599.0), (899.0, 599.0), (899.0, 1.0), (450.0, 1.0)];
        for c in corners.windows(2) { let n = (c[1].0 - c[0].0 as f32).hypot(c[1].1 - c[0].1 as f32) / 200.0 / DT; for s in 0..n as usize + 240 {
            let e = (s as f32 / n).min(1.0); let mut i = at(c[0].0 + (c[1].0 - c[0].0) * e, c[0].1 + (c[1].1 - c[0].1) * e, zone, side); (i.room_left, i.room_right, i.room_top, i.room_bottom) = (i.x, w - i.x, i.y, h - i.y); o.update(DT, &i);
            if s as f32 > n + 200.0 { assert!(o.x > 20.0 && o.x < w - 20.0 && o.y > 70.0 && o.y < h + 2.0, "side {side}, at {},{}: owl at {},{}", i.x, i.y, o.x, o.y); }
        } }
    }
}
#[test]
fn it_does_not_flutter_at_an_edge() {
    // A hand that trembles right where the owl has to change sides.
    let mut o = Owl::new(5); let zone = 40.0; let mut flips = 0; let mut left = None; o.place(120.0, 300.0);
    for f in 0..1200 { let x = 3.0 + 2.0 * (f as f32 * 0.4).sin(); let mut i = at(x, 300.0, zone, -PI / 2.0); (i.room_left, i.room_top, i.room_bottom) = (x, 300.0, 300.0); o.update(DT, &i); if f > 360 { let up = o.y - 43.0 * K < 300.0; if left.is_some_and(|l| l != up) { flips += 1; } left = Some(up); } }
    assert_eq!(flips, 0);
}
#[test]
fn without_a_zone_nothing_changes() {
    let (mut a, mut b) = (Owl::new(9), Owl::new(9));
    for f in 0..2400 { let t = f as f32 * DT; let mut i = at(500.0 + 200.0 * (t * 2.0).sin(), 500.0, 0.0, 1.0); a.update(DT, &i); i.side = 4.0; i.room_bottom = 0.0; b.update(DT, &i); assert_eq!((a.x, a.y), (b.x, b.y)); }
    settle(&mut a, &at(300.0, 300.0, 0.0, 0.0), 2.0); assert!((a.x - 300.0).abs() < 1.0 && (a.y - 300.0).abs() < 1.0);
}

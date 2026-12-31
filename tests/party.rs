//! The holidays: when they are, and what the owl does.
use owl::{calendar::*, draw::*, rig::*, Act, CursorKind, Hat, Input, Owl, TRICKS};
use tiny_skia::Pixmap;

const DT: f32 = 1.0 / 60.0;
fn at(x: f32, y: f32) -> Input { Input { x, y, unit: 1.0, room_top: 1e6, room_right: 1e6, room_left: 1e6, ..Default::default() } }
fn when(s: &str) -> Clock { Clock::parse(s).unwrap() }

#[test]
fn the_calendar() {
    for (d, hat) in [("2026-12-14", Hat::None), ("2026-12-15", Hat::Winter), ("2026-12-30", Hat::Winter), ("2026-12-31", Hat::Party), ("2027-01-01", Hat::Party), ("2027-01-14", Hat::Party), ("2027-01-15", Hat::None), ("2027-07-01", Hat::None)] { assert_eq!(when(&format!("{d} 12:00:00")).hat(), hat, "{d}"); }
    let cue = |s: &str, done| when(s).cue(done);
    assert_eq!(cue("2026-12-31 23:59:49", 0), Cue::Nothing); assert_eq!(cue("2026-12-31 23:59:50", 0), Cue::Count(10)); assert_eq!(cue("2026-12-31 23:59:59", 2026), Cue::Count(1));
    assert_eq!(cue("2027-01-01 00:00:00", 2026), Cue::Midnight(2027)); assert_eq!(cue("2027-01-01 00:00:03", 2026), Cue::Missed(2027)); assert_eq!(cue("2027-01-14 23:59:59", 0), Cue::Missed(2027));
    assert_eq!(cue("2027-01-15 00:00:00", 0), Cue::Nothing); assert_eq!(cue("2027-01-01 00:00:00", 2027), Cue::Nothing); assert_eq!(cue("2027-01-05 10:00:00", 2027), Cue::Nothing);
    assert_eq!(cue("2027-12-31 23:59:55", 2027), Cue::Count(5)); // and again next year
    assert_eq!(when("2026-12-31 23:59:50").later(11.0), when("2027-01-01 00:00:01")); assert_eq!(when("2028-02-28 23:00:00").later(7200.0), when("2028-02-29 01:00:00"));
    for bad in ["", "2026-12-31", "2026-12-31 23:59", "x-1-1 0:0:0"] { assert_eq!(Clock::parse(bad), None); }
}
#[test]
fn midnight() {
    let mut o = Owl::new(3); let i = at(500., 500.); o.hat = Hat::Party; for _ in 0..60 * 50 { o.update(DT, &i); } assert!(o.asleep());
    for n in (1..=10).rev() { for _ in 0..60 { o.count(n); o.update(DT, &i); } assert!(!o.asleep() && o.pose()[SAYS] == n as f32 && o.pose()[BOARD] > 0.9, "{n}"); }
    o.midnight(2027); let (mut rockets, mut sparks, mut n) = (0, 0, 0);
    while o.act().is_some() { o.update(DT, &i); assert_eq!((o.act().unwrap_or(Act::Midnight), o.pose()[SAYS]), (Act::Midnight, 2027.0)); rockets = rockets.max(o.bits.iter().filter(|b| matches!(b.kind, Bit::Rocket)).count()); sparks = sparks.max(o.bits.iter().filter(|b| matches!(b.kind, Bit::Spark(_))).count()); n += 1; assert!(n < 1000); }
    assert!(rockets > 0 && sparks > 30); for _ in 0..60 * 6 { o.update(DT, &i); } assert!(o.bits.iter().all(|b| matches!(b.kind, Bit::Feather | Bit::Pellet)) && o.rig.x[BOARD].abs() < 0.02 && o.reach() == REACH);
}
#[test]
fn found_in_the_new_year() {
    let mut o = Owl::new(3); o.hat = Hat::Party; o.place(500., 500.); o.sleep_it_off(2031, true);
    for _ in 0..60 * 60 * 20 { o.update(DT, &at(500., 500.)); } assert!(o.asleep() && o.act() == Some(Act::Found) && o.bits.len() > 40, "it waits for somebody");
    let (mut acts, mut t, mut horn) = (vec![], 0.0, 0.0f32);
    while o.act().is_some() {
        t += DT; o.update(DT, &at(500. + (t * 90.0).min(200.0), 500.)); if let Some(a) = o.act() { if acts.last() != Some(&a) { acts.push(a); } } horn = horn.max(o.rig.x[HORN]);
        if t < 2.0 { assert!(o.asleep() && (o.x - 500.0).abs() < 1.0, "it sleeps on for a moment"); } assert!(t < 20.0);
    }
    assert_eq!(acts, [Act::Found, Act::Startled, Act::Toot, Act::Show]); assert!(horn > 1.7 && o.pose()[SAYS] == 2031.0); for _ in 0..360 { o.update(DT, &at(700., 500.)); } assert!((o.x - 700.0).abs() < 1.0 && o.rig.x[HORN].abs() < 0.02);
}
/// Whatever the hand does meanwhile, nothing blows up and nothing is cut off by the window's edge.
#[test]
fn a_toddler_at_the_party() {
    let mut s = 4321u32; let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / 16777216.0 }; let k = 0.5; let mut o = Owl::new(77); let mut i = at(500., 500.); let (mut tx, mut ty, mut ease) = (500.0f32, 500.0f32, 0.1f32); let mut worst = [0u8; 4]; let mut most = 0; let mut acts = [0; 6];
    for n in 0..36000 {
        if rnd() < 0.02 { tx = rnd() * 3000.0; ty = rnd() * 2000.0; ease = 0.02 + rnd() * 0.6; } i.x += (tx - i.x) * ease; i.y += (ty - i.y) * ease;
        i.clicks = [(rnd() < 0.02) as u8, (rnd() < 0.02) as u8, (rnd() < 0.01) as u8]; i.wheel = if rnd() < 0.02 { rnd() * 4.0 - 2.0 } else { 0.0 }; if rnd() < 0.03 { i.left = !i.left; } if rnd() < 0.02 { i.menu = !i.menu; } if rnd() < 0.005 { i.glued = !i.glued; }
        if rnd() < 0.01 { i.cursor = [CursorKind::Arrow, CursorKind::Hand, CursorKind::Text, CursorKind::Busy][(rnd() * 4.0) as usize]; } if rnd() < 0.01 { o.play(TRICKS[(rnd() * TRICKS.len() as f32) as usize].1); }
        i.room_top = i.y; i.room_left = i.x; i.room_right = 3000.0 - i.x; i.second = n as f32 * DT % 60.0;
        o.snows = n / 700 % 2 == 0; if rnd() < 0.002 { o.tangle(); }
        o.hat = [Hat::Winter, Hat::Party, Hat::None][n / 1500 % 3];
        if o.act().is_none() && rnd() < 0.004 { match (rnd() * 3.0) as u32 { 0 => o.midnight(2027), 1 => o.sleep_it_off(2027, rnd() < 0.5), _ => o.count(10) } } else if o.act() == Some(Act::Count) && rnd() < 0.005 { o.midnight(2027); } else if rnd() < 0.0003 { o.stop_party(); }
        o.update(if n % 50 == 0 { 0.05 } else { DT }, &i); assert!(o.rig.x.iter().all(|v| v.is_finite() && v.abs() < 200.0), "{:?}", o.rig.x); most = most.max(o.bits.len()); if let Some(a) = o.act() { acts[a as usize] += 1; }
        if n % 3 == 0 {
            let r = o.reach(); let (l, t, d) = ((r.0 * k).ceil(), (r.1 * k).ceil(), (r.2 * k).ceil()); let mut px = Pixmap::new((l * 2.0) as u32, (t + d) as u32).unwrap(); let (w, h) = (px.width() as usize, px.height() as usize);
            draw_owl(&mut Canvas { px: &mut px, ox: l, oy: t, k: k * o.rig.x[SIZE], alpha: 1.0 }, o.pose(), Theme::Midnight, &o.bits.iter().copied().filter(|b| matches!(b.kind, Bit::Rocket | Bit::Spark(_))).collect::<Vec<_>>());
            let a = |x: usize, y: usize| px.data()[(y * w + x) * 4 + 3]; for y in 0..h { worst[0] = worst[0].max(a(0, y)); worst[1] = worst[1].max(a(w - 1, y)); } for x in 0..w { worst[2] = worst[2].max(a(x, 0)); worst[3] = worst[3].max(a(x, h - 1)); }
        }
    }
    println!("at most {most} pieces, frames in each act {acts:?}"); assert!(acts.iter().all(|n| *n > 0)); assert_eq!(worst, [0; 4], "left/right/top/bottom edge touched"); assert!(most < 900);
}

#[test]
fn snow_settles_until_it_moves() {
    let mut o = Owl::new(3); o.snows = true; let i = at(500., 500.); for _ in 0..60 * 25 { o.update(DT, &i); } let some = o.pose()[SNOW]; assert!(some > 0.3 && o.bits.iter().any(|b| matches!(b.kind, Bit::Flake)), "{some}");
    for _ in 0..60 * 60 { o.update(DT, &i); } assert!(o.pose()[SNOW] == 1.0 && o.asleep());
    // Shaken: all of it flies off at once.
    for n in 0..60 { o.update(DT, &at(500. + if n / 5 % 2 == 0 { 150. } else { -150. }, 500.)); } assert!(o.pose()[SNOW] < 0.05); for _ in 0..120 { o.update(DT, &i); } assert!(o.bits.iter().all(|b| !matches!(b.kind, Bit::Clump)));
    // And none falls outside the holidays, over a menu, or during the party.
    let mut o = Owl::new(3); for _ in 0..60 * 30 { o.update(DT, &i); } assert_eq!(o.pose()[SNOW], 0.0);
}
#[test]
fn it_gets_out_of_the_lights() {
    let mut o = Owl::new(3); let i = at(500., 500.); for _ in 0..60 { o.update(DT, &i); } assert!(o.tangle() && !o.tangle()); let (mut n, mut most) = (0, 0.0f32);
    while o.is_tangled() { o.update(DT, &i); most = most.max(o.pose()[TANGLE]); n += 1; assert!(n < 600); } assert!(most > 0.97 && o.just_freed() && !o.just_freed()); for _ in 0..180 { o.update(DT, &i); } assert!(o.pose()[TANGLE].abs() < 0.01);
    // Midnight does not wait for that.
    assert!(o.tangle()); for _ in 0..30 { o.update(DT, &i); } o.midnight(2027); o.update(DT, &i); assert!(!o.is_tangled() && !o.tangle());
}

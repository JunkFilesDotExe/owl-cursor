//! The free owl, in made-up worlds.
use owl::{roam::*, *};

const DT: f32 = 1.0 / 60.0;
fn screen() -> Screen { Screen { all: Area { l: 0., t: 0., r: 1920., b: 1080. }, work: Area { l: 0., t: 0., r: 1920., b: 1032. }, tray: Some(1650.), unit: 0.74 } }
fn win(id: isize, l: f32, t: f32, r: f32, b: f32) -> Window { Window { id, at: Area { l, t, r, b }, hosts: true, active: id == 1 } }
struct Life { owl: Owl, roam: Roam, ball: Ball, t: f32, idle: f32, tricks: Vec<(f32, Trick)>, rested: f32, asleep: f32, played: f32, flights: u32 }
impl Life {
    fn new(seed: u32) -> Life { let mut owl = Owl::new(seed); owl.place(960., 500.); Life { owl, roam: Roam::new((960., 500.), seed), ball: Ball { x: 900., y: 700., speed: 0. }, t: 0., idle: 0., tricks: vec![], rested: 0., asleep: 0., played: 0., flights: 0 } }
    fn live(&mut self, w: &World, s: f32, mut look: impl FnMut(&Life)) {
        for _ in 0..(s / DT) as usize {
            let was = self.owl.gait; let a = Around { world: w, pointer: (300., 300.), idle: self.idle, ball: Some(self.ball) }; if let Some(t) = self.roam.step(DT, &a, &self.owl) { self.tricks.push((self.t, t)); self.owl.play(t); }
            let (x, y) = self.roam.point(); self.owl.update(DT, &Input { x, y, unit: 0.74, free: true, fit: self.roam.fit, room_top: 1e6, room_left: 1e6, room_right: 1e6, hour: 12., ..Default::default() }); self.t += DT;
            // The ball, without the walls.
            let (dx, dy) = (self.ball.x - self.owl.x, self.ball.y - self.owl.y); let d = dx.hypot(dy); if d < 18.0 { self.ball.speed = 420.0; } if self.ball.speed > 4.0 { let v = self.ball.speed; self.ball.x = (self.ball.x + dx / d.max(1.) * v * DT).clamp(20., 1900.); self.ball.y = (self.ball.y + dy / d.max(1.) * v * DT).clamp(20., 1010.); self.ball.speed *= (-1.5 * DT).exp(); } else { self.ball.speed = 0.; }
            self.rested += if self.roam.resting() { DT } else { 0. }; self.asleep += if self.owl.asleep() { DT } else { 0. }; self.played += if self.roam.plays() { DT } else { 0. }; if self.owl.gait == brain::Gait::Fly && was != brain::Gait::Fly { self.flights += 1; } look(self);
        }
    }
}

#[test]
fn an_empty_desktop_is_a_playground() {
    let w = World::new(&[], &[screen()]); assert!(w.floors.len() == 1); let (mut seen, mut far) = ((9e9f32, -9e9f32), 0.0f32);
    for seed in 1..5 { let mut l = Life::new(seed); l.live(&w, 900., |l| { if l.t > 5. { seen = (seen.0.min(l.owl.x), seen.1.max(l.owl.x)); far = far.max((10.0 - l.owl.x).max(l.owl.x - 1910.).max(l.owl.y - 1036.)); } });
        let part = |s: f32| s / l.t * 100.; println!("seed {seed}: rests {:.0}%, asleep {:.0}%, plays {:.0}%, {} flights in 15 minutes, {} tricks", part(l.rested), part(l.asleep), part(l.played), l.flights, l.tricks.len());
        assert!((35.0..85.0).contains(&part(l.rested)) && l.played > 5. && l.tricks.iter().any(|t| t.1 == Trick::Pounce)); }
    assert!(seen.0 < 500. && seen.1 > 1400. && far <= 0., "{seen:?} {far}");
}
#[test]
fn it_stays_on_edges_and_off_the_work() {
    // The window in front, one behind it, one that is hidden by both, and the taskbar.
    let front = win(1, 400., 300., 1300., 900.); let w = World::new(&[front, win(2, 900., 420., 1700., 980.), win(3, 500., 500., 1200., 800.)], &[screen()]);
    println!("{:?}", w.ledges); assert!(w.floors.is_empty() && !w.ledges.iter().any(|l| l.id == 3)); let behind = w.ledges.iter().find(|l| l.id == 2).unwrap(); assert!(behind.from > 1300. && behind.to < 1600.);
    let mut on = std::collections::HashSet::new();
    for seed in 1..6 { let mut l = Life::new(seed * 7); l.live(&w, 900., |l| if l.t > 4. && l.owl.gait == brain::Gait::Stand && l.roam.resting() { on.insert(l.owl.y.round() as i32);
            let (x, y) = (l.owl.x, l.owl.y); assert!(!(x > 400. && x < 1300. && y > 310. && y < 900.), "in front of the work: {x},{y}"); });
        println!("seed {seed}: rests {:.0}%, asleep {:.0}%, {} flights in 15 minutes", l.rested / 9., l.asleep / 9., l.flights); assert!(l.rested > 720. && l.flights < 12); }
    println!("{on:?}"); assert!(on.iter().any(|y| (y - 300).abs() < 3) && on.iter().any(|y| (y - 420).abs() < 3) && on.iter().any(|y| (y - 1032).abs() < 3));
}
#[test]
fn it_flies_off_when_its_window_goes() {
    let a = win(1, 400., 300., 1300., 900.); let one = World::new(&[a], &[screen()]);
    for (what, two) in [("closed", World::new(&[], &[screen()])), ("moved", World::new(&[win(1, 420., 380., 1320., 980.)], &[screen()])), ("maximised", World::new(&[win(1, -8., -8., 1928., 1040.)], &[screen()])), ("covered", World::new(&[win(4, 200., 100., 1700., 1000.), a], &[screen()]))] { for seed in 1..9 {
        let mut l = Life::new(seed); while l.roam.perch() != Some(1) || !l.roam.resting() { l.live(&one, 1., |_| {}); assert!(l.t < 4000.); }
        l.live(&one, 1.5, |_| {}); let y = l.owl.y; assert!((y - 300.).abs() < 3., "{y}"); l.live(&two, 4.0, |_| {}); let (x, y) = (l.owl.x, l.owl.y); println!("{what}: to {x:.0},{y:.0}, size {:.2}", l.owl.rig.x[rig::SIZE]);
        assert!(match what { "closed" => true, "maximised" => y > 1070. && (1500.0..1650.0).contains(&x) && l.owl.rig.x[rig::SIZE] < 0.7, "moved" => (y - 380.).abs() < 3. || (y - 1032.).abs() < 3., _ => (y - 100.).abs() < 3. || (y - 1032.).abs() < 3. });
    } }
}
#[test]
fn it_sleeps_when_nobody_is_there_and_hides_from_films() {
    let w = World::new(&[], &[screen()]); let mut l = Life::new(3); l.live(&w, 60., |_| {}); l.idle = 200.; l.live(&w, 200., |_| {}); let (f, a) = (l.flights, l.asleep); l.live(&w, 600., |_| {}); assert!(l.flights == f && l.asleep - a > 595., "{} {}", l.flights - f, l.asleep - a);
    let film = World::new(&[win(1, 0., 0., 1920., 1080.)], &[screen()]); l.idle = 0.; l.live(&film, 1., |_| {}); assert!(l.roam.gone); l.live(&w, 3., |_| {}); assert!(!l.roam.gone);
}
#[test]
fn it_uses_the_free_screen() {
    let s2 = Screen { all: Area { l: 1920., t: 0., r: 4480., b: 1440. }, work: Area { l: 1920., t: 0., r: 4480., b: 1380. }, tray: None, unit: 1.1 }; let w = World::new(&[win(1, -8., -8., 1928., 1040.)], &[screen(), s2]);
    let mut l = Life::new(11); let mut there = 0; l.live(&w, 300., |l| if l.t > 6. && l.owl.x > 1920. { there += 1; }); assert!(there as f32 * DT > 290., "{there}");
}

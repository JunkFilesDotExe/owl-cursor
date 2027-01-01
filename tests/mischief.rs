//! The free owl up to no good, in made-up worlds: every prank does what it says, and the limits hold.
use owl::{mischief::*, roam::*, *};

const DT: f32 = 1.0 / 60.0; const U: f32 = 0.74;
fn screen() -> Screen { Screen { all: Area { l: 0., t: 0., r: 1920., b: 1080. }, work: Area { l: 0., t: 0., r: 1920., b: 1032. }, tray: Some(1650.), unit: U } }
fn desk() -> World { World::new(&[Window { id: 1, at: Area { l: 400., t: 200., r: 1500., b: 900. }, hosts: true, active: true }], &[screen()]) }
struct Life { owl: Owl, mind: Mischief, pointer: (f32, f32), pull: (f32, f32), pressed: bool, reach: bool, idle: f32, typing: bool, busy: bool, notes: usize, t: f32, deeds: Vec<(f32, Deed)>, began: Vec<(f32, Prank)>, far: f32 }
impl Life {
    fn new(seed: u32, level: Level) -> Life { let mut owl = Owl::new(seed); owl.place(960., 500.); let mut mind = Mischief::new(seed); mind.level = level; Life { owl, mind, pointer: (1200., 700.), pull: (0., 0.), pressed: false, reach: true, idle: 0., typing: false, busy: false, notes: 0, t: 0., deeds: vec![], began: vec![], far: 0. } }
    /// One frame. The pointer goes along once the owl has it.
    fn step(&mut self, w: &World) -> bool {
        let s = Scene { world: w, pointer: self.pointer, pull: self.pull, pressed: self.pressed, in_reach: self.reach, idle: self.idle, typing: self.typing, busy: self.busy, unit: U, notes: self.notes, note: (310., 250.) };
        let was = self.mind.prank; let mut deeds = vec![]; let on = self.mind.step(DT, &s, &self.owl, &mut deeds); if let (None, Some(p)) = (was, self.mind.prank) { self.began.push((self.t, p)); }
        for a in deeds { match a { Deed::Trick(t) => self.owl.play(t), Deed::LetGo => self.mind.released(), _ => {} } self.deeds.push((self.t, a)); }
        let (x, y) = if on { self.mind.point() } else { (self.owl.x, self.owl.y) };
        self.owl.update(DT, &Input { x, y, unit: U, free: true, fit: 1.0, carry: self.mind.holds, room_top: 1e6, room_left: 1e6, room_right: 1e6, hour: 12., ..Default::default() }); self.t += DT;
        if self.mind.holds { self.pointer = (self.owl.x, self.owl.y); } assert!(self.owl.x.is_finite()); if on && self.mind.prank != Some(Prank::Note) { self.far = self.far.max(-self.owl.x).max(self.owl.x - 1920.).max(-self.owl.y).max(self.owl.y - 1080.); } on
    }
    fn begin(&mut self, w: &World, p: Prank) { let s = Scene { world: w, pointer: self.pointer, pull: (0., 0.), pressed: false, in_reach: true, idle: 0., typing: false, busy: false, unit: U, notes: 0, note: (310., 250.) }; assert!(self.mind.begin(p, &s, &self.owl)); }
    fn until(&mut self, w: &World, s: f32, mut f: impl FnMut(&Life) -> bool) -> f32 { let t = self.t; while !f(self) { assert!(self.t - t < s, "waited in vain, {:?} at {:?}", self.mind.prank, (self.owl.x, self.owl.y)); self.step(w); } self.t - t }
}

#[test]
fn a_good_owl_does_nothing_of_the_kind() {
    let w = desk(); let mut l = Life::new(3, Level::Good); for _ in 0..60 * 1200 { assert!(!l.step(&w)); } assert!(l.deeds.is_empty());
}
#[test]
fn every_level_has_its_own() {
    let w = desk();
    for (level, most, kinds) in [(Level::Cheeky, 24, 3), (Level::Menace, 75, 5)] { for seed in 1..5 {
        let mut l = Life::new(seed, level); for _ in 0..60 * 900 { l.step(&w); } let mut k: Vec<_> = l.began.iter().map(|b| format!("{:?}", b.1)).collect(); println!("{level:?} {seed}: {} in 15 minutes, the first after {:.0} s", k.len(), l.began[0].0); let n = k.len(); k.sort(); k.dedup();
        assert!(k.len() == kinds && n <= most && n >= most / 3, "{k:?} {n}"); assert!(l.far < 30., "off the screen by {}", l.far);
    } }
}
#[test]
fn it_gives_the_pointer_back() {
    let w = desk();
    for seed in 1..12 { for level in [Level::Cheeky, Level::Menace] {
        // Nobody does anything about it.
        let mut l = Life::new(seed, level); l.begin(&w, Prank::Grab); let took = l.until(&w, 9., |l| l.mind.holds); let at = l.pointer; let mut far = 0.0f32; let kept = l.until(&w, 8.3, |l| { far = far.max((l.pointer.0 - at.0).hypot(l.pointer.1 - at.1)); !l.mind.holds }); println!("{level:?} {seed}: caught after {took:.1} s, kept for {kept:.1} s, {far:.0} px away");
        if level == Level::Menace { assert!(kept > 7. && far > 400.); } else { assert!(kept < 2.5 && far < 260.); }
        // A click is enough, and so is a good shake. Going on slowly is not.
        let mut l = Life::new(seed, level); l.begin(&w, Prank::Grab); l.until(&w, 9., |l| l.mind.holds); l.pressed = true; l.step(&w); assert!(!l.mind.holds && l.deeds.iter().any(|a| a.1 == Deed::LetGo));
        let mut l = Life::new(seed, level); l.begin(&w, Prank::Grab); l.until(&w, 9., |l| l.mind.holds); let t = l.t; let mut n = 0; while l.mind.holds { n += 1; l.pull = (if n / 6 % 2 == 0 { 34. } else { -34. }, 3.); l.step(&w); } let s = l.t - t; println!("  shaken loose after {s:.2} s"); assert!(s < 0.9); l.pull = (0., 0.); l.until(&w, 6., |l| !l.mind.busy());
    }
    let mut l = Life::new(seed, Level::Menace); l.begin(&w, Prank::Grab); l.until(&w, 9., |l| l.mind.holds); l.pull = (4., 0.); let t = l.until(&w, 9., |l| !l.mind.holds); assert!(t > 5., "{t}"); }
}
#[test]
fn it_knows_when_to_stop() {
    let w = desk();
    // No pointer in reach, and a chase ends by itself.
    let mut l = Life::new(5, Level::Menace); l.begin(&w, Prank::Grab); l.reach = false; l.until(&w, 3., |l| !l.mind.busy()); assert!(!l.deeds.iter().any(|a| a.1 == Deed::LetGo));
    // A film, or the settings: all of it is over at once, and nothing new begins.
    for p in PRANKS { let mut l = Life::new(6, Level::Menace); l.begin(&w, p); for _ in 0..100 { l.step(&w); } l.busy = true; assert!(!l.step(&w) && !l.mind.holds && !l.mind.busy()); for _ in 0..60 * 200 { assert!(!l.step(&w)); } }
    // Nobody there, or a cheeky one while somebody types.
    for (idle, typing, level) in [(90., false, Level::Menace), (30., false, Level::Cheeky), (0., true, Level::Cheeky)] { let mut l = Life::new(7, level); (l.idle, l.typing) = (idle, typing); for _ in 0..60 * 400 { assert!(!l.step(&w)); } }
    let mut l = Life::new(7, Level::Menace); l.typing = true; l.until(&w, 60., |l| l.mind.busy());
    // No more than three notes. And a click on it drives it away.
    let mut l = Life::new(8, Level::Menace); l.notes = 3; for _ in 0..60 * 900 { l.step(&w); } assert!(!l.began.iter().any(|b| b.1 == Prank::Note));
    let mut l = Life::new(9, Level::Menace); l.begin(&w, Prank::Mud); for _ in 0..180 { l.step(&w); } l.mind.shoo(); l.until(&w, 2., |l| !l.mind.busy()); assert!(l.deeds.iter().any(|a| a.1 == Deed::Mud(false)));
}
#[test]
fn a_film_has_the_screen_to_itself() {
    let w = World::new(&[Window { id: 1, at: Area { l: 0., t: 0., r: 1920., b: 1080. }, hosts: false, active: true }], &[screen()]); assert!(w.film && w.yards.is_empty()); let mut l = Life::new(2, Level::Menace); for _ in 0..60 * 300 { assert!(!l.step(&w)); }
}
#[test]
fn a_note_comes_in_from_the_outer_side() {
    let two = Screen { all: Area { l: 1920., t: 0., r: 3840., b: 1080. }, work: Area { l: 1920., t: 0., r: 3840., b: 1032. }, tray: None, unit: U }; let w = World::new(&[], &[screen(), two]);
    for seed in 1..9 { let mut l = Life::new(seed, Level::Menace); l.owl.place(1700., 500.); l.begin(&w, Prank::Note); l.until(&w, 30., |l| !l.mind.busy()); let side = l.deeds.iter().find_map(|a| if let Deed::Fetch(s) = a.1 { Some(s) } else { None }); assert_eq!(side, Some(-1.0)); assert!(l.owl.x > 300. && l.owl.x < 1300., "{}", l.owl.x); }
}
#[test]
fn to_bed_means_to_bed() {
    let w = desk(); let mut owl = Owl::new(4); owl.place(700., 300.); let mut roam = Roam::new((700., 300.), 4); roam.bed = true; let mut slept = 0.0;
    for i in 0..60 * 600 { if let Some(t) = roam.step(DT, &Around { world: &w, pointer: (300., 300.), idle: 0., ball: None }, &owl) { owl.play(t); } let (x, y) = roam.point(); owl.update(DT, &Input { x, y, unit: U, free: true, fit: roam.fit, room_top: 1e6, room_left: 1e6, room_right: 1e6, hour: 23., ..Default::default() }); if i > 60 * 8 { assert!(owl.asleep() && roam.sits_in_a_corner(&w), "{i}"); } if owl.asleep() { slept += DT; } }
    println!("asleep for {slept:.0} of 600 s"); roam.bed = false; roam.resume((owl.x, owl.y)); for _ in 0..60 * 20 { roam.step(DT, &Around { world: &w, pointer: (300., 300.), idle: 0., ball: None }, &owl); let (x, y) = roam.point(); owl.update(DT, &Input { x, y, unit: U, free: true, fit: roam.fit, hour: 23., ..Default::default() }); } assert!(!roam.sits_in_a_corner(&w));
}

//! What the owl writes and draws in the little windows that it drags in. It writes small, and draws as well as it can.
use tiny_skia::*;

/// The same thing in English and in Russian. What the drawing of the same number shows goes with it.
pub const NOTES: [(&str, &str); 12] = [
    ("your code is bad.\ni sat on it.", "твой код плохой.\nя на нём посидела."),
    ("this is mine now.", "это теперь моё."),
    ("self-portrait\n(i am taller)", "автопортрет\n(я выше)"),
    ("your work since\ni came here:", "твоя работа\nс тех пор, как я тут:"),
    ("to do:\n1. nap\n2. your pointer\n3. nap", "дела на сегодня:\n1. поспать\n2. твоя стрелка\n3. поспать"),
    ("i tried your mouse.\n2/10, no tail.", "я попробовала мышь.\n2/10, хвоста нет."),
    ("it is dark outside.\nwhy are YOU awake?", "на улице темно.\nа ТЫ чего не спишь?"),
    ("someone walked\nall over your screen.\nnot me.", "кто-то наследил\nна экране.\nне я."),
    ("lost: one feather.\nif found, keep it.\ni have more.", "потеряно перо.\nнашедшему: оставь\nсебе, у меня ещё есть."),
    ("how humans work:", "как работают люди:"),
    ("WANTED\nsnacks. any.\nreward: i stop.", "РАЗЫСКИВАЮТСЯ\nвкусняшки. любые.\nнаграда: я перестану."),
    ("hoot.", "ух."),
];
/// The size of the paper, for a screen without scaling, and the strip at the bottom that is for the drawing.
pub const SIZE: (f32, f32) = (296.0, 214.0);
pub fn strip(n: usize) -> (f32, f32) { let lines = NOTES[n].0.lines().count() as f32; let top = 16.0 + lines * 30.0; (top, SIZE.1 - top - 8.0) }

const INK: u32 = 0x3a3550; const RED: u32 = 0xd1495b; const MUD: u32 = 0x7a5636; const GOLD: u32 = 0xe9a91f;
struct Pen<'a> { to: &'a mut Pixmap, k: f32, x: f32, y: f32, seed: u32 }
impl Pen<'_> {
    fn shake(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; ((self.seed >> 8) as f32 / 16777216.0 - 0.5) * 1.6 }
    /// A line by hand, or rather by foot.
    fn line(&mut self, pts: &[(f32, f32)], w: f32, rgb: u32) {
        let mut b = PathBuilder::new(); let mut was = None;
        for p in pts { let q = (self.x + p.0 + self.shake(), self.y + p.1 + self.shake()); match was { None => b.move_to(q.0, q.1), Some((x, y)) => { let m = ((x + q.0) * 0.5 + self.shake(), (y + q.1) * 0.5 + self.shake()); b.quad_to(m.0, m.1, q.0, q.1); } } was = Some(q); }
        let Some(path) = b.finish() else { return }; let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
        self.to.stroke_path(&path, &p, &Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, Transform::from_scale(self.k, self.k), None);
    }
    fn ring(&mut self, x: f32, y: f32, rx: f32, ry: f32, w: f32, rgb: u32) { let pts: Vec<_> = (0..20).map(|i| { let a = i as f32 / 18.2 * std::f32::consts::TAU - 1.2; (x + a.cos() * rx, y + a.sin() * ry) }).collect(); self.line(&pts, w, rgb); }
    fn dot(&mut self, x: f32, y: f32, r: f32, rgb: u32) { self.line(&[(x, y), (x + 0.1, y)], r * 2.0, rgb); }
    /// How an owl sees itself. `x`, `y`: its feet; about 60 high.
    fn me(&mut self, x: f32, y: f32, k: f32) {
        let at = |a: f32, b: f32| (x + a * k, y - b * k); let w = 2.4;
        self.line(&[at(-19., 8.), at(-22., 30.), at(-20., 50.), at(-24., 66.), at(-10., 58.), at(10., 58.), at(24., 66.), at(20., 50.), at(22., 30.), at(19., 8.), at(0., 2.), at(-19., 8.)], w, INK);
        for s in [-1.0, 1.0] { let (a, b) = at(s * 9.0, 44.); self.ring(a, b, 7.5 * k, 7.5 * k, 2.0, INK); self.dot(a + s, b, 2.4 * k, INK); let (c, d) = (at(s * 7.0, 2.), at(s * 7.0, -4.)); self.line(&[c, d], w, GOLD); self.line(&[at(s * 20., 32.), at(s * 27., 18.), at(s * 20., 12.)], 2.0, INK); }
        self.line(&[at(-3., 37.), at(0., 31.), at(3., 37.)], 2.4, GOLD); for (a, b) in [(-6., 22.), (4., 24.), (-1., 14.)] { self.line(&[at(a, b), at(a + 2.5, b - 3.), at(a + 5., b)], 1.6, INK); }
    }
    fn arrow(&mut self, x: f32, y: f32, k: f32) { let at = |a: f32, b: f32| (x + a * k, y + b * k); self.line(&[at(0., 0.), at(0., 30.), at(7., 24.), at(12., 35.), at(17., 33.), at(12., 22.), at(21., 21.), at(0., 0.)], 2.4, INK); }
    fn print(&mut self, x: f32, y: f32, a: f32) { let (s, c) = a.sin_cos(); for (p, q) in [(-5., -8.), (2., -10.), (7., -5.), (0., 7.)] { self.line(&[(x, y), (x + p * c - q * s, y + p * s + q * c)], 3.0, MUD); } }
}
/// The drawing for note `n`, `k` pixels for each of the paper's.
pub fn draw(to: &mut Pixmap, n: usize, k: f32) {
    let (top, h) = strip(n); let w = SIZE.0; let (m, low) = (w * 0.5, h - 8.0); let mut p = Pen { to, k, x: 0.0, y: top, seed: 77 + n as u32 * 131 };
    match n {
        0 => { for (i, (x, l, c)) in [(36., 62., 0x5b7fd1), (50., 92., 0x3f9c6d), (64., 150., INK), (50., 180., RED), (36., 226., 0x5b7fd1)].into_iter().enumerate() { let y = low - 48. + i as f32 * 12.; p.line(&[(x, y), (x + l * 0.5, y + 1.), (x + l, y)], 2.4, c); } p.me(m + 46., low - 28., 1.1); }
        1 => { let y = h * 0.5 + 34.0; p.me(m - 52., y + 10., 1.35); p.arrow(m + 2., y - 34., 1.1); p.line(&[(m - 18., y - 24.), (m - 6., y - 30.), (m + 2., y - 26.)], 2.6, INK); p.ring(m + 12., y - 14., 30., 36., 2.2, RED); p.line(&[(m + 88., y - 62.), (m + 50., y - 38.)], 2.2, RED); p.line(&[(m + 62., y - 38.), (m + 50., y - 38.), (m + 54., y - 50.)], 2.2, RED); }
        2 => { p.me(m, low - 2., (h - 22.) / 66.); p.line(&[(m - 62., low), (m + 62., low + 1.)], 2.0, 0x3f9c6d); for s in [-52., -44., 47., 56.] { p.line(&[(m + s, low), (m + s + 3., low - 9.)], 2.0, 0x3f9c6d); } }
        3 => { p.line(&[(46., 2.), (46., low), (w - 40., low)], 2.4, INK); p.line(&[(52., 12.), (80., 18.), (104., 10.), (126., 20.)], 2.8, 0x3f9c6d); p.line(&[(126., 20.), (142., low - 26.), (170., low - 14.), (200., low - 9.), (w - 50., low - 6.)], 2.8, RED); p.me(140., 20. + 30., 0.45); }
        4 => { p.ring(w - 62., h * 0.45, 20., 20., 2.2, INK); p.line(&[(w - 72., h * 0.45 - 2.), (w - 66., h * 0.45 + 2.), (w - 60., h * 0.45 - 2.)], 2.0, INK); p.line(&[(w - 40., h * 0.2), (w - 28., h * 0.2), (w - 40., h * 0.2 + 12.), (w - 28., h * 0.2 + 12.)], 2.2, INK); }
        5 => { let y = h * 0.55; p.ring(m - 20., y, 38., 24., 2.4, INK); p.line(&[(m - 20., y - 24.), (m - 20., y - 4.)], 2.0, INK); p.line(&[(m - 58., y), (m - 84., y - 14.), (m - 104., y + 6.), (m - 126., y - 6.)], 2.0, INK); for i in 0..4 { let a = -0.9 + i as f32 * 0.6; p.ring(m + 20. + a.cos() * 12., y + a.sin() * 22., 7., 7., 2.0, RED); } p.me(m + 86., low, 0.8); }
        6 => { { let y = h * 0.42; let arc = |r: f32, d: f32, from: f32, to: f32| -> Vec<(f32, f32)> { (0..10).map(|i| { let a = from + (to - from) * i as f32 / 9.0; (62. + d + a.cos() * r, y + a.sin() * r) }).collect() }; p.line(&arc(23., 0., 0.95, 5.33), 2.4, GOLD); p.line(&arc(19.5, 13., 2.1, 4.18), 2.2, GOLD); } for (x, y) in [(110., 14.), (150., 34.), (232., 12.), (258., 48.), (96., 62.)] { p.line(&[(x - 4., y), (x + 4., y)], 1.8, GOLD); p.line(&[(x, y - 4.), (x, y + 4.)], 1.8, GOLD); } p.me(196., low, 0.95); }
        7 => for i in 0..7 { let f = i as f32; p.print(34. + f * 38., h * 0.5 + if i % 2 == 0 { -11. } else { 11. }, 1.45 + (f * 1.7).sin() * 0.2); },
        8 => { let y = h * 0.5; p.line(&[(m - 62., y + 16.), (m + 50., y - 12.)], 2.2, INK); p.line(&[(m - 44., y + 12.), (m - 20., y - 12.), (m + 30., y - 26.), (m + 52., y - 14.), (m + 36., y + 6.), (m - 10., y + 18.), (m - 44., y + 12.)], 2.4, INK); for i in 0..5 { let x = m - 22. + i as f32 * 14.; p.line(&[(x, y + 4. - i as f32 * 3.4), (x + 9., y - 12. - i as f32 * 2.)], 1.6, INK); } }
        9 => { let y = low - 6.; p.line(&[(150., y), (150., y - 62.), (236., y - 64.), (236., y), (150., y)], 2.4, INK); p.line(&[(160., y - 50.), (212., y - 51.)], 2.0, 0x5b7fd1); p.line(&[(160., y - 38.), (198., y - 38.)], 2.0, RED); p.line(&[(193., y), (193., y + 9.)], 2.4, INK); p.ring(84., y - 58., 13., 13., 2.4, INK); p.dot(88., y - 60., 1.6, INK); p.line(&[(82., y - 44.), (72., y - 20.), (76., y + 6.)], 2.4, INK); p.line(&[(80., y - 36.), (104., y - 24.), (134., y - 30.)], 2.4, INK); p.line(&[(91., y - 52.), (95., y - 50.)], 2.0, INK); p.line(&[(44., y + 8.), (250., y + 9.)], 2.0, INK); p.line(&[(104., y - 92.), (116., y - 92.), (104., y - 80.), (116., y - 80.)], 2.0, INK); }
        10 => { let y = h * 0.55; p.ring(m - 52., y, 20., 20., 2.4, MUD); for (a, b) in [(-58., -6.), (-46., -2.), (-54., 7.)] { p.dot(m + a, y + b, 2.6, MUD); } p.line(&[(m + 4., y + 14.), (m + 8., y - 12.), (m + 32., y - 20.), (m + 44., y - 2.), (m + 28., y + 16.), (m + 4., y + 14.)], 2.4, INK); p.line(&[(m + 44., y - 2.), (m + 62., y + 10.), (m + 78., y)], 2.0, INK); p.dot(m + 15., y - 2., 1.8, INK); }
        _ => p.me(m, low, (h - 14.) / 66.),
    }
}

//! Plays a scripted tour of the owl's moves as raw RGBA frames on stdout (see docs/make-demo.sh).
use owl::{brain::*, draw::*, rig::SIZE};
use std::io::Write;
use tiny_skia::*;

const W: u32 = 720; const H: u32 = 420; const S: f32 = 1.15;
fn paint(rgb: u32, a: u8) -> Paint<'static> { let mut p = Paint { anti_alias: true, ..Default::default() }; p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, a); p }
fn slab(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: u32, a: u8) {
    let mut b = PathBuilder::new(); let k = r * 0.45;
    b.move_to(x + r, y); b.line_to(x + w - r, y); b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r); b.line_to(x + w, y + h - r); b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h); b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r); b.line_to(x, y + r); b.cubic_to(x, y + k, x + k, y, x + r, y); b.close();
    px.fill_path(&b.finish().unwrap(), &paint(rgb, a), FillRule::Winding, Transform::identity(), None);
}
fn arrow(px: &mut Pixmap, x: f32, y: f32) {
    let pts = [(0., 0.), (0., 17.), (4., 13.2), (6.7, 19.4), (9.4, 18.2), (6.8, 12.2), (12.2, 12.)];
    let mut b = PathBuilder::new(); b.move_to(x, y); for p in &pts[1..] { b.line_to(x + p.0, y + p.1); } b.close(); let p = b.finish().unwrap();
    px.fill_path(&p, &paint(0xffffff, 255), FillRule::Winding, Transform::identity(), None);
    px.stroke_path(&p, &paint(0x141414, 255), &Stroke { width: 1.2, line_join: LineJoin::Round, ..Default::default() }, Transform::identity(), None);
}
fn file(px: &mut Pixmap, x: f32, y: f32) { slab(px, x - 15., y - 19., 30., 38., 4., 0x9aa7b8, 255); slab(px, x - 14., y - 18., 28., 36., 3., 0xffffff, 255); for i in 0..4 { slab(px, x - 9., y - 9. + i as f32 * 6., if i == 3 { 11. } else { 18. }, 2., 1., 0xb9c4d2, 255); } }

fn main() {
    // time, x, y: the pointer eases from each point to the next.
    let path = [(0.0, 120., 300.), (1.0, 120., 300.), (3.0, 215., 300.), (3.2, 215., 300.), (4.4, 420., 300.), (4.9, 420., 300.), (5.25, 120., 160.), (6.1, 120., 160.), (6.5, 520., 170.), (10.2, 520., 170.),
        (10.7, 560., 208.), (11.5, 585., 262.), (12.4, 585., 262.), (12.7, 360., 230.), (15.2, 360., 230.), (15.7, 240., 290.), (16.0, 240., 290.), (17.9, 520., 190.), (18.2, 520., 190.), (18.6, 360., 260.), (29.6, 360., 260.), (30.0, 390., 250.), (32.0, 390., 250.), (32.4, 120., 300.), (40.0, 120., 300.)];
    let left = [7.4, 7.9, 16.0]; let right = [9.6]; let mid = [21.6]; let wheel = [13.5, 13.95, 14.4];
    let end = 33.6; let fps = 30.0; let sub = 4;
    let mut o = Owl::new(9); let (mut fx, mut fy) = (240.0f32, 290.0f32); let mut out = std::io::stdout().lock();
    let mut prev = -1.0f32; let mut tricks = vec![(23.2, Trick::TiltL), (25.0, Trick::Hoot), (27.0, Trick::Nap), (30.7, Trick::Stretch)];
    for f in 0..(end * fps) as usize {
        let mut last = Input::default(); let mut t = 0.0;
        for q in 0..sub {
            t = (f * sub + q) as f32 / (fps * sub as f32);
            let n = path.iter().rposition(|p| p.0 <= t).unwrap(); let (a, b) = (path[n], path[(n + 1).min(path.len() - 1)]);
            let k = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0., 1.) } else { 1. }; let e = if b.0 - a.0 < 1.0 { k * k * (3. - 2. * k) } else { k };
            let hit = |v: &[f32]| v.iter().any(|c| prev < *c && *c <= t) as u8;
            let mut i = Input { x: a.1 + (b.1 - a.1) * e, y: a.2 + (b.2 - a.2) * e, unit: S, room_top: 1e6, room_right: 1e6, clicks: [hit(&left), hit(&right), hit(&mid)], wheel: -(hit(&wheel) as f32), ..Default::default() };
            i.left = (16.0..18.0).contains(&t); i.menu = (10.6..12.45).contains(&t); if (19.3..21.2).contains(&t) { i.cursor = CursorKind::Busy; }
            if i.left { fx = i.x; fy = i.y + 14.; }
            if let Some(p) = tricks.iter().position(|x| x.0 <= t) { o.play(tricks[p].1); tricks.remove(p); }
            o.update(1.0 / (fps * sub as f32), &i); prev = t; last = i;
        }
        let theme = if t < 29.8 { Theme::Midnight } else if t < 32.0 { Theme::Tawny } else { Theme::Snowy };
        let mut px = Pixmap::new(W, H).unwrap(); px.fill(Color::from_rgba8(222, 228, 236, 255));
        file(&mut px, fx, fy);
        if (9.7..12.45).contains(&t) {
            slab(&mut px, 521., 172., 132., 142., 9., 0x5a6577, 60); slab(&mut px, 520., 170., 132., 140., 8., 0xffffff, 255);
            let row = ((last.y - 176.) / 22.).floor(); if last.x > 521. && t > 10.4 { slab(&mut px, 525., 175. + row * 22., 122., 21., 5., 0x2f7de1, 255); }
            for r in 0..6 { slab(&mut px, 533., 183. + r as f32 * 22., [58., 74., 46., 82., 52., 66.][r], 5., 2.5, if r as f32 == row && t > 10.4 { 0xffffff } else { 0x8793a5 }, 255); }
        }
        draw_owl(&mut Canvas { px: &mut px, ox: o.x, oy: o.y, k: S * o.rig.x[SIZE], alpha: 1.0 }, &o.rig.x, theme, &o.bits);
        arrow(&mut px, last.x, last.y);
        out.write_all(px.data()).unwrap();
    }
}

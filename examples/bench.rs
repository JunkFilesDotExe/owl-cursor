//! How long a frame takes: moving the skeleton, painting it, and turning it into what Windows wants.
//! The last column is listing the shapes for a graphics card instead, without handing them over.
use owl::{draw::*, rig::SIZE, Input, Owl};
use std::time::Instant;
use tiny_skia::Pixmap;
fn main() {
    println!("{:<34}{:>8}{:>8}{:>8}{:>8}   microseconds{:>14}{:>8}   of one core{:>8}", "", "typical", "99%", "worst", "move", "120 fps", "240 fps", "listing");
    let mut l = owl::shapes::Shapes::default();
    for (name, k) in [("Medium, 100% scaling", 0.74f32), ("Large, 150% scaling", 1.5), ("Huge, 200% scaling", 3.0)] {
        for (what, speed) in [("standing", 0.0f32), ("walking", 110.0), ("flying", 900.0)] {
            let mut o = Owl::new(5); let (l_, t) = ((REACH.0 * k).ceil(), (REACH.1 * k).ceil());
            let mut px = Pixmap::new((l_ * 2.0) as u32, (t + REACH.2 * k).ceil() as u32).unwrap(); let mut out = vec![0u8; px.data().len()];
            let (mut all, mut mv, mut li) = (vec![], 0.0f64, vec![]); let dt = 1.0 / 120.0; let n = 300;
            for f in 0..n {
                let a = f as f32 * dt; let i = Input { x: 500. + (a * 1.3).sin() * speed * k / 1.3, y: 500. + (a * 1.7).cos() * speed * k / 1.7, unit: k, room_top: 1e6, room_left: 1e6, room_right: 1e6, ..Default::default() };
                let s = Instant::now(); o.update(dt, &i); mv += s.elapsed().as_secs_f64();
                px.data_mut().fill(0); draw_owl(&mut Canvas { px: &mut px, ox: l_, oy: t, k: k * o.rig.x[SIZE], alpha: 1.0 }, o.pose(), Theme::Midnight, &o.bits);
                for (d, s) in out.chunks_exact_mut(4).zip(px.data().chunks_exact(4)) { d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = s[3]; }
                let spent = s.elapsed().as_secs_f64() * 1e6;
                let t2 = Instant::now(); list_owl(&mut l, (px.width(), px.height()), (l_, t, k * o.rig.x[SIZE]), o.pose(), Theme::Midnight, &o.bits, None); li.push(t2.elapsed().as_secs_f64() * 1e6);
                if f > 20 { all.push(spent); }
            }
            all.sort_by(f64::total_cmp); li.sort_by(f64::total_cmp);
            let mean = all.iter().sum::<f64>() / all.len() as f64;
            println!("{:<34}{:>8.0}{:>8.0}{:>8.0}{:>8.0}{:>28.0}%{:>7.0}%{:>21.0}", format!("{name}, {what}"), all[all.len() / 2], all[all.len() * 99 / 100], all[all.len() - 1], mv / n as f64 * 1e6, mean * 0.012, mean * 0.024, li[li.len() / 2]);
        }
    }
}

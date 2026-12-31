//! The settings page has a real owl on it: the same skeleton, moods and paint as on the desktop, drawn into a canvas.
//! The page makes one of these for every canvas, tells it where the pointer is and copies the picture it gets back.
use owl::{draw::*, rig::*, CursorKind, Hat, Input, Owl, TRICKS};
use tiny_skia::Pixmap;

pub struct Stage { owl: Owl, pix: Pixmap, look: (f32, f32), heed: f32, clicked: bool, nudge: f32, warm: f32 }

#[no_mangle]
pub extern "C" fn stage(seed: u32) -> *mut Stage { Box::into_raw(Box::new(Stage { owl: Owl::new(seed), pix: Pixmap::new(1, 1).unwrap(), look: (0.0, 0.0), heed: 0.0, clicked: false, nudge: 0.0, warm: 0.0 })) }

/// Which trick, or a number past the last one for a surprise.
#[no_mangle]
pub unsafe extern "C" fn trick(s: *mut Stage, n: u32) { let s = &mut *s; let t = TRICKS[n as usize % TRICKS.len()].1; s.owl.play(t); s.clicked = true; }
#[no_mangle]
pub extern "C" fn tricks() -> u32 { TRICKS.len() as u32 }
/// Fly into the lights.
#[no_mangle]
pub unsafe extern "C" fn tangle(s: *mut Stage) { (*s).owl.tangle(); }

/// One picture of `w` by `h` pixels. The owl stands at (`ox`, `oy`), `k` pixels to one of its units, and looks to (`px`, `py`).
/// `moved`: the pointer did. `mood`: the hour, 0 to 24. Gives back where the picture is: four bytes a pixel, not premultiplied.
#[no_mangle]
pub unsafe extern "C" fn draw(s: *mut Stage, dt: f32, w: u32, h: u32, ox: f32, oy: f32, k: f32, px: f32, py: f32, moved: u32, hour: f32, colour: u32, hat: u32, snow: u32) -> *const u8 {
    let s = &mut *s; let (w, h) = (w.clamp(1, 4000), h.clamp(1, 4000));
    if (s.pix.width(), s.pix.height()) != (w, h) { s.pix = Pixmap::new(w, h).unwrap(); } else { s.pix.data_mut().fill(0); }
    s.owl.hat = [Hat::None, Hat::Winter, Hat::Party][hat.min(2) as usize]; s.owl.snows = snow != 0;
    // It stays where it is. A hair's breadth of a move is enough to keep it awake.
    if moved != 0 { s.nudge = 0.03 - s.nudge; }
    let i = Input { x: 1000.0 + s.nudge, y: 1000.0, unit: 1.0, cursor: CursorKind::Arrow, room_top: oy / k, room_left: ox / k, room_right: (w as f32 - ox) / k, hour, ..Default::default() };
    if s.warm == 0.0 { s.owl.place(i.x, i.y); for _ in 0..40 { s.owl.update(1.0 / 60.0, &i); } s.warm = 1.0; } s.owl.update(dt.min(0.1), &i);
    let far = |v: f32| (v / 170.0).clamp(-1.0, 1.0); let to = (far((px - ox) / k), far((oy - py) / k - 62.0)); let e = 1.0 - (-dt * 9.0).exp();
    s.look = (s.look.0 + (to.0 - s.look.0) * e, s.look.1 + (to.1 - s.look.1) * e); s.heed += ((s.owl.heeds() as u8 as f32) - s.heed) * (1.0 - (-dt * 6.0).exp());
    let mut x = *s.owl.pose(); let n = s.heed; let mut mix = |i: usize, v: f32| x[i] += (v - x[i]) * n; let (gx, gy) = s.look;
    mix(YAW, gx * 0.4); mix(HYAW, gx * 0.95); mix(HPITCH, -gy * 0.38); mix(GX, gx); mix(GY, gy);
    draw_owl(&mut Canvas { px: &mut s.pix, ox, oy, k: k * x[SIZE], alpha: 1.0 }, &x, [Theme::Midnight, Theme::Tawny, Theme::Snowy][colour.min(2) as usize], &s.owl.bits);
    for p in s.pix.data_mut().chunks_exact_mut(4) { let a = p[3] as u32; if a != 0 && a != 255 { for c in &mut p[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; } } }
    s.pix.data().as_ptr()
}

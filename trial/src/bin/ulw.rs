use spike::*; use std::time::Instant;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
fn main() { unsafe { let born = Instant::now(); let h = window(WINDOW_EX_STYLE(0)); let dc = CreateCompatibleDC(None); let mut have = (0, 0, std::ptr::null_mut::<u32>());
    run("today's way", born, h, |_, w, hh| {
        if (have.0, have.1) != (w, hh) { let mut bits = std::ptr::null_mut(); let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: -(hh as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let b = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap(); let old = SelectObject(dc, b.into()); if !have.2.is_null() { let _ = DeleteObject(old); } have = (w, hh, bits.cast()); }
        let p = std::slice::from_raw_parts_mut(have.2, (w * hh) as usize); p.fill(0); for y in 100..160 { for x in 100..160 { p[(y * w + x) as usize] = 0xFFFF0000; p[(y * w + x + 80) as usize] = 0x80800000; } }
        UpdateLayeredWindow(h, None, Some(&POINT { x: 200, y: 200 }), Some(&SIZE { cx: w as i32, cy: hh as i32 }), Some(dc), Some(&POINT { x: 0, y: 0 }), COLORREF(0), Some(&BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 }), ULW_ALPHA).is_ok()
    }); } }

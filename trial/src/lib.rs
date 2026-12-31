//! Common ground for the three trials: the window, the measuring and the checks.
use std::time::Instant;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::DwmFlush, Gdi::*}, System::{LibraryLoader::*, ProcessStatus::*, Threading::*, WindowsProgramming::*}, UI::WindowsAndMessaging::*}};
pub const W: u32 = 336; pub const H: u32 = 255; pub const VERTS: usize = 9000;
#[repr(C)] #[derive(Clone, Copy)] pub struct Vert { pub x: f32, pub y: f32, pub c: u32 }
/// Pixels 100..160 opaque red, 180..240 half red, the rest see-through; the remaining vertices are tiny opaque triangles inside the first box.
pub fn scene(out: &mut Vec<Vert>) {
    out.clear(); let v = |x: f32, y: f32, c: u32| Vert { x: x / W as f32 * 2.0 - 1.0, y: 1.0 - y / H as f32 * 2.0, c };
    for (x, c) in [(100.0, 0xFF0000FFu32), (180.0, 0x80000080)] { let (a, b, d, e) = (v(x, 100.0, c), v(x + 60.0, 100.0, c), v(x, 160.0, c), v(x + 60.0, 160.0, c)); out.extend([a, b, d, b, e, d]); }
    while out.len() < VERTS { let n = out.len() as f32 / 3.0; let (x, y) = (101.0 + n % 57.0, 101.0 + n / 57.0); let c = 0xFF0000FF; out.extend([v(x, y, c), v(x + 1.5, y, c), v(x, y + 1.5, c)]); }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
pub unsafe fn window(ex: WINDOW_EX_STYLE) -> HWND {
    let inst = GetModuleHandleW(None).unwrap(); let class = w!("Spike");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | ex, class, w!("Spike"), WS_POPUP, 200, 200, W as i32, H as i32, None, None, Some(inst.into()), None).unwrap();
    if ex.0 != 0 { SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA).unwrap(); }
    h
}
fn cycles() -> (u64, u64) { unsafe { let mut n = 0; let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut n); (n, core::arch::x86_64::_rdtsc()) } }
fn memory() -> (f32, f32) { unsafe { let mut m = PROCESS_MEMORY_COUNTERS_EX::default(); let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut m as _, size_of_val(&m) as u32); (m.PrivateUsage as f32 / 1048576.0, m.WorkingSetSize as f32 / 1048576.0) } }
unsafe fn look(x: i32, y: i32) -> [u32; 3] { let d = GetDC(None); let c = GetPixel(d, x, y).0; ReleaseDC(None, d); [c & 255, (c >> 8) & 255, (c >> 16) & 255] }
pub fn run(name: &str, born: Instant, h: HWND, mut frame: impl FnMut(&[Vert], u32, u32) -> bool) { unsafe {
    let spots = [(210, 210), (330, 330), (410, 330)]; let before = spots.map(|p| look(p.0, p.1));
    let mut v = Vec::new(); scene(&mut v); let ok = frame(&v, W, H); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); let start = born.elapsed();
    let mut pump = || { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } };
    for _ in 0..60 { pump(); scene(&mut v); frame(&v, W, H); let _ = DwmFlush(); }
    let after = spots.map(|p| look(p.0, p.1)); let hit = WindowFromPoint(POINT { x: 330, y: 330 });
    let (mut t, c, all) = (vec![], cycles(), Instant::now());
    for _ in 0..300 { pump(); let s = Instant::now(); scene(&mut v); frame(&v, W, H); t.push(s.elapsed().as_secs_f64() * 1e6); let _ = DwmFlush(); }
    let d = cycles(); let secs = all.elapsed().as_secs_f64(); t.sort_by(f64::total_cmp);
    let per = (d.0 - c.0) as f64 / (d.1 - c.1) as f64 * secs * 1e6 / 300.0; let m = memory();
    // Changing size, as the owl does when its scale changes.
    let s = Instant::now(); let mut fine = true; for n in 0..20 { pump(); fine &= frame(&v, W + n * 8, H + n * 6); } let resize = s.elapsed().as_secs_f64() * 1000.0 / 20.0;
    println!("{name}: first frame ok {ok}, start {:.0} ms, processor {per:.0} us a frame ({:.0} typical, {:.0} worst on this thread), memory {:.1} MB private {:.1} MB working, resize {resize:.1} ms ok {fine}, {:.0} fps", start.as_secs_f64() * 1000.0, t[150], t[299], m.0, m.1, 300.0 / secs);
    println!("   see-through spot {:?} -> {:?}, solid {:?} -> {:?}, half {:?} -> {:?}; clicks fall through: {}", before[0], after[0], before[1], after[1], before[2], after[2], hit != h);
} }

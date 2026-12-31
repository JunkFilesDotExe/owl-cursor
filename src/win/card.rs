//! Drawing on the graphics card: getting hold of one, and letting go of it when it fails.
//!
//! The device is made on a thread of its own, because a driver can take its time. Until it is ready, and whenever
//! anything goes wrong, the processor draws as it always has. So there is never a frame without an owl.
use super::{wide, Layer};
use owl::{gpu::*, shapes::Shapes};
use std::ptr::null_mut;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "OwlCursorCard";
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Off, Starting, On, None, Lost }
pub struct Card { pub state: State, on: Option<On>, coming: Option<Receiver<Result<Gpu, ()>>>, again: Instant, losses: u32, software: bool, lose_after: Option<u32>, pub list: Shapes }
struct On { extra: Option<(HWND, Sheet)>, sheet: Sheet, gpu: Gpu, hwnd: HWND, shown: bool, solid: u8, frames: u32, at: (i32, i32, u32, u32) }
impl Drop for On { fn drop(&mut self) { unsafe { DestroyWindow(self.hwnd); } } }

impl Card {
    pub fn new() -> Card {
        // For the tests, which run where there is no card: "software" allows Windows' own renderer, and "lose=9" pretends that the ninth frame fails.
        let t = std::env::var("OWL_TEST_CARD").unwrap_or_default();
        Card { state: State::Off, on: None, coming: None, again: Instant::now(), losses: 0, software: t.contains("software"), lose_after: t.split("lose=").nth(1).and_then(|n| n.parse().ok()), list: Shapes::default() }
    }
    pub fn name(&self) -> &str { self.on.as_ref().map_or("", |o| &o.gpu.name) }
    /// Milliseconds the card spends on a frame.
    pub fn busy(&self) -> Option<f32> { self.on.as_ref().and_then(|o| o.gpu.busy()) }
    pub fn window(&self) -> Option<HWND> { self.on.as_ref().map(|o| o.hwnd) }
    pub fn hide(&mut self) { if let Some(o) = &mut self.on { if o.shown { unsafe { ShowWindow(o.hwnd, SW_HIDE); } o.shown = false; } } }
    /// Give everything back, and forget earlier failures.
    pub fn stop(&mut self) { self.on = None; self.coming = None; self.losses = 0; self.state = State::Off; self.again = Instant::now(); }

    /// Call every frame while the card is wanted. True once it can draw.
    pub fn ready(&mut self, screen: isize, inst: HINSTANCE, (w, h): (u32, u32)) -> bool {
        if self.on.is_some() { return true; }
        if let Some(c) = &self.coming {
            match c.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(Ok(gpu)) => { self.coming = None; if let Some(on) = unsafe { On::new(gpu, inst, w, h) } { self.on = Some(on); self.state = State::On; return true; } self.fail(); }
                Ok(Err(())) => { self.coming = None; self.state = State::None; self.again = Instant::now() + Duration::from_secs(600); }
                Err(TryRecvError::Disconnected) => { self.coming = None; self.fail(); }
            }
            return false;
        }
        if Instant::now() < self.again || self.losses >= 3 { return false; }
        if self.state != State::Lost { self.state = State::Starting; }
        let (tell, coming) = channel(); let software = self.software; self.coming = Some(coming);
        std::thread::spawn(move || { let _ = tell.send(Gpu::new(screen, software).map_err(|_| ())); });
        false
    }
    /// Draw on the left end of the settings window. False if the card does not.
    pub fn preview(&mut self, window: HWND, w: u32, h: u32, list: &Shapes) -> bool {
        let Some(o) = &mut self.on else { return false };
        if o.extra.as_ref().is_none_or(|e| e.0 != window) { o.extra = None; o.extra = unsafe { Sheet::new(&o.gpu, window as isize, w, h) }.ok().map(|s| (window, s)); let _ = o.gpu.queue(2); }
        o.gpu.timed = false; o.extra.as_mut().is_some_and(|(_, s)| s.show(&mut o.gpu, w, h, list).is_ok())
    }
    pub fn end_preview(&mut self) { if let Some(o) = &mut self.on { o.extra = None; let _ = o.gpu.queue(1); } }
    fn fail(&mut self) { self.on = None; self.losses += 1; self.state = State::Lost; self.again = Instant::now() + Duration::from_secs(5); }

    /// Put `list` on the screen. False if the card would not: then the processor has to draw this frame.
    pub fn present(&mut self, x: i32, y: i32, w: u32, h: u32, solid: u8, timed: bool) -> bool {
        let Some(o) = &mut self.on else { return false }; o.frames += 1; o.gpu.timed = timed;
        let pretend = self.lose_after == Some(o.frames);
        if pretend || o.sheet.show(&mut o.gpu, w, h, &self.list).is_err() { self.fail(); return false; }
        if o.frames == 3000 { self.losses = 0; } // it has been fine for a while
        if o.solid != solid { o.solid = solid; unsafe { SetLayeredWindowAttributes(o.hwnd, 0, solid, LWA_ALPHA); } }
        if o.at != (x, y, w, h) {
            let keep = if (o.at.2, o.at.3) == (w, h) { SWP_NOSIZE } else { 0 }; o.at = (x, y, w, h);
            unsafe { SetWindowPos(o.hwnd, null_mut(), x, y, w as i32, h as i32, keep | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOCOPYBITS | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING); }
        }
        if !o.shown { unsafe { ShowWindow(o.hwnd, SW_SHOWNOACTIVATE); } o.shown = true; Layer::raise_window(o.hwnd, HWND_TOPMOST); }
        true
    }
}
impl On {
    unsafe fn new(gpu: Gpu, inst: HINSTANCE, w: u32, h: u32) -> Option<On> {
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, wide(CLASS).as_ptr(), wide("Owl Cursor").as_ptr(), WS_POPUP, 0, 0, w as i32, h as i32, null_mut(), null_mut(), inst, null_mut());
        if hwnd.is_null() { return None; }
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        match Sheet::new(&gpu, hwnd as isize, w, h) { Ok(sheet) => Some(On { extra: None, sheet, gpu, hwnd, shown: false, solid: 255, frames: 0, at: (0, 0, w, h) }), Err(_) => { DestroyWindow(hwnd); None } }
    }
}

/// What the owl costs right now, for the settings window.
pub struct Meter { since: Instant, frames: u32, cycles: (u64, u64), pub fps: f32, pub core: f32, pub memory: f32 }
impl Meter {
    pub fn new() -> Meter { Meter { since: Instant::now(), frames: 0, cycles: Meter::cycles(), fps: 0.0, core: 0.0, memory: 0.0 } }
    pub fn frame(&mut self) { self.frames += 1; }
    fn cycles() -> (u64, u64) {
        use windows_sys::Win32::System::{Threading::GetCurrentProcess, WindowsProgramming::QueryProcessCycleTime};
        #[cfg(target_arch = "x86_64")] { let mut n = 0; unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut n); (n, core::arch::x86_64::_rdtsc()) } }
        #[cfg(not(target_arch = "x86_64"))] { (0, 0) }
    }
    /// Takes stock about once a second. True when there is something new to tell.
    pub fn look(&mut self) -> bool {
        let t = self.since.elapsed().as_secs_f32(); if t < 1.0 { return false; }
        let c = Meter::cycles(); self.core = (c.0 - self.cycles.0) as f32 / (c.1 - self.cycles.1).max(1) as f32 * 100.0;
        self.fps = self.frames as f32 / t; (self.since, self.frames, self.cycles) = (Instant::now(), 0, c);
        use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32); }
        self.memory = m.PrivateUsage as f32 / 1048576.0; true
    }
}

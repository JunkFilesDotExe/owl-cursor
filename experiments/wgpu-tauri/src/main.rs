//! The same owl as in the main program, with its two Windows-only parts swapped: wgpu fills the shapes instead of
//! Direct3D 11, and Tauri makes the windows, the tray icon and the settings page.
//!
//! It is an experiment for comparing the two. It follows, clicks, scales and sleeps; what needs Windows' own calls
//! (hiding the arrow, menus, typing, full-screen games, the wheel, shortcuts) is left out, and nothing is saved.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() { eprintln!("Only the drawing is built on this system: cargo test --test picture"); }

#[cfg(windows)]
fn main() { app::main() }

#[cfg(windows)]
mod app {
    use owl::{draw::*, rig::SIZE, shapes::Shapes, CursorKind, Input, Owl, Theme};
    use owl_wgpu::paint::Painter;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tauri::{menu::*, tray::TrayIconBuilder, window::WindowBuilder, *};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

    const THEMES: [(&str, Theme); 3] = [("Midnight", Theme::Midnight), ("Tawny", Theme::Tawny), ("Snowy", Theme::Snowy)];
    #[derive(Clone, serde::Serialize, serde::Deserialize)]
    struct Settings { colour: usize, size: f32, fast: bool }
    #[derive(Default)]
    struct Shared { set: Mutex<Option<Settings>>, cost: Mutex<String> }

    #[tauri::command]
    fn settings(s: State<Arc<Shared>>) -> Settings { s.set.lock().unwrap().clone().unwrap() }
    #[tauri::command]
    fn change(s: State<Arc<Shared>>, to: Settings) { *s.set.lock().unwrap() = Some(Settings { colour: to.colour.min(2), size: to.size.clamp(0.4, 2.0), fast: to.fast }); }
    #[tauri::command]
    fn cost(s: State<Arc<Shared>>) -> String { s.cost.lock().unwrap().clone() }

    fn open(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("settings") { let _ = w.set_focus(); return; }
        // A page may not be opened from the main thread's own events: Windows would wait for itself.
        let app = app.clone();
        std::thread::spawn(move || { let _ = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html".into())).title("Owl Cursor: settings (wgpu and Tauri)").inner_size(560.0, 330.0).resizable(false).maximizable(false).build(); });
    }

    pub fn main() {
        let born = Instant::now(); let shared = Arc::new(Shared::default()); let env = |k: &str| std::env::var(k).ok();
        *shared.set.lock().unwrap() = Some(Settings { colour: 0, size: env("OWL_SIZE").and_then(|s| s.parse().ok()).unwrap_or(0.74), fast: env("OWL_FAST").is_some() });
        let s2 = shared.clone();
        tauri::Builder::default().manage(shared).invoke_handler(tauri::generate_handler![settings, change, cost])
            .setup(move |app| {
                let h = app.handle();
                let menu = Menu::with_items(h, &[&MenuItem::with_id(h, "settings", "Settings…", true, None::<&str>)?, &MenuItem::with_id(h, "quit", "Quit", true, None::<&str>)?])?;
                TrayIconBuilder::new().icon(app.default_window_icon().unwrap().clone()).tooltip("Owl Cursor (wgpu and Tauri)").menu(&menu)
                    .on_menu_event(|app, e| match e.id().as_ref() { "quit" => app.exit(0), _ => open(app) }).build(h)?;
                let w = WindowBuilder::new(h, "owl").title("Owl Cursor").inner_size(100.0, 100.0).decorations(false).transparent(true).no_redirection_bitmap(true).shadow(false).resizable(false)
                    .always_on_top(true).skip_taskbar(true).focused(false).focusable(false).visible(false).build()?;
                w.set_ignore_cursor_events(true)?;
                let inst = Painter::instance(); let on = inst.create_surface(w.clone())?;
                let app = h.clone(); std::thread::spawn(move || fly(app, w, inst, on, s2, born));
                if env("OWL_SETTINGS").is_some() { open(h); }
                Ok(())
            })
            .build(tauri::generate_context!()).expect("Tauri")
            // Closing the settings must not take the owl with it.
            .run(|_, e| if let RunEvent::ExitRequested { api, code: None, .. } = e { api.prevent_exit(); });
    }

    fn fly(app: AppHandle, w: Window, inst: wgpu::Instance, on: wgpu::Surface<'static>, shared: Arc<Shared>, born: Instant) {
        let (g, ad) = match Painter::new(&inst, Some(&on)) { Ok(g) => g, Err(e) => { *shared.cost.lock().unwrap() = e; return; } };
        let mut cfg = on.get_default_config(&ad, 1, 1).expect("a surface"); cfg.format = Painter::FORMAT; cfg.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied; cfg.present_mode = wgpu::PresentMode::Fifo; cfg.desired_maximum_frame_latency = 1;
        let (mut owl, mut list) = (Owl::new(std::process::id()), Shapes::default()); let mut held = [false; 3]; let (mut at, mut shown) = ((i32::MIN, 0), false);
        let (mut last, mut look, mut screen, mut dpi) = (Instant::now(), Instant::now() - Duration::from_secs(1), None::<(f32, f32, f32)>, 1.0f32); let mut meter = Meter::new();
        loop {
            let set = shared.set.lock().unwrap().clone().unwrap();
            let Ok(p) = app.cursor_position() else { std::thread::sleep(Duration::from_millis(250)); continue }; let (px, py) = (p.x as f32, p.y as f32);
            let now = Instant::now(); let dt = now - last; last = now;
            if now >= look {
                look = now + Duration::from_millis(90);
                if let Ok(Some(m)) = app.monitor_from_point(p.x, p.y) { dpi = m.scale_factor() as f32; screen = Some((m.position().x as f32, m.position().y as f32, m.position().x as f32 + m.size().width as f32)); }
            }
            let k = set.size * dpi; let (l, t, r) = screen.unwrap_or((-1e6, -1e6, 1e6)); let mut clicks = [0; 3];
            for (i, key) in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().enumerate() { let down = unsafe { GetAsyncKeyState(key as i32) } < 0; clicks[i] = (down && !held[i]) as u8; held[i] = down; }
            if !shown { owl.place(px, py); }
            owl.update(dt.as_secs_f32().min(0.1), &Input { x: px, y: py, unit: k, left: held[0], right: held[1], middle: held[2], clicks, cursor: CursorKind::Arrow, room_top: py - t, room_left: px - l, room_right: r - px, hour: 12.0, ..Default::default() });
            let (rx, ry) = ((REACH.0 * k).ceil(), (REACH.1 * k).ceil()); let (ww, wh) = ((rx * 2.0) as u32, (ry + REACH.2 * k).ceil() as u32); let (wx, wy) = ((owl.x - rx).floor(), (owl.y - ry).floor());
            if (cfg.width, cfg.height) != (ww, wh) { (cfg.width, cfg.height) = (ww, wh); on.configure(&g.dev, &cfg); let _ = w.set_size(PhysicalSize::new(ww, wh)); }
            list_owl(&mut list, (ww, wh), (owl.x - wx, owl.y - wy, k * owl.rig.x[SIZE]), owl.pose(), THEMES[set.colour].1, &owl.bits, None);
            if !g.show(&on, (ww, wh), &list) { on.configure(&g.dev, &cfg); }
            if at != (wx as i32, wy as i32) { at = (wx as i32, wy as i32); let _ = w.set_position(PhysicalPosition::new(at.0, at.1)); }
            if !shown { shown = true; let _ = w.show(); if let Ok(f) = std::env::var("OWL_BORN") { let _ = std::fs::write(f, format!("{} ms, {}", born.elapsed().as_millis(), g.name)); } }
            if meter.look() { *shared.cost.lock().unwrap() = format!("{}: {:.0} fps, {:.1}% of one core, {:.0} MB (this page not included)", g.name, meter.fps, meter.core, meter.memory); }
            // The same slowdowns as in the main program. Otherwise the screen's refresh sets the pace.
            let rest = if owl.asleep() { 60 } else if owl.calm() && !set.fast { 33 } else { 0 }; if rest > 0 { std::thread::sleep(Duration::from_millis(rest)); }
        }
    }

    /// As in the main program: processor cycles of this process, against those of one core.
    struct Meter { since: Instant, frames: u32, cycles: (u64, u64), fps: f32, core: f32, memory: f32 }
    impl Meter {
        fn new() -> Meter { Meter { since: Instant::now(), frames: 0, cycles: Meter::cycles(), fps: 0.0, core: 0.0, memory: 0.0 } }
        fn cycles() -> (u64, u64) { use windows_sys::Win32::System::{Threading::GetCurrentProcess, WindowsProgramming::QueryProcessCycleTime}; let mut n = 0; unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut n); (n, core::arch::x86_64::_rdtsc()) } }
        fn look(&mut self) -> bool {
            self.frames += 1; let t = self.since.elapsed().as_secs_f32(); if t < 1.0 { return false; }
            let c = Meter::cycles(); self.core = (c.0 - self.cycles.0) as f32 / (c.1 - self.cycles.1).max(1) as f32 * 100.0; self.fps = self.frames as f32 / t; (self.since, self.frames, self.cycles) = (Instant::now(), 0, c);
            use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess}; let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32); } self.memory = m.PrivateUsage as f32 / 1048576.0; true
        }
    }
}

//! TEMPORARY: where the time goes, written to the file named in OWL_PROBE.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub const NAMES: [&str; 16] = ["frame, all of it", "pointer", "screen and scaling", "place on top", "buttons and keys", "owl moves", "listing shapes", "card: draw calls", "card: present", "moving the window", "processor drawing", "handing to Windows", "messages", "preview in settings", "waking up", "raw mouse message"];
static SUM: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16]; static N: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
pub fn now() -> u64 { unsafe { core::arch::x86_64::_rdtsc() } }
pub fn add(i: usize, since: u64) { SUM[i].fetch_add(now() - since, Relaxed); N[i].fetch_add(1, Relaxed); }
pub fn report(label: &str) {
    let Some(p) = std::env::var_os("OWL_PROBE") else { return };
    use std::io::Write; use windows_sys::Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, Threading::*, WindowsProgramming::*}};
    let threads = || unsafe { let s = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0); let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..std::mem::zeroed() }; let mut v = vec![];
        let mut more = Thread32First(s, &mut e); while more != 0 { if e.th32OwnerProcessID == GetCurrentProcessId() { let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, e.th32ThreadID); if !h.is_null() { let mut c = 0; QueryThreadCycleTime(h, &mut c); let mut d = std::ptr::null_mut(); GetThreadDescription(h, &mut d); let mut n = String::new(); if !d.is_null() { let mut q = d; while *q != 0 { n.push(char::from_u32(*q as u32).unwrap_or('?')); q = q.add(1); } LocalFree(d.cast()); } v.push((e.th32ThreadID, c, n)); CloseHandle(h); } } more = Thread32Next(s, &mut e); }
        CloseHandle(s); v };
    let main = unsafe { GetCurrentThreadId() }; let label = label.to_string();
    std::thread::spawn(move || {
        for i in 0..16 { SUM[i].store(0, Relaxed); N[i].store(0, Relaxed); }
        for p in &owl::gpu::PARTS { p.store(0, Relaxed); } let a = threads(); let (t, c) = (std::time::Instant::now(), now()); std::thread::sleep(std::time::Duration::from_secs(3)); let (b, s) = (threads(), t.elapsed().as_secs_f64()); let mhz = (now() - c) as f64 / s / 1e6;
        let mut o = format!("PROBE {label}\n"); let frames = N[0].load(Relaxed).max(1) as f64; o += &format!("PROBE   {:.0} frames a second\n", frames / s);
        for i in 0..16 { let n = N[i].load(Relaxed); if n > 0 { let us = SUM[i].load(Relaxed) as f64 / mhz; o += &format!("PROBE   {:<22}{:>8.1} us each, {:>6.1} a second, {:>5.2}% of a core\n", NAMES[i], us / n as f64, n as f64 / s, us / s / 1e4); } }
        for (p, n) in owl::gpu::PARTS.iter().zip(["upload", "view", "states and draws", "clocks", "present", "back buffer"]) { o += &format!("PROBE     {n:<20}{:>8.1} us a frame\n", p.load(Relaxed) as f64 / mhz / frames); }
        let mut w: Vec<_> = b.iter().map(|x| (x.1 - a.iter().find(|y| y.0 == x.0).map_or(0, |y| y.1), x.0, x.2.clone())).collect(); w.sort(); w.reverse();
        for (c, id, n) in w.iter().take(7) { o += &format!("PROBE   thread {:<18}{:>6.2}% of a core\n", if *id == main { "main".into() } else if n.is_empty() { format!("{id}") } else { n.clone() }, *c as f64 / mhz / 1e4 / s); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) { let _ = f.write_all(o.as_bytes()); }
    });
}

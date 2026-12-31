//! Draws the same owls with the processor and with Direct3D, and compares the pictures.
//! With OWL_SHADERS set it writes the compiled shaders, which src/gpu.rs includes: run it after changing owl.hlsl.
#![cfg(windows)]
use owl::{draw::*, gpu::Gpu, rig::*, shapes::Shapes};
use tiny_skia::Pixmap;
use windows::{core::*, Win32::Graphics::Direct3D::{Fxc::*, ID3DBlob}};

fn compile(entry: PCSTR, target: PCSTR) -> Vec<u8> {
    let src = include_str!("../src/owl.hlsl"); let (mut code, mut said) = (None::<ID3DBlob>, None::<ID3DBlob>);
    let bytes = |b: &ID3DBlob| unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec() };
    let r = unsafe { D3DCompile(src.as_ptr().cast(), src.len(), s!("owl.hlsl"), None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut said)) };
    if let Err(e) = r { panic!("{e}: {}", said.map(|b| String::from_utf8_lossy(&bytes(&b)).into_owned()).unwrap_or_default()); }
    bytes(&code.unwrap())
}
type Case = (&'static str, f32, [f32; N], Theme, Vec<Particle>);
fn cases() -> Vec<Case> {
    let pose = |yaw: f32, more: &[(usize, f32)]| { let mut x = REST; x[YAW] = yaw.to_radians(); x[HYAW] = x[YAW]; for (i, v) in more { x[*i] = *v; } x };
    let bit = |kind, x, y| Particle { kind, x, y, vx: 0., vy: 0., rot: 0.4, age: 0.7, life: 2.0 };
    let wings = [(LOPEN, 1.0), (ROPEN, 1.0), (LFLAP, 0.4), (RFLAP, 0.4), (PITCH, 0.4)];
    let mut v = vec![];
    for (i, t) in [Theme::Midnight, Theme::Tawny, Theme::Snowy].into_iter().enumerate() { for a in 0..8 { v.push(("turning", 1.5, pose(a as f32 * 45.0 - 180.0 + i as f32 * 15.0, &[]), t, vec![])); } }
    for k in [0.55, 0.74, 1.5, 3.0] { v.push(("standing", k, pose(20., &[]), Theme::Tawny, vec![])); v.push(("flying", k, pose(60., &wings), Theme::Snowy, vec![])); }
    v.push(("foot up", 1.5, pose(0., &[(RFY, 10.), (RFZ, 14.)]), Theme::Tawny, vec![])); v.push(("yawning", 1.5, pose(15., &[(BEAK, 1.0), (LID, 0.6)]), Theme::Midnight, vec![]));
    // The envelope is drawn facing us, from the sides, from behind, small and while it is still growing.
    for a in 0..12 { v.push(("with a letter", 1.5, pose(a as f32 * 30.0 - 180.0, &[(MAIL, 1.0)]), Theme::Midnight, vec![])); }
    for k in [0.55, 0.74, 3.0] { v.push(("with a letter", k, pose(-25., &[(MAIL, 1.0), (HPITCH, 0.3)]), Theme::Tawny, vec![])); } v.push(("with a letter", 1.5, pose(25., &[(MAIL, 0.4)]), Theme::Snowy, vec![]));
    v.push(("dizzy", 1.5, pose(10., &[(DIZZY, 1.0)]), Theme::Tawny, vec![])); v.push(("tumbling", 1.5, pose(35., &[(TUMBLE, 4.0)]), Theme::Snowy, vec![]));
    v.push(("everything about", 1.5, pose(-20., &[]), Theme::Midnight, vec![bit(Bit::Zed, 40., 80.), bit(Bit::Heart, -40., 90.), bit(Bit::Feather, 50., 30.), bit(Bit::Pellet, -50., 10.)]));
    v
}
#[test]
fn same_picture() {
    let out = std::path::PathBuf::from(std::env::var_os("OWL_SHOTS").unwrap_or("target/shots".into())); std::fs::create_dir_all(&out).unwrap();
    let (vs, ps) = (compile(s!("vs"), s!("vs_4_0")), compile(s!("ps"), s!("ps_4_0"))); println!("shaders: {} and {} bytes", vs.len(), ps.len());
    if let Some(d) = std::env::var_os("OWL_SHADERS") { let d = std::path::PathBuf::from(d); std::fs::write(d.join("owl.vs.bin"), &vs).unwrap(); std::fs::write(d.join("owl.ps.bin"), &ps).unwrap(); }
    // The compiled ones that ship, if they are there; a fresh pair while they are being changed.
    let mut g = if std::env::var_os("OWL_SHADERS").is_some() { unsafe { Gpu::with(0, true, &vs, &ps) } } else { Gpu::new(0, true) }.expect("a software device");
    let mut l = Shapes::default(); let mut worst = (0.0f64, ""); let mut most = 0;
    for (n, (what, k, x, theme, bits)) in cases().into_iter().enumerate() {
        let (left, top) = ((REACH.0 * k).ceil(), (REACH.1 * k).ceil()); let (w, h) = (left as u32 * 2, (top + REACH.2 * k).ceil() as u32);
        let (ox, oy) = (left + 0.37, top + 0.61); let mut p = Pixmap::new(w, h).unwrap();
        draw_owl(&mut Canvas { px: &mut p, ox, oy, k, alpha: 1.0 }, &x, theme, &bits); list_owl(&mut l, (w, h), (ox, oy, k), &x, theme, &bits, None); most = most.max(l.list.len());
        let q = g.picture(w, h, &l).unwrap();
        let owl = p.data().chunks_exact(4).filter(|c| c[3] > 0).count(); let mut d = Pixmap::new(w, h).unwrap(); let (mut off, mut sum) = (0, 0u64);
        for ((a, b), d) in p.data().chunks_exact(4).zip(q.chunks_exact(4)).zip(d.data_mut().chunks_exact_mut(4)) {
            let e = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap(); sum += e as u64; if e > 40 { off += 1; } d.copy_from_slice(&[e, e, e, 255]);
        }
        let share = off as f64 / owl as f64 * 100.0; println!("{what:>16} at {k}: {share:.2}% of the owl's pixels differ clearly, {:.2} of 255 on average", sum as f64 / owl as f64);
        if share > worst.0 { worst = (share, what); }
        if share > 0.6 || n % 9 == 0 { p.save_png(out.join(format!("7-{n:02}-processor.png"))).unwrap(); d.save_png(out.join(format!("7-{n:02}-difference.png"))).unwrap(); p.data_mut().copy_from_slice(&q); p.save_png(out.join(format!("7-{n:02}-card.png"))).unwrap(); }
    }
    println!("at most {most} shapes; the worst picture is off by {:.2}% ({})", worst.0, worst.1);
    assert!(worst.0 < 1.0, "the card draws a different owl");
}

/// What drawing costs the program's own thread, both ways. The software renderer works on other threads, as a real
/// card would work on its own, so this part of the comparison holds without one.
#[test]
fn what_it_saves() {
    use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    let cycles = || unsafe { let mut n = 0; let _ = QueryThreadCycleTime(GetCurrentThread(), &mut n); n };
    let per_us = { let (a, t) = (unsafe { core::arch::x86_64::_rdtsc() }, std::time::Instant::now()); std::thread::sleep(std::time::Duration::from_millis(100)); (unsafe { core::arch::x86_64::_rdtsc() } - a) as f64 / t.elapsed().as_secs_f64() / 1e6 };
    let mut g = Gpu::new(0, true).expect("a software device"); let mut l = Shapes::default();
    for (name, k) in [("Medium, 100% scaling", 0.74f32), ("Large, 150% scaling", 1.5), ("Huge, 200% scaling", 3.0)] {
        let (left, top) = ((REACH.0 * k).ceil(), (REACH.1 * k).ceil()); let (w, h) = (left as u32 * 2, (top + REACH.2 * k).ceil() as u32); let mut p = Pixmap::new(w, h).unwrap();
        let mut x = REST; let n = 120; let mut turn = |i: i32| { x[YAW] = i as f32 * 0.05; x[HYAW] = x[YAW]; x[LOPEN] = 0.8; x };
        let c = cycles(); for i in 0..n { let x = turn(i); p.data_mut().fill(0); draw_owl(&mut Canvas { px: &mut p, ox: left, oy: top, k, alpha: 1.0 }, &x, Theme::Midnight, &[]); } let a = cycles() - c;
        let c = cycles(); let mut asleep = 0; for i in 0..n { let x = turn(i); list_owl(&mut l, (w, h), (left, top, k), &x, Theme::Midnight, &[], None); g.rehearse(w, h, &l).unwrap(); let r = cycles(); std::thread::sleep(std::time::Duration::from_millis(4)); asleep += cycles() - r; } let b = cycles() - c - asleep;
        let us = |c: u64| c as f64 / per_us / n as f64; println!("SAVES {name}: {:.0} us a frame drawing it, {:.0} us handing it to a card ({} shapes)", us(a), us(b), l.list.len());
    }
}

//! Fills the owl's shapes on a graphics card, with Direct3D 11. Anything that goes wrong comes back as an error,
//! and the caller goes on with the processor; nothing here may stop the program.
use crate::shapes::{Hide, Shape, Shapes};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}};

pub static PARTS: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];
fn lap(i: usize, t: &mut u64) { let n = unsafe { core::arch::x86_64::_rdtsc() }; PARTS[i].fetch_add(n - *t, std::sync::atomic::Ordering::Relaxed); *t = n; }
type Res<T> = Result<T>;
/// Compiled from `owl.hlsl`; see `tests/gpu.rs`.
const VS: &[u8] = include_bytes!("owl.vs.bin");
const PS: &[u8] = include_bytes!("owl.ps.bin");
const HIDES: usize = 8;
const ROOM: usize = 4096; // shapes at most; an owl with all its feathers and hearts is about a thousand

#[repr(C)]
struct Frame { size: [f32; 4], hides: [Hide; HIDES] }

pub struct Gpu {
    pub name: String,
    /// Ask the card how long each frame takes it.
    pub timed: bool,
    dev: ID3D11Device, ctx: ID3D11DeviceContext, vs: ID3D11VertexShader, ps: ID3D11PixelShader, layout: ID3D11InputLayout,
    list: ID3D11Buffer, frame: ID3D11Buffer, over: ID3D11BlendState, most: ID3D11BlendState, raster: ID3D11RasterizerState, clocks: Clocks, set: bool,
}
// Made on one thread and then handed over whole to another; never shared.
unsafe impl Send for Gpu {}

fn made<T>(o: Option<T>) -> Res<T> { o.ok_or_else(|| Error::from_hresult(E_POINTER)) }

impl Gpu {
    /// Use the chip that drives the given screen. On a laptop that is nearly always the frugal one, and either way
    /// it is awake already. Windows' own software renderer does not count, unless `software` asks for it (in tests).
    pub fn new(screen: isize, software: bool) -> Res<Gpu> { unsafe { Gpu::with(screen, software, VS, PS) } }
    /// # Safety
    /// The two programs must be compiled from `owl.hlsl`.
    pub unsafe fn with(screen: isize, software: bool, vs: &[u8], ps: &[u8]) -> Res<Gpu> {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let (mut best, mut n) = (None::<(bool, IDXGIAdapter1)>, 0);
        while let Ok(a) = factory.EnumAdapters1(n) {
            n += 1; let d = a.GetDesc1()?;
            if d.VendorId == 0x1414 || d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 { continue; }
            let mut here = false; let mut o = 0;
            while let Ok(out) = a.EnumOutputs(o) { o += 1; here |= out.GetDesc().is_ok_and(|d| d.Monitor.0 as isize == screen); }
            if best.is_none() || here && !best.as_ref().unwrap().0 { best = Some((here, a)); }
        }
        let (mut dev, mut ctx) = (None, None); let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
        // The driver would start threads of its own to help with heavy scenes. This is not one, and they cost memory.
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
        let mut make = |a: Option<&IDXGIAdapter>, kind| D3D11CreateDevice(a, kind, HMODULE::default(), flags, Some(&levels), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx));
        let name = match best {
            Some((_, a)) if !software => { let d = a.GetDesc1()?; make(Some(&a.cast()?), D3D_DRIVER_TYPE_UNKNOWN)?; let s = String::from_utf16_lossy(&d.Description); s.trim_end_matches('\0').trim().to_string() }
            _ if software => { make(None, D3D_DRIVER_TYPE_WARP)?; "software".into() }
            _ => return Err(Error::from_hresult(DXGI_ERROR_NOT_FOUND)),
        };
        let (dev, ctx) = (made(dev)?, made(ctx)?);
        let (mut v, mut p, mut layout) = (None, None, None);
        dev.CreateVertexShader(vs, None, Some(&mut v))?; dev.CreatePixelShader(ps, None, Some(&mut p))?;
        let e = |n, f, o| D3D11_INPUT_ELEMENT_DESC { SemanticName: n, Format: f, AlignedByteOffset: o, InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA, InstanceDataStepRate: 1, ..Default::default() };
        dev.CreateInputLayout(&[e(s!("A"), DXGI_FORMAT_R32G32B32A32_FLOAT, 0), e(s!("B"), DXGI_FORMAT_R32G32B32A32_FLOAT, 16), e(s!("C"), DXGI_FORMAT_R32_FLOAT, 32),
            e(s!("D"), DXGI_FORMAT_R8G8B8A8_UNORM, 36), e(s!("E"), DXGI_FORMAT_R32_UINT, 40)], vs, Some(&mut layout))?;
        let buffer = |size: usize, bind: D3D11_BIND_FLAG| { let mut b = None; dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: bind.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() }, None, Some(&mut b))?; made(b) };
        let blend = |dst, op| { let mut d = D3D11_BLEND_DESC::default(); let mut b = None;
            d.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: true.into(), SrcBlend: D3D11_BLEND_ONE, DestBlend: dst, BlendOp: op, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: dst, BlendOpAlpha: op, RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8 };
            dev.CreateBlendState(&d, Some(&mut b))?; made(b) };
        let mut raster = None; dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() }, Some(&mut raster))?;
        Ok(Gpu {
            name, timed: false, vs: made(v)?, ps: made(p)?, layout: made(layout)?, list: buffer(ROOM * size_of::<Shape>(), D3D11_BIND_VERTEX_BUFFER)?, frame: buffer(size_of::<Frame>(), D3D11_BIND_CONSTANT_BUFFER)?,
            over: blend(D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_OP_ADD)?, most: blend(D3D11_BLEND_ONE, D3D11_BLEND_OP_MAX)?, raster: made(raster)?, clocks: Clocks::new(&dev), set: false, dev, ctx,
        })
    }

    unsafe fn write<T>(&self, to: &ID3D11Buffer, from: &[T]) -> Res<()> {
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(to, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?;
        std::ptr::copy_nonoverlapping(from.as_ptr(), m.pData.cast(), from.len()); self.ctx.Unmap(to, 0); Ok(())
    }
    unsafe fn view(&self, of: &ID3D11Texture2D) -> Res<ID3D11RenderTargetView> { let mut v = None; self.dev.CreateRenderTargetView(of, None, Some(&mut v))?; made(v) }
    /// What stays the same from one frame to the next.
    unsafe fn set_up(&mut self) {
        let c = &self.ctx; self.set = true;
        c.RSSetState(&self.raster); c.IASetInputLayout(&self.layout); c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c.IASetVertexBuffers(0, 1, Some(&Some(self.list.clone())), Some(&(size_of::<Shape>() as u32)), Some(&0));
        c.VSSetShader(&self.vs, None); c.PSSetShader(&self.ps, None); let b = [Some(self.frame.clone())]; c.VSSetConstantBuffers(0, Some(&b)); c.PSSetConstantBuffers(0, Some(&b));
    }
    unsafe fn draw(&mut self, onto: &ID3D11RenderTargetView, w: u32, h: u32, s: &Shapes) -> Res<()> {
        let mut f = Frame { size: [2.0 / w as f32, 2.0 / h as f32, 0.0, 0.0], hides: [Hide::default(); HIDES] };
        for (a, b) in f.hides.iter_mut().zip(&s.hides) { *a = *b; }
        let n = s.list.len().min(ROOM); let shadow = s.shadow.min(n);
        let mut t = core::arch::x86_64::_rdtsc(); let hollow = std::env::var("OWL_TEST_CARD").is_ok_and(|t| t.contains("hollow")); let n = if hollow { 0 } else { n }; let shadow = shadow.min(n);
        self.write(&self.frame, std::slice::from_ref(&f))?; self.write(&self.list, &s.list)?; lap(0, &mut t);
        if !self.set { self.set_up(); }
        let c = &self.ctx; if self.timed { self.clocks.start(c); } lap(3, &mut t);
        c.ClearRenderTargetView(onto, &[0.0; 4]); c.OMSetRenderTargets(Some(&[Some(onto.clone())]), None);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
        c.OMSetBlendState(&self.most, None, !0); c.DrawInstanced(6, shadow as u32, 0, 0);
        c.OMSetBlendState(&self.over, None, !0); c.DrawInstanced(6, (n - shadow) as u32, 0, shadow as u32);
        lap(2, &mut t); if self.timed { self.clocks.stop(c); } lap(3, &mut t);
        Ok(())
    }
    /// Everything that `Sheet::show` does short of showing it, for measuring.
    pub fn rehearse(&mut self, w: u32, h: u32, s: &Shapes) -> Res<()> { unsafe { let t = self.texture(w, h, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?; let v = self.view(&t)?; self.draw(&v, w, h, s)?; self.ctx.Flush(); Ok(()) } }
    /// How many frames may wait to be shown: one for each window that is drawn on, or they would hold each other up.
    pub fn queue(&self, n: u32) -> Res<()> { unsafe { self.dev.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(n) } }
    /// Milliseconds the card itself spent on a recent frame, if it says.
    pub fn busy(&self) -> Option<f32> { self.clocks.last }

    unsafe fn texture(&self, w: u32, h: u32, usage: D3D11_USAGE, bind: u32, cpu: u32) -> Res<ID3D11Texture2D> {
        let mut t = None; self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: bind, CPUAccessFlags: cpu, MiscFlags: 0 }, None, Some(&mut t))?; made(t)
    }
    /// Draw into memory instead of a window: premultiplied RGBA, row by row.
    pub fn picture(&mut self, w: u32, h: u32, s: &Shapes) -> Res<Vec<u8>> { unsafe {
        let (t, back) = (self.texture(w, h, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?, self.texture(w, h, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)?);
        let v = self.view(&t)?; self.draw(&v, w, h, s)?; self.ctx.CopyResource(&back, &t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&back, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { let row = std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), w as usize * 4); for p in row.chunks_exact(4) { out.extend([p[2], p[1], p[0], p[3]]); } }
        self.ctx.Unmap(&back, 0); Ok(out)
    } }
}

/// Asks the card how long it was at work. The answers come a few frames late, and are never waited for.
struct Clocks { sets: Vec<(ID3D11Query, ID3D11Query, ID3D11Query, bool)>, now: usize, last: Option<f32> }
impl Clocks {
    fn new(dev: &ID3D11Device) -> Clocks {
        let q = |k| { let mut q = None; unsafe { dev.CreateQuery(&D3D11_QUERY_DESC { Query: k, MiscFlags: 0 }, Some(&mut q)).ok()?; } q };
        let sets = (0..4).filter_map(|_| Some((q(D3D11_QUERY_TIMESTAMP_DISJOINT)?, q(D3D11_QUERY_TIMESTAMP)?, q(D3D11_QUERY_TIMESTAMP)?, false))).collect();
        Clocks { sets, now: 0, last: None }
    }
    unsafe fn start(&mut self, c: &ID3D11DeviceContext) {
        if self.sets.is_empty() { return; }
        self.now = (self.now + 1) % self.sets.len(); let (span, a, b, asked) = &mut self.sets[self.now];
        if *asked {
            let (mut d, mut t0, mut t1) = (D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), 0u64, 0u64); let no_wait = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
            let got = c.GetData(&*span, Some((&raw mut d).cast()), size_of_val(&d) as u32, no_wait).is_ok() && c.GetData(&*a, Some((&raw mut t0).cast()), 8, no_wait).is_ok() && c.GetData(&*b, Some((&raw mut t1).cast()), 8, no_wait).is_ok();
            if got && d.Frequency > 0 && !d.Disjoint.as_bool() && t1 >= t0 { self.last = Some((t1 - t0) as f32 / d.Frequency as f32 * 1000.0); }
        }
        *asked = true; c.Begin(&*span); c.End(&*a);
    }
    unsafe fn stop(&mut self, c: &ID3D11DeviceContext) { if let Some((span, _, b, _)) = self.sets.get(self.now) { c.End(b); c.End(span); } }
}

/// A see-through picture on a window. The window needs WS_EX_NOREDIRECTIONBITMAP.
pub struct Sheet { view: Option<ID3D11RenderTargetView>, chain: IDXGISwapChain1, size: (u32, u32), _on: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual) }
impl Sheet {
    /// # Safety
    /// `window` must be a live window of this thread.
    pub unsafe fn new(g: &Gpu, window: isize, w: u32, h: u32) -> Res<Sheet> {
        let dx: IDXGIDevice1 = g.dev.cast()?; g.queue(1)?; let factory: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
        let chain = factory.CreateSwapChainForComposition(&g.dev, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, Scaling: DXGI_SCALING_STRETCH, ..Default::default() }, None)?;
        let comp: IDCompositionDevice = DCompositionCreateDevice(&dx)?; let target = comp.CreateTargetForHwnd(HWND(window as _), true)?; let visual = comp.CreateVisual()?;
        visual.SetContent(&chain)?; target.SetRoot(&visual)?; comp.Commit()?;
        Ok(Sheet { view: None, chain, size: (w, h), _on: (comp, target, visual) })
    }
    pub fn show(&mut self, g: &mut Gpu, w: u32, h: u32, s: &Shapes) -> Res<()> { unsafe {
        // Buffers can only change size once nothing points at them.
        if (w, h) != self.size { self.view = None; g.ctx.OMSetRenderTargets(None, None); self.chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?; self.size = (w, h); }
        // The first buffer is always the one to draw on, whichever is on the screen.
        if self.view.is_none() { let back: ID3D11Texture2D = self.chain.GetBuffer(0)?; self.view = Some(g.view(&back)?); }
        g.draw(self.view.as_ref().unwrap(), w, h, s)?;
        let mut t = core::arch::x86_64::_rdtsc(); let r = self.chain.Present(0, DXGI_PRESENT(0)).ok(); lap(4, &mut t); r
    } }
}

use spike::*; use std::time::Instant;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::{*, Fxc::*}, Direct3D11::*, DirectComposition::*, Dxgi::{*, Common::*}}, UI::WindowsAndMessaging::*}};
const SRC: &str = "struct V { float4 p : SV_Position; float4 c : COLOR; }; V vs(float2 p : POSITION, float4 c : COLOR) { V v; v.p = float4(p, 0, 1); v.c = c; return v; } float4 ps(V v) : SV_Target { return v.c; }";
unsafe fn compile(f: PCSTR, t: PCSTR) -> ID3DBlob { let mut b = None; D3DCompile(SRC.as_ptr().cast(), SRC.len(), None, None, None, f, t, 0, 0, &mut b, None).unwrap(); b.unwrap() }
fn main() -> Result<()> { unsafe { let born = Instant::now(); let h = window(WS_EX_NOREDIRECTIONBITMAP);
    let (mut dev, mut ctx) = (None, None); let mut kind = "hardware";
    if D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).is_err() {
        kind = "WARP"; D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?; }
    let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.unwrap(), ctx.unwrap()); let dx: IDXGIDevice = dev.cast()?; let ad = dx.GetAdapter()?; let de = ad.GetDesc()?;
    println!("d3d11 {kind}: {}", String::from_utf16_lossy(&de.Description).trim_end_matches('\0')); let fac: IDXGIFactory2 = ad.GetParent()?;
    let mut size = (W, H);
    let sc = fac.CreateSwapChainForComposition(&dev, &DXGI_SWAP_CHAIN_DESC1 { Width: W, Height: H, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, Scaling: DXGI_SCALING_STRETCH, ..Default::default() }, None)?;
    let dc: IDCompositionDevice = DCompositionCreateDevice(&dx)?; let target = dc.CreateTargetForHwnd(h, true)?; let vis = dc.CreateVisual()?; vis.SetContent(&sc)?; target.SetRoot(&vis)?; dc.Commit()?;
    let (vb, pb) = (compile(s!("vs"), s!("vs_4_0")), compile(s!("ps"), s!("ps_4_0"))); let code = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize());
    let (mut vs, mut ps, mut il, mut buf, mut bs) = (None, None, None, None, None); dev.CreateVertexShader(code(&vb), None, Some(&mut vs))?; dev.CreatePixelShader(code(&pb), None, Some(&mut ps))?;
    let e = |n, f, o| D3D11_INPUT_ELEMENT_DESC { SemanticName: n, Format: f, AlignedByteOffset: o, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, ..Default::default() };
    dev.CreateInputLayout(&[e(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, 0), e(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 8)], code(&vb), Some(&mut il))?;
    dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: (VERTS * 12) as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() }, None, Some(&mut buf))?;
    let mut bd = D3D11_BLEND_DESC::default(); bd.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: true.into(), SrcBlend: D3D11_BLEND_ONE, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: 15 }; dev.CreateBlendState(&bd, Some(&mut bs))?;
    let buf = buf.unwrap(); let mut rs = None; dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ..Default::default() }, Some(&mut rs))?;
    run("Direct3D 11", born, h, |v, w, hh| {
        if (w, hh) != size { ctx.ClearState(); if sc.ResizeBuffers(0, w, hh, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).is_err() { return false; } size = (w, hh); let _ = SetWindowPos(h, None, 0, 0, w as i32, hh as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        let back: ID3D11Texture2D = sc.GetBuffer(0).unwrap(); let mut rt = None; dev.CreateRenderTargetView(&back, None, Some(&mut rt)).unwrap();
        let mut m = D3D11_MAPPED_SUBRESOURCE::default(); ctx.Map(&buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m)).unwrap(); std::ptr::copy_nonoverlapping(v.as_ptr(), m.pData.cast(), v.len()); ctx.Unmap(&buf, 0);
        ctx.OMSetRenderTargets(Some(&[rt.clone()]), None); ctx.ClearRenderTargetView(rt.as_ref().unwrap(), &[0.0; 4]); ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: hh as f32, MaxDepth: 1.0, ..Default::default() }])); ctx.RSSetState(rs.as_ref());
        ctx.IASetInputLayout(il.as_ref()); ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST); ctx.IASetVertexBuffers(0, 1, Some(&Some(buf.clone())), Some(&12), Some(&0));
        ctx.VSSetShader(vs.as_ref(), None); ctx.PSSetShader(ps.as_ref(), None); ctx.OMSetBlendState(bs.as_ref(), None, !0); ctx.Draw(v.len() as u32, 0); sc.Present(0, DXGI_PRESENT(0)).is_ok()
    }); Ok(()) } }

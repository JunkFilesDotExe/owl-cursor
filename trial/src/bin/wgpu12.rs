use spike::*; use std::{num::NonZeroIsize, time::Instant};
use raw_window_handle::*; use windows::Win32::UI::WindowsAndMessaging::*;
const SRC: &str = "struct V { @builtin(position) p: vec4f, @location(0) c: vec4f }; @vertex fn vs(@location(0) p: vec2f, @location(1) c: vec4f) -> V { return V(vec4f(p, 0.0, 1.0), c); } @fragment fn ps(v: V) -> @location(0) vec4f { return v.c; }";
fn main() { unsafe { let born = Instant::now(); let h = window(WS_EX_NOREDIRECTIONBITMAP);
    let mut d = wgpu::InstanceDescriptor::new_without_display_handle(); d.backends = wgpu::Backends::DX12; d.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual; d.flags = wgpu::InstanceFlags::empty();
    let inst = wgpu::Instance::new(d);
    let surf = inst.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(WindowsDisplayHandle::new().into()), raw_window_handle: Win32WindowHandle::new(NonZeroIsize::new(h.0 as isize).unwrap()).into() }).unwrap();
    let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::LowPower, compatible_surface: Some(&surf), ..Default::default() })).expect("no adapter");
    let info = ad.get_info(); println!("wgpu {:?}: {} ({:?})", info.backend, info.name, info.device_type);
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, required_limits: wgpu::Limits::downlevel_defaults(), ..Default::default() })).unwrap();
    let caps = surf.get_capabilities(&ad); println!("   alpha {:?}, present {:?}, formats {:?}", caps.alpha_modes, caps.present_modes, caps.formats);
    let mut cfg = surf.get_default_config(&ad, W, H).unwrap(); cfg.format = wgpu::TextureFormat::Bgra8Unorm; cfg.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied; cfg.present_mode = wgpu::PresentMode::AutoNoVsync; cfg.desired_maximum_frame_latency = 1; surf.configure(&dev, &cfg);
    let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SRC.into()) });
    let pipe = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: None, vertex: wgpu::VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4] })] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &sh, entry_point: Some("ps"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: cfg.format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
    let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (VERTS * 12) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    run("wgpu", born, h, |v, w, hh| {
        if (w, hh) != (cfg.width, cfg.height) { (cfg.width, cfg.height) = (w, hh); surf.configure(&dev, &cfg); let _ = SetWindowPos(h, None, 0, 0, w as i32, hh as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        q.write_buffer(&buf, 0, std::slice::from_raw_parts(v.as_ptr().cast(), v.len() * 12));
        let (wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t)) = surf.get_current_texture() else { return false }; let view = t.texture.create_view(&Default::default());
        let mut e = dev.create_command_encoder(&Default::default());
        { let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })], ..Default::default() }); p.set_pipeline(&pipe); p.set_vertex_buffer(0, buf.slice(..)); p.draw(0..v.len() as u32, 0..1); }
        q.submit([e.finish()]); q.present(t); true
    }); } }

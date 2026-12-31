use owl::shapes::{Hide, Shape, Shapes};
use wgpu::*;

const ROOM: usize = 4096;
#[repr(C)]
struct Frame { size: [f32; 4], hides: [Hide; 8] }
fn bytes<T>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) } }

pub struct Painter { pub name: String, pub dev: Device, queue: Queue, most: RenderPipeline, over: RenderPipeline, list: Buffer, frame: Buffer, bind: BindGroup }
impl Painter {
    pub const FORMAT: TextureFormat = TextureFormat::Bgra8Unorm;
    pub fn instance() -> Instance {
        let mut d = InstanceDescriptor::new_without_display_handle();
        // The only one of wgpu's ways to a window on Windows that can be see-through.
        d.backend_options.dx12.presentation_system = Dx12SwapchainKind::DxgiFromVisual; d.flags = InstanceFlags::empty();
        Instance::new(d)
    }
    pub fn new(inst: &Instance, on: Option<&Surface>) -> Result<(Painter, Adapter), String> {
        // The frugal chip on a laptop. (The main program takes whichever drives the screen; wgpu does not say.)
        let ad = pollster::block_on(inst.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::LowPower, compatible_surface: on, ..Default::default() })).map_err(|e| e.to_string())?;
        let limits = Limits { max_buffer_size: 1 << 24, ..Limits::downlevel_defaults() };
        let (dev, queue) = pollster::block_on(ad.request_device(&DeviceDescriptor { memory_hints: MemoryHints::MemoryUsage, required_limits: limits, ..Default::default() })).map_err(|e| e.to_string())?;
        let code = dev.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("owl.wgsl").into()) });
        let buffer = |size: usize, usage| dev.create_buffer(&BufferDescriptor { label: None, size: size as u64, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let layout = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
        let both = dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], ..Default::default() });
        const AT: [VertexAttribute; 5] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32, 3 => Unorm8x4, 4 => Uint32];
        let pipe = |to, op| {
            let c = BlendComponent { src_factor: BlendFactor::One, dst_factor: to, operation: op };
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: None, layout: Some(&both), primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
                vertex: VertexState { module: &code, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: size_of::<Shape>() as u64, step_mode: VertexStepMode::Instance, attributes: &AT })] },
                fragment: Some(FragmentState { module: &code, entry_point: Some("ps"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: Self::FORMAT, blend: Some(BlendState { color: c, alpha: c }), write_mask: ColorWrites::ALL })] }),
            })
        };
        let (most, over) = (pipe(BlendFactor::One, BlendOperation::Max), pipe(BlendFactor::OneMinusSrcAlpha, BlendOperation::Add));
        let (list, frame) = (buffer(ROOM * size_of::<Shape>(), BufferUsages::VERTEX), buffer(size_of::<Frame>(), BufferUsages::UNIFORM));
        let bind = dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &layout, entries: &[BindGroupEntry { binding: 0, resource: frame.as_entire_binding() }] });
        Ok((Painter { name: ad.get_info().name, dev, queue, most, over, list, frame, bind }, ad))
    }
    pub fn draw(&self, onto: &TextureView, (w, h): (u32, u32), s: &Shapes) -> CommandEncoder {
        let mut f = Frame { size: [2.0 / w as f32, 2.0 / h as f32, 0.0, 0.0], hides: [Hide::default(); 8] };
        for (a, b) in f.hides.iter_mut().zip(&s.hides) { *a = *b; }
        let n = s.list.len().min(ROOM); let shadow = s.shadow.min(n) as u32;
        self.queue.write_buffer(&self.frame, 0, bytes(std::slice::from_ref(&f))); self.queue.write_buffer(&self.list, 0, bytes(&s.list[..n]));
        let mut e = self.dev.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view: onto, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } })], ..Default::default() });
            p.set_bind_group(0, &self.bind, &[]); p.set_vertex_buffer(0, self.list.slice(..));
            p.set_pipeline(&self.most); p.draw(0..6, 0..shadow); p.set_pipeline(&self.over); p.draw(0..6, shadow..n as u32);
        }
        e
    }
    /// False when the surface has to be set up again.
    pub fn show(&self, on: &Surface, size: (u32, u32), s: &Shapes) -> bool {
        let (CurrentSurfaceTexture::Success(t) | CurrentSurfaceTexture::Suboptimal(t)) = on.get_current_texture() else { return false };
        let v = t.texture.create_view(&Default::default()); let e = self.draw(&v, size, s); self.queue.submit([e.finish()]); self.queue.present(t); true
    }
    /// Premultiplied RGBA, for the tests.
    pub fn picture(&self, (w, h): (u32, u32), s: &Shapes) -> Vec<u8> {
        let size = Extent3d { width: w, height: h, depth_or_array_layers: 1 }; let row = (w * 4).next_multiple_of(256);
        let t = self.dev.create_texture(&TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: Self::FORMAT, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
        let b = self.dev.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.draw(&t.create_view(&Default::default()), (w, h), s);
        e.copy_texture_to_buffer(t.as_image_copy(), TexelCopyBufferInfo { buffer: &b, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, size);
        self.queue.submit([e.finish()]); b.slice(..).map_async(MapMode::Read, |r| r.unwrap()); self.dev.poll(PollType::wait_indefinitely()).unwrap();
        let d = b.slice(..).get_mapped_range().unwrap(); d.chunks(row as usize).flat_map(|r| r[..w as usize * 4].chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]])).collect()
    }
}

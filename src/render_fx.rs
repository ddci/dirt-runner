//! Extra render features layered on the core renderer: grass, water, particles, HUD.
use crate::hud::{HudVert, ATLAS_H, ATLAS_W};
use crate::particles::ParticleInst;
use crate::render::*;
use wgpu::util::DeviceExt;

pub struct FxInput<'a> {
    pub particles: &'a [ParticleInst],
    /// how many of the last particles are lamps (drawn as glare after the fog)
    pub glows: usize,
    pub hud_verts: &'a [HudVert],
    pub hud_idx: &'a [u32],
}

impl<'a> FxInput<'a> {
    pub fn empty() -> FxInput<'static> {
        FxInput { particles: &[], glows: 0, hud_verts: &[], hud_idx: &[] }
    }
}

pub struct Fx {
    grass_depth: wgpu::RenderPipeline,
    grass_main: wgpu::RenderPipeline,
    grass_vbuf: wgpu::Buffer,
    grass_ibuf: wgpu::Buffer,
    grass_n: u32,
    water: wgpu::RenderPipeline,
    /// the mirror pass: water, glass, polished metal (only where the GPU traces rays)
    pub mirror: Option<[wgpu::RenderPipeline; 3]>,
    particles: wgpu::RenderPipeline,
    part_buf: wgpu::Buffer,
    part_cap: usize,
    part_count: u32,
    glow_count: u32,
    glow: wgpu::RenderPipeline,
    hud: wgpu::RenderPipeline,
    hud_bg: wgpu::BindGroup,
    hud_vbuf: wgpu::Buffer,
    hud_ibuf: wgpu::Buffer,
    hud_vcap: usize,
    hud_icap: usize,
    hud_count: u32,
    pub grass_enabled: bool,
}

impl Fx {
    #[allow(clippy::too_many_arguments)]
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, bgl_frame: &wgpu::BindGroupLayout, bgl_light: &wgpu::BindGroupLayout, bgl_post: &wgpu::BindGroupLayout, out_format: wgpu::TextureFormat, q: &Quality) -> Fx {
        use wgpu::CompareFunction as CF;
        let pl_frame = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("fx frame"), bind_group_layouts: &[Some(bgl_frame)], immediate_size: 0 });
        let pl_lit = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("fx lit"), bind_group_layouts: &[Some(bgl_frame), Some(bgl_light)], immediate_size: 0 });
        let pl_post = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("fx post"), bind_group_layouts: &[Some(bgl_frame), Some(bgl_light), Some(bgl_post)], immediate_size: 0 });
        let ms = q.msaa;
        // ---------------- grass
        let sh_grass = make_shader(device, "grass", &[SH_COMMON, SH_LIGHT, include_str!("shaders/grass.wgsl")]);
        const GVA: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x4];
        let glayout = [wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &GVA }];
        let dummy_t = [Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::empty() })];
        let hdr_t = [color_target(HDR_FMT, None)];
        let grass_depth = make_pipeline(device, PipeDesc { label: "grass depth", layout: &pl_frame, module: &sh_grass, vs: "vs", fs: Some("fs_depth"), buffers: &glayout, targets: &dummy_t, depth: depth_state(true, CF::Greater), cull: None, samples: ms, a2c: true });
        let grass_main = make_pipeline(device, PipeDesc { label: "grass main", layout: &pl_lit, module: &sh_grass, vs: "vs", fs: Some("fs"), buffers: &glayout, targets: &hdr_t, depth: depth_state(false, CF::GreaterEqual), cull: None, samples: ms, a2c: true });
        // two crossed cards, each 2 x 3 quads
        let mut gv: Vec<[f32; 4]> = Vec::new();
        let mut gi: Vec<u32> = Vec::new();
        for card in 0..2 {
            let base = gv.len() as u32;
            for row in 0..4 {
                let y = row as f32 / 3.0;
                gv.push([-0.5, y, card as f32, 0.0]);
                gv.push([0.5, y, card as f32, 0.0]);
            }
            for row in 0..3u32 {
                let a = base + row * 2;
                gi.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
        let grass_vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("grass v"), contents: bytemuck::cast_slice(&gv), usage: wgpu::BufferUsages::VERTEX });
        let grass_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("grass i"), contents: bytemuck::cast_slice(&gi), usage: wgpu::BufferUsages::INDEX });
        // ---------------- water
        let sh_water = make_shader(device, "water", &[SH_COMMON, SH_LIGHT, include_str!("shaders/water.wgsl")]);
        const CLIP_VA: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];
        const CLIP_IA: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Float32x4];
        let clip_layouts = [
            wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CLIP_VA },
            wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Instance, attributes: &CLIP_IA },
        ];
        let alpha_t = [color_target(HDR_FMT, Some(wgpu::BlendState::ALPHA_BLENDING))];
        let water = make_pipeline(device, PipeDesc { label: "water", layout: &pl_post, module: &sh_water, vs: "vs", fs: Some("fs"), buffers: &clip_layouts, targets: &alpha_t, depth: depth_state(false, CF::GreaterEqual), cull: None, samples: ms, a2c: false });
        // ---------------- the mirror pass: the same surfaces drawn again with a shader that casts one ray
        let mirror = if crate::render::rt_shaders() {
            let sh_wm = make_shader(device, "mirror water", &[SH_COMMON, SH_LIGHT, include_str!("shaders/water.wgsl")]);
            let sh_mm = make_shader(device, "mirror mesh", &[SH_COMMON, SH_LIGHT, include_str!("shaders/mesh.wgsl")]);
            let mt = [color_target(HDR_FMT, None)];
            let ml = crate::render::vertex_layouts();
            Some([
                make_pipeline(device, PipeDesc { label: "mirror water", layout: &pl_post, module: &sh_wm, vs: "vs_mirror", fs: Some("fs_mirror"), buffers: &clip_layouts, targets: &mt, depth: None, cull: None, samples: 1, a2c: false }),
                make_pipeline(device, PipeDesc { label: "mirror glass", layout: &pl_lit, module: &sh_mm, vs: "vs", fs: Some("fs_glass_mirror"), buffers: &ml, targets: &mt, depth: None, cull: None, samples: 1, a2c: false }),
                make_pipeline(device, PipeDesc { label: "mirror metal", layout: &pl_lit, module: &sh_mm, vs: "vs", fs: Some("fs_metal_mirror"), buffers: &ml, targets: &mt, depth: None, cull: None, samples: 1, a2c: false }),
            ])
        } else {
            None
        };
        // ---------------- particles
        let sh_part = make_shader(device, "particles", &[SH_COMMON, SH_LIGHT, include_str!("shaders/particles.wgsl")]);
        const PA: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let playout = [wgpu::VertexBufferLayout { array_stride: 64, step_mode: wgpu::VertexStepMode::Instance, attributes: &PA }];
        let premul_t = [color_target(HDR_FMT, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))];
        let particles = make_pipeline(device, PipeDesc { label: "particles", layout: &pl_post, module: &sh_part, vs: "vs", fs: Some("fs"), buffers: &playout, targets: &premul_t, depth: depth_state(false, CF::GreaterEqual), cull: None, samples: ms, a2c: false });
        let add_t = [color_target(HDR_FMT, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))];
        // no light textures here: last frame's picture is among them and this pass draws onto it
        let pl_glow = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("fx glow"), bind_group_layouts: &[Some(bgl_frame), None, Some(bgl_post)], immediate_size: 0 });
        let glow = make_pipeline(device, PipeDesc { label: "glows", layout: &pl_glow, module: &sh_part, vs: "vs_glow", fs: Some("fs_glow"), buffers: &playout, targets: &add_t, depth: None, cull: None, samples: 1, a2c: false });
        let part_cap = 4096;
        let part_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("particles"), size: (part_cap * 64) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        // ---------------- HUD
        let atlas = crate::hud::font_atlas();
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("font"),
            size: wgpu::Extent3d { width: ATLAS_W as u32, height: ATLAS_H as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &atlas_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &atlas,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS_W as u32), rows_per_image: Some(ATLAS_H as u32) },
            wgpu::Extent3d { width: ATLAS_W as u32, height: ATLAS_H as u32, depth_or_array_layers: 1 },
        );
        let atlas_view = atlas_tex.create_view(&Default::default());
        let bgl_hud = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud"),
            entries: &[
                tex_entry(0, wgpu::TextureViewDimension::D2, true),
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let hud_samp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let hud_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud"),
            layout: &bgl_hud,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&atlas_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&hud_samp) }],
        });
        let pl_hud = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("hud"), bind_group_layouts: &[Some(&bgl_hud)], immediate_size: 0 });
        let sh_hud = make_shader(device, "hud", &[include_str!("shaders/hud.wgsl")]);
        const HA: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
        let hlayout = [wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &HA }];
        let hud = make_pipeline(device, PipeDesc { label: "hud", layout: &pl_hud, module: &sh_hud, vs: "vs", fs: Some("fs"), buffers: &hlayout, targets: &[color_target(out_format, Some(wgpu::BlendState::ALPHA_BLENDING))], depth: None, cull: None, samples: 1, a2c: false });
        let (hud_vcap, hud_icap) = (8192, 16384);
        let hud_vbuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hud v"), size: (hud_vcap * 20) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let hud_ibuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hud i"), size: (hud_icap * 4) as u64, usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Fx {
            grass_depth,
            grass_main,
            grass_vbuf,
            grass_ibuf,
            grass_n: q.grass_n,
            water,
            particles,
            part_buf,
            part_cap,
            part_count: 0,
            glow_count: 0,
            glow,
            hud,
            hud_bg,
            hud_vbuf,
            hud_ibuf,
            hud_vcap,
            hud_icap,
            hud_count: 0,
            grass_enabled: true,
            mirror,
        }
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, input: &FxInput, _size: (u32, u32)) {
        if input.particles.len() > self.part_cap {
            self.part_cap = input.particles.len().next_power_of_two();
            self.part_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("particles"), size: (self.part_cap * 64) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.glow_count = input.glows.min(input.particles.len()) as u32;
        self.part_count = input.particles.len() as u32 - self.glow_count;
        if !input.particles.is_empty() {
            queue.write_buffer(&self.part_buf, 0, bytemuck::cast_slice(input.particles));
        }
        if input.hud_verts.len() > self.hud_vcap {
            self.hud_vcap = input.hud_verts.len().next_power_of_two();
            self.hud_vbuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hud v"), size: (self.hud_vcap * 20) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        if input.hud_idx.len() > self.hud_icap {
            self.hud_icap = input.hud_idx.len().next_power_of_two();
            self.hud_ibuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("hud i"), size: (self.hud_icap * 4) as u64, usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.hud_count = input.hud_idx.len() as u32;
        if self.hud_count > 0 {
            queue.write_buffer(&self.hud_vbuf, 0, bytemuck::cast_slice(input.hud_verts));
            queue.write_buffer(&self.hud_ibuf, 0, bytemuck::cast_slice(input.hud_idx));
        }
    }

    fn draw_grass(&self, rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline) {
        if !self.grass_enabled {
            return;
        }
        rp.set_pipeline(pipe);
        rp.set_vertex_buffer(0, self.grass_vbuf.slice(..));
        rp.set_index_buffer(self.grass_ibuf.slice(..), wgpu::IndexFormat::Uint32);
        let near = self.grass_n * self.grass_n;
        rp.draw_indexed(0..36, 0, 0..near);
        // the far ring of clumps
        let m = self.grass_far_n();
        rp.draw_indexed(0..36, 0, near..near + m * m);
    }
    /// Cells across the far grass ring (each 3.4 times a near cell).
    pub fn grass_far_n(&self) -> u32 {
        self.grass_n * 3 / 4
    }
    pub fn draw_depth(&self, rp: &mut wgpu::RenderPass<'_>) {
        self.draw_grass(rp, &self.grass_depth);
    }
    pub fn draw_opaque(&self, rp: &mut wgpu::RenderPass<'_>) {
        self.draw_grass(rp, &self.grass_main);
    }
    pub fn begin_water(&self, rp: &mut wgpu::RenderPass<'_>) -> bool {
        rp.set_pipeline(&self.water);
        true
    }
    pub fn draw_transparent(&self, rp: &mut wgpu::RenderPass<'_>) {
        if self.part_count > 0 {
            rp.set_pipeline(&self.particles);
            rp.set_vertex_buffer(0, self.part_buf.slice(..));
            rp.draw(0..6, 0..self.part_count);
        }
    }
    /// Lamps as glare, over the fogged picture.
    pub fn draw_glows(&self, rp: &mut wgpu::RenderPass<'_>) {
        if self.glow_count > 0 {
            rp.set_pipeline(&self.glow);
            rp.set_vertex_buffer(0, self.part_buf.slice(..));
            rp.draw(0..6, self.part_count..self.part_count + self.glow_count);
        }
    }
    pub fn draw_hud(&self, rp: &mut wgpu::RenderPass<'_>) {
        if self.hud_count > 0 {
            rp.set_pipeline(&self.hud);
            rp.set_bind_group(0, &self.hud_bg, &[]);
            rp.set_vertex_buffer(0, self.hud_vbuf.slice(..));
            rp.set_index_buffer(self.hud_ibuf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..self.hud_count, 0, 0..1);
        }
    }
}

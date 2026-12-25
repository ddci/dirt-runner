//! The renderer: GPU resources, passes and frame orchestration.
use crate::env::Env;
use crate::mesh::{Mesh, Vertex};
use crate::terrain::{Terrain, DEF};
use crate::world::{HM, SM, WORLD};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

pub const HDR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const DEF_MIPS: u32 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub clip_n: u32,
    pub shadow_res: u32,
    pub msaa: u32,
    pub tex_res: usize,
    pub grass_n: u32,
    pub shadow_dist: f32,
    pub tree_lod: f32,
    /// internal render resolution relative to the window (the image is upscaled at the end)
    pub render_scale: f32,
    /// hardware ray tracing: 0 = off, 1 = on with a quarter of the pixels traced per frame, 2 = every pixel
    pub rt: u32,
}
impl Quality {
    pub fn internal(&self, w: u32, h: u32) -> (u32, u32) {
        (((w as f32 * self.render_scale) as u32).max(16), ((h as f32 * self.render_scale) as u32).max(16))
    }
    pub fn preset(name: &str) -> Quality {
        match name {
            "low" => Quality { clip_n: 256, shadow_res: 1024, msaa: 4, tex_res: 512, grass_n: 200, shadow_dist: 150.0, tree_lod: 0.7, render_scale: 1.0, rt: 0 },
            "medium" => Quality { clip_n: 384, shadow_res: 2048, msaa: 4, tex_res: 1024, grass_n: 300, shadow_dist: 190.0, tree_lod: 1.0, render_scale: 1.0, rt: 0 },
            "ultra" => Quality { clip_n: 512, shadow_res: 4096, msaa: 4, tex_res: 1024, grass_n: 520, shadow_dist: 260.0, tree_lod: 1.6, render_scale: 1.0, rt: 0 },
            _ => Quality { clip_n: 512, shadow_res: 2048, msaa: 4, tex_res: 1024, grass_n: 420, shadow_dist: 230.0, tree_lod: 1.25, render_scale: 1.0, rt: 0 },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub dir: Vec3,
    pub up: Vec3,
    pub fov_y: f32,
    pub near: f32,
    pub aspect: f32,
}
impl Camera {
    pub fn view(&self) -> Mat4 {
        Mat4::look_to_rh(self.pos, self.dir, self.up)
    }
    pub fn proj(&self) -> Mat4 {
        Mat4::perspective_infinite_reverse_rh(self.fov_y, self.aspect, self.near)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub m: [[f32; 4]; 3],
    pub tint: [f32; 4],
    /// x = fade (1 = fully visible), y = 1 to use the complementary dither pattern
    pub extra: [f32; 4],
}
impl Instance {
    pub fn new(mat: Mat4, tint: [f32; 4]) -> Instance {
        let t = mat.transpose().to_cols_array_2d();
        Instance { m: [t[0], t[1], t[2]], tint, extra: [1.0, 0.0, 0.0, 0.0] }
    }
    /// Same instance, partially faded (used for LOD cross-fades and distance fade-out).
    pub fn faded(mut self, fade: f32, complementary: bool) -> Instance {
        self.extra = [fade, if complementary { 1.0 } else { 0.0 }, 0.0, 0.0];
        self
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub inv_view_proj: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub cam_pos: [f32; 4],
    pub cam_fwd: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun_color: [f32; 4],
    pub amb_sky: [f32; 4],
    pub amb_horizon: [f32; 4],
    pub amb_ground: [f32; 4],
    pub fog_color: [f32; 4],
    pub fog_params: [f32; 4],
    pub screen: [f32; 4],
    pub wind: [f32; 4],
    pub cascade_vp: [[[f32; 4]; 4]; 4],
    pub cascade_far: [f32; 4],
    pub cascade_texel: [f32; 4],
    pub lamp_pos: [[f32; 4]; 2],
    pub lamp_dir: [[f32; 4]; 2],
    pub misc: [f32; 4],
    pub veh_pos: [f32; 4],
    pub quality: [f32; 4],
    pub cascade_uv: [f32; 4],
    /// x = rain intensity, y = ground wetness, z = puddle rise (m), w = overcast
    pub weather: [f32; 4],
    /// x = chassis height of the wading tide mark, y = how wet it still is
    pub veh_wade: [f32; 4],
    /// x = ray tracing (0 off, 1 on, 2 on with usable history), y = which pixel of each cell is traced
    /// this frame, z = cell size, w = 1 bounce light, 2 bounce light and contact shadows
    pub rt: [f32; 4],
    /// x = debug view (0 = none)
    pub debug: [f32; 4],
    pub prev_view_proj: [[f32; 4]; 4],
    /// the headlamps' own shadow map (layer 4 of the shadow array): view-projection from between the lamps
    pub lamp_vp: [[f32; 4]; 4],
    /// street lamps, all of them: x = 1 when any is lit, y = cells of the grid per metre
    pub pl_info: [f32; 4],
    /// position + reach, colour + strength (0 = out)
    pub pl_pos: [[f32; 4]; PL_MAX],
    pub pl_col: [[f32; 4]; PL_MAX],
    /// which lamps reach each cell of a grid laid over the world: eight to a cell, a byte each, 255 = no more
    pub pl_grid: [[u32; 4]; PL_GRID * PL_GRID / 2],
}

/// The most street lamps the world may hold, and the cells along a side of the grid they are sorted into.
pub const PL_MAX: usize = 96;
pub const PL_GRID: usize = 32;

/// Every street lamp of the world, sorted once into a grid, so that a point on the ground is lit by the lamps
/// that reach it however far it is from the camera, and the cost does not grow with the number of lamps.
pub struct LampSet {
    pub n: usize,
    /// 1 when the lamps are lit at all
    pub on: f32,
    pub pos: [[f32; 4]; PL_MAX],
    pub col: [[f32; 4]; PL_MAX],
    pub grid: [[u32; 4]; PL_GRID * PL_GRID / 2],
}

impl LampSet {
    pub fn empty() -> Box<LampSet> {
        Box::new(LampSet { n: 0, on: 0.0, pos: [[0.0; 4]; PL_MAX], col: [[0.0; 4]; PL_MAX], grid: [[u32::MAX; 4]; PL_GRID * PL_GRID / 2] })
    }
    /// `lamps`: where each bulb hangs and its colour; `reach`: how far its light carries; `world`: side of the world.
    pub fn build(lamps: &[(Vec3, [f32; 3])], reach: f32, world: f32) -> Box<LampSet> {
        let mut s = Self::empty();
        s.n = lamps.len().min(PL_MAX);
        for (i, (p, c)) in lamps.iter().take(PL_MAX).enumerate() {
            s.pos[i] = [p.x, p.y, p.z, reach];
            s.col[i] = [c[0], c[1], c[2], 0.0];
        }
        let cell = world / PL_GRID as f32;
        for cz in 0..PL_GRID {
            for cx in 0..PL_GRID {
                let lo = Vec2::new(cx as f32 * cell - world * 0.5, cz as f32 * cell - world * 0.5);
                let mid = lo + Vec2::splat(cell * 0.5);
                // the lamps whose pool touches this cell, the nearest to its middle first
                let mut hit: Vec<(f32, usize)> = (0..s.n)
                    .filter_map(|i| {
                        let p = Vec2::new(s.pos[i][0], s.pos[i][2]);
                        let q = p.clamp(lo, lo + Vec2::splat(cell));
                        ((p - q).length() < reach).then(|| ((p - mid).length(), i))
                    })
                    .collect();
                hit.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut words = [u32::MAX; 2];
                for (k, (_, i)) in hit.iter().take(8).enumerate() {
                    let sh = (k % 4) * 8;
                    words[k / 4] = (words[k / 4] & !(255 << sh)) | ((*i as u32) << sh);
                }
                let ci = cz * PL_GRID + cx;
                s.grid[ci / 2][(ci % 2) * 2] = words[0];
                s.grid[ci / 2][(ci % 2) * 2 + 1] = words[1];
            }
        }
        s
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassU {
    view_proj: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    params: [f32; 4],
}

/// Per-frame dynamic state the game hands to the renderer.
#[derive(Clone, Copy, Default)]
pub struct FrameExtras {
    pub lamp_pos: [[f32; 4]; 2],
    pub lamp_dir: [[f32; 4]; 2],
    pub brake: f32,
    pub reverse: f32,
    pub headlight: f32,
    pub veh_pos: Vec3,
    pub time: f32,
    pub frame: u32,
    pub weather: [f32; 4],
    pub veh_wade: [f32; 4],
}

/// Camera + shadow cascade set for one frame, also used for culling.
pub struct Views {
    pub cam: Camera,
    pub view_proj: Mat4,
    pub planes: [Vec4; 5],
    pub casc_vp: [Mat4; 4],
    pub casc_far: [f32; 4],
    pub casc_texel: [f32; 4],
    pub casc_center: [Vec3; 4],
    pub casc_radius: [f32; 4],
    pub sun_dir: Vec3,
    /// false = keep last frame's shadow map for this cascade (far cascades refresh less often)
    pub casc_update: [bool; 4],
}

impl Views {
    pub fn new(cam: Camera, sun_dir: Vec3, shadow_res: u32, shadow_dist: f32) -> Views {
        let view = cam.view();
        let vp = cam.proj() * view;
        let r = |i: usize| vp.row(i);
        let norm = |p: Vec4| p / p.truncate().length();
        let planes = [norm(r(3) + r(0)), norm(r(3) - r(0)), norm(r(3) + r(1)), norm(r(3) - r(1)), norm(r(3) - r(2))];
        let splits = [0.0, shadow_dist * 0.045, shadow_dist * 0.15, shadow_dist * 0.42, shadow_dist];
        let right = cam.dir.cross(cam.up).normalize();
        let up = right.cross(cam.dir);
        let th = (cam.fov_y * 0.5).tan();
        let tw = th * cam.aspect;
        let light_up = if sun_dir.y.abs() > 0.98 { Vec3::X } else { Vec3::Y };
        let lview = Mat4::look_to_rh(Vec3::ZERO, -sun_dir, light_up);
        let mut casc_vp = [Mat4::IDENTITY; 4];
        let mut casc_texel = [0.0; 4];
        let mut casc_center = [Vec3::ZERO; 4];
        let mut casc_radius = [0.0; 4];
        for c in 0..4 {
            let (n, f) = (splits[c].max(cam.near), splits[c + 1]);
            // bounding sphere of the frustum slice
            let mut corners = [Vec3::ZERO; 8];
            let mut k = 0;
            for d in [n, f] {
                for sx in [-1.0f32, 1.0] {
                    for sy in [-1.0f32, 1.0] {
                        corners[k] = cam.pos + cam.dir * d + right * (sx * tw * d) + up * (sy * th * d);
                        k += 1;
                    }
                }
            }
            let center = cam.pos + cam.dir * ((n + f) * 0.5);
            let mut radius = 0.0f32;
            for p in corners {
                radius = radius.max((p - center).length());
            }
            let radius = (radius * 16.0).ceil() / 16.0;
            let texel = 2.0 * radius / (shadow_res as f32 * CASC_SCALE[c]);
            let mut cl = lview.transform_point3(center);
            cl.x = (cl.x / texel).round() * texel;
            cl.y = (cl.y / texel).round() * texel;
            let back = 260.0;
            let proj = Mat4::orthographic_rh(cl.x - radius, cl.x + radius, cl.y - radius, cl.y + radius, -(cl.z + radius + back), -(cl.z - radius));
            casc_vp[c] = proj * lview;
            casc_texel[c] = texel;
            casc_center[c] = center;
            casc_radius[c] = radius;
        }
        Views { cam, view_proj: vp, planes, casc_vp, casc_far: [splits[1], splits[2], splits[3], splits[4]], casc_texel, casc_center, casc_radius, sun_dir, casc_update: [true; 4] }
    }
    #[inline]
    pub fn visible(&self, c: Vec3, r: f32) -> bool {
        for p in &self.planes {
            if p.x * c.x + p.y * c.y + p.z * c.z + p.w < -r {
                return false;
            }
        }
        true
    }
    #[inline]
    pub fn in_cascade(&self, i: usize, c: Vec3, r: f32) -> bool {
        let d = c - self.casc_center[i];
        let along = d.dot(self.sun_dir);
        let perp = d - self.sun_dir * along;
        let lim = self.casc_radius[i] + r;
        // casters further towards the sun than a tall tree's shadow can reach are irrelevant
        let reach = (45.0 / self.sun_dir.y.max(0.05)).min(260.0);
        perp.length_squared() < lim * lim && along > -lim && along < lim + reach
    }
}

/// Far cascades are rendered into a quarter of their shadow-map layer.
pub const CASC_SCALE: [f32; 4] = [1.0, 1.0, 0.5, 0.5];

#[derive(Clone, Copy)]
pub struct DrawItem {
    pub model: usize,
    pub first: u32,
    pub count: u32,
}

#[derive(Default)]
pub struct DrawLists {
    pub instances: Vec<Instance>,
    /// 0 = main view, 1..=4 = shadow cascades
    pub items: [Vec<DrawItem>; 5],
}

pub struct ModelDesc {
    pub opaque: Mesh,
    pub cutout: Mesh,
}

struct GpuModel {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    n_opaque: u32,
    n_cutout: u32,
    n_glass: u32,
    /// has polished metal that the mirror pass should trace
    mirror: bool,
    pub center: Vec3,
    pub radius: f32,
}

struct Targets {
    w: u32,
    h: u32,
    depth_ms: wgpu::TextureView,
    dummy_ms: wgpu::TextureView,
    hdr_ms: wgpu::TextureView,
    lin_depth: wgpu::TextureView,
    ssao_raw: wgpu::TextureView,
    ssao: wgpu::TextureView,
    hdr_a: wgpu::TextureView,
    hdr_b: wgpu::TextureView,
    hdr_c: wgpu::TextureView,
    bloom: Vec<wgpu::TextureView>,
    ldr: wgpu::TextureView,
    bg_light: wgpu::BindGroup,
    bg_lin: wgpu::BindGroup,
    bg_ssao: wgpu::BindGroup,
    bg_ssao_blur: wgpu::BindGroup,
    bg_fog: wgpu::BindGroup,
    fog_half: wgpu::TextureView,
    bg_fog_apply: wgpu::BindGroup,
    bg_bloom_src: wgpu::BindGroup,
    bg_bloom: Vec<wgpu::BindGroup>,
    bg_tonemap: wgpu::BindGroup,
    bg_fxaa: wgpu::BindGroup,
    pub bg_water: wgpu::BindGroup,
    /// half-resolution buffer of traced reflections, and the light bind group to use while drawing into it
    mirror: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    rt: Option<RtTargets>,
}

/// Render targets of the ray-traced screen pass.
struct RtTargets {
    fresh: wgpu::TextureView,
    hist: [wgpu::TextureView; 2],
    dhist: [wgpu::TextureView; 2],
    tmp: wgpu::TextureView,
    gi: wgpu::TextureView,
    bg_trace: wgpu::BindGroup,
    bg_temporal: [wgpu::BindGroup; 2],
    bg_filter_a: [wgpu::BindGroup; 2],
    bg_filter_b: [wgpu::BindGroup; 2],
    /// screen pixels per traced pixel, each way
    div: u32,
    gid: wgpu::TextureView,
}

/// Names of the timed stages of a frame (see `GpuProf`).
/// Depth range of the headlamps' shadow map. The near plane lies beyond the truck's own nose, so the
/// bull bar in front of the lamps does not throw its shadow down the whole road.
pub const LAMP_NEAR: f32 = 1.3;
pub const LAMP_FAR: f32 = 90.0;

pub const PROF_STAGES: [&str; 6] = ["shadow maps", "depth prepass", "ray tracing / ssao", "main pass", "water + glass", "post"];

/// GPU time of each stage of the frame, from timestamp queries written at pass boundaries.
pub struct GpuProf {
    pub on: bool,
    qs: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: std::sync::Arc<std::sync::atomic::AtomicU8>,
    period: f32,
    /// smoothed milliseconds per stage
    pub ms: [f32; 6],
    pub samples: u32,
}

impl GpuProf {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> GpuProf {
        let n = PROF_STAGES.len() as u64 * 2;
        GpuProf {
            on: false,
            qs: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("prof"), ty: wgpu::QueryType::Timestamp, count: n as u32 }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor { label: Some("prof resolve"), size: n * 8, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false }),
            read: device.create_buffer(&wgpu::BufferDescriptor { label: Some("prof read"), size: n * 8, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            state: Default::default(),
            period: queue.get_timestamp_period(),
            ms: [0.0; 6],
            samples: 0,
        }
    }
    /// Take in the results of an earlier frame, if they have arrived.
    fn collect(&mut self) {
        use std::sync::atomic::Ordering::SeqCst;
        if self.state.load(SeqCst) != 2 {
            return;
        }
        if let Ok(data) = self.read.slice(..).get_mapped_range() {
            let t: &[u64] = bytemuck::cast_slice(&data);
            for k in 0..PROF_STAGES.len() {
                let (a, b) = (t[k * 2], t[k * 2 + 1]);
                if b > a && a != 0 {
                    let ms = (b - a) as f32 * self.period * 1e-6;
                    self.ms[k] = if self.samples == 0 { ms } else { self.ms[k] * 0.9 + ms * 0.1 };
                }
            }
            self.samples += 1;
        }
        self.read.unmap();
        self.state.store(0, SeqCst);
    }
    fn free(&self) -> bool {
        self.on && self.state.load(std::sync::atomic::Ordering::SeqCst) == 0
    }
    fn writes(&self, active: bool, begin: Option<usize>, end: Option<usize>) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        if !active || (begin.is_none() && end.is_none()) {
            return None;
        }
        Some(wgpu::RenderPassTimestampWrites { query_set: &self.qs, beginning_of_pass_write_index: begin.map(|k| k as u32 * 2), end_of_pass_write_index: end.map(|k| k as u32 * 2 + 1) })
    }
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub quality: Quality,
    pub out_format: wgpu::TextureFormat,
    targets: Targets,
    bgl_frame: wgpu::BindGroupLayout,
    bgl_light: wgpu::BindGroupLayout,
    bgl_post: wgpu::BindGroupLayout,
    bgl_lin: wgpu::BindGroupLayout,
    globals_buf: wgpu::Buffer,
    pass_bufs: Vec<wgpu::Buffer>,
    bg_frame: Vec<wgpu::BindGroup>,
    shadow_view: wgpu::TextureView,
    shadow_layers: Vec<wgpu::TextureView>,
    shadow_samp: wgpu::Sampler,
    deform_tex: wgpu::Texture,
    ripple_tex: wgpu::Texture,
    lamp_tex: wgpu::Texture,
    deform_mips: Vec<Vec<i16>>,
    models: Vec<GpuModel>,
    inst_buf: wgpu::Buffer,
    inst_cap: usize,
    clip_vbuf: wgpu::Buffer,
    clip_ibuf: wgpu::Buffer,
    clip_full: u32,
    clip_ring: Vec<(u32, u32)>,
    clip_inst: wgpu::Buffer,
    clip_levels: u32,
    clip_holes: Vec<usize>,
    p: Pipelines,
    pub extra: crate::render_fx::Fx,
    pub globals: Globals,
    /// the street lamps (set once by the game; strengths change as lamps flicker and fall)
    pub lamps: Box<LampSet>,
    pub dbg: String,
    /// hardware ray tracing, where the GPU offers it
    pub rt: Option<crate::rt::Rt>,
    rt_pipes: Option<RtPipes>,
    bgl_rt: wgpu::BindGroupLayout,
    prev_vp: Mat4,
    rt_frame: u32,
    lamp_dirty: bool,
    rt_history: bool,
    /// 0 = normal image; otherwise one channel of the shading (see DEBUG_VIEWS)
    pub debug_view: u32,
    pub prof: Option<GpuProf>,
}

/// What `debug_view` shows.
pub const DEBUG_VIEWS: [&str; 10] = ["off", "albedo", "normals", "roughness", "metallic", "sun shadow", "indirect light", "reflections", "ambient occlusion", "wetness"];

struct RtPipes {
    trace: wgpu::RenderPipeline,
    temporal: wgpu::RenderPipeline,
    filter_a: wgpu::RenderPipeline,
    filter_b: wgpu::RenderPipeline,
}

struct Pipelines {
    terrain_depth: wgpu::RenderPipeline,
    terrain_main: wgpu::RenderPipeline,
    terrain_shadow: wgpu::RenderPipeline,
    mesh_depth: wgpu::RenderPipeline,
    mesh_depth_cut: wgpu::RenderPipeline,
    mesh_main: wgpu::RenderPipeline,
    mesh_main_cut: wgpu::RenderPipeline,
    mesh_glass: wgpu::RenderPipeline,
    mesh_shadow: wgpu::RenderPipeline,
    mesh_shadow_cut: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    linearize: wgpu::RenderPipeline,
    ssao: wgpu::RenderPipeline,
    ssao_blur: wgpu::RenderPipeline,
    fog: wgpu::RenderPipeline,
    fog_apply: wgpu::RenderPipeline,
    bloom_first: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    tonemap: wgpu::RenderPipeline,
    fxaa: wgpu::RenderPipeline,
}

pub const SH_COMMON: &str = include_str!("shaders/common.wgsl");
pub const SH_LIGHT: &str = include_str!("shaders/lighting.wgsl");

/// Set once the device is known to support ray queries: every lit shader is then built with them.
pub static RT_SHADERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Experimental: surface shaders cast their own mirror rays for what the screen does not show.
pub static RT_REFLECT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Were the shaders built for a device that traces rays?
pub fn rt_shaders() -> bool {
    RT_SHADERS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn make_shader(device: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    let rt = RT_SHADERS.load(std::sync::atomic::Ordering::Relaxed);
    // Only the traced screen pass casts rays. Everything else reads the result of
    // the screen pass: on Apple GPUs a fragment shader that so much as contains a ray query runs several
    // times slower, whether or not the query is ever executed.
    // `--rt-reflections` puts them into the surface shaders as well (experimental: see docs/rendering_changes.md).
    let rays = rt && (label == "rt pass" || label.starts_with("mirror") || RT_REFLECT.load(std::sync::atomic::Ordering::Relaxed));
    let mut src = String::new();
    if rays && parts.iter().any(|p| *p == SH_LIGHT) {
        src.push_str("enable wgpu_ray_query;\n");
    }
    for p in parts {
        src.push_str(p);
        src.push('\n');
        if *p == SH_LIGHT {
            // the lighting code calls into the ray tracing helpers, real or inert
            if !rt {
                src.push_str(include_str!("shaders/rt_off.wgsl"));
            } else {
                src.push_str(if rays { include_str!("shaders/rt_on.wgsl") } else { include_str!("shaders/rt_norays.wgsl") });
                src.push('\n');
                src.push_str(include_str!("shaders/rt_fetch.wgsl"));
            }
            src.push('\n');
        }
    }
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) })
}

pub fn tex_entry(binding: u32, dim: wgpu::TextureViewDimension, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: dim, multisampled: false },
        count: None,
    }
}

pub struct PipeDesc<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vs: &'a str,
    pub fs: Option<&'a str>,
    pub buffers: &'a [wgpu::VertexBufferLayout<'a>],
    pub targets: &'a [Option<wgpu::ColorTargetState>],
    pub depth: Option<wgpu::DepthStencilState>,
    pub cull: Option<wgpu::Face>,
    pub samples: u32,
    pub a2c: bool,
}

pub fn make_pipeline(device: &wgpu::Device, d: PipeDesc) -> wgpu::RenderPipeline {
    let buffers: Vec<Option<wgpu::VertexBufferLayout>> = d.buffers.iter().cloned().map(Some).collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.label),
        layout: Some(d.layout),
        vertex: wgpu::VertexState { module: d.module, entry_point: Some(d.vs), compilation_options: Default::default(), buffers: &buffers },
        primitive: wgpu::PrimitiveState { cull_mode: d.cull, ..Default::default() },
        depth_stencil: d.depth,
        multisample: wgpu::MultisampleState { count: d.samples, mask: !0, alpha_to_coverage_enabled: d.a2c },
        fragment: d.fs.map(|fs| wgpu::FragmentState { module: d.module, entry_point: Some(fs), compilation_options: Default::default(), targets: d.targets }),
        multiview_mask: None,
        cache: None,
    })
}

pub fn depth_state(write: bool, compare: wgpu::CompareFunction) -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState { format: DEPTH_FMT, depth_write_enabled: Some(write), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() })
}

fn shadow_depth_state() -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState {
        format: DEPTH_FMT,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: Default::default(),
        bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.2, clamp: 0.0 },
    })
}

pub fn color_target(format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })
}

fn make_tex(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const VA: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint8x4];
    const IA: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
    [
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &VA },
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &IA },
    ]
}

impl Renderer {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, out_format: wgpu::TextureFormat, w: u32, h: u32, quality: Quality, terrain: &Terrain, mats: &crate::texgen::Materials) -> Renderer {
        let t0 = std::time::Instant::now();
        let rt_ok = device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
        RT_SHADERS.store(rt_ok, std::sync::atomic::Ordering::Relaxed);
        // ------------------------------------------------------------ layouts
        let ub = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let samp = |binding: u32| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let d2 = wgpu::TextureViewDimension::D2;
        let d2a = wgpu::TextureViewDimension::D2Array;
        let bgl_frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[ub(0), ub(1), tex_entry(2, d2a, true), tex_entry(3, d2a, true), samp(4), samp(5), tex_entry(6, d2, true), tex_entry(7, d2, true), tex_entry(8, d2, true), tex_entry(9, d2, true), tex_entry(10, d2, true), tex_entry(11, d2, true), tex_entry(12, d2, true), tex_entry(13, d2, true), tex_entry(14, d2, true)],
        });
        let mut light_entries = vec![
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: d2a, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            tex_entry(2, d2, true),
            // last frame's lit scene and this frame's linear depth, for screen-space reflections
            tex_entry(3, d2, true),
            tex_entry(4, d2, true),
        ];
        if rt_ok {
            // the traced scene, its material tables and the denoised result of the screen pass
            light_entries.push(wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::AccelerationStructure { vertex_return: false }, count: None });
            for b in 6..=8 {
                light_entries.push(wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None });
            }
            light_entries.push(tex_entry(9, d2, true));
            light_entries.push(tex_entry(10, d2, true));
            light_entries.push(tex_entry(11, d2, true));
        }
        let bgl_light = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("light"), entries: &light_entries });
        let bgl_rt = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("rt"), entries: &[tex_entry(0, d2, true), tex_entry(1, d2, true), tex_entry(2, d2, true), tex_entry(3, d2, true)] });
        let bgl_post = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("post"), entries: &[tex_entry(0, d2, true), tex_entry(1, d2, true), tex_entry(2, d2, true)] });
        let bgl_lin = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lin"),
            entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: d2, multisampled: true }, count: None }],
        });

        // ------------------------------------------------------------ static textures
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("globals"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let pass_bufs: Vec<wgpu::Buffer> = (0..6)
            .map(|_| device.create_buffer(&wgpu::BufferDescriptor { label: Some("pass"), size: std::mem::size_of::<PassU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }))
            .collect();
        let upload2d = |label: &str, n: u32, format: wgpu::TextureFormat, data: &[u8], bpp: u32| -> wgpu::TextureView {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * bpp), rows_per_image: Some(n) },
                wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
            );
            tex.create_view(&Default::default())
        };
        let w_ = &terrain.world;
        let height_view = upload2d("height", HM as u32, wgpu::TextureFormat::R32Float, bytemuck::cast_slice(&w_.height), 4);
        let splat_view = upload2d("splat", SM as u32, wgpu::TextureFormat::Rgba8Unorm, bytemuck::cast_slice(&w_.splat), 4);
        let aux_view = upload2d("aux", HM as u32, wgpu::TextureFormat::Rgba8Unorm, bytemuck::cast_slice(&w_.aux), 4);
        let detail_view = upload2d("detail", SM as u32, wgpu::TextureFormat::Rgba8Unorm, bytemuck::cast_slice(&w_.detail), 4);
        let rn = crate::ripple::RN as u32;
        let ripple_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ripple"),
            size: wgpu::Extent3d { width: rn, height: rn, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &ripple_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&vec![[0.0f32; 2]; (rn * rn) as usize]),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(rn * 8), rows_per_image: Some(rn) },
            wgpu::Extent3d { width: rn, height: rn, depth_or_array_layers: 1 },
        );
        let ripple_view = ripple_tex.create_view(&Default::default());
        // the light of the street lamps on the ground, baked (the game fills it in)
        let lamp_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lamp light"),
            size: wgpu::Extent3d { width: HM as u32, height: HM as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &lamp_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &vec![0u8; HM * HM * 4],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(HM as u32 * 4), rows_per_image: Some(HM as u32) },
            wgpu::Extent3d { width: HM as u32, height: HM as u32, depth_or_array_layers: 1 },
        );
        let lamp_view = lamp_tex.create_view(&Default::default());
        let water_data: Vec<[f32; 4]> = (0..HM * HM).map(|i| [w_.water_rel[i], w_.flow[i][0], w_.flow[i][1], 0.0]).collect();
        let water_view = upload2d("water", HM as u32, wgpu::TextureFormat::Rgba32Float, bytemuck::cast_slice(&water_data), 16);
        let deform_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("deform"),
            size: wgpu::Extent3d { width: DEF as u32, height: DEF as u32, depth_or_array_layers: 1 },
            mip_level_count: DEF_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let deform_view = deform_tex.create_view(&Default::default());
        let deform_mips: Vec<Vec<i16>> = (1..DEF_MIPS).map(|l| vec![0i16; (DEF >> l) * (DEF >> l)]).collect();

        // material arrays
        let layers = mats.layers as u32;
        let res = mats.res as u32;
        let mips = (res as f32).log2() as u32 + 1;
        let mk_array = |label: &str, format: wgpu::TextureFormat, data: &[Vec<Vec<u8>>]| -> wgpu::TextureView {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: res, height: res, depth_or_array_layers: layers },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (l, layer) in data.iter().enumerate() {
                for (m, mip) in layer.iter().enumerate() {
                    let s = res >> m;
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: l as u32 }, aspect: wgpu::TextureAspect::All },
                        mip,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                        wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
                    );
                }
            }
            tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(d2a), ..Default::default() })
        };
        let albedo_view = mk_array("albedo", wgpu::TextureFormat::Rgba8UnormSrgb, &mats.albedo);
        let normal_view = mk_array("normal", wgpu::TextureFormat::Rgba8Unorm, &mats.normal);
        // the pictures on the screens inside the Mazda
        let (sw, sh, smips) = crate::ez60::screens();
        let screen_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("car screens"),
            size: wgpu::Extent3d { width: sw, height: sh, depth_or_array_layers: 1 },
            mip_level_count: smips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (l, data) in smips.iter().enumerate() {
            let (w, h) = ((sw >> l).max(1), (sh >> l).max(1));
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &screen_tex, mip_level: l as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        let screen_view = screen_tex.create_view(&Default::default());
        let samp_repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let samp_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bg_frame: Vec<wgpu::BindGroup> = (0..6)
            .map(|i| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frame"),
                    layout: &bgl_frame,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: pass_bufs[i].as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&albedo_view) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&normal_view) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&samp_repeat) },
                        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&samp_clamp) },
                        wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&height_view) },
                        wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&deform_view) },
                        wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&splat_view) },
                        wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&aux_view) },
                        wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&water_view) },
                        wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&detail_view) },
                        wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&ripple_view) },
                        wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&lamp_view) },
                        wgpu::BindGroupEntry { binding: 14, resource: wgpu::BindingResource::TextureView(&screen_view) },
                    ],
                })
            })
            .collect();

        // shadows
        let sres = quality.shadow_res;
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d { width: sres, height: sres, depth_or_array_layers: 5 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FMT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(d2a), ..Default::default() });
        let shadow_layers: Vec<wgpu::TextureView> =
            (0..5).map(|i| shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(d2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();
        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        // ------------------------------------------------------------ clipmap grid
        let n = quality.clip_n;
        let mut cv: Vec<[f32; 2]> = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
        for j in 0..=n {
            for i in 0..=n {
                cv.push([i as f32, j as f32]);
            }
        }
        let mut ci: Vec<u32> = Vec::new();
        let quad = |ci: &mut Vec<u32>, i: u32, j: u32| {
            let a = j * (n + 1) + i;
            let (b, c, d) = (a + 1, a + n + 2, a + n + 1);
            // winding: +y up with x right, z down the grid => a, d, c, b is CCW from above
            ci.extend_from_slice(&[a, d, c, a, c, b]);
        };
        for j in 0..n {
            for i in 0..n {
                quad(&mut ci, i, j);
            }
        }
        let clip_full = ci.len() as u32;
        let mut clip_ring = Vec::new();
        for oz in -1i32..=1 {
            for ox in -1i32..=1 {
                let start = ci.len() as u32;
                let (x0, x1) = ((n as i32 / 4 + ox) as u32, (3 * n as i32 / 4 + ox) as u32);
                let (z0, z1) = ((n as i32 / 4 + oz) as u32, (3 * n as i32 / 4 + oz) as u32);
                for j in 0..n {
                    for i in 0..n {
                        if i >= x0 && i < x1 && j >= z0 && j < z1 {
                            continue;
                        }
                        quad(&mut ci, i, j);
                    }
                }
                clip_ring.push((start, ci.len() as u32 - start));
            }
        }
        let clip_vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("clip v"), contents: bytemuck::cast_slice(&cv), usage: wgpu::BufferUsages::VERTEX });
        let clip_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("clip i"), contents: bytemuck::cast_slice(&ci), usage: wgpu::BufferUsages::INDEX });
        let s0 = WORLD / DEF as f32;
        let mut clip_levels = 1;
        while (n as f32) * 0.5 * s0 * (1u32 << (clip_levels - 1)) as f32 > 0.0 && (n as f32) * 0.5 * s0 * ((1u32 << (clip_levels - 1)) as f32) < 400.0 {
            clip_levels += 1;
        }
        let clip_inst = device.create_buffer(&wgpu::BufferDescriptor { label: Some("clip inst"), size: 16 * 16, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        // ------------------------------------------------------------ pipelines
        let pl_frame = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl frame"), bind_group_layouts: &[Some(&bgl_frame)], immediate_size: 0 });
        let pl_lit = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl lit"), bind_group_layouts: &[Some(&bgl_frame), Some(&bgl_light)], immediate_size: 0 });
        let pl_post = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl post"), bind_group_layouts: &[Some(&bgl_frame), Some(&bgl_light), Some(&bgl_post)], immediate_size: 0 });
        let pl_post_nl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl post nl"), bind_group_layouts: &[Some(&bgl_frame), None, Some(&bgl_post)], immediate_size: 0 });
        let pl_lin = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl lin"), bind_group_layouts: &[Some(&bgl_frame), None, Some(&bgl_lin)], immediate_size: 0 });
        let sh_terrain = make_shader(&device, "terrain", &[SH_COMMON, SH_LIGHT, include_str!("shaders/terrain.wgsl")]);
        let sh_mesh = make_shader(&device, "mesh", &[SH_COMMON, SH_LIGHT, include_str!("shaders/mesh.wgsl")]);
        let sh_sky = make_shader(&device, "sky", &[SH_COMMON, SH_LIGHT, include_str!("shaders/sky.wgsl")]);
        let sh_post = make_shader(&device, "post", &[SH_COMMON, SH_LIGHT, include_str!("shaders/post.wgsl")]);
        let sh_lin = make_shader(&device, "lin", &[SH_COMMON, include_str!("shaders/linearize.wgsl")]);
        const CLIP_VA: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];
        const CLIP_IA: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Float32x4];
        let clip_layouts = [
            wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CLIP_VA },
            wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Instance, attributes: &CLIP_IA },
        ];
        let mesh_layouts = vertex_layouts();
        let ms = quality.msaa;
        let dummy_t = [Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::empty() })];
        let hdr_t = [color_target(HDR_FMT, None)];
        use wgpu::CompareFunction as CF;
        let back = Some(wgpu::Face::Back);
        let pd = |label, layout, module, vs, fs, buffers, targets, depth, cull, samples, a2c| make_pipeline(&device, PipeDesc { label, layout, module, vs, fs, buffers, targets, depth, cull, samples, a2c });
        let p = Pipelines {
            terrain_depth: pd("terrain depth", &pl_frame, &sh_terrain, "vs", Some("fs_depth"), &clip_layouts, &dummy_t, depth_state(true, CF::Greater), back, ms, false),
            terrain_main: pd("terrain main", &pl_lit, &sh_terrain, "vs", Some("fs"), &clip_layouts, &hdr_t, depth_state(false, CF::GreaterEqual), back, ms, false),
            terrain_shadow: pd("terrain shadow", &pl_frame, &sh_terrain, "vs", None, &clip_layouts, &[], shadow_depth_state(), None, 1, false),
            mesh_depth: pd("mesh depth", &pl_frame, &sh_mesh, "vs", Some("fs_depth"), &mesh_layouts, &dummy_t, depth_state(true, CF::Greater), None, ms, false),
            mesh_depth_cut: pd("mesh depth cut", &pl_frame, &sh_mesh, "vs", Some("fs_depth_cutout"), &mesh_layouts, &dummy_t, depth_state(true, CF::Greater), None, ms, true),
            mesh_main: pd("mesh main", &pl_lit, &sh_mesh, "vs", Some("fs"), &mesh_layouts, &hdr_t, depth_state(false, CF::GreaterEqual), None, ms, false),
            mesh_main_cut: pd("mesh main cut", &pl_lit, &sh_mesh, "vs", Some("fs_cutout"), &mesh_layouts, &hdr_t, depth_state(false, CF::GreaterEqual), None, ms, true),
            mesh_glass: pd("mesh glass", &pl_lit, &sh_mesh, "vs", Some("fs_glass"), &mesh_layouts, &[color_target(HDR_FMT, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING))], depth_state(false, CF::GreaterEqual), None, ms, false),
            mesh_shadow: pd("mesh shadow", &pl_frame, &sh_mesh, "vs", None, &mesh_layouts, &[], shadow_depth_state(), None, 1, false),
            mesh_shadow_cut: pd("mesh shadow cut", &pl_frame, &sh_mesh, "vs", Some("fs_shadow_cutout"), &mesh_layouts, &[], shadow_depth_state(), None, 1, false),
            sky: pd("sky", &pl_lit, &sh_sky, "vs", Some("fs"), &[], &hdr_t, depth_state(false, CF::Equal), None, ms, false),
            linearize: pd("lin", &pl_lin, &sh_lin, "vs", Some("fs"), &[], &[color_target(wgpu::TextureFormat::R32Float, None)], None, None, 1, false),
            ssao: pd("ssao", &pl_post_nl, &sh_post, "vs", Some("fs_ssao"), &[], &[color_target(wgpu::TextureFormat::Rg16Float, None)], None, None, 1, false),
            ssao_blur: pd("ssao blur", &pl_post_nl, &sh_post, "vs", Some("fs_ssao_blur"), &[], &[color_target(wgpu::TextureFormat::R8Unorm, None)], None, None, 1, false),
            fog: pd("fog", &pl_post, &sh_post, "vs", Some("fs_fog"), &[], &hdr_t, None, None, 1, false),
            fog_apply: pd("fog apply", &pl_post_nl, &sh_post, "vs", Some("fs_fog_apply"), &[], &hdr_t, None, None, 1, false),
            bloom_first: pd("bloom first", &pl_post_nl, &sh_post, "vs", Some("fs_bloom_down_first"), &[], &hdr_t, None, None, 1, false),
            bloom_down: pd("bloom down", &pl_post_nl, &sh_post, "vs", Some("fs_bloom_down"), &[], &hdr_t, None, None, 1, false),
            bloom_up: pd(
                "bloom up",
                &pl_post_nl,
                &sh_post,
                "vs",
                Some("fs_bloom_up"),
                &[],
                &[color_target(HDR_FMT, Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE }))],
                None,
                None,
                1,
                false,
            ),
            tonemap: pd("tonemap", &pl_post_nl, &sh_post, "vs", Some("fs_tonemap"), &[], &[color_target(wgpu::TextureFormat::Rgba8Unorm, None)], None, None, 1, false),
            fxaa: pd("fxaa", &pl_post_nl, &sh_post, "vs", Some("fs_fxaa"), &[], &[color_target(out_format, None)], None, None, 1, false),
        };
        let rt = if rt_ok { Some(crate::rt::Rt::new(&device, &terrain.world, mats)) } else { None };
        let rt_pipes = if rt_ok {
            let sh = make_shader(&device, "rt pass", &[SH_COMMON, SH_LIGHT, include_str!("shaders/rt_pass.wgsl")]);
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl rt"), bind_group_layouts: &[Some(&bgl_frame), Some(&bgl_light), Some(&bgl_rt)], immediate_size: 0 });
            let pl_nl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("pl rt nl"), bind_group_layouts: &[Some(&bgl_frame), None, Some(&bgl_rt)], immediate_size: 0 });
            let mk = |label: &'static str, layout: &wgpu::PipelineLayout, fs: &'static str, targets: &[Option<wgpu::ColorTargetState>]| make_pipeline(&device, PipeDesc { label, layout, module: &sh, vs: "vs", fs: Some(fs), buffers: &[], targets, depth: None, cull: None, samples: 1, a2c: false });
            Some(RtPipes {
                trace: mk("rt trace", &pl, "fs_rt_trace", &[color_target(HDR_FMT, None)]),
                temporal: mk("rt temporal", &pl_nl, "fs_rt_temporal", &[color_target(HDR_FMT, None), color_target(wgpu::TextureFormat::R32Float, None)]),
                filter_a: mk("rt filter a", &pl_nl, "fs_rt_filter_a", &[color_target(HDR_FMT, None)]),
                filter_b: mk("rt filter b", &pl_nl, "fs_rt_filter_b", &[color_target(HDR_FMT, None), color_target(wgpu::TextureFormat::R32Float, None)]),
            })
        } else {
            None
        };
        let prof = if device.features().contains(wgpu::Features::TIMESTAMP_QUERY) { Some(GpuProf::new(&device, &queue)) } else { None };
        let inst_cap = 65536;
        let inst_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("instances"), size: (inst_cap * std::mem::size_of::<Instance>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let extra = crate::render_fx::Fx::new(&device, &queue, &bgl_frame, &bgl_light, &bgl_post, out_format, &quality);
        let targets = Self::make_targets(&device, w, h, &quality, &bgl_light, &bgl_post, &bgl_lin, &bgl_rt, &shadow_view, &shadow_samp, rt.as_ref());
        eprintln!("renderer: init {:.2}s, {} clip levels, ray tracing {}", t0.elapsed().as_secs_f32(), clip_levels, if rt_ok { "available" } else { "not available" });
        Renderer {
            device,
            queue,
            quality,
            out_format,
            targets,
            bgl_frame,
            bgl_light,
            bgl_post,
            bgl_lin,
            globals_buf,
            pass_bufs,
            bg_frame,
            shadow_view,
            shadow_layers,
            shadow_samp,
            deform_tex,
            ripple_tex,
            lamp_tex,
            deform_mips,
            models: Vec::new(),
            inst_buf,
            inst_cap,
            clip_vbuf,
            clip_ibuf,
            clip_full,
            clip_ring,
            clip_inst,
            clip_levels,
            clip_holes: vec![4; 16],
            p,
            extra,
            globals: Globals::zeroed(),
            lamps: LampSet::empty(),
            dbg: std::env::var("DIRT_DBG").unwrap_or_default(),
            rt,
            rt_pipes,
            bgl_rt,
            prev_vp: Mat4::IDENTITY,
            rt_frame: 0,
            lamp_dirty: true,
            rt_history: false,
            debug_view: 0,
            prof,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_targets(device: &wgpu::Device, w: u32, h: u32, q: &Quality, bgl_light: &wgpu::BindGroupLayout, bgl_post: &wgpu::BindGroupLayout, bgl_lin: &wgpu::BindGroupLayout, bgl_rt: &wgpu::BindGroupLayout, shadow_view: &wgpu::TextureView, shadow_samp: &wgpu::Sampler, rtx: Option<&crate::rt::Rt>) -> Targets {
        use wgpu::TextureUsages as U;
        let rt = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
        let depth_ms = make_tex(device, "depth ms", w, h, DEPTH_FMT, q.msaa, rt);
        let dummy_ms = make_tex(device, "dummy ms", w, h, wgpu::TextureFormat::Rgba8Unorm, q.msaa, U::RENDER_ATTACHMENT);
        let hdr_ms = make_tex(device, "hdr ms", w, h, HDR_FMT, q.msaa, U::RENDER_ATTACHMENT);
        let lin_depth = make_tex(device, "lin depth", w, h, wgpu::TextureFormat::R32Float, 1, rt);
        let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
        let ssao_raw = make_tex(device, "ssao raw", hw, hh, wgpu::TextureFormat::Rg16Float, 1, rt);
        let ssao = make_tex(device, "ssao", hw, hh, wgpu::TextureFormat::R8Unorm, 1, rt);
        let hdr_a = make_tex(device, "hdr a", w, h, HDR_FMT, 1, rt);
        let hdr_b = make_tex(device, "hdr b", w, h, HDR_FMT, 1, rt);
        let hdr_c = make_tex(device, "hdr c", w, h, HDR_FMT, 1, rt);
        let ldr = make_tex(device, "ldr", w, h, wgpu::TextureFormat::Rgba8Unorm, 1, rt);
        let mut bloom = Vec::new();
        let (mut bw, mut bh) = (w / 2, h / 2);
        for _ in 0..6 {
            bloom.push(make_tex(device, "bloom", bw.max(1), bh.max(1), HDR_FMT, 1, rt));
            bw /= 2;
            bh /= 2;
        }
        let post3 = |a: &wgpu::TextureView, b: &wgpu::TextureView, c: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: bgl_post,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(c) },
                ],
            })
        };
        let post = |a: &wgpu::TextureView, b: &wgpu::TextureView| post3(a, b, b);
        // the traced buffers: half the screen each way in the hybrid mode, full size otherwise
        let rt_div = rtx.map_or(1, |r| if r.mode == 2 { 1 } else { 2 });
        let (rw, rh) = (w.div_ceil(rt_div), h.div_ceil(rt_div));
        let rt_gi = rtx.map(|_| (make_tex(device, "rt gi", rw, rh, HDR_FMT, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING), make_tex(device, "rt gi depth", rw, rh, wgpu::TextureFormat::R32Float, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)));
        let mut light = vec![
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(shadow_view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(shadow_samp) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&ssao) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&hdr_c) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&lin_depth) },
        ];
        if let (Some(rt), Some((gi, gid))) = (rtx, rt_gi.as_ref()) {
            light.push(wgpu::BindGroupEntry { binding: 5, resource: rt.tlas.as_binding() });
            light.push(wgpu::BindGroupEntry { binding: 6, resource: rt.models_buf.as_entire_binding() });
            light.push(wgpu::BindGroupEntry { binding: 7, resource: rt.tris_buf.as_entire_binding() });
            light.push(wgpu::BindGroupEntry { binding: 8, resource: rt.uvs_buf.as_entire_binding() });
            light.push(wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(gi) });
            light.push(wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(gid) });
        }
        // the mirror buffer is read by every lit shader; the pass that fills it sees a stand-in instead
        let mirror_tex = rt_gi.as_ref().map(|_| make_tex(device, "mirror", (w / 2).max(1), (h / 2).max(1), HDR_FMT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING));
        let mut mirror = None;
        if let (Some(mt), Some((gi, _))) = (mirror_tex.as_ref(), rt_gi.as_ref()) {
            let mut lm = light.clone();
            lm.push(wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(gi) });
            mirror = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("light (mirror pass)"), layout: bgl_light, entries: &lm }));
            light.push(wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(mt) });
        }
        let bg_light = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("light"), layout: bgl_light, entries: &light });
        drop(light);
        let mirror = mirror_tex.zip(mirror);
        let rt_targets = rt_gi.map(|(gi, gid)| {
            let tex = |label: &str, f: wgpu::TextureFormat| make_tex(device, label, rw, rh, f, 1, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
            let fresh = tex("rt fresh", HDR_FMT);
            let hist = [tex("rt hist 0", HDR_FMT), tex("rt hist 1", HDR_FMT)];
            let dhist = [tex("rt depth 0", wgpu::TextureFormat::R32Float), tex("rt depth 1", wgpu::TextureFormat::R32Float)];
            let tmp = tex("rt tmp", HDR_FMT);
            let bg4 = |a: &wgpu::TextureView, b: &wgpu::TextureView, c: &wgpu::TextureView, d: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rt"),
                    layout: bgl_rt,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(c) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(d) },
                    ],
                })
            };
            RtTargets {
                bg_trace: bg4(&lin_depth, &lin_depth, &lin_depth, &lin_depth),
                // frame i writes hist[i] from hist[1 - i]
                bg_temporal: [bg4(&fresh, &hist[1], &lin_depth, &dhist[1]), bg4(&fresh, &hist[0], &lin_depth, &dhist[0])],
                bg_filter_a: [bg4(&hist[0], &dhist[0], &lin_depth, &lin_depth), bg4(&hist[1], &dhist[1], &lin_depth, &lin_depth)],
                bg_filter_b: [bg4(&tmp, &dhist[0], &lin_depth, &lin_depth), bg4(&tmp, &dhist[1], &lin_depth, &lin_depth)],
                div: rt_div,
                gid,
                fresh,
                hist,
                dhist,
                tmp,
                gi,
            }
        });
        let bg_lin = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lin"), layout: bgl_lin, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&depth_ms) }] });
        let bg_ssao = post(&lin_depth, &lin_depth);
        let bg_ssao_blur = post(&ssao_raw, &lin_depth);
        let fog_half = make_tex(device, "fog half", hw, hh, HDR_FMT, 1, rt);
        let bg_fog = post(&hdr_b, &lin_depth);
        let bg_fog_apply = post3(&hdr_b, &fog_half, &lin_depth);
        let bg_bloom_src = post(&hdr_c, &lin_depth);
        let bg_bloom: Vec<wgpu::BindGroup> = bloom.iter().map(|b| post(b, &lin_depth)).collect();
        let bg_tonemap = post(&hdr_c, &bloom[0]);
        let bg_fxaa = post(&ldr, &lin_depth);
        let bg_water = post(&hdr_a, &lin_depth);
        Targets { w, h, depth_ms, dummy_ms, hdr_ms, lin_depth, ssao_raw, ssao, hdr_a, hdr_b, hdr_c, bloom, ldr, bg_light, bg_lin, bg_ssao, bg_ssao_blur, bg_fog, fog_half, bg_fog_apply, bg_bloom_src, bg_bloom, bg_tonemap, bg_fxaa, bg_water, mirror, rt: rt_targets }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w == self.targets.w && h == self.targets.h) {
            return;
        }
        self.targets = Self::make_targets(&self.device, w, h, &self.quality, &self.bgl_light, &self.bgl_post, &self.bgl_lin, &self.bgl_rt, &self.shadow_view, &self.shadow_samp, self.rt.as_ref());
        self.rt_history = false;
    }
    pub fn size(&self) -> (u32, u32) {
        (self.targets.w, self.targets.h)
    }

    pub fn add_model(&mut self, desc: &ModelDesc) -> usize {
        self.add_model_ex(desc, &Mesh::default()).0
    }
    /// Add a model with an optional transparent (glass) part. Returns the id and the combined
    /// vertex array (opaque, cutout, glass) so that callers can deform it later.
    pub fn add_model_ex(&mut self, desc: &ModelDesc, glass: &Mesh) -> (usize, Vec<Vertex>) {
        let mut verts = desc.opaque.verts.clone();
        let base = verts.len() as u32;
        verts.extend_from_slice(&desc.cutout.verts);
        let base2 = verts.len() as u32;
        verts.extend_from_slice(&glass.verts);
        let mut idx = desc.opaque.idx.clone();
        idx.extend(desc.cutout.idx.iter().map(|i| i + base));
        idx.extend(glass.idx.iter().map(|i| i + base2));
        if verts.is_empty() {
            verts.push(Vertex::zeroed());
        }
        if idx.is_empty() {
            idx.extend_from_slice(&[0, 0, 0]);
        }
        let all = Mesh { verts, idx };
        let (center, radius) = all.bounds();
        // with ray tracing the same buffers also feed the acceleration structures
        let blas = if self.rt.is_some() { wgpu::BufferUsages::BLAS_INPUT } else { wgpu::BufferUsages::empty() };
        let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("model v"), contents: bytemuck::cast_slice(&all.verts), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | blas });
        let ibuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("model i"), contents: bytemuck::cast_slice(&all.idx), usage: wgpu::BufferUsages::INDEX | blas });
        if let Some(rt) = &mut self.rt {
            rt.add_model(&desc.opaque, &desc.cutout, all.verts.len() as u32);
        }
        self.models.push(GpuModel { vbuf, ibuf, n_opaque: desc.opaque.idx.len() as u32, n_cutout: desc.cutout.idx.len() as u32, n_glass: glass.idx.len() as u32, mirror: desc.opaque.verts.iter().any(|v| v.params[1] == crate::mesh::M_METAL && v.params[3] > 0 && v.params[3] <= 26), center, radius });
        (self.models.len() - 1, all.verts)
    }
    /// Replace the vertices of a model (same count) - used for crash deformation.
    pub fn update_model_vertices(&self, id: usize, verts: &[Vertex]) {
        self.queue.write_buffer(&self.models[id].vbuf, 0, bytemuck::cast_slice(verts));
    }
    pub fn model_index_data_len(&self, id: usize) -> (u32, u32, u32) {
        let m = &self.models[id];
        (m.n_opaque, m.n_cutout, m.n_glass)
    }
    pub fn model_count(&self) -> usize {
        self.models.len()
    }
    pub fn model_bounds(&self, id: usize) -> (Vec3, f32) {
        (self.models[id].center, self.models[id].radius)
    }

    /// Upload modified parts of the deformation map (and its mip chain).
    /// Replace a rectangle of the baked lamp light (texels of the height map; `data` is RGBA8, row by row).
    pub fn upload_lamp_light(&self, x: u32, y: u32, w: u32, h: u32, data: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.lamp_tex, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    /// Send the latest state of the interactive water surface to the GPU.
    pub fn upload_ripple(&mut self, ripple: &mut crate::ripple::Ripple) {
        if !ripple.upload {
            return;
        }
        ripple.upload = false;
        let rn = crate::ripple::RN as u32;
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.ripple_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&ripple.out),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(rn * 8), rows_per_image: Some(rn) },
            wgpu::Extent3d { width: rn, height: rn, depth_or_array_layers: 1 },
        );
    }

    pub fn upload_deform(&mut self, terrain: &mut Terrain) {
        let Some((x0, y0, x1, y1)) = terrain.dirty.take() else { return };
        let (mut x0, mut y0, mut x1, mut y1) = (x0 & !1, y0 & !1, (x1 | 1).min(DEF - 1), (y1 | 1).min(DEF - 1));
        let mut tmp: Vec<i16> = Vec::new();
        for level in 0..DEF_MIPS as usize {
            let n = DEF >> level;
            if level > 0 {
                // rebuild this level's rect from the previous one
                let (src, dst): (&[i16], &mut [i16]) = if level == 1 {
                    (&terrain.deform, &mut self.deform_mips[0])
                } else {
                    let (a, b) = self.deform_mips.split_at_mut(level - 1);
                    (&a[level - 2], &mut b[0])
                };
                let sn = n * 2;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let s = src[(2 * y) * sn + 2 * x] as i32 + src[(2 * y) * sn + 2 * x + 1] as i32 + src[(2 * y + 1) * sn + 2 * x] as i32 + src[(2 * y + 1) * sn + 2 * x + 1] as i32;
                        dst[y * n + x] = (s >> 2) as i16;
                    }
                }
            }
            let data: &[i16] = if level == 0 { &terrain.deform } else { &self.deform_mips[level - 1] };
            let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
            tmp.clear();
            for y in y0..=y1 {
                tmp.extend_from_slice(&data[y * n + x0..y * n + x0 + w]);
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.deform_tex, mip_level: level as u32, origin: wgpu::Origin3d { x: x0 as u32, y: y0 as u32, z: 0 }, aspect: wgpu::TextureAspect::All },
                bytemuck::cast_slice(&tmp),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32 * 2), rows_per_image: Some(h as u32) },
                wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
            );
            // next level rect (kept even-aligned so 2x2 blocks are complete)
            let nn = n / 2;
            x0 = (x0 / 2) & !1;
            y0 = (y0 / 2) & !1;
            x1 = ((x1 / 2) | 1).min(nn - 1);
            y1 = ((y1 / 2) | 1).min(nn - 1);
        }
    }

    fn update_uniforms(&mut self, views: &Views, env: &Env, ex: &FrameExtras) {
        let cam = &views.cam;
        let (w, h) = (self.targets.w as f32, self.targets.h as f32);
        // the two headlamps share one shadow map, seen from between them
        let lamp_vp = {
            let mid = (Vec3::from_slice(&ex.lamp_pos[0][..3]) + Vec3::from_slice(&ex.lamp_pos[1][..3])) * 0.5;
            let dir = Vec3::from_slice(&ex.lamp_dir[0][..3]).normalize_or(Vec3::X);
            let up = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
            Mat4::perspective_rh(1.5, 1.0, LAMP_NEAR, LAMP_FAR) * Mat4::look_to_rh(mid, dir, up)
        };
        let g = Globals {
            view_proj: views.view_proj.to_cols_array_2d(),
            inv_view_proj: views.view_proj.inverse().to_cols_array_2d(),
            view: cam.view().to_cols_array_2d(),
            cam_pos: [cam.pos.x, cam.pos.y, cam.pos.z, ex.time],
            cam_fwd: [cam.dir.x, cam.dir.y, cam.dir.z, cam.near],
            sun_dir: [env.sun_dir.x, env.sun_dir.y, env.sun_dir.z, env.sun_disc],
            sun_color: env.sun_color.extend(1.0).into(),
            amb_sky: env.amb_sky.extend(1.0).into(),
            amb_horizon: env.amb_horizon.extend(1.0).into(),
            amb_ground: env.amb_ground.extend(1.0).into(),
            fog_color: env.fog_color.extend(env.fog_density).into(),
            fog_params: [env.fog_falloff, env.fog_base, env.sun_scatter, 110.0],
            screen: [w, h, 1.0 / w, 1.0 / h],
            wind: [env.wind_dir[0], env.wind_dir[1], env.wind_strength, ex.time],
            cascade_vp: [views.casc_vp[0].to_cols_array_2d(), views.casc_vp[1].to_cols_array_2d(), views.casc_vp[2].to_cols_array_2d(), views.casc_vp[3].to_cols_array_2d()],
            cascade_far: views.casc_far,
            cascade_texel: views.casc_texel,
            lamp_pos: ex.lamp_pos,
            lamp_dir: ex.lamp_dir,
            misc: [env.exposure, ex.brake, (ex.frame % 64) as f32, ex.reverse],
            veh_pos: [ex.veh_pos.x, ex.veh_pos.y, ex.veh_pos.z, ex.headlight],
            quality: [self.quality.clip_n as f32, WORLD, self.quality.shadow_dist, env.cloudiness],
            cascade_uv: CASC_SCALE,
            weather: ex.weather,
            veh_wade: ex.veh_wade,
            rt: match self.rt.as_ref().filter(|r| r.mode > 0) {
                Some(r) => {
                    let cell = if r.mode == 2 { 1.0 } else { 2.0 };
                    let phase = if r.mode == 2 { 0.0 } else { [0.0, 3.0, 1.0, 2.0][(self.rt_frame % 4) as usize] };
                    [if self.rt_history { 2.0 } else { 1.0 }, phase, cell, if r.gi { 2.0 } else { 0.0 }]
                }
                None => [0.0; 4],
            },
            debug: [self.debug_view as f32, (self.rt_frame % 256) as f32, if self.rt.as_ref().map_or(true, |r| r.dbg.contains('r') || !r.mirrors) { 1.0 } else { 0.0 }, if self.rt.as_ref().map_or(false, |r| r.mode == 1) { 1.0 } else { 0.0 }],
            prev_view_proj: self.prev_vp.to_cols_array_2d(),
            lamp_vp: lamp_vp.to_cols_array_2d(),
            pl_info: [if self.lamps.n > 0 { self.lamps.on } else { 0.0 }, PL_GRID as f32 / crate::world::WORLD, 0.0, 0.0],
            pl_pos: self.lamps.pos,
            pl_col: self.lamps.col,
            pl_grid: self.lamps.grid,
        };
        self.globals = g;
        self.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));
        let campos = [cam.pos.x, cam.pos.y, cam.pos.z, 0.0];
        let main = PassU { view_proj: views.view_proj.to_cols_array_2d(), cam_pos: campos, params: [self.extra.grass_far_n() as f32, 0.21 * 3.4, self.quality.grass_n as f32, 0.21] };
        self.queue.write_buffer(&self.pass_bufs[0], 0, bytemuck::bytes_of(&main));
        self.queue.write_buffer(&self.pass_bufs[5], 0, bytemuck::bytes_of(&PassU { view_proj: lamp_vp.to_cols_array_2d(), cam_pos: campos, params: [1.0, 0.0, 0.0, 0.0] }));
        for c in 0..4 {
            if !views.casc_update[c] {
                continue;
            }
            let p = PassU { view_proj: views.casc_vp[c].to_cols_array_2d(), cam_pos: campos, params: [1.0, 0.0, 0.0, 0.0] };
            self.queue.write_buffer(&self.pass_bufs[c + 1], 0, bytemuck::bytes_of(&p));
        }
        // clipmap levels
        let n = self.quality.clip_n as f32;
        let s0 = WORLD / DEF as f32;
        let mut inst = [[0.0f32; 4]; 16];
        let mut centers = [[0.0f32; 2]; 16];
        for l in 0..self.clip_levels as usize {
            let s = s0 * (1u32 << l) as f32;
            let cx = (cam.pos.x / (2.0 * s)).round() * 2.0 * s;
            let cz = (cam.pos.z / (2.0 * s)).round() * 2.0 * s;
            centers[l] = [cx, cz];
            inst[l] = [cx - n * 0.5 * s, cz - n * 0.5 * s, s, l as f32];
        }
        for l in 1..self.clip_levels as usize {
            // hole offset of level l relative to its own centre, in its cells
            let s = s0 * (1u32 << l) as f32;
            let ox = ((centers[l - 1][0] - centers[l][0]) / s).round() as i32;
            let oz = ((centers[l - 1][1] - centers[l][1]) / s).round() as i32;
            self.clip_holes[l] = ((oz.clamp(-1, 1) + 1) * 3 + (ox.clamp(-1, 1) + 1)) as usize;
        }
        self.queue.write_buffer(&self.clip_inst, 0, bytemuck::cast_slice(&inst));
    }

    fn draw_terrain<'a>(&'a self, rp: &mut wgpu::RenderPass<'a>, max_level: u32) {
        if self.dbg.contains('T') {
            return;
        }
        rp.set_vertex_buffer(0, self.clip_vbuf.slice(..));
        rp.set_vertex_buffer(1, self.clip_inst.slice(..));
        rp.set_index_buffer(self.clip_ibuf.slice(..), wgpu::IndexFormat::Uint32);
        for l in 0..self.clip_levels.min(max_level) {
            if l == 0 {
                rp.draw_indexed(0..self.clip_full, 0, 0..1);
            } else {
                let (start, count) = self.clip_ring[self.clip_holes[l as usize]];
                rp.draw_indexed(start..start + count, 0, l..l + 1);
            }
        }
    }

    fn draw_models<'a>(&'a self, rp: &mut wgpu::RenderPass<'a>, items: &[DrawItem], opaque: &'a wgpu::RenderPipeline, cutout: &'a wgpu::RenderPipeline) {
        if self.dbg.contains('t') {
            return;
        }
        rp.set_vertex_buffer(1, self.inst_buf.slice(..));
        rp.set_pipeline(opaque);
        for it in items {
            let m = &self.models[it.model];
            if m.n_opaque == 0 || it.count == 0 {
                continue;
            }
            rp.set_vertex_buffer(0, m.vbuf.slice(..));
            rp.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..m.n_opaque, 0, it.first..it.first + it.count);
        }
        if self.dbg.contains('c') {
            // no foliage: for looking at what happens under the trees
            return;
        }
        rp.set_pipeline(cutout);
        for it in items {
            let m = &self.models[it.model];
            if m.n_cutout == 0 || it.count == 0 {
                continue;
            }
            rp.set_vertex_buffer(0, m.vbuf.slice(..));
            rp.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(m.n_opaque..m.n_opaque + m.n_cutout, 0, it.first..it.first + it.count);
        }
    }

    /// Is the ray-traced path in use this frame?
    pub fn rt_active(&self) -> bool {
        self.rt.as_ref().map_or(false, |r| r.mode > 0 || r.mirrors)
    }

    /// Should the game gather the scene for the rays this frame? Shadows and bounce light need it every
    /// frame; reflections alone make do with every third one (a mirror image may lag by a frame or two).
    pub fn rt_wants_scene(&self) -> Option<f32> {
        let r = self.rt.as_ref()?;
        if r.mode > 0 {
            Some(1.0)
        } else if r.mirrors && self.rt_frame % 3 == 0 {
            Some(0.55)
        } else {
            None
        }
    }

    /// Render one frame into `target` (format = out_format).
    pub fn render(&mut self, target: &wgpu::TextureView, views: &Views, lists: &DrawLists, env: &Env, ex: &FrameExtras, fxin: &crate::render_fx::FxInput) {
        let mut enc = self.device.create_command_encoder(&Default::default());
        // ---------------- ray tracing: acceleration structures for this frame's scene
        // (the scene structure is needed for mirrors alone as well; the shadow and bounce passes are not)
        let rt_any = self.rt_active();
        let rt_on = self.rt.as_ref().map_or(false, |r| r.mode > 0);
        if (rt_any && self.rt.as_ref().map_or(false, |r| r.fresh)) || self.rt.as_ref().map_or(false, |r| r.never_built()) {
            if let Some(r) = self.rt.as_mut() {
                r.fresh = false;
            }
            let models = &self.models;
            let rt = self.rt.as_mut().unwrap();
            rt.update(&self.device, &self.queue, &mut enc, |m| (&models[m].vbuf, &models[m].ibuf));
            if rt.rebind {
                rt.rebind = false;
                let (w, h) = (self.targets.w, self.targets.h);
                self.targets = Self::make_targets(&self.device, w, h, &self.quality, &self.bgl_light, &self.bgl_post, &self.bgl_lin, &self.bgl_rt, &self.shadow_view, &self.shadow_samp, self.rt.as_ref());
                self.rt_history = false;
            }
            let want = if self.rt.as_ref().map_or(1, |r| r.mode) == 2 { 1 } else { 2 };
            if self.targets.rt.as_ref().map_or(false, |r| r.div != want) {
                let (w, h) = (self.targets.w, self.targets.h);
                self.targets = Self::make_targets(&self.device, w, h, &self.quality, &self.bgl_light, &self.bgl_post, &self.bgl_lin, &self.bgl_rt, &self.shadow_view, &self.shadow_samp, self.rt.as_ref());
                self.rt_history = false;
            }
        } else {
            self.rt_history = false;
        }
        self.update_uniforms(views, env, ex);
        if self.dbg.contains('g') {
            self.extra.grass_enabled = false;
        }
        // instances
        if lists.instances.len() > self.inst_cap {
            self.inst_cap = lists.instances.len().next_power_of_two();
            self.inst_buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("instances"), size: (self.inst_cap * std::mem::size_of::<Instance>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        if !lists.instances.is_empty() {
            self.queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&lists.instances));
        }
        self.extra.prepare(&self.device, &self.queue, fxin, (self.targets.w, self.targets.h));
        // GPU timing: results of an earlier frame come in, this frame is measured if the reader is free
        if let Some(p) = &mut self.prof {
            p.collect();
        }
        let timed = self.prof.as_ref().map_or(false, |p| p.free());
        let ts = |begin: Option<usize>, end: Option<usize>| self.prof.as_ref().and_then(|p| p.writes(timed, begin, end));
        let t = &self.targets;
        let clear_none = wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store };

        // ---------------- shadow cascades
        let cascades: Vec<usize> = (0..4usize).filter(|c| views.casc_update[*c] && !self.dbg.contains(char::from(b'0' + *c as u8))).collect();
        for (k, &c) in cascades.iter().enumerate() {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_layers[c], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: ts(if k == 0 { Some(0) } else { None }, if k + 1 == cascades.len() { Some(0) } else { None }),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let vp = self.quality.shadow_res as f32 * CASC_SCALE[c];
            rp.set_viewport(0.0, 0.0, vp, vp, 0.0, 1.0);
            rp.set_bind_group(0, &self.bg_frame[c + 1], &[]);
            rp.set_pipeline(&self.p.terrain_shadow);
            if !self.dbg.contains('s') {
                self.draw_terrain(&mut rp, c as u32 + 3);
                self.draw_models(&mut rp, &lists.items[c + 1], &self.p.mesh_shadow, &self.p.mesh_shadow_cut);
            }
        }
        // ---------------- the headlamps' shadow map, when they are lit
        if (ex.lamp_pos[0][3] + ex.lamp_pos[1][3] > 0.0 || self.lamp_dirty) && !self.dbg.contains('s') {
            // (one more frame after they go out, to leave the layer cleared)
            self.lamp_dirty = ex.lamp_pos[0][3] + ex.lamp_pos[1][3] > 0.0;
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lamp shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_layers[4], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if self.lamp_dirty {
                rp.set_bind_group(0, &self.bg_frame[5], &[]);
                rp.set_pipeline(&self.p.terrain_shadow);
                self.draw_terrain(&mut rp, 4);
                self.draw_models(&mut rp, &lists.items[2], &self.p.mesh_shadow, &self.p.mesh_shadow_cut);
            }
        }
        // ---------------- depth pre-pass
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.dummy_ms, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth_ms, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: ts(Some(1), Some(1)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, &self.bg_frame[0], &[]);
            rp.set_pipeline(&self.p.terrain_depth);
            self.draw_terrain(&mut rp, 99);
            self.draw_models(&mut rp, &lists.items[0], &self.p.mesh_depth, &self.p.mesh_depth_cut);
            self.extra.draw_depth(&mut rp);
        }
        #[allow(clippy::too_many_arguments)]
        let fullscreen = |enc: &mut wgpu::CommandEncoder, label: &str, views: &[&wgpu::TextureView], pipe: &wgpu::RenderPipeline, bg0: &wgpu::BindGroup, bg1: Option<&wgpu::BindGroup>, bg2: &wgpu::BindGroup, load: wgpu::LoadOp<wgpu::Color>, tw: Option<wgpu::RenderPassTimestampWrites>| {
            let atts: Vec<Option<wgpu::RenderPassColorAttachment>> = views.iter().map(|view| Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })).collect();
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(label), color_attachments: &atts, depth_stencil_attachment: None, timestamp_writes: tw, occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, bg0, &[]);
            if let Some(b) = bg1 {
                rp.set_bind_group(1, b, &[]);
            }
            rp.set_bind_group(2, bg2, &[]);
            rp.draw(0..3, 0..1);
        };
        let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let white = wgpu::LoadOp::Clear(wgpu::Color::WHITE);
        // ---------------- linear depth, then either the ray-traced light pass or SSAO
        fullscreen(&mut enc, "linearize", &[&t.lin_depth], &self.p.linearize, &self.bg_frame[0], None, &t.bg_lin, black, ts(Some(2), None));
        let rt_dbg = self.rt.as_ref().map_or("", |r| r.dbg.as_str());
        match (rt_on && !rt_dbg.contains('p'), &t.rt, &self.rt_pipes) {
            (true, Some(r), Some(p)) => {
                let i = (self.rt_frame % 2) as usize;
                if !rt_dbg.contains('x') {
                    fullscreen(&mut enc, "rt trace", &[&r.fresh], &p.trace, &self.bg_frame[0], Some(&t.bg_light), &r.bg_trace, black, None);
                }
                fullscreen(&mut enc, "rt temporal", &[&r.hist[i], &r.dhist[i]], &p.temporal, &self.bg_frame[0], None, &r.bg_temporal[i], black, None);
                fullscreen(&mut enc, "rt filter a", &[&r.tmp], &p.filter_a, &self.bg_frame[0], None, &r.bg_filter_a[i], black, None);
                fullscreen(&mut enc, "rt filter b", &[&r.gi, &r.gid], &p.filter_b, &self.bg_frame[0], None, &r.bg_filter_b[i], black, ts(None, Some(2)));
                if !self.rt.as_ref().map_or(true, |r| r.gi) {
                    // shadows only: the ambient term is still the old one and needs its SSAO
                    fullscreen(&mut enc, "ssao", &[&t.ssao_raw], &self.p.ssao, &self.bg_frame[0], None, &t.bg_ssao, white, None);
                    fullscreen(&mut enc, "ssao blur", &[&t.ssao], &self.p.ssao_blur, &self.bg_frame[0], None, &t.bg_ssao_blur, white, None);
                }
            }
            _ => if !self.dbg.contains('A') {
                fullscreen(&mut enc, "ssao", &[&t.ssao_raw], &self.p.ssao, &self.bg_frame[0], None, &t.bg_ssao, white, None);
                fullscreen(&mut enc, "ssao blur", &[&t.ssao], &self.p.ssao_blur, &self.bg_frame[0], None, &t.bg_ssao_blur, white, ts(None, Some(2)));
            }
        }
        // ---------------- mirror pass: rays only where the screen shows water, glass or polished metal
        if let Some((view, bg)) = &t.mirror {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mirror"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let (true, Some(pipes)) = (self.rt.as_ref().map_or(false, |r| r.mirrors), &self.extra.mirror) {
                rp.set_bind_group(0, &self.bg_frame[0], &[]);
                rp.set_bind_group(1, bg, &[]);
                rp.set_bind_group(2, &t.bg_water, &[]);
                if !self.dbg.contains('w') {
                    rp.set_pipeline(&pipes[0]);
                    rp.set_vertex_buffer(0, self.clip_vbuf.slice(..));
                    rp.set_vertex_buffer(1, self.clip_inst.slice(..));
                    rp.set_index_buffer(self.clip_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    for l in 1..self.clip_levels {
                        let (start, count) = self.clip_ring[self.clip_holes[l as usize]];
                        if l == 1 {
                            rp.draw_indexed(0..self.clip_full, 0, 1..2);
                        } else {
                            rp.draw_indexed(start..start + count, 0, l..l + 1);
                        }
                    }
                }
                rp.set_vertex_buffer(1, self.inst_buf.slice(..));
                for (k, pipe) in [(0usize, &pipes[1]), (1, &pipes[2])] {
                    rp.set_pipeline(pipe);
                    for it in &lists.items[0] {
                        let m = &self.models[it.model];
                        let range = if k == 0 { m.n_opaque + m.n_cutout..m.n_opaque + m.n_cutout + m.n_glass } else { 0..m.n_opaque };
                        if it.count == 0 || range.is_empty() || (k == 1 && !m.mirror) {
                            continue;
                        }
                        rp.set_vertex_buffer(0, m.vbuf.slice(..));
                        rp.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        rp.draw_indexed(range, 0, it.first..it.first + it.count);
                    }
                }
            }
        }
        // ---------------- main opaque pass
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr_ms, depth_slice: None, resolve_target: Some(&t.hdr_a), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth_ms, depth_ops: Some(clear_none), stencil_ops: None }),
                timestamp_writes: ts(Some(3), Some(3)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, &self.bg_frame[0], &[]);
            rp.set_bind_group(1, &t.bg_light, &[]);
            rp.set_pipeline(&self.p.terrain_main);
            self.draw_terrain(&mut rp, 99);
            self.draw_models(&mut rp, &lists.items[0], &self.p.mesh_main, &self.p.mesh_main_cut);
            self.extra.draw_opaque(&mut rp);
            rp.set_pipeline(&self.p.sky);
            rp.draw(0..3, 0..1);
        }
        // ---------------- transparent pass (water, particles) -> resolve into hdr_b
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("transparent"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr_ms, depth_slice: None, resolve_target: Some(&t.hdr_b), ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth_ms, depth_ops: Some(clear_none), stencil_ops: None }),
                timestamp_writes: ts(Some(4), Some(4)),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, &self.bg_frame[0], &[]);
            rp.set_bind_group(1, &t.bg_light, &[]);
            rp.set_bind_group(2, &t.bg_water, &[]);
            // water uses the terrain clip grid
            rp.set_vertex_buffer(0, self.clip_vbuf.slice(..));
            rp.set_vertex_buffer(1, self.clip_inst.slice(..));
            rp.set_index_buffer(self.clip_ibuf.slice(..), wgpu::IndexFormat::Uint32);
            if !self.dbg.contains('w') && self.extra.begin_water(&mut rp) {
                for l in 1..self.clip_levels {
                    let (start, count) = self.clip_ring[self.clip_holes[l as usize]];
                    if l == 1 {
                        // level 1 drawn without a hole so that it also covers the level 0 area
                        rp.draw_indexed(0..self.clip_full, 0, 1..2);
                    } else {
                        rp.draw_indexed(start..start + count, 0, l..l + 1);
                    }
                }
            }
            // glass (vehicle windows)
            rp.set_pipeline(&self.p.mesh_glass);
            rp.set_vertex_buffer(1, self.inst_buf.slice(..));
            for it in &lists.items[0] {
                let m = &self.models[it.model];
                if m.n_glass == 0 || it.count == 0 {
                    continue;
                }
                rp.set_vertex_buffer(0, m.vbuf.slice(..));
                rp.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(m.n_opaque + m.n_cutout..m.n_opaque + m.n_cutout + m.n_glass, 0, it.first..it.first + it.count);
            }
            self.extra.draw_transparent(&mut rp);
        }
        // ---------------- fog, bloom, tonemap, fxaa
        if !self.dbg.contains('F') {
        fullscreen(&mut enc, "fog", &[&t.fog_half], &self.p.fog, &self.bg_frame[0], Some(&t.bg_light), &t.bg_fog, black, ts(Some(5), None));
        }
        fullscreen(&mut enc, "fog apply", &[&t.hdr_c], &self.p.fog_apply, &self.bg_frame[0], None, &t.bg_fog_apply, black, None);
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glows"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr_c, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, &self.bg_frame[0], &[]);
            rp.set_bind_group(2, &t.bg_water, &[]);
            self.extra.draw_glows(&mut rp);
        }
        if !self.dbg.contains('B') {
        fullscreen(&mut enc, "bloom0", &[&t.bloom[0]], &self.p.bloom_first, &self.bg_frame[0], None, &t.bg_bloom_src, black, None);
        for i in 1..t.bloom.len() {
            fullscreen(&mut enc, "bloom down", &[&t.bloom[i]], &self.p.bloom_down, &self.bg_frame[0], None, &t.bg_bloom[i - 1], black, None);
        }
        for i in (0..t.bloom.len() - 1).rev() {
            fullscreen(&mut enc, "bloom up", &[&t.bloom[i]], &self.p.bloom_up, &self.bg_frame[0], None, &t.bg_bloom[i + 1], wgpu::LoadOp::Load, None);
        }
        }
        fullscreen(&mut enc, "tonemap", &[&t.ldr], &self.p.tonemap, &self.bg_frame[0], None, &t.bg_tonemap, black, None);
        fullscreen(&mut enc, "fxaa", &[target], &self.p.fxaa, &self.bg_frame[0], None, &t.bg_fxaa, black, ts(None, Some(5)));
        // ---------------- HUD
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.extra.draw_hud(&mut rp);
        }
        if timed {
            let p = self.prof.as_ref().unwrap();
            let n = PROF_STAGES.len() as u32 * 2;
            enc.resolve_query_set(&p.qs, 0..n, &p.resolve, 0);
            enc.copy_buffer_to_buffer(&p.resolve, 0, &p.read, 0, n as u64 * 8);
        }
        self.queue.submit(Some(enc.finish()));
        if timed {
            let p = self.prof.as_ref().unwrap();
            p.state.store(1, std::sync::atomic::Ordering::SeqCst);
            let st = p.state.clone();
            p.read.slice(..).map_async(wgpu::MapMode::Read, move |r| st.store(if r.is_ok() { 2 } else { 0 }, std::sync::atomic::Ordering::SeqCst));
        }
        self.prev_vp = views.view_proj;
        self.rt_history = rt_on;
        self.rt_frame = self.rt_frame.wrapping_add(1);
    }
}

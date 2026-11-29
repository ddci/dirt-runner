//! Hardware ray tracing through wgpu ray queries: acceleration structures for the scene and the small
//! material tables the shaders need to shade whatever a ray hits.
//!
//! Every model the game hands in gets up to two bottom-level structures (its opaque part and its cut-out
//! foliage part), built once on first use. The top level is rebuilt every frame from the instances near
//! the camera, so falling trees, the truck and loose objects need no special handling.
use crate::mesh::{Mesh, Vertex};
use crate::world::{World, HALF, WORLD};
use glam::Vec3;
use wgpu::util::DeviceExt;

/// One traced object: the model whose solid part is traced, the model whose foliage is traced (trees use
/// their coarsest level there: far fewer leaf cards for a ray to test), and the 3x4 row-major transform.
pub type RtInst = (u32, u32, [f32; 12]);

const TERRAIN_N: usize = 512;
/// The traced ground is the undeformed height field on a coarse grid, lowered by this much: rays start on
/// the real surface, which ruts and puddles can put well below the original ground, and must never begin
/// underneath their own floor. Half a metre of error in a hill's shadow does not show.
const TERRAIN_SINK: f32 = 0.5;
const MAX_INSTANCES: u32 = 49152;

struct Part {
    blas: wgpu::Blas,
    size: wgpu::BlasTriangleGeometrySizeDescriptor,
    first_index: u32,
}

#[derive(Default)]
struct ModelInfo {
    /// first triangle record of the opaque and of the cut-out part
    tri_base: [u32; 2],
    uv_base: u32,
    idx_count: [u32; 2],
    vert_count: u32,
    parts: [Option<Part>; 2],
    skip: bool,
}

pub struct Rt {
    /// 0 = off; 1 = hybrid: one pixel in four traced per frame, foliage shadows left to the shadow maps;
    /// 2 = full: every pixel every frame, foliage traced leaf by leaf
    pub mode: u32,
    /// trace reflections for the pixels that show water, glass and polished metal
    pub mirrors: bool,
    /// the game has handed over a new instance list since the structure was last built
    pub fresh: bool,
    /// bounce light (and the contact shadows that go with it) on top of the sun shadows
    pub gi: bool,
    pub list: Vec<RtInst>,
    pub tlas: wgpu::Tlas,
    last_n: usize,
    models: Vec<ModelInfo>,
    tris: Vec<u32>,
    uvs: Vec<[f32; 4]>,
    table: Vec<[u32; 4]>,
    data_dirty: bool,
    /// the storage buffers were re-created: bind groups that hold them must be rebuilt
    pub rebind: bool,
    pub models_buf: wgpu::Buffer,
    pub tris_buf: wgpu::Buffer,
    pub uvs_buf: wgpu::Buffer,
    caps: [usize; 3],
    terrain_v: wgpu::Buffer,
    terrain_i: wgpu::Buffer,
    terrain: Part,
    terrain_built: bool,
    pending: Vec<(usize, usize)>,
    layer_mean: Vec<[f32; 3]>,
    pub stats: (usize, usize),
    /// instances in the top level this frame
    pub instances: usize,
    /// DIRT_RT switches for profiling: f = leave foliage out, s = build the top level once, r = no reflection rays
    pub dbg: String,
    built_once: bool,
}

fn storage(device: &wgpu::Device, label: &str, bytes: &[u8], cap_bytes: usize) -> wgpu::Buffer {
    let mut padded = bytes.to_vec();
    padded.resize(cap_bytes.max(bytes.len()).max(32), 0);
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: &padded, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST })
}

fn oct_encode(n: Vec3) -> (u32, u32) {
    let s = n.x.abs() + n.y.abs() + n.z.abs();
    let (mut x, mut y) = (n.x / s, n.y / s);
    if n.z < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    let q = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u32;
    (q(x), q(y))
}

impl Rt {
    pub fn new(device: &wgpu::Device, world: &World, mats: &crate::texgen::Materials) -> Rt {
        // mean colour of every material layer: its smallest mip, sRGB -> linear
        let layer_mean = mats
            .albedo
            .iter()
            .map(|mips| {
                let p = mips.last().unwrap();
                let lin = |c: u8| (c as f32 / 255.0).powf(2.2);
                [lin(p[0]), lin(p[1]), lin(p[2])]
            })
            .collect();
        // the ground as one static mesh: the undeformed height field on a coarse grid
        let n = TERRAIN_N;
        let step = WORLD / n as f32;
        let mut tv: Vec<[f32; 3]> = Vec::with_capacity((n + 1) * (n + 1));
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = (-HALF + i as f32 * step, -HALF + j as f32 * step);
                tv.push([x, world.base_h(x.clamp(-HALF + 0.01, HALF - 0.01), z.clamp(-HALF + 0.01, HALF - 0.01)) - TERRAIN_SINK, z]);
            }
        }
        let mut ti: Vec<u32> = Vec::with_capacity(n * n * 6);
        for j in 0..n as u32 {
            for i in 0..n as u32 {
                let a = j * (n as u32 + 1) + i;
                let (b, c, d) = (a + 1, a + n as u32 + 2, a + n as u32 + 1);
                ti.extend_from_slice(&[a, d, c, a, c, b]);
            }
        }
        let terrain_v = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rt terrain v"), contents: bytemuck::cast_slice(&tv), usage: wgpu::BufferUsages::BLAS_INPUT });
        let terrain_i = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("rt terrain i"), contents: bytemuck::cast_slice(&ti), usage: wgpu::BufferUsages::BLAS_INPUT });
        let terrain = Self::make_part(device, "rt terrain", tv.len() as u32, 0, ti.len() as u32, true);
        let tlas = device.create_tlas(&wgpu::CreateTlasDescriptor { label: Some("scene"), max_instances: MAX_INSTANCES, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
        let table = vec![[0u32, 0, 2, 0]];
        Rt {
            mode: 1,
            mirrors: false,
            fresh: false,
            gi: true,
            list: Vec::new(),
            tlas,
            last_n: 0,
            models: Vec::new(),
            tris: Vec::new(),
            uvs: Vec::new(),
            models_buf: storage(device, "rt models", bytemuck::cast_slice(&table), 16),
            tris_buf: storage(device, "rt tris", &[], 16),
            uvs_buf: storage(device, "rt uvs", &[], 32),
            table,
            data_dirty: true,
            rebind: false,
            caps: [0; 3],
            terrain_v,
            terrain_i,
            terrain,
            terrain_built: false,
            pending: Vec::new(),
            layer_mean,
            stats: (0, 0),
            instances: 0,
            dbg: std::env::var("DIRT_RT").unwrap_or_default(),
            built_once: false,
        }
    }

    fn make_part(device: &wgpu::Device, label: &str, vertex_count: u32, first_index: u32, index_count: u32, opaque: bool) -> Part {
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count,
            index_format: Some(wgpu::IndexFormat::Uint32),
            index_count: Some(index_count),
            flags: if opaque { wgpu::AccelerationStructureGeometryFlags::OPAQUE } else { wgpu::AccelerationStructureGeometryFlags::empty() },
        };
        let blas = device.create_blas(
            &wgpu::CreateBlasDescriptor { label: Some(label), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
            wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        );
        Part { blas, size, first_index }
    }

    /// Record what a ray needs to know about each triangle of a new model. Called for every model, in
    /// the order the renderer numbers them; the structures themselves are only built for models that
    /// actually turn up in the scene.
    pub fn add_model(&mut self, opaque: &Mesh, cutout: &Mesh, vert_count: u32) {
        let mut info = ModelInfo { vert_count, idx_count: [opaque.idx.len() as u32, cutout.idx.len() as u32], ..Default::default() };
        info.uv_base = (self.uvs.len() / 2) as u32;
        for (part, mesh) in [opaque, cutout].into_iter().enumerate() {
            info.tri_base[part] = self.tris.len() as u32;
            for t in mesh.idx.chunks_exact(3) {
                let v: [&Vertex; 3] = [&mesh.verts[t[0] as usize], &mesh.verts[t[1] as usize], &mesh.verts[t[2] as usize]];
                let p = [Vec3::from(v[0].pos), Vec3::from(v[1].pos), Vec3::from(v[2].pos)];
                let nrm = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
                let mut col = [0.0f32; 3];
                for k in 0..3 {
                    col[k] = (v[0].color[k] as f32 + v[1].color[k] as f32 + v[2].color[k] as f32) / 765.0;
                }
                if part == 0 {
                    // opaque triangles carry their whole colour; foliage takes its texture at the hit
                    let mean = self.layer_mean.get(v[0].params[0] as usize).copied().unwrap_or([0.5; 3]);
                    for k in 0..3 {
                        col[k] *= mean[k];
                    }
                    if v[0].params[1] == crate::mesh::M_ROOM {
                        col = [0.02; 3];
                    }
                }
                let e = |c: f32, m: f32| (c.clamp(0.0, 1.0).sqrt() * m).round() as u32;
                let (ox, oy) = oct_encode(nrm);
                self.tris.push(e(col[0], 31.0) | e(col[1], 63.0) << 5 | e(col[2], 31.0) << 11 | ox << 16 | oy << 24);
                if part == 1 {
                    self.uvs.push([v[0].uv[0], v[0].uv[1], v[1].uv[0], v[1].uv[1]]);
                    self.uvs.push([v[2].uv[0], v[2].uv[1], v[0].params[0] as f32, 0.0]);
                }
            }
        }
        self.table.push([info.tri_base[0], 0, 0, 0]);
        self.table.push([info.tri_base[1], info.uv_base, 1, 0]);
        self.models.push(info);
        self.data_dirty = true;
    }

    /// Never trace this model (light beams, markers).
    pub fn skip_model(&mut self, id: usize) {
        if let Some(m) = self.models.get_mut(id) {
            m.skip = true;
        }
    }

    /// Bring the acceleration structures in line with `self.list`. `buffers` gives the vertex and index
    /// buffer of a model. Must run before any pass that traces.
    /// The top-level structure sits in a bind group whether rays are cast or not, and may not be used unbuilt.
    pub fn never_built(&self) -> bool {
        !self.built_once
    }

    pub fn update<'a>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, buffers: impl Fn(usize) -> (&'a wgpu::Buffer, &'a wgpu::Buffer)) {
        // material tables
        if self.data_dirty {
            self.data_dirty = false;
            let parts: [(&[u8], &str); 3] = [(bytemuck::cast_slice(&self.table), "rt models"), (bytemuck::cast_slice(&self.tris), "rt tris"), (bytemuck::cast_slice(&self.uvs), "rt uvs")];
            for (k, (bytes, label)) in parts.into_iter().enumerate() {
                if bytes.len() > self.caps[k] {
                    self.caps[k] = (bytes.len() * 5 / 4).next_multiple_of(16);
                    let buf = storage(device, label, bytes, self.caps[k]);
                    match k {
                        0 => self.models_buf = buf,
                        1 => self.tris_buf = buf,
                        _ => self.uvs_buf = buf,
                    }
                    self.rebind = true;
                } else if !bytes.is_empty() {
                    queue.write_buffer([&self.models_buf, &self.tris_buf, &self.uvs_buf][k], 0, bytes);
                }
            }
        }
        // structures for models seen for the first time
        for (solid, leafy, _) in &self.list {
            for (m, part) in [(*solid as usize, 0usize), (*leafy as usize, 1)] {
                let Some(info) = self.models.get_mut(m) else { continue };
                if info.skip || info.parts[part].is_some() || info.idx_count[part] < 3 {
                    continue;
                }
                let first = if part == 0 { 0 } else { info.idx_count[0] };
                info.parts[part] = Some(Self::make_part(device, "rt model", info.vert_count, first, info.idx_count[part], part == 0));
                self.pending.push((m, part));
                self.stats.0 += 1;
                self.stats.1 += info.idx_count[part] as usize / 3;
            }
        }
        // instances
        let mut n = 1usize;
        {
            let cap = (1 + self.list.len() * 2).max(self.last_n).min(MAX_INSTANCES as usize);
            let slots = self.tlas.get_mut_slice(0..cap).expect("tlas slots");
            slots[0] = Some(wgpu::TlasInstance::new(&self.terrain.blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], 0, if self.dbg.contains('t') { 0 } else { 1 }));
            for (solid, leafy, xf) in &self.list {
                for (m, part) in [(*solid, 0usize), (*leafy, 1)] {
                    if part == 1 && self.dbg.contains('f') {
                        continue;
                    }
                    let Some(info) = self.models.get(m as usize) else { continue };
                    if let (Some(p), false, true) = (&info.parts[part], info.skip, n < cap) {
                        slots[n] = Some(wgpu::TlasInstance::new(&p.blas, *xf, 1 + m * 2 + part as u32, if part == 0 { 1 } else { 2 }));
                        n += 1;
                    }
                }
            }
            for s in slots[n..self.last_n.max(n)].iter_mut() {
                *s = None;
            }
        }
        self.last_n = n;
        self.instances = n;
        // build
        let mut geos: Vec<(&Part, &wgpu::Buffer, &wgpu::Buffer, u64)> = Vec::new();
        if !self.terrain_built {
            geos.push((&self.terrain, &self.terrain_v, &self.terrain_i, 12));
        }
        for (m, part) in &self.pending {
            let (v, i) = buffers(*m);
            geos.push((self.models[*m].parts[*part].as_ref().unwrap(), v, i, std::mem::size_of::<Vertex>() as u64));
        }
        let entries: Vec<wgpu::BlasBuildEntry> = geos
            .iter()
            .map(|(p, v, i, stride)| wgpu::BlasBuildEntry {
                blas: &p.blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size: &p.size, vertex_buffer: v, first_vertex: 0, vertex_stride: *stride, index_buffer: Some(i), first_index: Some(p.first_index), transform_buffer: None, transform_buffer_offset: None }]),
            })
            .collect();
        let skip_tlas = self.dbg.contains('s') && self.built_once && entries.is_empty();
        if skip_tlas {
            return;
        }
        self.built_once = true;
        enc.build_acceleration_structures(entries.iter(), std::iter::once(&self.tlas));
        drop(entries);
        drop(geos);
        self.terrain_built = true;
        self.pending.clear();
    }
}

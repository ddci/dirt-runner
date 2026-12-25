//! The Mazda EZ-60: a detailed model read from `assets/ez60/ez60.bin` at start-up. The file is not part of the
//! repository; without it the game simply does not offer the car.
use crate::mesh::{Mesh, Vertex};
use crate::render::{ModelDesc, Renderer};
use glam::Vec3;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Ez60Models {
    pub body: usize,
    pub interior: usize,
    pub steer: usize,
    pub steer_hub: Vec3,
    pub steer_axis: Vec3,
    /// left, right
    pub wheel: [usize; 2],
    /// front left, front right, rear left, rear right
    pub caliper: [usize; 4],
}

static AVAILABLE: AtomicBool = AtomicBool::new(false);
pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

fn find() -> Option<Vec<u8>> {
    let rel = "assets/ez60/ez60.bin";
    let exe = std::env::current_exe().ok();
    let mut dirs: Vec<std::path::PathBuf> = vec![".".into()];
    // next to the program, or above it when it runs from target/release
    dirs.extend(exe.iter().flat_map(|e| e.ancestors().skip(1).take(5)).map(|p| p.to_path_buf()));
    dirs.iter().find_map(|d| std::fs::read(d.join(rel)).ok())
}

struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn vec3(&mut self) -> Option<Vec3> {
        let mut f = || Some(f32::from_bits(self.u32()?));
        Some(Vec3::new(f()?, f()?, f()?))
    }
    fn mesh(&mut self) -> Option<Mesh> {
        let (nv, ni) = (self.u32()? as usize, self.u32()? as usize);
        let verts: Vec<Vertex> = bytemuck::pod_collect_to_vec(self.take(nv.checked_mul(std::mem::size_of::<Vertex>())?)?);
        let idx: Vec<u32> = bytemuck::pod_collect_to_vec(self.take(ni.checked_mul(4)?)?);
        idx.iter().all(|i| (*i as usize) < nv).then_some(Mesh { verts, idx })
    }
}

pub fn load(r: &mut Renderer) -> Option<Ez60Models> {
    let data = find()?;
    let Some((hub, axis, parts)) = parse(&data) else {
        eprintln!("ez60.bin is damaged: the car is left out");
        return None;
    };
    let id: Vec<usize> = parts.into_iter().map(|(opaque, glass)| r.add_model_ex(&ModelDesc { opaque, cutout: Mesh::default() }, &glass).0).collect();
    AVAILABLE.store(true, Ordering::Relaxed);
    Some(Ez60Models { body: id[0], interior: id[1], steer: id[2], steer_hub: hub, steer_axis: axis, wheel: [id[3], id[4]], caliper: [id[5], id[6], id[7], id[8]] })
}

#[allow(clippy::type_complexity)]
fn parse(data: &[u8]) -> Option<(Vec3, Vec3, Vec<(Mesh, Mesh)>)> {
    let mut rd = Rd(data);
    if rd.take(4)? != b"EZ01" || rd.u32()? != 9 {
        return None;
    }
    let (hub, axis) = (rd.vec3()?, rd.vec3()?.normalize_or(Vec3::NEG_X));
    let mut parts = Vec::new();
    for _ in 0..9 {
        parts.push((rd.mesh()?, rd.mesh()?));
    }
    Some((hub, axis, parts))
}

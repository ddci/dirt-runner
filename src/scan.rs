//! Scanned models (photogrammetry and hand-finished scans, CC0): meshes and materials converted by
//! tools/import_scans.py. Each comes with three levels of detail.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::scan_gen::MESHES;
use crate::texgen::L_BUILTIN;

/// Texture layer of a scanned material.
pub fn layer(mat: usize) -> u8 {
    (L_BUILTIN + mat) as u8
}

struct Rd<'a>(&'a [u8], usize);
impl Rd<'_> {
    fn u8(&mut self) -> u8 {
        self.1 += 1;
        self.0[self.1 - 1]
    }
    fn u16(&mut self) -> u16 {
        self.1 += 2;
        u16::from_le_bytes([self.0[self.1 - 2], self.0[self.1 - 1]])
    }
    fn u32(&mut self) -> u32 {
        self.1 += 4;
        u32::from_le_bytes(self.0[self.1 - 4..self.1].try_into().unwrap())
    }
    fn f32(&mut self) -> f32 {
        f32::from_bits(self.u32())
    }
}

/// The three levels of detail of a model, nearest first.
pub fn load(name: &str) -> [ModelDesc; 3] {
    let data = MESHES.iter().find(|m| m.0 == name).unwrap_or_else(|| panic!("no scanned model {name}")).1;
    let mut r = Rd(data, 4);
    assert_eq!(&data[..4], b"TM01");
    let n_lods = r.u32();
    assert_eq!(n_lods, 3);
    let mut out: [ModelDesc; 3] = std::array::from_fn(|_| ModelDesc { opaque: Mesh::default(), cutout: Mesh::default() });
    for d in out.iter_mut() {
        for _ in 0..r.u32() {
            let mat = r.u8() as usize;
            let kind = r.u8();
            let cut = kind == 1;
            r.u16();
            let (nv, ni) = (r.u32() as usize, r.u32() as usize);
            let lo = [r.f32(), r.f32(), r.f32()];
            let size = [r.f32(), r.f32(), r.f32()];
            let ulo = [r.f32(), r.f32()];
            let usize_ = [r.f32(), r.f32()];
            let m = if cut { &mut d.cutout } else { &mut d.opaque };
            let base = m.verts.len() as u32;
            for _ in 0..nv {
                let p = [r.u16(), r.u16(), r.u16()];
                let (ox, oy) = (r.u8() as f32 / 127.5 - 1.0, r.u8() as f32 / 127.5 - 1.0);
                let uv = [r.u16(), r.u16()];
                let ao = r.u8();
                let wind = r.u8();
                // octahedral normal: x and z folded over the up axis
                let ny = 1.0 - ox.abs() - oy.abs();
                let (mut nx, mut nz) = (ox, oy);
                if ny < 0.0 {
                    nx = (1.0 - oy.abs()) * ox.signum();
                    nz = (1.0 - ox.abs()) * oy.signum();
                }
                let l = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
                m.verts.push(Vertex {
                    pos: [lo[0] + p[0] as f32 / 65535.0 * size[0], lo[1] + p[1] as f32 / 65535.0 * size[1], lo[2] + p[2] as f32 / 65535.0 * size[2]],
                    nrm: [nx / l, ny / l, nz / l],
                    uv: [ulo[0] + uv[0] as f32 / 65535.0 * usize_[0], ulo[1] + uv[1] as f32 / 65535.0 * usize_[1]],
                    color: [255, 255, 255, ao],
                    // (kind 2: a lamp's bulb, which glows after dark: roughness 255 tells the shader so)
                    params: [layer(mat), if kind == 1 { M_FOLIAGE } else if kind == 2 { M_EMISSIVE } else { M_DEFAULT }, wind, if kind == 2 { 255 } else { 0 }],
                });
            }
            for _ in 0..ni {
                let i = r.u32();
                m.idx.push(base + i);
            }
        }
    }
    out
}

/// Half extents of a model (its nearest level), as the importer measured them.
pub fn half(name: &str) -> glam::Vec3 {
    glam::Vec3::from(MESHES.iter().find(|m| m.0 == name).unwrap_or_else(|| panic!("no scanned model {name}")).2)
}

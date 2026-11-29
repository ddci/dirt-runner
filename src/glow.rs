//! Lit windows as points of light: from far off a house is a spark or two, a block of flats a constellation.
//! The windows themselves are drawn by the mesh shader; this finds where they are and repeats the shader's
//! choice of which ones are lit and in what colour, so that the far-off spark and the near window agree.
use crate::mesh::{Mesh, M_ROOM};
use glam::{Mat4, Vec2, Vec3};

fn fract(x: f32) -> f32 {
    x - x.floor()
}

/// The same hash the shaders use (`hash12` in common.wgsl).
fn hash12(p: Vec2) -> f32 {
    let mut p3 = Vec3::new(fract(p.x * 0.1031), fract(p.y * 0.1031), fract(p.x * 0.1031));
    let d = p3.dot(Vec3::new(p3.y, p3.z, p3.x) + Vec3::splat(33.33));
    p3 += Vec3::splat(d);
    fract((p3.x + p3.y) * p3.z)
}

/// Centres of the rooms behind a model's windows, in the model's own space.
pub fn rooms(mesh: &Mesh) -> Vec<Vec3> {
    let mut cl: Vec<(Vec3, f32)> = Vec::new();
    for t in mesh.idx.chunks_exact(3) {
        let v = [&mesh.verts[t[0] as usize], &mesh.verts[t[1] as usize], &mesh.verts[t[2] as usize]];
        if v[0].params[1] != M_ROOM {
            continue;
        }
        let c = (Vec3::from(v[0].pos) + Vec3::from(v[1].pos) + Vec3::from(v[2].pos)) / 3.0;
        match cl.iter_mut().find(|k| (k.0 / k.1 - c).length_squared() < 1.0) {
            Some(k) => {
                k.0 += c;
                k.1 += 1.0;
            }
            None => cl.push((c, 1.0)),
        }
    }
    cl.iter().map(|k| k.0 / k.1).collect()
}

/// For one placed model: the rooms that are lit tonight, as (world position, lamp colour).
pub fn lit(rooms: &[Vec3], m: Mat4, out: &mut Vec<(Vec3, [f32; 3])>) {
    for lp in rooms {
        let wp = m.transform_point3(*lp);
        let wid = Vec2::new((wp.x * 0.2).floor() + (lp.x * 0.4).floor(), (wp.z * 0.2).floor() + (lp.z * 0.4).floor());
        if hash12(wid) < 0.3 {
            continue;
        }
        let hue = hash12(wid + Vec2::splat(7.3));
        let k = crate::util::smoothstep(0.2, 0.8, hue);
        let c = if hue > 0.9 { [0.45, 0.62, 1.0] } else { [1.0, 0.56 + 0.24 * k, 0.24 + 0.26 * k] };
        out.push((wp, c));
    }
}

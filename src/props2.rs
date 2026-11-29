//! More props: forest-road debris and the Soviet-era industrial yard (concrete fence panels,
//! water tower, garage, slab stacks, fuel cistern, bus stop, lamp posts).
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};

fn opaque(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// A fallen branch lying on the ground (about 1.4 m long before scaling).
pub fn twig(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2000 + variant as u64);
    let birch = variant == 2;
    b.mat(if birch { L_BARK_BIRCH } else { L_BARK_SPRUCE }, M_DEFAULT, if birch { rgb(0.9, 0.9, 0.88) } else { rgb(0.7, 0.62, 0.55) }, 0.0);
    b.uv_scale = 2.0;
    let mut p = Vec3::new(-0.7, 0.035, 0.0);
    let mut dir = Vec3::X;
    let mut path = vec![p];
    for _ in 0..6 {
        dir = (dir + Vec3::new(0.0, rng.sf() * 0.06, rng.sf() * 0.35)).normalize();
        p += dir * 0.24;
        p.y = p.y.clamp(0.02, 0.09);
        path.push(p);
    }
    let r0 = rng.range(0.02, 0.035);
    b.tube(&path, &|i| r0 * (1.0 - i as f32 / 8.0), 5, true);
    // side shoots
    for k in [2usize, 3, 4] {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let a = path[k];
        let d = Vec3::new(rng.range(0.3, 0.8), rng.range(0.0, 0.25), side * rng.range(0.5, 1.0)).normalize();
        let l = rng.range(0.25, 0.5);
        b.tube(&[a, a + d * l * 0.5, a + d * l + Vec3::Y * -0.03], &|i| r0 * 0.5 * (1.0 - i as f32 / 3.0), 4, false);
    }
    opaque(b)
}

/// A scatter of small stones (visual only).
pub fn stones(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2100 + variant as u64);
    b.mat(L_ROCK, M_DEFAULT, rgb(0.95, 0.93, 0.9), 0.0);
    b.uv_scale = 1.2;
    for k in 0..(4 + variant as usize * 2) {
        let c = Vec3::new(rng.sf() * 0.45, 0.01, rng.sf() * 0.45);
        let r = rng.range(0.035, 0.1);
        let seed = 40 + k as u32 + variant as u32 * 9;
        b.ellipsoid(c, Vec3::new(r * rng.range(0.9, 1.4), r * 0.7, r * rng.range(0.9, 1.4)), 8, 5, |d| fbm3(d * 2.0, 2, seed) * 0.35);
    }
    opaque(b)
}

/// The classic precast concrete fence panel with diamond relief, 2.5 m wide.
pub fn fence_panel(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (hw, h, t) = (1.24f32, 2.2f32, 0.07f32);
    let tint = [rgb(0.95, 0.95, 0.93), rgb(0.82, 0.84, 0.8), rgb(1.0, 0.97, 0.9)][variant as usize % 3];
    b.mat(L_CONCRETE, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.5;
    // back slab and frame
    b.boxx(Vec3::new(0.0, 0.28 + h * 0.5, 0.0), Vec3::new(hw, h * 0.5, t * 0.5));
    for (c, half) in [(Vec3::new(0.0, 0.28 + h - 0.06, 0.0), Vec3::new(hw, 0.06, t)), (Vec3::new(0.0, 0.34, 0.0), Vec3::new(hw, 0.06, t)), (Vec3::new(-hw + 0.06, 0.28 + h * 0.5, 0.0), Vec3::new(0.06, h * 0.5, t)), (Vec3::new(hw - 0.06, 0.28 + h * 0.5, 0.0), Vec3::new(0.06, h * 0.5, t))] {
        b.boxx(c, half);
    }
    // diamond pyramids on both faces
    let (cols, rows) = (4, 4);
    let (cw, ch) = ((2.0 * hw - 0.24) / cols as f32, (h - 0.24) / rows as f32);
    for side in [-1.0f32, 1.0] {
        for j in 0..rows {
            for i in 0..cols {
                let cx = -hw + 0.12 + (i as f32 + 0.5) * cw;
                let cy = 0.28 + 0.12 + (j as f32 + 0.5) * ch;
                let z0 = side * t * 0.5;
                let apex = Vec3::new(cx, cy, side * (t * 0.5 + 0.022));
                let corners = [Vec3::new(cx - cw * 0.5, cy, z0), Vec3::new(cx, cy - ch * 0.5, z0), Vec3::new(cx + cw * 0.5, cy, z0), Vec3::new(cx, cy + ch * 0.5, z0)];
                for k in 0..4 {
                    let (p, q) = (corners[k], corners[(k + 1) % 4]);
                    let n = if side > 0.0 { (q - p).cross(apex - p) } else { (apex - p).cross(q - p) }.normalize_or_zero();
                    let a = b.v(p, n, Vec2::new(p.x, p.y));
                    let c = b.v(q, n, Vec2::new(q.x, q.y));
                    let d = b.v(apex, n, Vec2::new(apex.x, apex.y));
                    if side > 0.0 {
                        b.tri(a, c, d);
                    } else {
                        b.tri(a, d, c);
                    }
                }
            }
        }
    }
    // feet
    for x in [-0.8f32, 0.8] {
        b.boxx(Vec3::new(x, 0.1, 0.0), Vec3::new(0.2, 0.2, 0.25));
    }
    // rusty rebar loops on top
    b.mat(L_RUST, M_METAL, rgb(0.4, 0.3, 0.25), 0.0);
    for x in [-0.7f32, 0.7] {
        b.tube(&[Vec3::new(x - 0.07, h + 0.26, 0.0), Vec3::new(x - 0.05, h + 0.36, 0.0), Vec3::new(x + 0.05, h + 0.36, 0.0), Vec3::new(x + 0.07, h + 0.26, 0.0)], &|_| 0.008, 4, false);
    }
    opaque(b)
}

/// Steel water tower (tank on a column), about 14 m tall.
pub fn water_tower() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_RUST, M_DEFAULT, rgb(0.62, 0.64, 0.66), 0.0);
    b.uv_scale = 0.35;
    b.lathe(&[(1.0, -0.5), (0.75, 0.3), (0.72, 8.2), (1.2, 9.4), (1.75, 9.9), (1.78, 13.2), (1.2, 13.9), (0.15, 14.3), (0.0, 14.3)], 22, false);
    // weld bands
    b.mat(L_RUST, M_DEFAULT, rgb(0.45, 0.42, 0.4), 0.0);
    for y in [2.0f32, 4.0, 6.0, 8.0] {
        b.cyl(Vec3::new(0.0, y, 0.0), Vec3::new(0.0, y + 0.06, 0.0), 0.745, 0.745, 22, false, false);
    }
    for y in [10.9f32, 12.0] {
        b.cyl(Vec3::new(0.0, y, 0.0), Vec3::new(0.0, y + 0.07, 0.0), 1.8, 1.8, 22, false, false);
    }
    // ladder with safety hoops
    b.mat(L_RUST, M_METAL, rgb(0.35, 0.28, 0.24), 0.0);
    for s in [-1.0f32, 1.0] {
        b.cyl(Vec3::new(0.86, 0.0, s * 0.2), Vec3::new(0.86, 9.6, s * 0.2), 0.02, 0.02, 5, false, false);
        b.cyl(Vec3::new(1.86, 9.6, s * 0.2), Vec3::new(1.86, 13.4, s * 0.2), 0.02, 0.02, 5, false, false);
        b.cyl(Vec3::new(0.86, 9.6, s * 0.2), Vec3::new(1.86, 9.9, s * 0.2), 0.02, 0.02, 5, false, false);
    }
    let mut y = 0.3;
    while y < 13.3 {
        let x = if y < 9.6 { 0.86 } else { 1.86 };
        b.cyl(Vec3::new(x, y, -0.2), Vec3::new(x, y, 0.2), 0.012, 0.012, 4, false, false);
        y += 0.33;
    }
    // pipe and valve at the base
    b.cyl(Vec3::new(0.0, 0.5, 0.75), Vec3::new(0.0, 0.5, 1.5), 0.07, 0.07, 8, false, true);
    b.cyl(Vec3::new(0.0, 0.5, 1.5), Vec3::new(0.0, -0.3, 1.5), 0.07, 0.07, 8, false, false);
    opaque(b)
}

/// Whitewashed brick garage with steel doors and a flat slab roof (8 x 5 m, doors face +z).
pub fn garage() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (hx, hz, h) = (4.0f32, 2.6f32, 3.1f32);
    b.mat(L_BRICK, M_DEFAULT, rgb(1.6, 1.75, 1.75), 0.0);
    b.uv_scale = 0.5;
    b.boxx(Vec3::new(0.0, h * 0.5 - 0.3, 0.0), Vec3::new(hx, h * 0.5 + 0.3, hz));
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.85, 0.85, 0.83), 0.0);
    b.uv_scale = 0.4;
    b.boxx(Vec3::new(0.0, h + 0.09, 0.0), Vec3::new(hx + 0.25, 0.09, hz + 0.25));
    // two double doors
    for x in [-1.95f32, 1.95] {
        b.mat(L_RUST, M_DEFAULT, rgb(0.22, 0.34, 0.26), 0.0);
        b.uv_scale = 0.4;
        b.rbox(Vec3::new(x, 1.3, hz + 0.03), Vec3::new(1.5, 1.3, 0.04), 0.01);
        b.mat(L_RUST, M_DEFAULT, rgb(0.16, 0.24, 0.19), 0.0);
        b.rbox(Vec3::new(x, 1.3, hz + 0.075), Vec3::new(0.02, 1.3, 0.012), 0.004);
        for y in [0.5f32, 2.1] {
            b.rbox(Vec3::new(x, y, hz + 0.08), Vec3::new(1.5, 0.04, 0.012), 0.004);
        }
        // faded star on each leaf
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.5, 0.12, 0.08), 0.0);
        for dx in [-0.75f32, 0.75] {
            let c = Vec2::new(x + dx, 1.35);
            let mut pts = Vec::new();
            for k in 0..10 {
                let a = k as f32 / 10.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
                let r = if k % 2 == 0 { 0.3 } else { 0.12 };
                pts.push(Vec2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            b.with(translate(0.0, 0.0, hz + 0.082), |b| b.extrude(&pts, 0.006));
        }
    }
    // lamp over the doors, drain pipe
    b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.3), 0.5);
    b.cyl(Vec3::new(0.0, 2.85, hz), Vec3::new(0.0, 2.9, hz + 0.5), 0.02, 0.02, 5, false, false);
    b.with(translate(0.0, 2.9, hz + 0.5), |b| b.lathe(&[(0.0, 0.0), (0.14, -0.02), (0.16, -0.1)], 10, false));
    b.mat(L_RUST, M_METAL, rgb(0.4, 0.36, 0.33), 0.0);
    b.cyl(Vec3::new(hx + 0.05, -0.2, hz - 0.2), Vec3::new(hx + 0.05, h, hz - 0.2), 0.05, 0.05, 8, false, false);
    opaque(b)
}

/// A stack of precast road slabs.
pub fn slab_stack(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2300 + variant as u64);
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.92, 0.92, 0.9), 0.0);
    b.uv_scale = 0.5;
    let n = 4 + variant as usize;
    for k in 0..n {
        let y = 0.09 + k as f32 * 0.22;
        b.with(translate(rng.sf() * 0.08, y, rng.sf() * 0.06) * Mat4::from_rotation_y(rng.sf() * 0.04), |b| b.rbox(Vec3::ZERO, Vec3::new(1.5, 0.08, 0.875), 0.015));
        // timber spacers
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
        for x in [-1.0f32, 1.0] {
            b.boxx(Vec3::new(x, y + 0.11, 0.0), Vec3::new(0.05, 0.03, 0.85));
        }
        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.92, 0.92, 0.9), 0.0);
    }
    opaque(b)
}

/// A single road slab lying on the ground (3 x 1.75 m), top at local y = 0.
pub fn road_slab() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.88, 0.88, 0.86), 0.0);
    b.uv_scale = 0.5;
    b.rbox(Vec3::new(0.0, -0.09, 0.0), Vec3::new(1.49, 0.09, 0.865), 0.02);
    b.mat(L_RUST, M_METAL, rgb(0.35, 0.28, 0.24), 0.0);
    for (x, z) in [(-1.1f32, -0.6f32), (1.1, -0.6), (-1.1, 0.6), (1.1, 0.6)] {
        b.tube(&[Vec3::new(x - 0.05, -0.005, z), Vec3::new(x, 0.03, z), Vec3::new(x + 0.05, -0.005, z)], &|_| 0.008, 4, false);
    }
    opaque(b)
}

/// Rusty fuel cistern on concrete cradles (axis along x, 4.4 m long).
pub fn cistern() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_RUST, M_DEFAULT, rgb(0.7, 0.68, 0.62), 0.0);
    b.uv_scale = 0.4;
    b.with(translate(-2.2, 1.35, 0.0) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2), |b| {
        b.lathe(&[(0.0, -0.12), (0.6, -0.05), (0.92, 0.12), (0.95, 0.3), (0.95, 4.1), (0.92, 4.28), (0.6, 4.45), (0.0, 4.52)], 20, false);
    });
    b.cyl(Vec3::new(0.3, 2.25, 0.0), Vec3::new(0.3, 2.5, 0.0), 0.22, 0.22, 12, false, true);
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.9, 0.9, 0.88), 0.0);
    for x in [-1.3f32, 1.3] {
        b.boxx(Vec3::new(x, 0.25, 0.0), Vec3::new(0.2, 0.45, 0.9));
    }
    b.mat(L_RUST, M_METAL, rgb(0.35, 0.28, 0.24), 0.0);
    b.cyl(Vec3::new(1.9, 0.9, 0.9), Vec3::new(1.9, 0.9, 1.3), 0.04, 0.04, 6, false, true);
    for s in [-1.0f32, 1.0] {
        b.cyl(Vec3::new(-0.3, 0.0, s * 0.25 + 0.95), Vec3::new(-0.3, 2.3, s * 0.25 + 0.95), 0.018, 0.018, 4, false, false);
    }
    opaque(b)
}

/// Open steel gate leaf (hinge at the origin, extends along +x, 2.5 m wide).
pub fn gate_leaf() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_RUST, M_DEFAULT, rgb(0.24, 0.36, 0.3), 0.0);
    b.uv_scale = 0.4;
    b.boxx(Vec3::new(1.25, 1.25, 0.0), Vec3::new(1.25, 1.05, 0.012));
    b.mat(L_RUST, M_DEFAULT, rgb(0.17, 0.25, 0.2), 0.0);
    for (c, h) in [(Vec3::new(1.25, 2.3, 0.0), Vec3::new(1.25, 0.035, 0.03)), (Vec3::new(1.25, 0.2, 0.0), Vec3::new(1.25, 0.035, 0.03)), (Vec3::new(0.035, 1.25, 0.0), Vec3::new(0.035, 1.05, 0.03)), (Vec3::new(2.465, 1.25, 0.0), Vec3::new(0.035, 1.05, 0.03))] {
        b.boxx(c, h);
    }
    // sunburst ribs and a star
    for k in 0..7 {
        let a = 0.25 + k as f32 * 0.18;
        b.with(translate(0.05, 0.25, 0.018) * Mat4::from_rotation_z(a), |b| b.boxx(Vec3::new(1.2, 0.0, 0.0), Vec3::new(1.2, 0.012, 0.006)));
    }
    b.mat(L_PAINTED, M_DEFAULT, rgb(0.5, 0.12, 0.08), 0.0);
    let mut pts = Vec::new();
    for k in 0..10 {
        let a = k as f32 / 10.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2;
        let r = if k % 2 == 0 { 0.3 } else { 0.12 };
        pts.push(Vec2::new(1.6 + a.cos() * r, 1.7 + a.sin() * r));
    }
    b.with(translate(0.0, 0.0, 0.03), |b| b.extrude(&pts, 0.008));
    // post
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.9, 0.9, 0.88), 0.0);
    b.boxx(Vec3::new(-0.2, 1.3, 0.0), Vec3::new(0.18, 1.5, 0.18));
    opaque(b)
}

/// Concrete bus shelter with a bench (opening faces +z).
pub fn bus_stop() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let concrete = |b: &mut MeshBuilder, g: f32| {
        b.mat(L_CONCRETE, M_DEFAULT, rgb(g, g, g * 0.97), 0.0);
        b.uv_scale = 0.5;
    };
    // a cast slab to stand on, its front edge chipped round
    concrete(&mut b, 0.85);
    b.rbox(Vec3::new(0.0, 0.03, -0.1), Vec3::new(2.45, 0.09, 1.25), 0.04);
    // back wall: three precast panels with open joints between them
    for k in -1i32..=1 {
        concrete(&mut b, 0.96 + 0.04 * k as f32);
        b.rbox(Vec3::new(k as f32 * 1.34, 1.3, -1.0), Vec3::new(0.655, 1.22, 0.075), 0.015);
    }
    // side walls: slabs with a raking front edge
    for s in [-1.0f32, 1.0] {
        concrete(&mut b, 1.0);
        b.with(translate(s * 2.06, 0.0, 0.0) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2), |b| {
            b.extrude(&[Vec2::new(-1.08, 0.08), Vec2::new(0.62, 0.08), Vec2::new(0.62, 0.75), Vec2::new(0.1, 2.5), Vec2::new(-1.08, 2.5)], 0.15);
        });
        // a row of round ventilation holes, shown as dark recessed discs with a rim
        for k in 0..3 {
            let (y, z) = (1.75, -0.75 + k as f32 * 0.32);
            b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.95);
            b.cyl(Vec3::new(s * 1.98, y, z), Vec3::new(s * 2.14, y, z), 0.085, 0.085, 20, true, true);
            concrete(&mut b, 0.8);
            b.with(translate(s * 2.06, y, z) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.085, -0.082), (0.11, -0.082), (0.11, 0.082), (0.085, 0.082)], 20, false));
        }
    }
    // roof: a ribbed slab tipped to the back, felted on top, with a painted fascia
    b.with(translate(0.0, 2.58, -0.12) * Mat4::from_rotation_x(-0.07), |b| {
        concrete(b, 0.92);
        b.rbox(Vec3::ZERO, Vec3::new(2.5, 0.07, 1.38), 0.02);
        for x in [-1.6f32, -0.53, 0.53, 1.6] {
            b.rbox(Vec3::new(x, -0.11, 0.0), Vec3::new(0.07, 0.06, 1.3), 0.015);
        }
        b.mat(L_RUBBER, M_DEFAULT, rgb(0.16, 0.16, 0.17), 0.85);
        b.uv_scale = 0.4;
        b.rbox(Vec3::new(0.0, 0.075, 0.0), Vec3::new(2.52, 0.012, 1.4), 0.008);
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.24, 0.42, 0.62), 0.0);
        b.uv_scale = 0.8;
        b.rbox(Vec3::new(0.0, -0.01, 1.39), Vec3::new(2.5, 0.09, 0.015), 0.006);
    });
    // paint: blue dado inside, the rest once whitewashed
    b.mat(L_PAINTED, M_DEFAULT, rgb(0.22, 0.38, 0.58), 0.0);
    b.uv_scale = 0.7;
    b.boxx(Vec3::new(0.0, 0.62, -0.92), Vec3::new(1.98, 0.52, 0.004));
    for s in [-1.0f32, 1.0] {
        b.boxx(Vec3::new(s * 1.982, 0.62, -0.3), Vec3::new(0.004, 0.52, 0.66));
    }
    // a tile picture on the back wall: sun over the forest
    {
        let cols = [rgb(0.85, 0.7, 0.2), rgb(0.8, 0.35, 0.15), rgb(0.2, 0.42, 0.24), rgb(0.25, 0.4, 0.6), rgb(0.86, 0.84, 0.76)];
        let mut rng = Rng::new(2424);
        for iy in 0..9 {
            for ix in 0..16 {
                let (x, y) = (-0.9 + ix as f32 * 0.12, 1.3 + iy as f32 * 0.12);
                let sun = ((ix as f32 - 11.0).powi(2) + (iy as f32 - 6.0).powi(2)).sqrt();
                let tree = (iy as f32) < 3.5 + 1.8 * ((ix as f32 * 1.7).sin()).abs();
                let c = if sun < 1.6 { 0 } else if sun < 2.4 { 1 } else if tree { 2 } else if iy > 6 { 4 } else { 3 };
                // a few tiles have fallen out
                if rng.chance(0.06) {
                    continue;
                }
                b.mat(L_WHITE, M_PAINT, cols[c], 0.25);
                b.rbox(Vec3::new(x, y, -0.921), Vec3::new(0.056, 0.056, 0.005), 0.004);
            }
        }
    }
    // bench: three seat boards and two back boards on welded steel frames
    b.mat(L_RUST, M_DEFAULT, rgb(0.28, 0.26, 0.24), 0.6);
    for x in [-1.35f32, 0.0, 1.35] {
        b.tube(&[Vec3::new(x, 0.1, -0.42), Vec3::new(x, 0.5, -0.42), Vec3::new(x, 0.5, -0.82), Vec3::new(x, 0.1, -0.86)], &|_| 0.022, 8, false);
        b.tube(&[Vec3::new(x, 0.5, -0.82), Vec3::new(x, 1.0, -0.9)], &|_| 0.022, 8, false);
    }
    for (k, z) in [-0.46f32, -0.6, -0.74].iter().enumerate() {
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.52 + 0.04 * k as f32, 0.46, 0.4), 0.0);
        b.uv_scale = 0.7;
        b.rbox(Vec3::new(0.0, 0.535, *z), Vec3::new(1.6, 0.022, 0.062), 0.008);
    }
    for y in [0.74f32, 0.92] {
        b.with(translate(0.0, y, -0.855 - (y - 0.5) * 0.16) * Mat4::from_rotation_x(-0.16), |b| b.rbox(Vec3::ZERO, Vec3::new(1.6, 0.062, 0.02), 0.008));
    }
    // timetable board on the right-hand wall
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.36, 0.3, 0.24), 0.0);
    b.rbox(Vec3::new(1.975, 1.55, 0.1), Vec3::new(0.012, 0.3, 0.24), 0.006);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.82, 0.8, 0.72), 0.8);
    b.boxx(Vec3::new(1.961, 1.55, 0.1), Vec3::new(0.002, 0.26, 0.2));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.12, 0.12, 0.12), 0.8);
    for k in 0..7 {
        b.boxx(Vec3::new(1.958, 1.74 - k as f32 * 0.062, 0.1), Vec3::new(0.001, 0.008, 0.16 - 0.03 * (k % 3) as f32));
    }
    // the stop sign on its own post: a yellow plate with a black A
    b.mat(L_WHITE, M_METAL, rgb(0.42, 0.42, 0.42), 0.45);
    b.cyl(Vec3::new(2.75, 0.0, 0.9), Vec3::new(2.75, 2.9, 0.9), 0.03, 0.03, 12, false, true);
    b.mat(L_WHITE, M_PAINT, rgb(0.9, 0.72, 0.08), 0.3);
    b.rbox(Vec3::new(2.75, 2.6, 0.94), Vec3::new(0.26, 0.2, 0.008), 0.02);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.6);
    for s in [-1.0f32, 1.0] {
        b.with(translate(2.75 + s * 0.055, 2.6, 0.95) * Mat4::from_rotation_z(s * 0.33), |b| b.boxx(Vec3::ZERO, Vec3::new(0.02, 0.14, 0.002)));
    }
    b.boxx(Vec3::new(2.75, 2.56, 0.95), Vec3::new(0.07, 0.016, 0.002));
    // a concrete litter urn
    concrete(&mut b, 0.8);
    b.with(translate(-2.6, 0.0, 0.7), |b| b.lathe(&[(0.0, 0.0), (0.16, 0.0), (0.2, 0.08), (0.17, 0.14), (0.24, 0.55), (0.25, 0.6), (0.2, 0.6), (0.19, 0.2), (0.0, 0.2)], 24, false));
    opaque(b)
}

pub fn lamp_post() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.9, 0.9, 0.88), 0.0);
    b.uv_scale = 0.6;
    b.cyl(Vec3::new(0.0, -0.4, 0.0), Vec3::new(0.0, 6.5, 0.0), 0.14, 0.08, 8, false, true);
    b.mat(L_RUST, M_METAL, rgb(0.4, 0.38, 0.36), 0.0);
    b.tube(&[Vec3::new(0.0, 6.2, 0.0), Vec3::new(0.0, 6.7, 0.0), Vec3::new(0.0, 6.9, 0.4), Vec3::new(0.0, 6.85, 1.0)], &|_| 0.025, 6, false);
    b.with(translate(0.0, 6.85, 1.0), |b| b.lathe(&[(0.0, 0.06), (0.2, 0.0), (0.24, -0.12)], 12, false));
    b.mat(L_WHITE, M_EMISSIVE, rgb(0.6, 0.5, 0.3), 1.0);
    b.ellipsoid(Vec3::new(0.0, 6.76, 1.0), Vec3::new(0.09, 0.06, 0.09), 8, 6, |_| 0.0);
    opaque(b)
}

/// A washing line between two posts, with sheets and clothes that move in the wind.
pub fn laundry() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2500);
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
    for x in [-2.4f32, 2.4] {
        b.rbox(Vec3::new(x, 0.85, 0.0), Vec3::new(0.04, 1.15, 0.04), 0.01);
        b.rbox(Vec3::new(x, 1.92, 0.0), Vec3::new(0.03, 0.03, 0.3), 0.008);
    }
    let rope_y = |x: f32| 1.9 - 0.12 * (1.0 - (x / 2.4).powi(2));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.75, 0.72, 0.65), 0.8);
    let rope: Vec<Vec3> = (0..=12).map(|i| {
        let x = -2.4 + i as f32 * 0.4;
        Vec3::new(x, rope_y(x), 0.0)
    }).collect();
    b.tube(&rope, &|_| 0.006, 4, false);
    // cloths: (centre x, width, drop, colour)
    let items: [(f32, f32, f32, [u8; 4]); 6] = [
        (-1.75, 0.95, 1.05, rgb(0.86, 0.86, 0.84)),
        (-0.8, 0.5, 0.62, rgb(0.25, 0.4, 0.62)),
        (-0.2, 0.42, 0.7, rgb(0.62, 0.14, 0.12)),
        (0.45, 0.6, 0.45, rgb(0.85, 0.82, 0.7)),
        (1.15, 0.45, 0.75, rgb(0.3, 0.45, 0.3)),
        (1.85, 0.7, 0.95, rgb(0.9, 0.9, 0.88)),
    ];
    for (cx, w, drop, col) in items {
        b.mat(L_CANVAS, M_DEFAULT, col, 0.0);
        b.uv_scale = 1.5;
        let rows = 4;
        let z = rng.sf() * 0.01;
        for side in [false, true] {
            let base = b.mesh.verts.len() as u32;
            for j in 0..=rows {
                let f = j as f32 / rows as f32;
                b.wind = (f * 255.0) as u8;
                for (k, dx) in [-0.5f32, 0.5].iter().enumerate() {
                    let x = cx + dx * w * (1.0 - 0.04 * f);
                    let n = if side { Vec3::NEG_Z } else { Vec3::Z };
                    b.v(Vec3::new(x, rope_y(x) - 0.01 - f * drop, z), n, Vec2::new(k as f32 * w, f * drop));
                }
            }
            for j in 0..rows as u32 {
                let a = base + j * 2;
                if side {
                    b.quad_idx(a, a + 2, a + 3, a + 1);
                } else {
                    b.quad_idx(a, a + 1, a + 3, a + 2);
                }
            }
        }
        b.wind = 0;
    }
    opaque(b)
}

/// A kitchen garden: four earthed-up rows, the inner two planted.
pub fn garden_bed(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2600 + variant as u64);
    b.mat(L_DIRT, M_DEFAULT, rgb(0.55, 0.45, 0.38), 0.0);
    b.uv_scale = 0.5;
    for x in [-1.5f32, -0.5, 0.5, 1.5] {
        b.rbox(Vec3::new(x, 0.03, 0.0), Vec3::new(0.34, 0.13, 2.9), 0.1);
    }
    // board edging
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.46, 0.4), 0.0);
    b.uv_scale = 1.0;
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * 2.0, 0.06, 0.0), Vec3::new(0.02, 0.1, 3.0), 0.005);
        b.rbox(Vec3::new(0.0, 0.06, s * 3.0), Vec3::new(2.0, 0.1, 0.02), 0.005);
    }
    for x in [-0.5f32, 0.5] {
        let mut z = -2.6;
        while z < 2.7 {
            let g = rng.range(0.75, 1.15);
            match variant % 3 {
                0 => {
                    // potato tops: low bushy mounds
                    b.mat(L_WHITE, M_FOLIAGE, rgb(0.2 * g, 0.36 * g, 0.12 * g), 0.8);
                    b.ellipsoid(Vec3::new(x + rng.sf() * 0.05, 0.3, z), Vec3::new(0.2, 0.17, 0.2), 6, 4, |p| (p.x * 23.0).sin() * (p.z * 19.0).cos() * 0.03);
                }
                1 => {
                    // onions: a few upright spears
                    b.mat(L_WHITE, M_FOLIAGE, rgb(0.24 * g, 0.42 * g, 0.2 * g), 0.7);
                    for _ in 0..4 {
                        let (ox, oz) = (rng.sf() * 0.06, rng.sf() * 0.06);
                        b.cyl(Vec3::new(x + ox, 0.14, z + oz), Vec3::new(x + ox * 3.0, 0.5 + rng.f() * 0.15, z + oz * 3.0), 0.012, 0.003, 4, false, false);
                    }
                }
                _ => {
                    // carrots and beet: feathery rosettes
                    b.mat(L_WHITE, M_FOLIAGE, rgb(0.26 * g, 0.46 * g, 0.14 * g), 0.8);
                    for k in 0..5 {
                        let a = k as f32 * 1.257 + rng.f();
                        b.with(translate(x, 0.17, z) * Mat4::from_rotation_y(a) * Mat4::from_rotation_z(0.9), |b| b.ellipsoid(Vec3::new(0.11, 0.0, 0.0), Vec3::new(0.12, 0.01, 0.045), 5, 3, |_| 0.0));
                    }
                }
            }
            z += rng.range(0.36, 0.5);
        }
    }
    opaque(b)
}

/// A polytunnel: film stretched over wooden hoops.
pub fn greenhouse() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (r, h, hl) = (1.5f32, 2.0f32, 3.0f32);
    let arc = |k: usize, n: usize| -> (f32, f32) {
        let a = k as f32 / n as f32 * std::f32::consts::PI;
        (a.cos() * r, a.sin() * h)
    };
    b.mat(L_WHITE, M_DEFAULT, rgb(0.74, 0.8, 0.76), 0.28);
    let n = 12;
    for k in 0..n {
        let ((x0, y0), (x1, y1)) = (arc(k, n), arc(k + 1, n));
        b.quad(Vec3::new(x0, y0, hl), Vec3::new(x0, y0, -hl), Vec3::new(x1, y1, -hl), Vec3::new(x1, y1, hl));
    }
    // end walls
    let outline: Vec<Vec2> = (0..=n).map(|k| {
        let (x, y) = arc(k, n);
        Vec2::new(x, y)
    }).collect();
    for z in [-hl, hl - 0.02] {
        b.with(translate(0.0, 0.0, z), |b| b.extrude(&outline, 0.02));
    }
    // hoops, base boards, door frame
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.48, 0.43, 0.37), 0.0);
    b.uv_scale = 1.0;
    let mut z = -hl;
    while z <= hl + 0.01 {
        let path: Vec<Vec3> = (0..=n).map(|k| {
            let (x, y) = arc(k, n);
            Vec3::new(x * 1.01, y * 1.01, z)
        }).collect();
        b.tube(&path, &|_| 0.025, 5, false);
        z += 1.0;
    }
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * r, 0.1, 0.0), Vec3::new(0.03, 0.12, hl), 0.006);
        b.rbox(Vec3::new(s * 0.42, 0.9, hl + 0.01), Vec3::new(0.035, 0.9, 0.03), 0.006);
    }
    b.rbox(Vec3::new(0.0, 1.8, hl + 0.01), Vec3::new(0.45, 0.035, 0.03), 0.006);
    b.rbox(Vec3::new(0.0, h * 1.01, 0.0), Vec3::new(0.03, 0.03, hl), 0.006);
    opaque(b)
}

/// An old wheeled tractor, centred on its bounding box (half extents 1.75 x 1.05 x 0.9), nose at +x.
pub fn tractor() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let y0 = -1.05;
    let blue = rgb(0.16, 0.3, 0.5);
    // hood, grille, fuel tank
    b.mat(L_PAINT, M_PAINT, blue, 0.0);
    b.uv_scale = 0.7;
    b.rbox(Vec3::new(0.85, y0 + 1.12, 0.0), Vec3::new(0.8, 0.3, 0.3), 0.07);
    b.rbox(Vec3::new(-0.2, y0 + 0.95, 0.0), Vec3::new(0.5, 0.2, 0.33), 0.04);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.8);
    b.rbox(Vec3::new(1.655, y0 + 1.1, 0.0), Vec3::new(0.01, 0.24, 0.24), 0.01);
    b.mat(L_WHITE, M_LAMP_HEAD, rgb(0.9, 0.85, 0.7), 0.1);
    for z in [-0.42f32, 0.42] {
        b.cyl(Vec3::new(1.5, y0 + 1.25, z), Vec3::new(1.6, y0 + 1.25, z), 0.09, 0.09, 10, true, true);
    }
    // engine block and gearbox: the tractor's backbone
    b.mat(L_RUST, M_DEFAULT, rgb(0.22, 0.22, 0.23), 0.0);
    b.uv_scale = 0.5;
    b.rbox(Vec3::new(0.7, y0 + 0.72, 0.0), Vec3::new(0.75, 0.2, 0.22), 0.03);
    b.rbox(Vec3::new(-0.75, y0 + 0.72, 0.0), Vec3::new(0.75, 0.26, 0.26), 0.04);
    b.cyl(Vec3::new(1.25, y0 + 0.42, -0.62), Vec3::new(1.25, y0 + 0.42, 0.62), 0.05, 0.05, 8, false, false);
    b.cyl(Vec3::new(-0.95, y0 + 0.78, -0.72), Vec3::new(-0.95, y0 + 0.78, 0.72), 0.09, 0.09, 8, false, false);
    // exhaust stack
    b.cyl(Vec3::new(0.9, y0 + 1.4, 0.24), Vec3::new(0.9, y0 + 2.1, 0.24), 0.035, 0.035, 8, false, true);
    // cab: posts and a roof
    b.mat(L_PAINT, M_PAINT, blue, 0.0);
    for (x, z) in [(-0.25f32, -0.5f32), (-0.25, 0.5), (-1.35, -0.55), (-1.35, 0.55)] {
        b.rbox(Vec3::new(x, y0 + 1.55, z), Vec3::new(0.03, 0.5, 0.03), 0.01);
    }
    b.mat(L_WHITE, M_PAINT, rgb(0.82, 0.8, 0.74), 0.3);
    b.rbox(Vec3::new(-0.8, y0 + 2.07, 0.0), Vec3::new(0.68, 0.035, 0.66), 0.03);
    // seat, steering wheel
    b.mat(L_RUBBER, M_DEFAULT, rgb(0.08, 0.07, 0.06), 0.7);
    b.rbox(Vec3::new(-1.05, y0 + 1.15, 0.0), Vec3::new(0.22, 0.06, 0.24), 0.03);
    b.rbox(Vec3::new(-1.26, y0 + 1.4, 0.0), Vec3::new(0.05, 0.22, 0.24), 0.03);
    b.cyl(Vec3::new(-0.3, y0 + 1.2, 0.0), Vec3::new(-0.62, y0 + 1.5, 0.0), 0.015, 0.015, 6, false, false);
    b.with(translate(-0.64, y0 + 1.52, 0.0) * Mat4::from_rotation_z(0.8), |b| b.lathe(&[(0.17, -0.012), (0.19, 0.0), (0.17, 0.012), (0.15, 0.0), (0.17, -0.012)], 14, false));
    // rear mudguards
    b.mat(L_PAINT, M_PAINT, blue, 0.0);
    for s in [-1.0f32, 1.0] {
        for k in 0..6 {
            let a = 0.5 + k as f32 * 0.42;
            b.with(translate(-0.95 + a.cos() * 0.84, y0 + 0.78 + a.sin() * 0.84, s * 0.72) * Mat4::from_rotation_z(a + 1.5708), |b| b.rbox(Vec3::ZERO, Vec3::new(0.19, 0.012, 0.17), 0.005));
        }
    }
    // wheels: big driven ones at the back, small steered ones in front
    for s in [-1.0f32, 1.0] {
        for (x, r, w, zc) in [(-0.95f32, 0.78f32, 0.19f32, 0.72f32), (1.25, 0.42, 0.1, 0.72)] {
            b.mat(L_RUBBER, M_RUBBER, rgb(0.05, 0.05, 0.052), 0.0);
            b.with(translate(x, y0 + r, s * zc) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2), |b| {
                b.lathe(&[(r * 0.55, -w), (r * 0.9, -w), (r, -w * 0.5), (r, w * 0.5), (r * 0.9, w), (r * 0.55, w)], 22, false);
                // lugs
                let n = 16;
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    b.with(Mat4::from_rotation_y(a) * translate(r, 0.0, 0.0) * Mat4::from_rotation_x(0.5), |b| b.rbox(Vec3::ZERO, Vec3::new(0.03, w * 0.9, 0.03), 0.008));
                }
            });
            b.mat(L_WHITE, M_PAINT, rgb(0.75, 0.2, 0.1), 0.3);
            b.cyl(Vec3::new(x, y0 + r, s * (zc - w)), Vec3::new(x, y0 + r, s * (zc + w * 0.6)), r * 0.56, r * 0.5, 14, true, true);
        }
    }
    opaque(b)
}

/// An old three-box saloon, centred on its bounding box (half extents 2.0 x 0.7 x 0.8), nose at +x.
pub fn old_car(variant: u8) -> ModelDesc {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut b = MeshBuilder::new();
    let y0 = -0.7f32;
    let col = [rgb(0.74, 0.72, 0.64), rgb(0.5, 0.16, 0.12), rgb(0.22, 0.38, 0.3)][variant as usize % 3];
    let paint = |b: &mut MeshBuilder| {
        b.mat(L_PAINT, M_PAINT, col, 0.0);
        b.uv_scale = 0.7;
    };
    let chrome = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_METAL, rgb(0.8, 0.8, 0.82), 0.2);
    };
    let black = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.022), 0.75);
    };
    let glass = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_PAINT, rgb(0.03, 0.04, 0.045), 0.05);
    };
    let (sill, wx) = (y0 + 0.3, [1.24f32, -1.2]);
    // top line of the lower body: bonnet, scuttle, waist, boot
    let top = |x: f32| -> f32 { y0 + 0.9 - 0.045 * smoothstep(0.75, 2.0, x) - 0.03 * smoothstep(-1.3, -2.0, x) };
    let half_w = |x: f32| -> f32 { 0.8 - 0.05 * (x / 2.0).powi(4) };
    // a point on the shell: u along the car, a round the section from the right sill over to the left
    let shell = |x: f32, a: f32| -> Vec3 {
        let (sn, cs) = a.sin_cos();
        // the ends are drawn in a little, like a bar of soap
        let k = 1.0 - 0.07 * smoothstep(1.75, 2.0, x.abs());
        Vec3::new(x, sill + (top(x) - sill) * sn.abs().powf(0.28) * k, half_w(x) * k * cs.signum() * cs.abs().powf(0.28))
    };
    paint(&mut b);
    b.grid(40, 20, false, |u, v| shell(lerp(-2.0, 2.0, u), v * PI), |u, v| Vec2::new(u * 4.0, v * 2.4));
    // nose and tail panels
    for s in [-1.0f32, 1.0] {
        let n = 20;
        let c = b.v(Vec3::new(s * 2.0, sill + 0.3, 0.0), Vec3::X * s, Vec2::ZERO);
        let base = b.mesh.verts.len() as u32;
        for i in 0..=n {
            let p = shell(s * 2.0, i as f32 / n as f32 * PI);
            b.v(p, Vec3::X * s, Vec2::new(p.z, p.y));
        }
        for i in 0..n as u32 {
            if s > 0.0 { b.tri(c, base + i, base + i + 1) } else { b.tri(c, base + i + 1, base + i) }
        }
    }
    // floor pan
    black(&mut b);
    b.quad(Vec3::new(-1.95, sill, 0.74), Vec3::new(1.95, sill, 0.74), Vec3::new(1.95, sill, -0.74), Vec3::new(-1.95, sill, -0.74));
    // ---- the greenhouse: glass all round, pillars and roof over it
    let (belt, roof) = (y0 + 0.895, y0 + 1.4);
    let (bf, br, rf, rr) = (0.8f32, -1.32f32, 0.3f32, -0.95f32);
    let (bw, rw) = (0.755f32, 0.62f32);
    glass(&mut b);
    for s in [-1.0f32, 1.0] {
        let (p0, p1, p2, p3) = (Vec3::new(br, belt, s * bw), Vec3::new(bf, belt, s * bw), Vec3::new(rf, roof, s * rw), Vec3::new(rr, roof, s * rw));
        if s > 0.0 { b.quad(p0, p1, p2, p3) } else { b.quad(p1, p0, p3, p2) }
    }
    b.quad(Vec3::new(bf, belt, bw), Vec3::new(bf, belt, -bw), Vec3::new(rf, roof, -rw), Vec3::new(rf, roof, rw));
    b.quad(Vec3::new(br, belt, -bw), Vec3::new(br, belt, bw), Vec3::new(rr, roof, rw), Vec3::new(rr, roof, -rw));
    paint(&mut b);
    // roof skin, crowned, with a rain gutter along each side
    b.grid(8, 8, false, |u, v| {
        let (x, z) = (lerp(rr - 0.03, rf + 0.03, u), lerp(rw + 0.02, -rw - 0.02, v));
        Vec3::new(x, roof + 0.035 * (1.0 - (v * 2.0 - 1.0).powi(4)) * (1.0 - (u * 2.0 - 1.0).powi(6)), z)
    }, |u, v| Vec2::new(u * 1.3, v * 1.3));
    b.rbox(Vec3::new((rr + rf) * 0.5, roof - 0.012, 0.0), Vec3::new((rf - rr) * 0.5 + 0.03, 0.014, rw + 0.02), 0.012);
    for s in [-1.0f32, 1.0] {
        // pillars: screen, centre, rear quarter
        for (x0, x1, r) in [(bf, rf, 0.032f32), (-0.22, -0.22, 0.028), (br, rr, 0.05)] {
            b.cyl(Vec3::new(x0, belt - 0.01, s * (bw - 0.005)), Vec3::new(x1, roof, s * (rw + 0.004)), r, r * 0.9, 10, false, false);
        }
        chrome(&mut b);
        b.cyl(Vec3::new(rr, roof + 0.004, s * (rw + 0.03)), Vec3::new(rf, roof + 0.004, s * (rw + 0.03)), 0.01, 0.01, 6, true, true);
        // waist moulding, door handles, sill strip
        b.rbox(Vec3::new(-0.25, belt - 0.03, s * (bw + 0.047)), Vec3::new(1.1, 0.008, 0.004), 0.003);
        for x in [0.36f32, -0.62] {
            b.rbox(Vec3::new(x, belt - 0.11, s * 0.806), Vec3::new(0.055, 0.011, 0.01), 0.005);
        }
        b.rbox(Vec3::new(0.02, sill + 0.03, s * 0.795), Vec3::new(0.86, 0.016, 0.006), 0.004);
        // shut lines of the doors
        black(&mut b);
        for x in [0.78f32, -0.22, -1.08] {
            b.boxx(Vec3::new(x, (sill + belt) * 0.5 + 0.02, s * 0.8005), Vec3::new(0.004, (belt - sill) * 0.5 - 0.04, 0.001));
        }
        // wing mirror
        chrome(&mut b);
        b.cyl(Vec3::new(0.72, belt + 0.01, s * 0.77), Vec3::new(0.74, belt + 0.07, s * 0.86), 0.007, 0.007, 6, false, false);
        b.blob(Vec3::new(0.74, belt + 0.09, s * 0.88), Vec3::new(0.02, 0.04, 0.055), 3, |_| 0.0);
        paint(&mut b);
    }
    // wipers
    black(&mut b);
    for z in [-0.3f32, 0.22] {
        b.cyl(Vec3::new(bf + 0.03, belt + 0.01, z), Vec3::new(bf - 0.13, belt + 0.14, z + 0.3), 0.006, 0.006, 5, false, false);
    }
    // ---- wheels sit in dark arches with a rolled lip
    for s in [-1.0f32, 1.0] {
        for x in wx {
            let c = Vec3::new(x, y0 + 0.31, 0.0);
            black(&mut b);
            b.cyl(Vec3::new(x, c.y, s * 0.6), Vec3::new(x, c.y, s * (half_w(x) + 0.003)), 0.385, 0.385, 28, false, true);
            paint(&mut b);
            let lip: Vec<Vec3> = (0..=16).map(|i| {
                let a = i as f32 / 16.0 * PI;
                Vec3::new(x + a.cos() * 0.39, c.y + a.sin() * 0.39, s * (half_w(x) + 0.004))
            }).collect();
            b.tube(&lip, &|_| 0.016, 6, false);
            b.mat(L_RUBBER, M_RUBBER, rgb(0.5, 0.5, 0.5), 0.0);
            b.with(translate(x, c.y, s * 0.735) * Mat4::from_rotation_x(FRAC_PI_2), |b| {
                b.lathe(&[(0.19, -0.085), (0.275, -0.09), (0.305, -0.06), (0.31, 0.0), (0.305, 0.06), (0.275, 0.09), (0.19, 0.085)], 28, false);
            });
            // steel wheel and a domed hubcap
            b.mat(L_PAINT, M_PAINT, rgb(0.6, 0.6, 0.58), 0.4);
            b.cyl(Vec3::new(x, c.y, s * 0.7), Vec3::new(x, c.y, s * 0.79), 0.195, 0.19, 24, false, true);
            chrome(&mut b);
            b.with(translate(x, c.y, s * 0.79) * Mat4::from_rotation_x(s * FRAC_PI_2), |b| b.lathe(&[(0.13, 0.0), (0.12, 0.022), (0.07, 0.036), (0.0, 0.04)], 20, false));
        }
    }
    // ---- front: grille, round lamps in chrome rims, indicators, bumper, plate
    black(&mut b);
    b.rbox(Vec3::new(2.0, y0 + 0.66, 0.0), Vec3::new(0.012, 0.085, 0.4), 0.01);
    chrome(&mut b);
    for k in 0..5 {
        b.boxx(Vec3::new(2.014, y0 + 0.6 + k as f32 * 0.03, 0.0), Vec3::new(0.003, 0.004, 0.39));
    }
    b.rbox(Vec3::new(2.012, y0 + 0.66, 0.0), Vec3::new(0.004, 0.092, 0.408), 0.006);
    for s in [-1.0f32, 1.0] {
        chrome(&mut b);
        b.with(translate(1.985, y0 + 0.66, s * 0.56) * Mat4::from_rotation_z(-FRAC_PI_2), |b| b.lathe(&[(0.1, 0.0), (0.108, 0.02), (0.095, 0.034)], 24, false));
        b.mat(L_WHITE, M_PAINT, rgb(0.8, 0.82, 0.8), 0.05);
        b.with(translate(1.985, y0 + 0.66, s * 0.56) * Mat4::from_rotation_z(-FRAC_PI_2), |b| b.lathe(&[(0.095, 0.03), (0.06, 0.045), (0.0, 0.05)], 24, false));
        b.mat(L_WHITE, M_PAINT, rgb(0.9, 0.45, 0.05), 0.2);
        b.rbox(Vec3::new(1.995, y0 + 0.5, s * 0.6), Vec3::new(0.01, 0.022, 0.06), 0.008);
        b.mat(L_WHITE, M_PAINT, rgb(0.75, 0.05, 0.03), 0.15);
        b.rbox(Vec3::new(-1.995, y0 + 0.68, s * 0.58), Vec3::new(0.012, 0.075, 0.13), 0.012);
        b.mat(L_WHITE, M_PAINT, rgb(0.9, 0.5, 0.05), 0.2);
        b.rbox(Vec3::new(-1.998, y0 + 0.68, s * 0.71), Vec3::new(0.01, 0.07, 0.03), 0.008);
    }
    for (x, s) in [(2.04f32, 1.0f32), (-2.04, -1.0)] {
        chrome(&mut b);
        let bar: Vec<Vec3> = [(-0.16f32, 0.81f32), (-0.03, 0.8), (0.0, 0.7), (0.01, 0.0), (0.0, -0.7), (-0.03, -0.8), (-0.16, -0.81)].iter().map(|p| Vec3::new(x + s * p.0, y0 + 0.43, p.1)).collect();
        b.tube(&bar, &|_| 0.035, 10, true);
        for z in [-0.42f32, 0.42] {
            b.rbox(Vec3::new(x + s * 0.03, y0 + 0.45, z), Vec3::new(0.02, 0.06, 0.03), 0.012);
        }
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.5);
        b.rbox(Vec3::new(x + s * 0.04, y0 + 0.43, 0.0), Vec3::new(0.004, 0.055, 0.185), 0.004);
        b.decal(crate::texgen::decal::PLATE_CAR, Vec3::new(x + s * 0.0455, y0 + 0.43, 0.0), Vec3::new(0.0, 0.0, -s * 0.17), Vec3::new(0.0, 0.05, 0.0), 0.45);
    }
    let _ = TAU;
    opaque(b)
}

/// A length of dry-stone field wall: 4 m long, the top uneven, a row of cope stones along it.
pub fn dry_wall(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(2700 + variant as u64 * 13);
    let seed = 2700 + variant as u32;
    b.mat(L_DRYWALL, M_DEFAULT, rgb(1.0, 0.98, 0.94), 0.0);
    b.uv_scale = 0.55;
    let (hl, hw) = (2.0f32, 0.28f32);
    let top = |x: f32| 0.82 + fbm2(x * 0.9 + variant as f32 * 5.0, 0.0, 2, seed, 0) * 0.14;
    // two battered faces and the ends
    for s in [-1.0f32, 1.0] {
        b.grid(
            16,
            4,
            s < 0.0,
            |u, v| {
                let x = lerp(-hl, hl, u);
                let y = lerp(-0.3, top(x), v);
                let bulge = fbm2(x * 2.3, y * 2.3 + s * 7.0, 2, seed + 3, 0) * 0.05;
                Vec3::new(x, y, s * (hw + 0.1 * (1.0 - v) + bulge))
            },
            |u, v| Vec2::new(u * 4.0, v * 1.1),
        );
    }
    for s in [-1.0f32, 1.0] {
        let x = s * hl;
        let (p0, p1, p2, p3) = (Vec3::new(x, -0.3, -hw - 0.1), Vec3::new(x, -0.3, hw + 0.1), Vec3::new(x, top(x), hw), Vec3::new(x, top(x), -hw));
        if s < 0.0 { b.quad(p0, p1, p2, p3) } else { b.quad(p1, p0, p3, p2) }
    }
    b.grid(16, 1, false, |u, v| { let x = lerp(-hl, hl, u); Vec3::new(x, top(x), lerp(hw, -hw, v)) }, |u, v| Vec2::new(u * 4.0, v * 0.6));
    // cope stones standing on edge
    b.mat(L_STONE, M_DEFAULT, rgb(0.8, 0.78, 0.72), 0.0);
    b.uv_scale = 0.5;
    let mut x = -hl + 0.12;
    while x < hl - 0.1 {
        // mostly flat stones of every size, now and then one on edge or a gap where one has gone
        let w = rng.range(0.13, 0.42);
        let h = if rng.chance(0.2) { rng.range(0.09, 0.14) } else { rng.range(0.035, 0.08) };
        if rng.chance(0.12) {
            x += w;
            continue;
        }
        b.with(translate(x + w * 0.5, top(x + w * 0.5) + h * 0.8, rng.sf() * 0.03) * Mat4::from_rotation_y(rng.sf() * 0.5) * Mat4::from_rotation_x(rng.sf() * 0.25) * Mat4::from_rotation_z(rng.sf() * 0.12), |b| b.rbox(Vec3::ZERO, Vec3::new(w * 0.5, h, hw * rng.range(0.6, 1.1)), 0.03));
        x += w + rng.range(0.005, 0.03);
    }
    opaque(b)
}

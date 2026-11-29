//! The town's smaller things: the kiosk and the substation, road signs, the notice board, heaps of
//! rubble, and what stands in the yard - a swing, washing lines, a sandbox, the bins.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::town::*;
use crate::town_bld::{desc, door, faces, letters, op, rot_y, wall, window, Op, Win};
use crate::town_mesh::slab;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn kiosk(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (KIOSK_HALF.x, KIOSK_HALF.z, 2.55f32);
    b.mat(L_CRACKED, M_DEFAULT, rgb(0.68, 0.67, 0.64), 0.0);
    b.uv_scale = 0.5;
    slab(&mut b, Vec3::new(0.0, 0.14, 0.2), hx + 0.35, hz + 0.6, 0.6, 0.02);
    let blue = rgb(0.4, 0.52, 0.6);
    faces(&mut b, hx, hz, |b, side, w| {
        let ops: Vec<(Op, u8)> = match side {
            0 => vec![(op(0.0, 2.7, 1.05, 2.1), 0)],
            1 => vec![(op(0.7, 0.8, 0.16, 2.05), 1)],
            _ => vec![(op(0.0, 1.5, 1.05, 2.1), 0)],
        };
        let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.iter().map(|o| o.0).collect() };
        b.mat(L_RUSTPAINT, M_DEFAULT, blue, 0.0);
        b.uv_scale = 0.4;
        b.uv_off = Vec2::new(side as f32 * 0.9, 0.1);
        wall(b, -w, w, 0.12, top, &holes, 0.06);
        b.uv_off = Vec2::ZERO;
        if lod == 0 {
            // the sheets meet at standing seams
            b.col = rgb(0.32, 0.42, 0.5);
            let n = (w / 0.56) as i32;
            for k in -n..=n {
                let x = k as f32 * 0.56 + 0.28;
                if x.abs() < w {
                    b.boxx(Vec3::new(x, 0.58, 0.0), Vec3::new(0.014, 0.45, 0.012));
                    b.boxx(Vec3::new(x, 2.32, 0.0), Vec3::new(0.014, 0.2, 0.012));
                }
            }
        }
        for (i, (o, what)) in ops.iter().enumerate() {
            let (cx, cy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
            if *what == 0 {
                let wn = Win { w: ow, h: oh, depth: 0.06, frame: rgb(0.6, 0.62, 0.62), kind: 3, sill: false };
                b.with(translate(cx, cy, 0.0), |b| window(b, &wn, lod.max(1), 200 + side as u8 * 3 + i as u8, 31 + side as u32));
            } else {
                b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, 0.06, rgb(0.36, 0.46, 0.54), 2, lod, 77));
            }
        }
        if side == 0 && lod < 2 {
            // the counter under the hatch, on two brackets
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.5, 0.48), 0.0);
            b.boxx(Vec3::new(0.0, 1.02, 0.14), Vec3::new(1.4, 0.015, 0.15));
            for x in [-1.1f32, 1.1] {
                b.tube(&[Vec3::new(x, 1.0, 0.27), Vec3::new(x, 0.72, 0.01)], &|_| 0.012, 2, false);
            }
        }
    });
    // the roof: a shallow tray with a visor over the hatch, and the name of what was sold here
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.34, 0.44, 0.52), 0.0);
    b.uv_scale = 0.4;
    b.with(translate(0.0, top, 0.0) * Mat4::from_rotation_x(0.04), |b| {
        if lod == 0 {
            b.rbox(Vec3::new(0.0, 0.06, 0.25), Vec3::new(hx + 0.12, 0.07, hz + 0.45), 0.03);
        } else {
            b.boxx(Vec3::new(0.0, 0.06, 0.25), Vec3::new(hx + 0.12, 0.07, hz + 0.45));
        }
    });
    if lod < 2 {
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.74, 0.66, 0.36), 0.0);
        b.uv_scale = 0.7;
        b.boxx(Vec3::new(0.0, top + 0.36, hz + 0.3), Vec3::new(1.25, 0.24, 0.02));
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.42, 0.14, 0.1), 0.0);
        b.with(translate(-0.72, top + 0.21, hz + 0.325), |b| {
            letters(b, "КВАС", 0.3, 0.008);
        });
        b.mat(L_RUST, M_METAL, rgb(0.3, 0.26, 0.22), 0.0);
        for x in [-1.0f32, 1.0] {
            b.boxx(Vec3::new(x, top + 0.26, hz + 0.27), Vec3::new(0.015, 0.2, 0.015));
        }
    }
    desc(b)
}

fn substation(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (SUBST_HALF.x, SUBST_HALF.z, SUBST_HALF.y * 2.0);
    faces(&mut b, hx, hz, |b, side, w| {
        let ops: Vec<Op> = if side == 0 { vec![op(-1.0, 1.05, 0.2, 2.2), op(1.05, 1.05, 0.2, 2.2)] } else if side >= 2 { vec![op(0.0, 1.1, 2.2, 2.75)] } else { vec![] };
        let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.clone() };
        b.mat(L_BRICK, M_DEFAULT, rgb(1.0, 0.98, 0.94), 0.0);
        b.uv_scale = 0.5;
        b.uv_off = Vec2::new(side as f32 * 2.1, 0.4);
        wall(b, -w, w, -0.6, top, &holes, 0.14);
        b.uv_off = Vec2::ZERO;
        if lod < 2 {
            b.mat(L_BRICK, M_DEFAULT, rgb(0.8, 0.78, 0.75), 0.0);
            for s in [-1.0f32, 1.0] {
                b.boxx(Vec3::new(s * (w - 0.18), top * 0.5, 0.0), Vec3::new(0.22, top * 0.5, 0.04));
            }
            b.mat(L_CONCRETE, M_DEFAULT, rgb(0.45, 0.45, 0.43), 0.0);
            b.boxx(Vec3::new(0.0, 0.0, 0.0), Vec3::new(w + 0.01, 0.2, 0.05));
        }
        for (i, o) in ops.iter().enumerate() {
            let (cx, cy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
            if side == 0 {
                b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, 0.14, rgb(0.5, 0.52, 0.52), 2, lod, 40 + i as u32));
                if lod < 2 {
                    // danger: a yellow triangle with a bolt of lightning
                    b.mat(L_WHITE, M_PAINT, rgb(0.75, 0.62, 0.08), 0.4);
                    b.with(translate(cx, 1.45, -0.07), |b| b.extrude(&[Vec2::new(-0.17, -0.12), Vec2::new(0.17, -0.12), Vec2::new(0.0, 0.18)], 0.008));
                    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.6);
                    b.with(translate(cx, 1.44, -0.064) * Mat4::from_rotation_z(0.35), |b| b.boxx(Vec3::ZERO, Vec3::new(0.012, 0.09, 0.002)));
                }
            } else {
                // louvres
                b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.95);
                b.quad(Vec3::new(o.x0, o.y0, -0.12), Vec3::new(o.x1, o.y0, -0.12), Vec3::new(o.x1, o.y1, -0.12), Vec3::new(o.x0, o.y1, -0.12));
                if lod == 0 {
                    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.5, 0.48), 0.0);
                    for k in 0..5 {
                        b.with(translate(cx, o.y0 + 0.06 + k as f32 * oh / 5.0, -0.06) * Mat4::from_rotation_x(0.7), |b| b.boxx(Vec3::ZERO, Vec3::new(ow * 0.5, 0.004, 0.06)));
                    }
                }
                let _ = cy;
            }
        }
    });
    b.mat(L_CRACKED, M_DEFAULT, rgb(0.62, 0.62, 0.6), 0.0);
    b.uv_scale = 0.5;
    b.with(translate(0.0, top, 0.0) * Mat4::from_rotation_x(-0.03), |b| {
        slab(b, Vec3::new(0.0, 0.2, 0.0), hx + 0.3, hz + 0.3, 0.2, 0.02);
        b.quad(Vec3::new(-hx - 0.3, 0.0, -hz - 0.3), Vec3::new(hx + 0.3, 0.0, -hz - 0.3), Vec3::new(hx + 0.3, 0.0, hz + 0.3), Vec3::new(-hx - 0.3, 0.0, hz + 0.3));
        b.mat(L_RUBBER, M_DEFAULT, rgb(0.15, 0.15, 0.16), 0.85);
        b.boxx(Vec3::new(0.0, 0.207, 0.0), Vec3::new(hx + 0.31, 0.008, hz + 0.31));
    });
    if lod < 2 {
        // the gantry the line comes in on: two posts, a bar, three insulators
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.42, 0.4, 0.36), 0.0);
        for x in [-1.3f32, 1.3] {
            b.boxx(Vec3::new(x, top + 1.0, -0.8), Vec3::new(0.04, 0.9, 0.04));
        }
        b.boxx(Vec3::new(0.0, top + 1.85, -0.8), Vec3::new(1.5, 0.04, 0.04));
        b.mat(L_WHITE, M_PAINT, rgb(0.5, 0.3, 0.2), 0.3);
        for x in [-0.9f32, 0.0, 0.9] {
            b.with(translate(x, top + 1.89, -0.8), |b| b.lathe(&[(0.02, 0.0), (0.06, 0.03), (0.03, 0.06), (0.065, 0.1), (0.03, 0.13), (0.05, 0.17), (0.0, 0.2)], 5, false));
        }
    }
    desc(b)
}

/// Road signs on posts of pipe: 0 the name of the place, 1 a speed limit, 2 a crossing, 3 give way.
fn sign(kind: usize, lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let post = |b: &mut MeshBuilder, x: f32, h: f32| {
        b.mat(L_PAINT, M_METAL, rgb(0.42, 0.43, 0.44), 0.5);
        b.uv_scale = 0.6;
        b.tube(&[Vec3::new(x, -0.4, 0.0), Vec3::new(x, h * 0.45, 0.0), Vec3::new(x + 0.015, h * 0.75, 0.01), Vec3::new(x, h, 0.0)], &|_| 0.03, 4, true);
    };
    let white = rgb(0.78, 0.78, 0.74);
    let red = rgb(0.55, 0.15, 0.11);
    let back = rgb(0.4, 0.41, 0.42);
    let y = 2.25;
    match kind {
        0 => {
            post(&mut b, -0.62, 2.0);
            post(&mut b, 0.62, 2.0);
            b.mat(L_PAINT, M_PAINT, white, 0.5);
            b.boxx(Vec3::new(0.0, 1.72, 0.045), Vec3::new(0.8, 0.2, 0.006));
            b.mat(L_PAINT, M_PAINT, back, 0.6);
            b.boxx(Vec3::new(0.0, 1.72, 0.036), Vec3::new(0.8, 0.2, 0.004));
            b.mat(L_WHITE, M_DEFAULT, rgb(0.04, 0.04, 0.04), 0.6);
            for (c, hh) in [(Vec3::new(0.0, 1.905, 0.052), Vec3::new(0.79, 0.012, 0.002)), (Vec3::new(0.0, 1.535, 0.052), Vec3::new(0.79, 0.012, 0.002)), (Vec3::new(-0.778, 1.72, 0.052), Vec3::new(0.012, 0.19, 0.002)), (Vec3::new(0.778, 1.72, 0.052), Vec3::new(0.012, 0.19, 0.002))] {
                b.boxx(c, hh);
            }
            if lod < 2 {
                b.with(translate(-0.66, 1.63, 0.053), |b| {
                    letters(b, "СОСНОВКА", 0.18, 0.002);
                });
            }
        }
        1 => {
            post(&mut b, 0.0, 2.6);
            b.mat(L_PAINT, M_PAINT, back, 0.6);
            b.cyl(Vec3::new(0.0, y, 0.032), Vec3::new(0.0, y, 0.04), 0.3, 0.3, 12, true, false);
            b.mat(L_PAINT, M_PAINT, red, 0.5);
            b.cyl(Vec3::new(0.0, y, 0.04), Vec3::new(0.0, y, 0.046), 0.3, 0.3, 12, false, true);
            b.mat(L_PAINT, M_PAINT, white, 0.5);
            b.cyl(Vec3::new(0.0, y, 0.046), Vec3::new(0.0, y, 0.05), 0.235, 0.235, 12, false, true);
            b.mat(L_WHITE, M_DEFAULT, rgb(0.04, 0.04, 0.04), 0.6);
            if lod < 2 {
                b.with(translate(-0.145, y - 0.1, 0.052), |b| {
                    letters(b, "40", 0.2, 0.002);
                });
            }
        }
        2 => {
            post(&mut b, 0.0, 2.6);
            b.mat(L_PAINT, M_PAINT, back, 0.6);
            b.boxx(Vec3::new(0.0, y, 0.036), Vec3::new(0.3, 0.3, 0.004));
            b.mat(L_PAINT, M_PAINT, rgb(0.18, 0.3, 0.5), 0.5);
            b.boxx(Vec3::new(0.0, y, 0.044), Vec3::new(0.3, 0.3, 0.004));
            b.mat(L_PAINT, M_PAINT, white, 0.5);
            b.with(translate(0.0, y, 0.05), |b| b.extrude(&[Vec2::new(-0.24, -0.2), Vec2::new(0.24, -0.2), Vec2::new(0.0, 0.24)], 0.004));
            // the walker: a body, a head, two legs astride
            b.mat(L_WHITE, M_DEFAULT, rgb(0.04, 0.04, 0.04), 0.6);
            b.with(translate(0.0, y - 0.02, 0.054) * Mat4::from_rotation_z(-0.15), |b| b.boxx(Vec3::ZERO, Vec3::new(0.018, 0.06, 0.002)));
            b.cyl(Vec3::new(0.012, y + 0.07, 0.052), Vec3::new(0.012, y + 0.07, 0.056), 0.022, 0.022, 5, false, true);
            for s in [-1.0f32, 1.0] {
                b.with(translate(s * 0.035, y - 0.12, 0.054) * Mat4::from_rotation_z(s * 0.45), |b| b.boxx(Vec3::ZERO, Vec3::new(0.012, 0.055, 0.002)));
            }
        }
        _ => {
            post(&mut b, 0.0, 2.6);
            b.mat(L_PAINT, M_PAINT, back, 0.6);
            b.with(translate(0.0, y, 0.036), |b| b.extrude(&[Vec2::new(-0.36, 0.2), Vec2::new(0.0, -0.42), Vec2::new(0.36, 0.2)], 0.006));
            b.mat(L_PAINT, M_PAINT, red, 0.5);
            b.with(translate(0.0, y, 0.043), |b| b.extrude(&[Vec2::new(-0.36, 0.2), Vec2::new(0.0, -0.42), Vec2::new(0.36, 0.2)], 0.006));
            b.mat(L_PAINT, M_PAINT, white, 0.5);
            b.with(translate(0.0, y, 0.049), |b| b.extrude(&[Vec2::new(-0.25, 0.14), Vec2::new(0.0, -0.3), Vec2::new(0.25, 0.14)], 0.004));
        }
    }
    desc(b)
}

fn seed_of(k: usize) -> usize {
    (k * 5) % 3
}

fn notice_board(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(4040);
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.47, 0.42), 0.0);
    b.uv_scale = 0.8;
    for x in [-0.85f32, 0.85] {
        b.uv_off = Vec2::new(x, 0.3);
        b.boxx(Vec3::new(x, 0.9, 0.0), Vec3::new(0.05, 1.3, 0.05));
    }
    b.uv_off = Vec2::ZERO;
    // the board: planks, a frame, a little roof against the rain
    for k in 0..7 {
        let g = rng.range(0.44, 0.58);
        b.col = rgb(g, g * 0.96, g * 0.9);
        b.uv_off = Vec2::new(rng.f() * 3.0, rng.f() * 3.0);
        b.boxx(Vec3::new(0.0, 0.92 + k as f32 * 0.162, 0.06), Vec3::new(0.95, 0.078, 0.012));
    }
    b.uv_off = Vec2::ZERO;
    b.mat(L_PAINTED, M_DEFAULT, rgb(0.3, 0.4, 0.46), 0.0);
    b.uv_scale = 1.0;
    b.boxx(Vec3::new(0.0, 2.02, 0.07), Vec3::new(1.0, 0.045, 0.03));
    b.boxx(Vec3::new(0.0, 0.83, 0.07), Vec3::new(1.0, 0.03, 0.03));
    b.with(translate(0.0, 2.16, 0.02) * Mat4::from_rotation_x(0.35), |b| b.boxx(Vec3::ZERO, Vec3::new(1.12, 0.012, 0.2)));
    if lod < 2 {
        // what has been pinned to it over the years: notices typed and handwritten, sun-yellowed, layered,
        // their tear-off tabs half gone
        for k in 0..12 {
            let w = rng.range(0.085, 0.12);
            let (x, y) = (rng.range(-0.85, 0.85), rng.range(1.05, 1.8));
            let rot = Mat4::from_rotation_z(rng.sf() * 0.1);
            let c = Vec3::new(x, y, 0.074 + k as f32 * 0.0008);
            b.decal(decal::notice(k + seed_of(k)), c, rot.transform_vector3(Vec3::new(w, 0.0, 0.0)), rot.transform_vector3(Vec3::new(0.0, w * 1.5, 0.0)), 0.8);
        }
    }
    desc(b)
}

/// Heaps of what was tipped: 0 broken slabs, 1 brick and plaster, 2 clinker from the boiler house.
fn rubble(variant: usize, lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(5100 + variant as u64 * 31);
    let (r, tint) = [(Vec3::new(1.55, 0.6, 1.25), rgb(0.72, 0.71, 0.68)), (Vec3::new(1.5, 0.55, 1.2), rgb(0.82, 0.62, 0.52)), (Vec3::new(2.3, 1.0, 1.9), rgb(0.2, 0.19, 0.19))][variant];
    b.mat(L_DEBRIS, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.7;
    let seed = 600 + variant as u32;
    b.blob(Vec3::new(0.0, -0.15, 0.0), r, if lod == 0 { 7 } else { 4 }, |d| fbm3(d * 2.3, 3, seed) * 0.3 - 0.25 * (1.0 - d.y).max(0.0) * 0.3);
    if lod >= 2 {
        return desc(b);
    }
    // the surface of the heap under a point, near enough
    let top = |x: f32, z: f32| -> f32 { -0.15 + r.y * (1.0 - (x / r.x).powi(2) - (z / r.z).powi(2)).max(0.0).sqrt() };
    let pieces = [8, 4, 0][variant];
    for k in 0..pieces {
        let (x, z) = (rng.sf() * r.x * 0.8, rng.sf() * r.z * 0.8);
        let (hx, hz) = (rng.range(0.25, 0.75), rng.range(0.2, 0.5));
        let g = rng.range(0.6, 0.85);
        b.mat(if k % 3 == 0 { L_CONCRETE } else { L_CRACKED }, M_DEFAULT, rgb(g, g * 0.99, g * 0.95), 0.0);
        b.uv_scale = 0.5;
        b.uv_off = Vec2::new(rng.f() * 3.0, rng.f() * 3.0);
        let m = translate(x, top(x, z) + rng.range(0.02, 0.14), z) * rot_y(rng.range(0.0, TAU)) * Mat4::from_rotation_x(rng.sf() * 0.5) * Mat4::from_rotation_z(rng.sf() * 0.5);
        b.with(m, |b| {
            // a broken slab: a full face on top, snapped off across one end
            slab(b, Vec3::ZERO, hx, hz, 0.15, 0.008);
            b.quad(Vec3::new(-hx, -0.15, -hz), Vec3::new(hx, -0.15, -hz), Vec3::new(hx, -0.15, hz), Vec3::new(-hx, -0.15, hz));
            if lod == 0 && k % 2 == 0 {
                // the reinforcement, bent where the slab let go
                b.mat(L_RUST, M_METAL, rgb(0.34, 0.26, 0.22), 0.0);
                for i in 0..3 {
                    let zz = -hz * 0.6 + i as f32 * hz * 0.6;
                    b.tube(&[Vec3::new(hx - 0.05, -0.08, zz), Vec3::new(hx + 0.18, -0.07, zz + 0.03), Vec3::new(hx + 0.3 + 0.1 * i as f32, 0.02 + 0.08 * i as f32, zz - 0.04)], &|_| 0.007, 2, false);
                }
            }
        });
    }
    b.uv_off = Vec2::ZERO;
    let bricks = [14, 46, 10][variant] / if lod == 0 { 1 } else { 3 };
    for _ in 0..bricks {
        let (x, z) = (rng.sf() * r.x * 0.95, rng.sf() * r.z * 0.95);
        let g = rng.range(0.55, 0.9);
        if variant == 2 {
            b.mat(L_DEBRIS, M_DEFAULT, rgb(0.16 * g, 0.15 * g, 0.15 * g), 0.0);
        } else {
            b.mat(L_BRICK_RED, M_DEFAULT, rgb(g, g * 0.92, g * 0.88), 0.0);
        }
        b.uv_scale = 0.5;
        b.uv_off = Vec2::new(rng.f() * 3.0, rng.f() * 3.0);
        let m = translate(x, top(x, z) + 0.04, z) * rot_y(rng.range(0.0, TAU)) * Mat4::from_rotation_x(rng.sf() * 0.6) * Mat4::from_rotation_z(rng.sf() * 0.6);
        let half = if rng.chance(0.4) { 0.07 } else { 0.125 };
        b.with(m, |b| b.boxx(Vec3::ZERO, Vec3::new(half, 0.0325, 0.06)));
    }
    b.uv_off = Vec2::ZERO;
    desc(b)
}

fn swing(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let paint = |b: &mut MeshBuilder, c: [f32; 3]| {
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(c[0], c[1], c[2]), 0.0);
        b.uv_scale = 0.6;
    };
    let h = 2.3;
    paint(&mut b, [0.6, 0.5, 0.2]);
    for x in [-1.6f32, 1.6] {
        for z in [-0.7f32, 0.7] {
            b.tube(&[Vec3::new(x, -0.3, z * 1.12), Vec3::new(x, h, 0.0)], &|_| 0.03, 4, false);
        }
        b.tube(&[Vec3::new(x, 0.75, -0.47), Vec3::new(x, 0.75, 0.47)], &|_| 0.02, 3, false);
    }
    paint(&mut b, [0.34, 0.44, 0.54]);
    b.tube(&[Vec3::new(-1.68, h, 0.0), Vec3::new(1.68, h, 0.0)], &|_| 0.032, 4, true);
    if lod < 2 {
        // one seat still hangs true; the other is down to a single rod
        b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
        let sw = Mat4::from_translation(Vec3::new(-0.65, h, 0.0)) * Mat4::from_rotation_x(0.12);
        b.with(sw, |b| {
            for s in [-1.0f32, 1.0] {
                b.cyl(Vec3::new(s * 0.2, 0.0, 0.0), Vec3::new(s * 0.2, -1.75, 0.0), 0.008, 0.008, 2, false, false);
            }
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.44, 0.36), 0.0);
            b.boxx(Vec3::new(0.0, -1.76, 0.0), Vec3::new(0.24, 0.015, 0.1));
        });
        b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
        b.with(Mat4::from_translation(Vec3::new(0.85, h, 0.0)) * Mat4::from_rotation_z(0.05), |b| {
            b.cyl(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, -1.75, 0.0), 0.008, 0.008, 2, false, false);
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.46, 0.4, 0.33), 0.0);
            b.with(translate(0.0, -1.95, 0.0) * Mat4::from_rotation_z(1.35), |b| b.boxx(Vec3::ZERO, Vec3::new(0.24, 0.015, 0.1)));
        });
    }
    desc(b)
}

// ------------------------------------------------------------------------------------------------ cloth
/// A piece of cloth with real thickness and a hem. `f(u, v)` is its middle surface, `uv` its size in
/// metres, and `aux(u, v)` gives a shade (1 = the colour set, less in the valleys of the folds) and
/// how much the wind takes it there (0..255: nothing where it is held, most at its free edge).
pub(crate) fn cloth(b: &mut MeshBuilder, nu: usize, nv: usize, thick: f32, uv: Vec2, f: &dyn Fn(f32, f32) -> Vec3, aux: &dyn Fn(f32, f32) -> (f32, f32)) {
    let base = b.col;
    let e = 4e-3;
    let w = nu as u32 + 1;
    let n1 = w * (nv as u32 + 1);
    let start = b.mesh.verts.len() as u32;
    let mut rim: Vec<(Vec3, Vec3, Vec3, Vec3, Vec2)> = Vec::with_capacity(n1 as usize);
    for side in [1.0f32, -1.0] {
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let p = f(u, v);
                let du = f((u + e).min(1.0), v) - f((u - e).max(0.0), v);
                let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
                let n = dv.cross(du).normalize_or_zero();
                let (tone, wind) = aux(u, v);
                b.col = [(base[0] as f32 * tone).min(255.0) as u8, (base[1] as f32 * tone).min(255.0) as u8, (base[2] as f32 * tone).min(255.0) as u8, base[3]];
                b.wind = wind.clamp(0.0, 255.0) as u8;
                let t = Vec2::new(u * uv.x, v * uv.y);
                b.v(p + n * side * thick * 0.5, n * side, t);
                if side > 0.0 {
                    rim.push((p, n * thick * 0.5, du.normalize_or_zero(), dv.normalize_or_zero(), t));
                }
            }
        }
    }
    for j in 0..nv as u32 {
        for i in 0..nu as u32 {
            let a = start + j * w + i;
            b.quad_idx(a, a + w, a + w + 1, a + 1);
            let a = a + n1;
            b.quad_idx(a, a + 1, a + w + 1, a + w);
        }
    }
    // the hem: the thickness of the stuff, seen at every edge
    let mut edge = |b: &mut MeshBuilder, ids: &[usize], out: &dyn Fn(usize) -> Vec3| {
        let s = b.mesh.verts.len() as u32;
        for &k in ids {
            let (p, h, _, _, t) = rim[k];
            let (u, v) = (k as u32 % w, k as u32 / w);
            let (tone, wind) = aux(u as f32 / nu as f32, v as f32 / nv as f32);
            b.col = [(base[0] as f32 * tone * 0.85) as u8, (base[1] as f32 * tone * 0.85) as u8, (base[2] as f32 * tone * 0.85) as u8, base[3]];
            b.wind = wind.clamp(0.0, 255.0) as u8;
            let n = out(k);
            b.v(p + h, n, t);
            b.v(p - h, n, t);
        }
        for k in 0..ids.len() as u32 - 1 {
            let a = s + k * 2;
            b.quad_idx(a, a + 1, a + 3, a + 2);
        }
    };
    let col_of = |i: usize| -> Vec<usize> { (0..=nv).map(|j| j * (nu + 1) + i).collect() };
    let row_of = |j: usize| -> Vec<usize> { (0..=nu).map(|i| j * (nu + 1) + i).collect() };
    edge(b, &col_of(0), &|k| -rim[k].2);
    edge(b, &col_of(nu), &|k| rim[k].2);
    edge(b, &row_of(0), &|k| -rim[k].3);
    edge(b, &row_of(nv), &|k| rim[k].3);
    b.col = base;
    b.wind = 0;
}

/// Cloth folded over a line (or over the shoulders of a shirt): `o` is the middle of the fold, `ax` runs
/// along it (its length is the width of the piece), `hang` is the way the cloth falls (a unit vector), and the two
/// halves hang `lb` behind and `lf` in front. `puff` parts the halves, `amp` is the depth of the folds, `sag` lets
/// the fold itself hang between two pegs. The wind takes it by how far below `line_y` a point is (of `reach`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn folded(b: &mut MeshBuilder, o: Vec3, ax: Vec3, hang: Vec3, lb: f32, lf: f32, puff: f32, amp: f32, sag: f32, thick: f32, stripe: f32, seed: u32, wind: f32, line_y: f32, reach: f32, fine: usize) {
    let w = ax.length();
    let r = |k: i32| h01(hash2i(seed as i32, k, 4411));
    let ph = [r(1) * TAU, r(2) * TAU, r(3) * TAU, r(4) * TAU, r(5) * TAU, r(6) * TAU];
    let nf = (w / (0.2 + 0.1 * r(7))).max(1.2);
    let zdir = ax.cross(hang).normalize_or_zero();
    let zdir = if zdir.z < 0.0 { -zdir } else { zdir };
    let fold = move |u: f32, s: f32| -> f32 {
        let k = if s > 0.0 { 0 } else { 3 };
        (u * nf * TAU + ph[k]).sin() * 0.55 + (u * nf * 2.3 * TAU + ph[k + 1]).sin() * 0.25 + (u * PI + ph[k + 2]).sin() * 0.35
    };
    let (lb, lf) = (lb.max(0.02), lf.max(0.02));
    // v: 0 the hem behind, 1/2 the fold, 1 the hem in front
    let t_of = move |v: f32| if v < 0.5 { -lb * (1.0 - 2.0 * v) } else { lf * (2.0 * v - 1.0) };
    let surf = move |u: f32, v: f32| -> Vec3 {
        let t = t_of(v);
        let d = t.abs();
        let len = if t < 0.0 { lb } else { lf };
        let dn = d / len;
        let sg = (t / 0.03).clamp(-1.0, 1.0);
        let grow = smoothstep(0.0, 0.3, d);
        // the folds gather the cloth: it is narrower at the hem than on the line, and the hem is never level
        let x = (u - 0.5) * (1.0 - 0.07 * dn * (amp / 0.04).min(1.5));
        let droop = sag * 4.0 * u * (1.0 - u) * (1.0 - 0.6 * dn);
        let hemw = ((u * nf * TAU + ph[2]).sin() * 0.012 + (u * 5.0 + ph[5]).sin() * 0.015) * dn * (amp / 0.04).min(1.0);
        o + ax * x + hang * (d - 0.008 * (1.0 - (t / 0.03).clamp(-1.0, 1.0).powi(2)) + droop + hemw) + zdir * (sg * (0.007 + puff * (dn * PI).sin().max(0.0).powf(0.6) * (0.4 + 0.6 * (u * PI).sin())) + fold(u, t) * amp * grow * (0.45 + 0.55 * dn))
    };
    let aux = move |u: f32, v: f32| -> (f32, f32) {
        let t = t_of(v);
        let p = surf(u, v);
        let depth = fold(u, t) * if t < 0.0 { 1.0 } else { -1.0 };
        let below = saturate((line_y - p.y) / reach.max(0.05));
        let dn = t.abs() / if t < 0.0 { lb } else { lf };
        let band = 1.0 - stripe * (1.0 - (dn - 0.8).abs() / 0.11).max(0.0);
        ((1.0 - 0.13 * smoothstep(0.0, 0.3, t.abs()) * (0.5 + 0.5 * depth).clamp(0.0, 1.0)) * band, below.powf(1.4) * wind)
    };
    let (nu, nv) = match fine {
        0 => ((((w / 0.055).ceil() as usize).clamp(4, 22)), 2 * (((lf.max(lb) / 0.12).ceil() as usize).clamp(2, 8))),
        1 => ((((w / 0.11).ceil() as usize).clamp(3, 9)), 2 * (((lf.max(lb) / 0.25).ceil() as usize).clamp(2, 4))),
        _ => (2, 2),
    };
    cloth(b, nu, nv, thick, Vec2::new(w, lb + lf), &surf, &aux);
}

/// One thing pegged to a washing line that runs along x at height `y` through z = 0: `x` is its left edge,
/// `w` its width on the line and `drop` how far it hangs. Kinds: 0 a sheet thrown over the line, 1 a towel
/// with a stripe, 2 a shirt by its shoulders, 3 trousers by the waist, 4 a pillowcase by two corners.
#[allow(clippy::too_many_arguments)]
pub(crate) fn washing(b: &mut MeshBuilder, kind: u32, x: f32, y: f32, w: f32, drop: f32, col: [f32; 3], seed: u32, wind: f32, fine: usize) {
    let r = |k: i32| h01(hash2i(seed as i32, k, 977));
    b.mat(L_CANVAS, M_DEFAULT, rgb(col[0], col[1], col[2]), 0.0);
    b.uv_scale = 1.5;
    b.uv_off = Vec2::new(r(1) * 3.0, r(2) * 3.0);
    let c = Vec3::new(x + w * 0.5, y, 0.0);
    let mut pegs: Vec<f32> = vec![x + w * 0.1, x + w * 0.9];
    match kind {
        0 => {
            folded(b, c, Vec3::X * w, -Vec3::Y, drop * (0.5 + 0.45 * r(3)), drop, 0.012, 0.045, 0.0, 0.004, 0.0, seed, wind, y, drop, fine);
            if w > 0.8 {
                pegs.push(x + w * 0.5);
            }
        }
        1 => {
            folded(b, c, Vec3::X * w, -Vec3::Y, drop * (0.75 + 0.2 * r(3)), drop, 0.01, 0.02, 0.0, 0.009, 0.5, seed, wind, y, drop, fine);
        }
        2 => {
            // a shirt: the body hangs from the shoulder seam, a sleeve falls from either end of it
            let bw = w * 0.6;
            folded(b, c, Vec3::X * bw, -Vec3::Y, drop, drop * 0.97, 0.03, 0.022, 0.0, 0.004, 0.0, seed, wind, y, drop, fine);
            for s in [-1.0f32, 1.0] {
                let a = 0.95 + 0.4 * r(if s < 0.0 { 5 } else { 6 });
                let dir = Vec3::new(s * a.cos(), -a.sin(), 0.0);
                let sl = drop * (0.5 + 0.2 * r(7));
                let sh = c + Vec3::X * s * (bw * 0.5 - 0.02) - Vec3::Y * 0.01;
                folded(b, sh + dir * sl * 0.5 + Vec3::Z * s * 0.004, dir * sl, Vec3::new(-s * a.sin(), -a.cos(), 0.0), 0.13, 0.13, 0.018, 0.006, 0.0, 0.004, 0.0, seed + 7, wind, y, drop, (fine + 1).min(2));
            }
            // the collar: a doubled band standing a little proud
            if fine == 0 {
                b.col = rgb(col[0] * 0.86, col[1] * 0.86, col[2] * 0.86);
                folded(b, c + Vec3::Y * 0.004, Vec3::X * 0.17, -Vec3::Y, 0.05, 0.06, 0.012, 0.002, 0.0, 0.006, 0.0, seed + 9, 0.0, y, drop, 1);
            }
            pegs = vec![x + w * 0.5 - bw * 0.42, x + w * 0.5 + bw * 0.42];
        }
        3 => {
            // trousers: the seat, and a leg from either side of it, each folded at its outer seam
            let hip = drop * 0.3;
            folded(b, c, Vec3::X * w, -Vec3::Y, hip, hip, 0.03, 0.01, 0.0, 0.005, 0.0, seed, wind, y, drop, fine);
            for s in [-1.0f32, 1.0] {
                let lean = s * 0.05 * (r(8) - 0.3);
                let down = Vec3::new(lean, -1.0, 0.0).normalize();
                let ll = drop - hip + 0.03;
                let top = c + Vec3::X * s * (w * 0.5 - 0.004) - Vec3::Y * (hip - 0.03);
                folded(b, top + down * ll * 0.5, down * ll, Vec3::new(-s, 0.0, 0.0), w * 0.47, w * 0.47, 0.022, 0.008, 0.0, 0.005, 0.0, seed + 3, wind, y, drop, (fine + 1).min(2));
            }
        }
        _ => folded(b, c, Vec3::X * w, -Vec3::Y, drop, drop, 0.025, 0.012, 0.03 + 0.03 * r(3), 0.004, 0.0, seed, wind, y, drop, fine),
    }
    b.uv_off = Vec2::ZERO;
    if fine == 0 {
        // pegs: wooden ones, and now and then a plastic one
        for (k, px) in pegs.iter().enumerate() {
            let hue = r(20 + k as i32);
            let pc = if hue < 0.55 { [0.62, 0.5, 0.34] } else if hue < 0.7 { [0.7, 0.16, 0.12] } else if hue < 0.85 { [0.2, 0.34, 0.6] } else { [0.75, 0.66, 0.2] };
            b.mat(L_WHITE, M_DEFAULT, rgb(pc[0], pc[1], pc[2]), 0.6);
            b.with(translate(*px, y - 0.012, 0.0) * Mat4::from_rotation_z((r(30 + k as i32) - 0.5) * 0.5), |b| {
                b.boxx(Vec3::new(0.0, 0.0, 0.013), Vec3::new(0.006, 0.036, 0.004));
                b.boxx(Vec3::new(0.0, 0.0, -0.013), Vec3::new(0.006, 0.036, 0.004));
                b.boxx(Vec3::new(0.0, 0.016, 0.0), Vec3::new(0.0065, 0.006, 0.014));
            });
        }
    }
}

/// A row of washing along a sagging line from x0 to x1 (`y_at` gives the height of the line): sheets, shirts,
/// towels, each hung its own way. Returns nothing; the line itself is the caller's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn washing_row(b: &mut MeshBuilder, x0: f32, x1: f32, y_at: &dyn Fn(f32) -> f32, z: f32, max_drop: f32, seed: u32, wind: f32, fine: usize) {
    let mut rng = Rng::new(seed as u64 * 31 + 5);
    let cols = [[0.86, 0.86, 0.83], [0.3, 0.42, 0.62], [0.62, 0.2, 0.16], [0.84, 0.8, 0.64], [0.36, 0.5, 0.38], [0.9, 0.9, 0.88], [0.78, 0.6, 0.66], [0.25, 0.27, 0.34], [0.8, 0.72, 0.4]];
    let mut x = x0 + rng.f() * 0.25;
    let mut k = 0u32;
    loop {
        let kind = [0u32, 2, 1, 3, 4, 2, 0, 1][(rng.int(8)) as usize];
        let (w, drop) = match kind {
            0 => (rng.range(0.75, 1.25), rng.range(0.75, 1.1)),
            1 => (rng.range(0.32, 0.45), rng.range(0.45, 0.65)),
            2 => (rng.range(0.7, 0.8), rng.range(0.6, 0.72)),
            3 => (rng.range(0.36, 0.42), rng.range(0.85, 1.0)),
            _ => (rng.range(0.45, 0.6), rng.range(0.4, 0.55)),
        };
        if x + w > x1 {
            break;
        }
        let c = if kind == 0 && rng.chance(0.6) { cols[[0usize, 5, 3][rng.int(3) as usize]] } else if kind == 3 { cols[[1usize, 7, 4][rng.int(3) as usize]] } else { cols[rng.int(cols.len() as u32) as usize] };
        let y = y_at(x + w * 0.5);
        b.with(translate(0.0, 0.0, z), |b| washing(b, kind, x, y, w, drop.min(max_drop), c, seed * 17 + k, wind, fine));
        x += w + rng.range(0.06, 0.45);
        k += 1;
    }
}

/// Two T-posts and the lines between them, with what was hung out this morning.
fn clothes(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.42, 0.44, 0.4), 0.0);
    b.uv_scale = 0.6;
    for x in [-3.0f32, 3.0] {
        b.tube(&[Vec3::new(x, -0.3, 0.0), Vec3::new(x, 2.1, 0.0)], &|_| 0.03, 4, false);
        b.tube(&[Vec3::new(x, 2.08, -0.6), Vec3::new(x, 2.08, 0.6)], &|_| 0.022, 3, true);
        b.tube(&[Vec3::new(x, 1.55, 0.0), Vec3::new(x, 2.06, 0.42)], &|_| 0.012, 2, false);
    }
    if lod >= 2 {
        return desc(b);
    }
    for (li, z) in [-0.5f32, 0.0, 0.5].iter().enumerate() {
        let sag = 0.13 + 0.05 * li as f32;
        let line: Vec<Vec3> = (0..=10).map(|k| {
            let t = k as f32 / 10.0;
            Vec3::new(lerp(-3.0, 3.0, t), 2.09 - sag * 4.0 * t * (1.0 - t), *z)
        }).collect();
        b.mat(L_WHITE, M_DEFAULT, rgb(0.7, 0.7, 0.66), 0.7);
        b.wind = 0;
        b.tube(&line, &|_| 0.004, 2, false);
        if li == 1 {
            continue;
        }
        let zz = *z;
        washing_row(&mut b, -2.75, 2.75, &|x| {
            let t = (x + 3.0) / 6.0;
            2.09 - sag * 4.0 * t * (1.0 - t)
        }, zz, 1.1, 7300 + li as u32, 150.0, lod);
    }
    desc(b)
}

/// A sandbox under a tin toadstool.
fn sandbox(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    b.mat(L_PAINTED, M_DEFAULT, rgb(0.5, 0.42, 0.26), 0.0);
    b.uv_scale = 1.0;
    for s in [-1.0f32, 1.0] {
        b.uv_off = Vec2::new(s, 0.2);
        b.boxx(Vec3::new(0.0, 0.14, s * 1.25), Vec3::new(1.3, 0.16, 0.025));
        b.boxx(Vec3::new(s * 1.25, 0.14, 0.0), Vec3::new(0.025, 0.16, 1.3));
        // a board across each corner to sit on
        for t in [-1.0f32, 1.0] {
            b.with(translate(s * 1.02, 0.3, t * 1.02) * rot_y(-s * t * FRAC_PI_2 * 0.5), |b| b.boxx(Vec3::ZERO, Vec3::new(0.3, 0.015, 0.09)));
        }
    }
    b.uv_off = Vec2::ZERO;
    b.mat(L_DIRT, M_DEFAULT, rgb(0.95, 0.88, 0.7), 0.0);
    b.uv_scale = 0.5;
    b.grid(8, 8, false, |u, v| Vec3::new(lerp(-1.22, 1.22, u), 0.14 + 0.12 * fbm2(u * 3.0, v * 3.0, 2, 77, 0) + 0.1 * (1.0 - ((u - 0.6).powi(2) + (v - 0.4).powi(2)) * 6.0).max(0.0), lerp(1.22, -1.22, v)), |u, v| Vec2::new(u * 2.4, v * 2.4));
    // the toadstool
    b.mat(L_PAINT, M_METAL, rgb(0.42, 0.43, 0.44), 0.5);
    b.cyl(Vec3::new(0.0, -0.3, 0.0), Vec3::new(0.0, 2.1, 0.0), 0.05, 0.045, 5, false, false);
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.62, 0.2, 0.15), 0.0);
    b.uv_scale = 0.5;
    b.lathe(&[(1.3, 1.98), (1.27, 2.03), (0.75, 2.36), (0.3, 2.56), (0.0, 2.62)], 10, false);
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.2, 0.16), 0.0);
    b.lathe(&[(0.0, 2.05), (1.28, 1.99)], 10, false);
    if lod < 2 {
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.84, 0.82, 0.76), 0.0);
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU + 0.3;
            let rr = if k % 2 == 0 { 0.95 } else { 0.5 };
            let y = if k % 2 == 0 { 2.24 } else { 2.48 };
            b.blob(Vec3::new(a.cos() * rr, y, a.sin() * rr), Vec3::new(0.1, 0.035, 0.1), 2, |_| 0.0);
        }
    }
    desc(b)
}

/// The rubbish point: three walls of concrete slab and two steel skips.
fn bins(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    b.mat(L_CRACKED, M_DEFAULT, rgb(0.66, 0.65, 0.62), 0.0);
    b.uv_scale = 0.5;
    slab(&mut b, Vec3::new(0.0, 0.05, 0.0), 2.4, 1.35, 0.4, 0.02);
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.74, 0.73, 0.7), 0.0);
    for k in 0..3 {
        b.uv_off = Vec2::new(k as f32 * 1.3, 0.2);
        b.with(translate(-1.5 + k as f32 * 1.5, 0.0, -1.2) * Mat4::from_rotation_x(0.02 * (k as f32 - 1.0)), |b| b.boxx(Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.74, 0.85, 0.05)));
    }
    for s in [-1.0f32, 1.0] {
        b.uv_off = Vec2::new(s * 2.0, 0.7);
        b.with(translate(s * 2.25, 0.0, -0.35) * Mat4::from_rotation_z(s * 0.03), |b| b.boxx(Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.05, 0.85, 0.85)));
    }
    b.uv_off = Vec2::ZERO;
    for (k, x) in [-1.05f32, 1.1].iter().enumerate() {
        b.with(translate(*x, 0.05, -0.3) * rot_y(if k == 0 { 0.06 } else { -0.1 }), |b| {
            b.mat(L_RUSTPAINT, M_DEFAULT, if k == 0 { rgb(0.32, 0.44, 0.34) } else { rgb(0.42, 0.4, 0.34) }, 0.0);
            b.uv_scale = 0.5;
            // a skip: wider at the top than at the foot, a rolled rim, runners underneath
            let (r0, r1, h0, h1) = (0.36, 0.5, 0.12, 1.12);
            for q in 0..4 {
                b.with(rot_y(q as f32 * FRAC_PI_2), |b| {
                    b.quad(Vec3::new(-r0, h0, r0), Vec3::new(r0, h0, r0), Vec3::new(r1, h1, r1), Vec3::new(-r1, h1, r1));
                    if lod == 0 {
                        b.boxx(Vec3::new(0.0, (h0 + h1) * 0.5, (r0 + r1) * 0.5 + 0.008), Vec3::new(0.02, (h1 - h0) * 0.5, 0.01));
                    }
                });
            }
            b.quad(Vec3::new(-r0, h0, -r0), Vec3::new(r0, h0, -r0), Vec3::new(r0, h0, r0), Vec3::new(-r0, h0, r0));
            if lod < 2 {
                let rim: Vec<Vec3> = [(-r1, r1), (r1, r1), (r1, -r1), (-r1, -r1), (-r1, r1)].iter().map(|p| Vec3::new(p.0, h1, p.1)).collect();
                b.tube(&rim, &|_| 0.02, 2, false);
                for z in [-0.25f32, 0.25] {
                    b.boxx(Vec3::new(0.0, 0.06, z), Vec3::new(0.4, 0.06, 0.03));
                }
                // the lid: thrown back on one, half shut on the other
                b.with(translate(0.0, h1, -r1) * Mat4::from_rotation_x(if k == 0 { -1.9 } else { -0.25 }), |b| b.boxx(Vec3::new(0.0, 0.01, r1), Vec3::new(r1 + 0.02, 0.01, r1 + 0.02)));
                // and what is in it
                b.mat(L_DEBRIS, M_DEFAULT, rgb(0.4, 0.38, 0.34), 0.0);
                b.blob(Vec3::new(0.0, h1 - 0.22, 0.0), Vec3::new(0.44, 0.22, 0.44), 3, |d| fbm3(d * 3.0, 2, 71) * 0.4);
            }
        });
    }
    desc(b)
}

/// The frame carpets are beaten on, and a carpet left over it.
fn carpet_frame(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.4, 0.44, 0.4), 0.0);
    b.uv_scale = 0.6;
    b.tube(&[Vec3::new(-1.3, -0.3, 0.0), Vec3::new(-1.3, 1.92, 0.0), Vec3::new(-1.22, 2.0, 0.0), Vec3::new(1.22, 2.0, 0.0), Vec3::new(1.3, 1.92, 0.0), Vec3::new(1.3, -0.3, 0.0)], &|_| 0.028, 4, false);
    b.tube(&[Vec3::new(-1.3, 0.9, 0.0), Vec3::new(1.3, 0.9, 0.0)], &|_| 0.02, 3, false);
    if lod < 2 {
        // the carpet: thrown over the bar, hanging further down one side
        b.mat(L_CANVAS, M_DEFAULT, rgb(0.46, 0.14, 0.11), 0.0);
        b.uv_scale = 1.6;
        let o = Vec3::new(0.05, 2.034, 0.0);
        folded(&mut b, o, Vec3::X * 1.6, -Vec3::Y, 0.55, 1.0, 0.012, 0.005, 0.0, 0.016, 0.0, 41, 40.0, 2.03, 1.0, lod);
        // its border in ochre, woven a little proud of the pile, and a fringe at each end
        b.mat(L_CANVAS, M_DEFAULT, rgb(0.66, 0.5, 0.24), 0.0);
        for sx in [-1.0f32, 1.0] {
            folded(&mut b, o + Vec3::X * sx * 0.7, Vec3::X * 0.07, -Vec3::Y, 0.552, 1.002, 0.012, 0.0, 0.0, 0.024, 0.0, 41, 40.0, 2.03, 1.0, lod + 1);
        }
        if lod == 0 {
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.8, 0.74, 0.6), 0.0);
            for (zz, yy) in [(0.022f32, 2.03 - 1.0), (-0.022, 2.03 - 0.55)] {
                for k in 0..40 {
                    let x = -0.74 + 1.58 * k as f32 / 39.0;
                    b.wind = 70;
                    b.boxx(Vec3::new(x, yy - 0.03, zz), Vec3::new(0.006, 0.03, 0.003));
                }
            }
            b.wind = 0;
        }
    }
    desc(b)
}

fn urn(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.8, 0.79, 0.74), 0.0);
    b.uv_scale = 0.6;
    b.lathe(&[(0.0, 0.0), (0.16, 0.0), (0.2, 0.08), (0.17, 0.14), (0.24, 0.55), (0.25, 0.6), (0.2, 0.6), (0.19, 0.2), (0.0, 0.2)], 9, false);
    b.mat(L_DEBRIS, M_DEFAULT, rgb(0.3, 0.28, 0.25), 0.0);
    b.cyl(Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.0, 0.47, 0.0), 0.19, 0.2, 6, false, true);
    desc(b)
}

pub fn model(id: u8) -> (Vec<ModelDesc>, [f32; 2], f32) {
    let three = |f: &dyn Fn(usize) -> ModelDesc| vec![f(0), f(1), f(2)];
    match id {
        T_KIOSK => (three(&kiosk), [30.0, 90.0], 1e9),
        T_SUBST => (three(&substation), [34.0, 100.0], 1e9),
        x if (T_SIGN..T_SIGN + 4).contains(&x) => (three(&|l| sign((x - T_SIGN) as usize, l)), [22.0, 60.0], 320.0),
        T_BOARD => (three(&notice_board), [22.0, 60.0], 320.0),
        x if (T_RUBBLE..T_RUBBLE + 3).contains(&x) => (three(&|l| rubble((x - T_RUBBLE) as usize, l)), [24.0, 70.0], 380.0),
        T_SWING => (three(&swing), [28.0, 80.0], 380.0),
        T_CLOTHES => (three(&clothes), [30.0, 90.0], 380.0),
        T_SANDBOX => (three(&sandbox), [28.0, 80.0], 380.0),
        T_BINS => (three(&bins), [28.0, 80.0], 420.0),
        T_CARPET => (three(&carpet_frame), [26.0, 70.0], 340.0),
        _ => (vec![urn(0), urn(2)], [16.0, 1e9], 160.0),
    }
}

#[allow(dead_code)]
fn _unused() {
    let _ = PI;
}

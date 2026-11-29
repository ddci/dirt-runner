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
    let mut rng = Rng::new(7300);
    for (li, z) in [-0.5f32, 0.0, 0.5].iter().enumerate() {
        let sag = 0.1 + 0.05 * li as f32;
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
        let mut x = -2.5 + rng.f() * 0.5;
        while x < 2.4 {
            let (w, drop) = (rng.range(0.35, 0.9), rng.range(0.5, 1.05));
            let c = [[0.86, 0.86, 0.84], [0.3, 0.42, 0.62], [0.62, 0.2, 0.16], [0.84, 0.8, 0.64], [0.36, 0.5, 0.38], [0.9, 0.9, 0.88]][rng.int(6) as usize];
            let t = (x + w * 0.5 + 3.0) / 6.0;
            let y = 2.09 - sag * 4.0 * t * (1.0 - t);
            b.mat(L_CANVAS, M_DEFAULT, rgb(c[0], c[1], c[2]), 0.0);
            b.uv_scale = 1.5;
            b.wind = 60;
            let zz = *z;
            b.grid(3, 3, false, |u, v| Vec3::new(x + u * w, y - drop * (1.0 - v), zz + (u * 6.0).sin() * 0.025 * (1.0 - v)), |u, v| Vec2::new(u * w, v * drop));
            b.wind = 0;
            x += w + rng.range(0.08, 0.7);
        }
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
    b.tube(&[Vec3::new(-1.3, 1.25, 0.0), Vec3::new(1.3, 1.25, 0.0)], &|_| 0.02, 3, false);
    if lod < 2 {
        // the carpet: thrown over the bar, hanging further down one side
        b.wind = 22;
        for (s, drop) in [(1.0f32, 1.0f32), (-1.0, 0.55)] {
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.46, 0.14, 0.11), 0.0);
            b.uv_scale = 1.6;
            b.grid(4, 4, s < 0.0, |u, v| Vec3::new(lerp(-0.75, 0.85, u), 2.03 - drop * (1.0 - v) + 0.03 * v * v, s * (0.035 + 0.02 * (1.0 - v) + (u * 7.0).sin() * 0.01)), |u, v| Vec2::new(u * 1.6, v * drop));
            // its border, in ochre
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.66, 0.5, 0.24), 0.0);
            for e in [0.06f32, 0.94] {
                b.grid(1, 4, s < 0.0, |u, v| Vec3::new(lerp(-0.75, 0.85, e) + (u - 0.5) * 0.07, 2.03 - drop * (1.0 - v) + 0.03 * v * v, s * (0.04 + 0.02 * (1.0 - v))), |u, v| Vec2::new(u * 0.1, v * drop));
            }
        }
        b.wind = 0;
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
